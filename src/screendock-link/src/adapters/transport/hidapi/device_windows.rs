//! The real Windows HID device: [`WindowsHidDevice`] opens one device interface path with
//! `CreateFileW` and implements [`HidDevice`] with `WriteFile` and an overlapped, timed
//! `ReadFile`; [`WindowsHidOpener`] reopens the same path for `HidapiHandle::try_clone`.
//! [`enumerate_dock_devices`] lists the dock's device interfaces.
//!
//! Unlike `hidraw`, a HID device handle on Windows has no `poll(2)` equivalent that reports
//! readability without consuming a report, so a timed read is the only read primitive; `handle`
//! builds `wait_readable` out of it (see `HidapiHandle`'s doc comment).
//!
//! Enumeration walks the system's HID device interfaces with `SetupDiGetClassDevsW` and
//! `SetupDiEnumDeviceInterfaces` under the standard HID device interface class GUID
//! (`{4D1E55B2-F16F-11CF-88CB-001111000030}`, hardcoded below rather than looked up at runtime,
//! since it never changes), then reads each interface's vendor ID, product ID and USB interface
//! number straight out of its device path - `VID_1DE1&PID_F201&MI_00&...` - the same string
//! shape R-015 found `USBUtil::FindDisplayHIDPath` matching in the real Windows driver, rather
//! than opening every device just to call `HidD_GetAttributes`.
//!
//! This module is compiled, but not run, by the offline cross-check (`cargo check`); it needs a
//! real Windows host to validate, which waits for the Windows VM.

use std::ptr;

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, ERROR_LOCK_VIOLATION, GENERIC_READ, GENERIC_WRITE,
    HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, LockFileEx, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ,
    FILE_SHARE_WRITE, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::types::{HidDevice, HidDeviceError, HidDeviceInfo, HidDeviceOpener};

/// `GUID_DEVINTERFACE_HID`, the standard HID device interface class GUID
/// (`{4D1E55B2-F16F-11CF-88CB-001111000030}`); it is a fixed Windows SDK constant, not something
/// the dock defines, so it is written out here rather than fetched from `hid.dll` at runtime.
const GUID_DEVINTERFACE_HID: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error_message(context: &str) -> HidDeviceError {
    // SAFETY: GetLastError takes no arguments and only reads thread-local state.
    let code = unsafe { GetLastError() };
    HidDeviceError::Other(format!("{context} failed with error {code}"))
}

/// Pulls the dock's vendor ID, product ID and USB interface number out of a device interface
/// path shaped like `\\?\HID#VID_1DE1&PID_F201&MI_00#...`, the same string the real Windows
/// driver matches (R-015). Returns `None` for a path that doesn't carry all three fields, which
/// is simply not a match rather than a parse error.
fn parse_path(path: &str) -> Option<(u16, u16, i32)> {
    let upper = path.to_ascii_uppercase();
    let vendor_at = upper.find("VID_")? + 4;
    let vendor = u16::from_str_radix(upper.get(vendor_at..vendor_at + 4)?, 16).ok()?;
    let product_at = upper.find("PID_")? + 4;
    let product = u16::from_str_radix(upper.get(product_at..product_at + 4)?, 16).ok()?;
    let interface_at = upper.find("MI_")? + 3;
    let interface_number = upper
        .get(interface_at..interface_at + 2)?
        .parse::<i32>()
        .ok()?;
    Some((vendor, product, interface_number))
}

/// Lists every HID device interface currently present on the system, with the vendor ID,
/// product ID and interface number parsed out of each device path by [`parse_path`].
pub fn enumerate_dock_devices() -> Result<Vec<HidDeviceInfo>, HidDeviceError> {
    // SAFETY: a null enumerator and null parent window ask for every present HID device
    // interface; the returned handle is checked against INVALID_HANDLE_VALUE below and always
    // destroyed before returning.
    let device_info_set: HDEVINFO = unsafe {
        SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_HID,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if device_info_set == INVALID_HANDLE_VALUE as HDEVINFO {
        return Err(last_error_message("SetupDiGetClassDevsW"));
    }

    let mut devices = Vec::new();
    let mut index = 0u32;
    loop {
        let mut interface_data = SP_DEVICE_INTERFACE_DATA {
            cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            InterfaceClassGuid: GUID_DEVINTERFACE_HID,
            Flags: 0,
            Reserved: 0,
        };
        // SAFETY: device_info_set is a valid, open device info list; interface_data is a
        // correctly sized, initialized out parameter.
        let found = unsafe {
            SetupDiEnumDeviceInterfaces(
                device_info_set,
                ptr::null(),
                &GUID_DEVINTERFACE_HID,
                index,
                &mut interface_data,
            )
        };
        if found == 0 {
            break; // No more interfaces: ERROR_NO_MORE_ITEMS, the normal end of the loop.
        }
        index += 1;

        let mut required_size: u32 = 0;
        // SAFETY: a null detail buffer with a zero size asks only for the required size; this
        // is the documented two-call pattern for SetupDiGetDeviceInterfaceDetailW.
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                device_info_set,
                &interface_data,
                ptr::null_mut(),
                0,
                &mut required_size,
                ptr::null_mut(),
            );
        }
        if required_size == 0 {
            continue;
        }

        let mut detail_buf = vec![0u8; required_size as usize];
        {
            let detail = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            // SAFETY: detail_buf is sized to required_size, which SetupDiGetDeviceInterfaceDetailW
            // itself reported as sufficient; cbSize must be the size of the fixed header only,
            // not the whole variable-length buffer, per the Windows SDK documentation.
            unsafe {
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            }
            let ok = unsafe {
                SetupDiGetDeviceInterfaceDetailW(
                    device_info_set,
                    &interface_data,
                    detail,
                    required_size,
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            if ok == 0 {
                continue;
            }
            // SAFETY: DevicePath is a NUL-terminated UTF-16 string within detail_buf, which is
            // kept alive for the duration of this block.
            let path_ptr = unsafe { ptr::addr_of!((*detail).DevicePath) } as *const u16;
            let path = unsafe { pcwstr_to_string(path_ptr) };
            if let Some((vendor_id, product_id, interface_number)) = parse_path(&path) {
                devices.push(HidDeviceInfo {
                    vendor_id,
                    product_id,
                    interface_number,
                    path,
                });
            }
        }
    }

    // SAFETY: device_info_set was returned by SetupDiGetClassDevsW above and is destroyed
    // exactly once, on every path out of this function.
    unsafe {
        SetupDiDestroyDeviceInfoList(device_info_set);
    }
    Ok(devices)
}

/// Reads a NUL-terminated UTF-16 string from a raw pointer. Used only for `DevicePath` fields
/// that `SetupDiGetDeviceInterfaceDetailW` already validated as NUL-terminated.
unsafe fn pcwstr_to_string(ptr: *const u16) -> String {
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}

/// One open Windows HID device handle, opened for overlapped (asynchronous) I/O so
/// [`read_timeout`](HidDevice::read_timeout) can wait with a timeout instead of blocking
/// forever - a plain synchronous `ReadFile` on a HID handle has no timeout of its own.
pub struct WindowsHidDevice {
    handle: HANDLE,
    read_event: HANDLE,
}

// SAFETY: a Windows `HANDLE` is an opaque, process-wide numeric reference, not a pointer this
// module dereferences; the Windows SDK documents passing a `HANDLE` to another thread as safe,
// and `HidapiHandle` already serializes every access to the device behind a `RefCell`, so no
// two threads ever use the same `WindowsHidDevice` at once regardless.
unsafe impl Send for WindowsHidDevice {}

/// Takes a non-blocking exclusive `LockFileEx` lock over the whole file on `handle`, the
/// Windows equivalent of `hidraw::lock_exclusive`'s advisory `flock`: whichever process opens
/// the device second gets [`HidDeviceError::Busy`] instead of sharing it, which `handle.rs`
/// maps onto [`TransportError::Busy`](crate::ports::transport::TransportError::Busy), the same
/// variant the hidraw path uses. `CreateFileW` above is opened with sharing flags so the lock
/// itself, not the open call, is what one process actually contends on - matching how an
/// advisory `flock` works on a file opened without `O_EXCL`.
fn lock_exclusive(handle: HANDLE) -> Result<(), HidDeviceError> {
    let mut overlapped = OVERLAPPED::default();
    // SAFETY: handle is open and overlapped is a valid, zero-initialized OVERLAPPED; locking
    // the whole representable range (u32::MAX, u32::MAX) covers any real report size.
    let ok = unsafe {
        LockFileEx(
            handle,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            u32::MAX,
            u32::MAX,
            &mut overlapped,
        )
    };
    if ok != 0 {
        return Ok(());
    }
    // SAFETY: GetLastError reads the error set by the LockFileEx call immediately above.
    if unsafe { GetLastError() } == ERROR_LOCK_VIOLATION {
        return Err(HidDeviceError::Busy);
    }
    Err(last_error_message("LockFileEx"))
}

impl WindowsHidDevice {
    fn open(path: &str) -> Result<Self, HidDeviceError> {
        let wide_path = to_wide(path);
        // SAFETY: wide_path is a NUL-terminated UTF-16 buffer kept alive for the call; no
        // security attributes or template file are needed for an existing device node.
        let handle = unsafe {
            CreateFileW(
                wide_path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(last_error_message("CreateFileW"));
        }
        if let Err(e) = lock_exclusive(handle) {
            // SAFETY: handle was just opened above and is not used again on this path.
            unsafe {
                CloseHandle(handle);
            }
            return Err(e);
        }
        // SAFETY: no security attributes, manual reset, not initially signaled, unnamed; the
        // returned handle is checked and closed in Drop.
        let read_event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if read_event.is_null() {
            // SAFETY: handle was just opened (and locked) above and is not used again on this
            // path; the lock belongs to the handle and is released when it closes.
            unsafe {
                CloseHandle(handle);
            }
            return Err(last_error_message("CreateEventW"));
        }
        Ok(Self { handle, read_event })
    }
}

impl HidDevice for WindowsHidDevice {
    fn write(&mut self, report: &[u8]) -> Result<usize, HidDeviceError> {
        let mut overlapped = OVERLAPPED::default();
        let mut written: u32 = 0;
        // SAFETY: self.handle is open for the lifetime of self; report and written outlive the
        // call; overlapped is zero-initialized with no event, which is fine for a write this
        // module waits on synchronously below.
        let ok = unsafe {
            WriteFile(
                self.handle,
                report.as_ptr(),
                report.len() as u32,
                &mut written,
                &mut overlapped,
            )
        };
        if ok == 0 {
            // SAFETY: GetLastError reads the error set by the WriteFile call immediately above.
            let pending = unsafe { GetLastError() } == ERROR_IO_PENDING;
            if !pending {
                return Err(last_error_message("WriteFile"));
            }
            // SAFETY: overlapped was passed to the WriteFile call above and is still valid;
            // bWait = TRUE blocks until the write completes.
            let completed =
                unsafe { GetOverlappedResult(self.handle, &overlapped, &mut written, 1) };
            if completed == 0 {
                return Err(last_error_message("GetOverlappedResult (write)"));
            }
        }
        Ok(written as usize)
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HidDeviceError> {
        let mut overlapped = OVERLAPPED {
            hEvent: self.read_event,
            ..Default::default()
        };
        let mut read: u32 = 0;
        // SAFETY: self.handle and self.read_event are open for the lifetime of self; buf and
        // read outlive the call.
        let ok = unsafe {
            ReadFile(
                self.handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut read,
                &mut overlapped,
            )
        };
        if ok != 0 {
            return Ok(read as usize);
        }
        // SAFETY: GetLastError reads the error set by the ReadFile call immediately above.
        if unsafe { GetLastError() } != ERROR_IO_PENDING {
            return Err(last_error_message("ReadFile"));
        }

        let wait_ms = if timeout_ms < 0 {
            u32::MAX
        } else {
            timeout_ms as u32
        };
        // SAFETY: self.read_event was signaled by the OS when the overlapped read completes.
        let wait_result = unsafe { WaitForSingleObject(self.read_event, wait_ms) };
        if wait_result != WAIT_OBJECT_0 {
            // The read did not complete in time: cancel it so the buffer is never written to
            // after this function returns, then report a timeout rather than an error.
            // SAFETY: self.handle and overlapped refer to the still-pending read started above.
            unsafe {
                CancelIoEx(self.handle, &overlapped);
            }
            return Ok(0);
        }
        // SAFETY: the wait above confirmed the overlapped operation completed; bWait = FALSE
        // only retrieves the already-known result.
        let completed = unsafe { GetOverlappedResult(self.handle, &overlapped, &mut read, 0) };
        if completed == 0 {
            return Err(last_error_message("GetOverlappedResult (read)"));
        }
        Ok(read as usize)
    }
}

impl Drop for WindowsHidDevice {
    fn drop(&mut self) {
        // SAFETY: both handles were opened by Self::open and are never closed anywhere else.
        unsafe {
            CloseHandle(self.read_event);
            CloseHandle(self.handle);
        }
    }
}

/// Opens a [`WindowsHidDevice`] at a fixed path every time, so `HidapiHandle::try_clone` can
/// hand a reader thread and a writer each their own handle to the same device interface.
#[derive(Clone)]
pub struct WindowsHidOpener {
    path: String,
}

impl WindowsHidOpener {
    pub fn new(path: String) -> Self {
        Self { path }
    }
}

impl HidDeviceOpener for WindowsHidOpener {
    type Device = WindowsHidDevice;

    fn open(&self) -> Result<WindowsHidDevice, HidDeviceError> {
        WindowsHidDevice::open(&self.path)
    }
}

// This module itself only builds under cfg(windows), so these tests run on the windows-latest
// CI job and need no further gating; they stand in a plain file for the real device path,
// proving the lock's busy semantics without needing an attached dock.
#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_path(name: &str) -> String {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "screendock_device_windows_test_{name}_{}",
            std::process::id()
        ));
        std::fs::write(&dir, []).unwrap();
        dir.to_string_lossy().into_owned()
    }

    #[test]
    fn a_second_open_of_a_locked_file_reports_it_busy() {
        let path = scratch_path("second_open_busy");
        let _first = WindowsHidDevice::open(&path).unwrap();
        let err = match WindowsHidDevice::open(&path) {
            Ok(_) => panic!("expected the locked file to be refused"),
            Err(e) => e,
        };
        assert_eq!(err, HidDeviceError::Busy);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_lock_is_released_when_the_handle_is_dropped() {
        let path = scratch_path("lock_released_on_drop");
        let first = WindowsHidDevice::open(&path).unwrap();
        drop(first);
        WindowsHidDevice::open(&path).unwrap();
        let _ = std::fs::remove_file(&path);
    }
}
