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
//! 读写各用一把锁：读线程会长时间阻塞在 `read_line` 上，若与写共用一把锁，
//! 主进程推状态时就会被卡住。
//!
//! * 服务端（主进程）：一个 Accept 线程 + 每条连接一个读线程；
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
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

/// 管道名的固定部分；测试会换成带进程号的名字，避免并行测试互撞。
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
    },
    /// 主进程要求界面退出（用户在托盘选了退出）。
    Quit,
}

/// 一条连接：读一半 + 写一半，各一把锁。
struct Connection {
    reader: Mutex<BufReader<File>>,
    writer: Mutex<File>,
}

impl Connection {
    /// 由管道句柄包装（读写各持一个克隆句柄，避免借用冲突）。
    fn from_handle(handle: HANDLE) -> Option<Self> {
        if handle.is_invalid() {
            return None;
        }
        // SAFETY: handle 是有效的管道句柄，交给 File 接管所有权。
        let reader_file = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
        let writer = reader_file.try_clone().ok()?;
        Some(Self {
            reader: Mutex::new(BufReader::new(reader_file)),
            writer: Mutex::new(writer),
        })
    }

    /// 从已打开的普通文件（客户端连接）包装。
    fn from_file(file: File) -> Result<Self, String> {
        let writer = file.try_clone().map_err(|error| error.to_string())?;
        Ok(Self {
            reader: Mutex::new(BufReader::new(file)),
            writer: Mutex::new(writer),
        })
    }

    /// 写一条消息（自动补换行并刷出）。
    fn send<T: Serialize>(&self, message: &T) -> Result<(), String> {
        let mut line = serde_json::to_string(message).map_err(|error| error.to_string())?;
        line.push('\n');
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| String::from("写入端状态损坏"))?;
        writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.flush())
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
    path: String,
    connection: Mutex<Option<Arc<Connection>>>,
    /// 处理客户端消息的函数；返回的 `Result` 会回给界面。
    on_message: Box<dyn Fn(ClientMessage) -> Option<ServerMessage> + Send + Sync>,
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
            path: path.to_string(),
            connection: Mutex::new(None),
            on_message: Box::new(on_message),
        });
        let accept = inner.clone();
        std::thread::Builder::new()
            .name(String::from("ph-ipc-accept"))
            .spawn(move || accept_loop(accept))
            .map_err(|error| format!("IPC 线程创建失败：{error}"))?;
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

/// Accept 循环：每次连接成功就交给读线程，读完再回去等下一个。
fn accept_loop(inner: Arc<ServerInner>) {
    loop {
        let Some(handle) = create_pipe(&inner.path) else {
            // 管道创建失败（通常是同名实例都占满了），稍等再试。
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        };
        // SAFETY: handle 由 CreateNamedPipeW 创建，失败时已在上一步排除。
        let connected = unsafe { ConnectNamedPipe(handle, None) };
        // 客户端可能抢在 ConnectNamedPipe 之前连上：此时返回 ERROR_PIPE_CONNECTED，
        // 那是「已经连上」而不是失败，不能当成错误把连接丢掉。
        let already = |error: &windows::core::Error| error.code().0 as u32 == ERROR_PIPE_CONNECTED.0;
        if let Err(error) = connected {
            if !already(&error) {
                // 对端在连接前就退出了：断开并重来。
                // SAFETY: handle 由本函数创建，只关闭一次。
                unsafe {
                    let _ = DisconnectNamedPipe(handle);
                    let _ = CloseHandle(handle);
                }
                continue;
            }
        }
        let Some(connection) = Connection::from_handle(handle) else {
            // SAFETY: 同上。
            unsafe {
                let _ = CloseHandle(handle);
            }
            continue;
        };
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
}

/// 读一条连接的循环：消息交给回调，连接断开就清空槽位。
///
/// 同一个管道只服务一个界面进程：后来的连接会把槽位顶掉，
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

/// 创建一个管道实例。
fn create_pipe(path: &str) -> Option<HANDLE> {
    let name = HSTRING::from(path);
    // SAFETY: 名字有效；缓冲区与超时参数为普通常量。
    let handle = unsafe {
        CreateNamedPipeW(
            &name,
            PIPE_ACCESS_DUPLEX,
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
    /// # Errors
    ///
    /// 超时或管道不可用。
    pub fn connect_at(path: &str, timeout: std::time::Duration) -> Result<Self, String> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
            {
                Ok(file) => return Ok(Self { connection: Connection::from_file(file)? }),
                Err(error) => {
                    if std::time::Instant::now() >= deadline {
                        return Err(format!("连接主进程失败：{error}"));
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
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
    }

    /// 端到端：客户端发命令，服务端回调被调用并回结果。
    #[test]
    fn command_travels_both_ways() {
        let path = pipe_name("cmd");
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen_in_server = seen.clone();
        let _server = Server::start_at(&path, move |message| match message {
            ClientMessage::Hello | ClientMessage::Poll | ClientMessage::Page { .. } => None,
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
                state: serde_json::json!({"devices": [], "version": "2.6.1"}),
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
                state: serde_json::json!({"devices": [], "version": "2.6.1"}),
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
