//! HID 句柄：打开 / 读写 / Feature 报告，全部带超时。
//!
//! 对应 Python 的 `HidHandle`。Windows 侧用 `FILE_FLAG_OVERLAPPED` + 事件等待
//! 实现"读不到就按时返回"，避免监测线程被一个不说话的设备卡住。

use windows::core::PCWSTR;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetFeature, HidD_SetFeature,
};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::info::HidDeviceInfo;
use crate::native;
use crate::util::wide;

/// 一次打开的设备句柄。
#[derive(Debug)]
pub struct HidHandle {
    info: HidDeviceInfo,
    device: Option<HANDLE>,
    event: Option<HANDLE>,
}

impl HidHandle {
    /// 记录设备信息，不打开。
    #[must_use]
    pub fn new(info: &HidDeviceInfo) -> Self {
        Self {
            info: info.clone(),
            device: None,
            event: None,
        }
    }

    /// 打开设备。失败不报错，用 [`Self::is_open`] 判断。
    pub fn open(&mut self) -> bool {
        if self.device.is_some() {
            return true;
        }
        let wide_path = wide(&self.info.path);
        // SAFETY: 路径是有效 UTF-16；事件与句柄在 open/close/Drop 里成对管理。
        unsafe {
            let device = CreateFileW(
                PCWSTR(wide_path.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED,
                HANDLE::default(),
            )
            .ok();
            let Some(device) = device else {
                return false;
            };
            let event = CreateEventW(None, BOOL(1), BOOL(0), PCWSTR::null()).ok();
            let Some(event) = event else {
                let _ = CloseHandle(device);
                return false;
            };
            self.device = Some(device);
            self.event = Some(event);
        }
        true
    }

    /// 打开并以句柄形式返回（对应 Python 的 `with HidHandle(info) as handle`）。
    #[must_use]
    pub fn opened(info: &HidDeviceInfo) -> Self {
        let mut handle = Self::new(info);
        handle.open();
        handle
    }

    /// 句柄是否可用。
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.device.is_some()
    }

    /// 设备信息。
    #[must_use]
    pub fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    /// 取能力摘要。
    #[must_use]
    pub fn caps(&self) -> Option<native::DeviceCaps> {
        let device = self.device?;
        // SAFETY: device 是已打开的有效句柄。
        unsafe { native::caps_from_handle(device) }
    }

    /// 写一条输出报告；超时或失败返回 `None`。
    pub fn write(&self, payload: &[u8], timeout_ms: u32) -> Option<usize> {
        let device = self.device?;
        let event = self.event?;
        let mut overlapped = OVERLAPPED {
            hEvent: event,
            ..Default::default()
        };
        let mut written = 0u32;
        // SAFETY: 缓冲与 OVERLAPPED 都活到等待结束；超时会先取消再收尾。
        unsafe {
            let result = WriteFile(device, Some(payload), Some(&mut written), Some(&mut overlapped));
            match result {
                Ok(()) => Some(written as usize),
                Err(_) => Self::finish_pending(device, event, &mut overlapped, timeout_ms),
            }
        }
    }

    /// 读一条输入报告；超时返回 `None`。
    pub fn read(&self, size: usize, timeout_ms: u32) -> Option<Vec<u8>> {
        let device = self.device?;
        let event = self.event?;
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size];
        let mut overlapped = OVERLAPPED {
            hEvent: event,
            ..Default::default()
        };
        let mut read = 0u32;
        // SAFETY: 缓冲与 OVERLAPPED 都活到等待结束；超时会先取消再收尾。
        unsafe {
            let result = ReadFile(
                device,
                Some(&mut buffer),
                Some(&mut read),
                Some(&mut overlapped),
            );
            match result {
                Ok(()) => {
                    buffer.truncate(read as usize);
                    Some(buffer)
                }
                Err(_) => {
                    let transferred = Self::finish_pending(device, event, &mut overlapped, timeout_ms)?;
                    buffer.truncate(transferred);
                    Some(buffer)
                }
            }
        }
    }

    /// 等待挂起的重叠 I/O，返回传输字节数；超时会取消操作。
    ///
    /// # Safety
    /// `device` / `event` / `overlapped` 必须来自同一个已开始的 I/O 调用。
    unsafe fn finish_pending(
        device: HANDLE,
        event: HANDLE,
        overlapped: &mut OVERLAPPED,
        timeout_ms: u32,
    ) -> Option<usize> {
        if GetLastError() != ERROR_IO_PENDING {
            return None;
        }
        let wait = WaitForSingleObject(event, timeout_ms);
        if wait != WAIT_OBJECT_0 {
            let _ = CancelIoEx(device, Some(overlapped));
            // 等取消真正生效，避免缓冲被驱动再写一次。
            let _ = WaitForSingleObject(event, 1000);
            let mut drained = 0u32;
            let _ = GetOverlappedResult(device, overlapped, &mut drained, BOOL(0));
            return None;
        }
        let mut transferred = 0u32;
        if GetOverlappedResult(device, overlapped, &mut transferred, BOOL(0)).is_err() {
            return None;
        }
        Some(transferred as usize)
    }

    /// 读一条 Feature 报告。
    pub fn read_feature(&self, report_id: u8, length: usize) -> Option<Vec<u8>> {
        let device = self.device?;
        if length == 0 {
            return None;
        }
        let mut buffer = vec![0u8; length];
        buffer[0] = report_id;
        // SAFETY: 缓冲长度按字节传入，HidD_GetFeature 只写这块缓冲。
        let ok = unsafe {
            HidD_GetFeature(device, buffer.as_mut_ptr().cast(), length as u32).as_bool()
        };
        if ok {
            Some(buffer)
        } else {
            None
        }
    }

    /// 写一条 Feature 报告。
    pub fn write_feature(&self, payload: &[u8]) -> bool {
        let Some(device) = self.device else {
            return false;
        };
        // SAFETY: payload 在调用期间有效。
        unsafe {
            HidD_SetFeature(device, payload.as_ptr().cast(), payload.len() as u32).as_bool()
        }
    }

    /// 清掉缓冲区里的残留上报。
    pub fn drain(&self, size: usize, timeout_ms: u32, limit: usize) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for _ in 0..limit {
            match self.read(size, timeout_ms) {
                Some(data) => out.push(data),
                None => break,
            }
        }
        out
    }

    /// 关闭句柄。
    pub fn close(&mut self) {
        // SAFETY: 只关闭本结构体持有的句柄，关闭后立刻置空。
        unsafe {
            if let Some(event) = self.event.take() {
                let _ = CloseHandle(event);
            }
            if let Some(device) = self.device.take() {
                let _ = CloseHandle(device);
            }
        }
    }
}

impl Drop for HidHandle {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_info() -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::from(r"\\?\hid#vid_0000&pid_0000"),
            vid: 0,
            pid: 0,
            product: String::new(),
            manufacturer: String::new(),
            serial: String::new(),
            usage_page: 0,
            usage: 0,
            interface: -1,
            release: 0,
        }
    }

    #[test]
    fn unopened_handle_is_safe_to_read_and_write() {
        let handle = HidHandle::new(&sample_info());
        assert!(!handle.is_open());
        assert_eq!(handle.read(64, 10), None);
        assert_eq!(handle.write(&[0x10], 10), None);
        assert_eq!(handle.read_feature(0, 64), None);
        assert!(!handle.write_feature(&[0]));
        assert!(handle.drain(64, 5, 2).is_empty());
    }

    #[test]
    fn opened_handle_can_be_opened_and_closed_twice() {
        let mut handle = HidHandle::new(&sample_info());
        // 假路径打不开，但不能崩。
        assert!(!handle.open());
        handle.close();
        handle.close();
    }
}
