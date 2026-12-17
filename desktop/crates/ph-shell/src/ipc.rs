//! 主进程与界面进程之间的命名管道通道（NDJSON，一行一条消息）。
//!
//! # 为什么需要它
//!
//! 常驻内存的大头是 WebView2。界面改成独立进程后，关窗就等于结束界面进程，
//! WebView2 全部退出；托盘与设备监测留在主进程（纯 Rust），两边靠这条管道对话。
//!
//! # 消息形态
//!
//! 每行一条 JSON，按 `type` 区分。参数与状态都走 `serde_json::Value`，
//! 这样新增命令不用在两个 crate 里各写一份强类型。
//!
//! # 线程模型
//!
//! 读写各用一把锁，也各走一条单向管道：读线程会长时间阻塞在 `read_line` 上，
//! 若与写共用一条同步管道，主进程推状态时就会被卡住（见 [`UP_SUFFIX`] 的说明）。
//!
//! * 服务端（主进程）：两条管道各一个接受线程，凑齐两半后每条连接一个读线程；
//!   [`Server::send`] 可从任意线程调用。
//! * 客户端（界面进程）：一个阻塞读线程；写操作串行化。

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{
    PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

/// 下行管道名的固定部分（主进程写、界面读）。上行是同名加 `.up`。
pub const PIPE_BASE: &str = r"\\.\pipe\PowerHub.UI";

/// 单条消息的长度上限（防止坏数据把内存吃满）。
const MAX_LINE: usize = 4 * 1024 * 1024;

/// 界面进程发给主进程的消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ClientMessage {
    /// 刚连上，请求一份完整状态。
    Hello,
    /// 执行一条后端命令（改名、改偏好、恢复默认……）。
    Command {
        /// 请求编号，服务端在 [`ServerMessage::Result`] 里原样带回。
        id: u64,
        /// 命令名（与旧前端的 `invoke` 名称一致）。
        name: String,
        /// 参数，缺省为空对象。
        #[serde(default)]
        args: Value,
    },
    /// 拉一次最新状态（界面每 300ms 发一次；应答是 [`ServerMessage::State`]）。
    ///
    /// 用轮询而不是服务端主动推：主动推要在读线程阻塞时往同一管道写，
    /// 实测会互相卡住；请求-应答只有一条写入路径，稳定得多。
    Poll,
    /// 界面换了页面。主进程记下来，下次新开界面进程就回到这一页。
    Page {
        /// 页面名（`devices` / `settings`）。
        page: String,
    },
    /// 界面首帧画好了。
    ///
    /// 主进程把「待补弹的设备卡片」留到这个时刻才发：界面进程刚起来时网页还在加载，
    /// 早发过去的事件会被丢掉，卡片就永远不出现。
    Ready,
}

/// 主进程发给界面进程的消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ServerMessage {
    /// 连接已建立；`version` 用于发现新旧版本混搭。
    Welcome {
        /// 主进程版本。
        version: String,
    },
    /// 全量状态（应答 [`ClientMessage::Poll`]）。
    State {
        /// 与旧 `powerhub:state` 事件同一份 JSON。
        state: Value,
        /// 主进程要求界面退出（用户在托盘选了退出）。
        #[serde(default)]
        quit: bool,
    },
    /// 某条命令的执行结果。
    Result {
        /// 与请求里的 `id` 对应。
        id: u64,
        /// 是否成功。
        ok: bool,
        /// 失败原因（成功时为 `None`）。
        #[serde(default)]
        error: Option<String>,
        /// 返回值：改设置时是全量状态，检查更新时是更新信息，
        /// 选数据目录时是选中的路径。
        #[serde(default)]
        value: Option<Value>,
    },
    /// 主进程要求界面切页（托盘菜单「设置」等）。
    Show {
        /// 目标页面；`None` 表示保持上次页面。
        #[serde(default)]
        page: Option<String>,
    },
    /// 主进程要求弹出某台设备的浮层。
    Peek {
        /// 设备 id。
        device: String,
        /// 点击托盘时的屏幕坐标（物理像素）；老消息缺省时由界面按当前光标定位。
        #[serde(default)]
        point: Option<(i32, i32)>,
    },
    /// 主进程要求界面退出（用户在托盘选了退出）。
    Quit,
}

/// 上行管道名的后缀：界面写、主进程读。
///
/// # 为什么拆成两条单向管道
///
/// 同步（非 Overlapped）命名管道的同一个文件对象上一次只能挂一个 I/O：
/// 读线程正阻塞在 `ReadFile` 上时，另一端（哪怕用的是 `try_clone` 出来的句柄副本，
/// 底层还是同一个文件对象）发起的 `WriteFile` 会一直排队，直到那次读完成。
/// 界面进程的读线程是常驻阻塞读，于是它的「写」永远等不到机会，
/// 主进程与界面互相等，整个程序冻结——窗口不出现、托盘也没反应。
/// 拆成两条各管一个方向后，一条上的阻塞读不再影响另一条上的写。
const UP_SUFFIX: &str = ".up";

/// 上行（界面 → 主进程）管道名。
fn upstream_of(path: &str) -> String {
    format!("{path}{UP_SUFFIX}")
}

/// 一条连接：读一半 + 写一半，各一把锁，也各走一条管道。
struct Connection {
    reader: Mutex<BufReader<File>>,
    writer: Mutex<File>,
}

impl Connection {
    /// 读端与写端分别来自两条单向管道。
    fn new(reader: File, writer: File) -> Self {
        Self {
            reader: Mutex::new(BufReader::new(reader)),
            writer: Mutex::new(writer),
        }
    }

    /// 写一条消息（自动补换行）。
    ///
    /// 写完就返回，**不调 `flush()`**：管道没有用户态缓冲，`WriteFile` 返回时
    /// 对端已经能读到；而 `FlushFileBuffers` 会一直等到对端把数据读走，
    /// 对端还没读到的那一刻反而会把写线程卡住。
    fn send<T: Serialize>(&self, message: &T) -> Result<(), String> {
        let mut line = serde_json::to_string(message).map_err(|error| error.to_string())?;
        line.push('\n');
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| String::from("写入端状态损坏"))?;
        writer
            .write_all(line.as_bytes())
            .map_err(|error| error.to_string())
    }

    /// 读一条消息；对端关闭返回 `Ok(None)`。
    fn recv<T: for<'de> Deserialize<'de>>(&self) -> Result<Option<T>, String> {
        let mut line = String::new();
        let read = {
            let mut reader = self
                .reader
                .lock()
                .map_err(|_| String::from("读取端状态损坏"))?;
            reader
                .read_line(&mut line)
                .map_err(|error| error.to_string())?
        };
        if read == 0 {
            return Ok(None);
        }
        if line.len() > MAX_LINE {
            return Err(String::from("单条消息超出长度上限"));
        }
        let message = serde_json::from_str(line.trim_end()).map_err(|error| error.to_string())?;
        Ok(Some(message))
    }
}

/// 服务端（主进程）。
pub struct Server {
    inner: Arc<ServerInner>,
}

struct ServerInner {
    /// 下行（主进程写、界面读）管道名。
    down_path: String,
    /// 上行（界面写、主进程读）管道名。
    up_path: String,
    connection: Mutex<Option<Arc<Connection>>>,
    /// 只到一半的连接：两条管道各来一个句柄，凑齐才算一条连接。
    halves: Mutex<Halves>,
    /// 处理客户端消息的函数；返回的 `Result` 会回给界面。
    on_message: Box<dyn Fn(ClientMessage) -> Option<ServerMessage> + Send + Sync>,
}

/// 等待配对的半条连接。
#[derive(Default)]
struct Halves {
    reader: Option<File>,
    writer: Option<File>,
}

impl Server {
    /// 在默认管道名上开始监听。
    ///
    /// # Errors
    ///
    /// 管道创建失败（同名管道被占、权限不足）。
    pub fn start<F>(on_message: F) -> Result<Self, String>
    where
        F: Fn(ClientMessage) -> Option<ServerMessage> + Send + Sync + 'static,
    {
        Self::start_at(PIPE_BASE, on_message)
    }

    /// 在指定管道名上监听（测试用）。
    ///
    /// # Errors
    ///
    /// 管道创建失败。
    pub fn start_at<F>(path: &str, on_message: F) -> Result<Self, String>
    where
        F: Fn(ClientMessage) -> Option<ServerMessage> + Send + Sync + 'static,
    {
        let inner = Arc::new(ServerInner {
            down_path: path.to_string(),
            up_path: upstream_of(path),
            connection: Mutex::new(None),
            halves: Mutex::new(Halves::default()),
            on_message: Box::new(on_message),
        });
        // 两条管道各一个接受线程：谁先连上都行，凑齐两半才组装成一条连接。
        spawn_accept(inner.clone(), true)?;
        spawn_accept(inner.clone(), false)?;
        Ok(Self { inner })
    }

    /// 当前是否有界面连着。
    #[must_use]
    pub fn connected(&self) -> bool {
        self.inner
            .connection
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// 给界面推一条消息；没有连接返回 `false`。
    pub fn send(&self, message: ServerMessage) -> bool {
        let connection = self
            .inner
            .connection
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        match connection {
            Some(connection) => connection.send(&message).is_ok(),
            None => false,
        }
    }

    /// 断开当前连接（主动踢掉旧界面；界面退出时读线程也会自动清空）。
    pub fn disconnect(&self) {
        if let Ok(mut guard) = self.inner.connection.lock() {
            *guard = None;
        }
    }

    /// 拿一个可跨线程的发送端。
    ///
    /// 联网、等安装包这类慢命令不能在读线程上算完再回（会把同一连接上的轮询堵死），
    /// 于是先返回 `None`，等慢线程算完再用这个句柄把结果补发回去。
    #[must_use]
    pub fn handle(&self) -> ReplyHandle {
        ReplyHandle {
            inner: self.inner.clone(),
        }
    }
}

/// 可跨线程的发送端。
#[derive(Clone)]
pub struct ReplyHandle {
    inner: Arc<ServerInner>,
}

impl ReplyHandle {
    /// 给界面推一条消息；没有连接返回 `false`。
    pub fn send(&self, message: ServerMessage) -> bool {
        let connection = self
            .inner
            .connection
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        connection.is_some_and(|connection| connection.send(&message).is_ok())
    }
}

/// 起一个接受线程：`read_side = true` 收上行（主进程读），否则收下行（主进程写）。
fn spawn_accept(inner: Arc<ServerInner>, read_side: bool) -> Result<(), String> {
    std::thread::Builder::new()
        .name(String::from(if read_side {
            "ph-ipc-up"
        } else {
            "ph-ipc-down"
        }))
        .spawn(move || accept_loop(inner, read_side))
        .map(|_| ())
        .map_err(|error| format!("IPC 线程创建失败：{error}"))
}

/// 接受循环：一条管道收一个句柄，交到「半条连接」槽位，凑齐两半就交给读线程。
fn accept_loop(inner: Arc<ServerInner>, read_side: bool) {
    let path = if read_side {
        inner.up_path.clone()
    } else {
        inner.down_path.clone()
    };
    loop {
        let Some(handle) = create_pipe(&path, read_side) else {
            // 管道创建失败（通常是同名实例都占满了），稍等再试。
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        };
        // SAFETY: handle 由 CreateNamedPipeW 创建，失败时已在上一步排除。
        let connected = unsafe { ConnectNamedPipe(handle, None) };
        // 客户端可能抢在 ConnectNamedPipe 之前连上：此时返回 ERROR_PIPE_CONNECTED，
        // 那是「已经连上」而不是失败，不能当成错误把连接丢掉。
        let ok = match connected {
            Ok(()) => true,
            Err(error) => already_connected(&error),
        };
        if !ok {
            // 对端在连接前就退出了：关掉这个实例重来。
            // SAFETY: handle 由本函数创建，只关闭一次。
            unsafe {
                let _ = DisconnectNamedPipe(handle);
                let _ = CloseHandle(handle);
            }
            continue;
        }
        // SAFETY: handle 有效且已连上，交给 File 接管所有权。
        let file = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
        let assembled = {
            let mut halves = inner
                .halves
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if read_side {
                halves.reader = Some(file);
            } else {
                halves.writer = Some(file);
            }
            match (halves.reader.take(), halves.writer.take()) {
                (Some(reader), Some(writer)) => Some(Connection::new(reader, writer)),
                (reader, writer) => {
                    halves.reader = reader;
                    halves.writer = writer;
                    None
                }
            }
        };
        if let Some(connection) = assembled {
            attach(&inner, connection);
        }
    }
}

/// `ConnectNamedPipe` 报「已经连上」时算成功（Win32 码藏在 HRESULT 低 16 位）。
fn already_connected(error: &windows::core::Error) -> bool {
    error.code().0 as u32 & 0xFFFF == ERROR_PIPE_CONNECTED.0
}

/// 登记一条新连接并起读线程；顶掉的旧连接由它自己的读线程收尾。
fn attach(inner: &Arc<ServerInner>, connection: Connection) {
    let connection = Arc::new(connection);
    if let Ok(mut guard) = inner.connection.lock() {
        *guard = Some(connection.clone());
    }
    let reader_inner = inner.clone();
    let spawned = std::thread::Builder::new()
        .name(String::from("ph-ipc-client"))
        .spawn(move || read_loop(reader_inner, connection));
    if spawned.is_err() {
        if let Ok(mut guard) = inner.connection.lock() {
            *guard = None;
        }
    }
}

/// 读一条连接的循环：消息交给回调，连接断开就清空槽位。
///
/// 同一组管道只服务一个界面进程：后来的连接会把槽位顶掉，
/// 被顶掉的那条在这里发现「我已经不是当前连接」就退出，服务端句柄随之关闭，
/// 那个客户端读到 EOF 会自己退出。否则两台界面的回复会串到另一台去。
fn read_loop(inner: Arc<ServerInner>, connection: Arc<Connection>) {
    loop {
        match connection.recv::<ClientMessage>() {
            Ok(Some(message)) => {
                // 读完再确认一次：这条连接可能已经被新界面顶掉。
                // 那就既不该执行命令，也不该再回包，否则回复会串到另一台界面去。
                if !is_current(&inner, &connection) {
                    return;
                }
                if let Some(reply) = (inner.on_message)(message) {
                    let _ = connection.send(&reply);
                }
            }
            Ok(None) | Err(_) => {
                if let Ok(mut guard) = inner.connection.lock() {
                    let same = guard
                        .as_ref()
                        .is_some_and(|current| Arc::ptr_eq(current, &connection));
                    if same {
                        *guard = None;
                    }
                }
                return;
            }
        }
    }
}

/// 这条连接是不是当前正在服务的那一条。
fn is_current(inner: &ServerInner, connection: &Arc<Connection>) -> bool {
    inner
        .connection
        .lock()
        .map(|guard| {
            guard
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, connection))
        })
        .unwrap_or(false)
}

/// 创建一个单向管道实例（`read_side` 决定主进程这一端只读还是只写）。
fn create_pipe(path: &str, read_side: bool) -> Option<HANDLE> {
    let name = HSTRING::from(path);
    let access = if read_side {
        PIPE_ACCESS_INBOUND
    } else {
        PIPE_ACCESS_OUTBOUND
    };
    // SAFETY: 名字有效；缓冲区与超时参数为普通常量。
    let handle = unsafe {
        CreateNamedPipeW(
            &name,
            access,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            64 * 1024,
            64 * 1024,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return None;
    }
    Some(handle)
}

/// 客户端（界面进程）。
pub struct Client {
    connection: Connection,
}

/// 打开管道的一端并在超时内重试。
///
/// `read = true` 打开下行（只读），否则打开上行（只写）。
fn open_pipe(path: &str, read: bool, deadline: std::time::Instant) -> Result<File, String> {
    let mut options = std::fs::OpenOptions::new();
    if read {
        options.read(true);
    } else {
        options.write(true);
    }
    loop {
        match options.open(path) {
            Ok(file) => return Ok(file),
            Err(error) => {
                if std::time::Instant::now() >= deadline {
                    return Err(format!("连接主进程失败（{path}）：{error}"));
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

impl Client {
    /// 连接默认管道，最多等 `timeout`。
    ///
    /// # Errors
    ///
    /// 超时或管道不可用。
    pub fn connect(timeout: std::time::Duration) -> Result<Self, String> {
        Self::connect_at(PIPE_BASE, timeout)
    }

    /// 连接指定管道（测试用）。
    ///
    /// 读端接下行、写端接上行：两条管道各连一次，谁先连上都行。
    ///
    /// # Errors
    ///
    /// 超时或管道不可用。
    pub fn connect_at(path: &str, timeout: std::time::Duration) -> Result<Self, String> {
        let deadline = std::time::Instant::now() + timeout;
        let reader = open_pipe(path, true, deadline)?;
        let writer = open_pipe(&upstream_of(path), false, deadline)?;
        Ok(Self {
            connection: Connection::new(reader, writer),
        })
    }

    /// 发一条消息。
    ///
    /// # Errors
    ///
    /// 管道已断开。
    pub fn send(&self, message: &ClientMessage) -> Result<(), String> {
        self.connection.send(message)
    }

    /// 阻塞读一条消息；主进程关闭返回 `Ok(None)`。
    ///
    /// # Errors
    ///
    /// 数据损坏或管道出错。
    pub fn recv(&self) -> Result<Option<ServerMessage>, String> {
        self.connection.recv()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipe_name(tag: &str) -> String {
        format!(r"\\.\pipe\PowerHub.Test.{}.{tag}", std::process::id())
    }

    #[test]
    fn client_message_roundtrip() {
        let message = ClientMessage::Command {
            id: 7,
            name: String::from("update_pref"),
            args: serde_json::json!({"key": "theme", "value": "dark"}),
        };
        let text = serde_json::to_string(&message).unwrap();
        assert!(text.contains("\"type\":\"command\""), "{text}");
        let back: ClientMessage = serde_json::from_str(&text).unwrap();
        assert_eq!(back, message);
    }

    #[test]
    fn server_message_roundtrip_with_optional_fields() {
        let message = ServerMessage::Show { page: None };
        let text = serde_json::to_string(&message).unwrap();
        let back: ServerMessage = serde_json::from_str(&text).unwrap();
        assert_eq!(back, message);

        let state = ServerMessage::State {
            state: serde_json::json!({"devices": []}),
            quit: false,
        };
        let text = serde_json::to_string(&state).unwrap();
        let back: ServerMessage = serde_json::from_str(&text).unwrap();
        assert_eq!(back, state);

        let peek = ServerMessage::Peek {
            device: String::from("mchose-g98pro"),
            point: Some((1920, 1080)),
        };
        let text = serde_json::to_string(&peek).unwrap();
        assert!(text.contains("\"point\":[1920,1080]"), "{text}");
        assert_eq!(serde_json::from_str::<ServerMessage>(&text).unwrap(), peek);
        let legacy: ServerMessage =
            serde_json::from_str(r#"{"type":"peek","device":"a"}"#).unwrap();
        assert_eq!(
            legacy,
            ServerMessage::Peek {
                device: String::from("a"),
                point: None
            },
            "缺少点击锚点的旧消息也要能解析，界面会退回当前光标"
        );
    }

    /// 端到端：客户端发命令，服务端回调被调用并回结果。
    #[test]
    fn command_travels_both_ways() {
        let path = pipe_name("cmd");
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen_in_server = seen.clone();
        let _server = Server::start_at(&path, move |message| match message {
            ClientMessage::Hello
            | ClientMessage::Poll
            | ClientMessage::Page { .. }
            | ClientMessage::Ready => None,
            ClientMessage::Command { id, name, .. } => {
                seen_in_server.lock().unwrap().push(name.clone());
                Some(ServerMessage::Result {
                    id,
                    ok: true,
                    error: None,
                    value: Some(serde_json::json!({"devices": []})),
                })
            }
        })
        .unwrap();

        let client = Client::connect_at(&path, std::time::Duration::from_secs(3)).unwrap();
        client
            .send(&ClientMessage::Command {
                id: 42,
                name: String::from("refresh_now"),
                args: serde_json::json!({}),
            })
            .unwrap();

        let reply = client.recv().unwrap().expect("应收到结果");
        assert_eq!(
            reply,
            ServerMessage::Result {
                id: 42,
                ok: true,
                error: None,
                value: Some(serde_json::json!({"devices": []})),
            }
        );
        assert_eq!(seen.lock().unwrap().as_slice(), ["refresh_now"]);
    }

    /// 结果里的返回值可缺省（开关类命令不回东西），不能因此解析失败。
    #[test]
    fn result_value_is_optional() {
        let back: ServerMessage =
            serde_json::from_str(r#"{"type":"result","id":3,"ok":true}"#).unwrap();
        assert_eq!(
            back,
            ServerMessage::Result {
                id: 3,
                ok: true,
                error: None,
                value: None
            }
        );
    }

    /// 界面切页上报也要能往返。
    #[test]
    fn page_message_roundtrip() {
        let message = ClientMessage::Page {
            page: String::from("settings"),
        };
        let text = serde_json::to_string(&message).unwrap();
        assert!(text.contains("\"type\":\"page\""), "{text}");
        assert_eq!(serde_json::from_str::<ClientMessage>(&text).unwrap(), message);
    }

    /// 服务端推送能到达客户端（应答路径与命令回包同一条）。
    #[test]
    fn poll_returns_state_and_quit_flag() {
        let path = pipe_name("poll");
        let _server = Server::start_at(&path, |message| match message {
            ClientMessage::Poll => Some(ServerMessage::State {
                state: serde_json::json!({"devices": [], "version": "2.7.3"}),
                quit: false,
            }),
            _ => None,
        })
        .unwrap();
        let client = Client::connect_at(&path, std::time::Duration::from_secs(3)).unwrap();
        client.send(&ClientMessage::Poll).unwrap();
        let reply = client.recv().unwrap().expect("应收到状态");
        assert_eq!(
            reply,
            ServerMessage::State {
                state: serde_json::json!({"devices": [], "version": "2.7.3"}),
                quit: false
            }
        );
    }

    /// 第二个界面连上来时，第一个必须被踢掉：否则两台界面的回复会串到另一台去。
    #[test]
    fn second_connection_kicks_the_first() {
        let path = pipe_name("kick");
        let _server = Server::start_at(&path, |message| match message {
            ClientMessage::Poll => Some(ServerMessage::State {
                state: serde_json::json!({}),
                quit: false,
            }),
            _ => None,
        })
        .unwrap();

        let first = Client::connect_at(&path, std::time::Duration::from_secs(3)).unwrap();
        first.send(&ClientMessage::Poll).unwrap();
        assert!(first.recv().unwrap().is_some(), "第一个客户端应当能用");

        let second = Client::connect_at(&path, std::time::Duration::from_secs(3)).unwrap();
        second.send(&ClientMessage::Poll).unwrap();
        assert!(second.recv().unwrap().is_some(), "第二个客户端应当能用");
        // 给服务端一点时间把新连接登记到槽位上。
        std::thread::sleep(std::time::Duration::from_millis(200));

        // 第一个再发消息：服务端发现它已被顶掉就关掉自己这一侧，客户端读回 EOF。
        let _ = first.send(&ClientMessage::Poll);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(first.recv());
        });
        match rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(Ok(None)) | Ok(Err(_)) => {}
            other => panic!("第一个客户端应当被踢掉，实际：{other:?}"),
        }
    }
}
