//! The real macOS HID device: IOKit through the raw `io-kit-sys` bindings (pure Rust, no
//! bundled C hidapi library, no build-time SDK requirement), paralleling `device_windows.rs`'s
//! direct `windows-sys` calls. [`MacosHidDevice`] opens one `IOHIDDeviceRef` by its IOKit
//! registry entry ID and implements [`HidDevice`] with `IOHIDDeviceSetReport` (write) and a
//! scheduled `IOHIDDeviceRegisterInputReportCallback` plus a bounded `CFRunLoopRunInMode` wait
//! (read, with a timeout). [`MacosHidOpener`] reopens the same registry entry for
//! `HidapiHandle::try_clone`. [`enumerate_dock_devices`] lists the dock's HID devices through
//! `IOHIDManagerCopyDevices`.
//!
//! Exclusive access: unlike `hidraw`'s `flock` on a `/dev` node or Windows' `LockFileEx`, an
//! `IOHIDDeviceRef` carries no file descriptor, and `IOHIDDeviceOpen`'s own seize option only
//! keeps out other `IOHIDManager` style opens, not an unrelated process using a different API.
//! So this module takes the same advisory, non-blocking exclusive `flock` `hidraw.rs` takes, on
//! a small per-device sentinel file under the user's cache directory, so a second daemon, hub
//! or validation tool on this host still gets [`HidDeviceError::Busy`] instead of silently
//! sharing the device - the same cross-process guarantee the Linux and Windows transports
//! already give, and the same exit status 69 the daemon already maps `TransportError::Busy`
//! onto, on every platform.
//!
//! Interface number: macOS has no sysfs `bInterfaceNumber` file, but IOKit's registry mirrors
//! the same USB topology `adapters::transport::discovery`'s sysfs walk relies on: each
//! `IOHIDDevice` service's parent, in the `"IOService"` plane, is the USB interface nub
//! carrying a `bInterfaceNumber` property - the same field the Linux sysfs walk reads, through
//! `IORegistryEntryCreateCFProperty` instead of a text file. [`read_interface_number`] reads it
//! the same way, rather than guessing the interface from report sizes or location ID bit
//! layout, which would be clever but device-specific and unverifiable without a real Mac.
//!
//! This module is compiled, but not run, by the offline cross-check (`cargo check`); it needs a
//! real macOS host to validate, tracked as the live task P-001-T49 (see
//! `docs/project/plans/P-001-hub/remaining-tasks.md`), which waits for the macOS VM.

use std::ffi::{c_void, CString};
use std::fs::OpenOptions;
use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use core_foundation_sys::base::{kCFAllocatorDefault, CFRelease, CFTypeRef};
use core_foundation_sys::number::{kCFNumberSInt32Type, CFNumberGetValue, CFNumberRef};
use core_foundation_sys::runloop::{
    kCFRunLoopDefaultMode, kCFRunLoopRunTimedOut, CFRunLoopGetCurrent, CFRunLoopRunInMode,
};
use core_foundation_sys::set::{CFSetGetCount, CFSetGetValues, CFSetRef};
use core_foundation_sys::string::{kCFStringEncodingUTF8, CFStringCreateWithCString};

use io_kit_sys::hid::base::IOHIDDeviceRef;
use io_kit_sys::hid::device::{
    IOHIDDeviceClose, IOHIDDeviceCreate, IOHIDDeviceGetProperty, IOHIDDeviceGetService,
    IOHIDDeviceOpen, IOHIDDeviceRegisterInputReportCallback, IOHIDDeviceScheduleWithRunLoop,
    IOHIDDeviceSetReport, IOHIDDeviceUnscheduleFromRunLoop,
};
use io_kit_sys::hid::keys::{kIOHIDOptionsTypeNone, kIOHIDReportTypeOutput};
use io_kit_sys::hid::manager::{
    IOHIDManagerCopyDevices, IOHIDManagerCreate, IOHIDManagerSetDeviceMatching,
};
use io_kit_sys::kIOMasterPortDefault;
use io_kit_sys::ret::kIOReturnSuccess;
use io_kit_sys::types::io_service_t;
use io_kit_sys::{
    IOObjectRelease, IORegistryEntryCreateCFProperty, IORegistryEntryGetParentEntry,
    IORegistryEntryGetRegistryEntryID, IORegistryEntryIDMatching, IOServiceGetMatchingService,
};

use super::types::{HidDevice, HidDeviceError, HidDeviceInfo, HidDeviceOpener};
use crate::protocol::framing::REPORT_SIZE;

/// Largest input report this module ever asks `IOHIDDeviceRegisterInputReportCallback` to fill;
/// every chunk the dock sends is exactly [`REPORT_SIZE`] bytes, the same assumption `hidraw.rs`
/// and `device_windows.rs` make.
const MAX_REPORT_LEN: usize = REPORT_SIZE;

fn io_return_message(context: &str, code: i32) -> HidDeviceError {
    HidDeviceError::Other(format!("{context} failed with IOReturn {code:#x}"))
}

/// Reads one `CFNumber` integer property off a HID device or a registry entry's property, as
/// an `i32`. Returns `None` when the property is missing or isn't a number - a device this
/// crate never intended to match, not a hard error.
fn property_i32(get: impl FnOnce() -> CFTypeRef) -> Option<i32> {
    let value = get();
    if value.is_null() {
        return None;
    }
    let number = value as CFNumberRef;
    let mut out: i32 = 0;
    // SAFETY: number is a non-null CFTypeRef this function just received; CFNumberGetValue
    // only reads it and writes into out, which outlives the call.
    let ok = unsafe {
        CFNumberGetValue(
            number,
            kCFNumberSInt32Type,
            &mut out as *mut i32 as *mut c_void,
        )
    };
    // SAFETY: value came from a "Get" (not "Copy") call everywhere this helper is used below,
    // so it is not owned by this function and must not be released here.
    if ok {
        Some(out)
    } else {
        None
    }
}

/// Reads the `bInterfaceNumber` property off `service`'s parent entry in the `"IOService"`
/// plane - the IOKit registry's equivalent of the Linux sysfs interface directory
/// `adapters::transport::discovery::discover_with_ids` reads the same field from. Returns
/// `None` when there is no parent, or the parent carries no such property (e.g. the matching
/// service already *is* the interface, or this HID device isn't backed by a USB interface at
/// all).
fn read_interface_number(service: io_service_t) -> Option<i32> {
    let plane = CString::new("IOService").unwrap();
    let mut parent: io_service_t = 0;
    // SAFETY: service is a valid, still-referenced io_service_t for the duration of this call;
    // parent is a valid out parameter.
    let kr = unsafe { IORegistryEntryGetParentEntry(service, plane.as_ptr(), &mut parent) };
    if kr != 0 || parent == 0 {
        return None;
    }
    let key_c = CString::new("bInterfaceNumber").unwrap();
    // SAFETY: key_c is a valid NUL-terminated C string kept alive for the call.
    let key_ref = unsafe {
        CFStringCreateWithCString(kCFAllocatorDefault, key_c.as_ptr(), kCFStringEncodingUTF8)
    };
    let number = property_i32(|| {
        // SAFETY: parent was just confirmed non-zero above; key_ref is a live CFStringRef;
        // allocator/options are the documented defaults for a one-off read.
        unsafe { IORegistryEntryCreateCFProperty(parent, key_ref, kCFAllocatorDefault, 0) }
    });
    // SAFETY: key_ref was created by this function and is never read again after this point.
    unsafe {
        CFRelease(key_ref as CFTypeRef);
        IOObjectRelease(parent);
    }
    number
}

/// Lists every HID device currently present, with the vendor ID, product ID and USB interface
/// number read off each one, and the path encoding the device's IOKit registry entry ID so
/// [`MacosHidOpener`] can reopen the exact same device later.
pub fn enumerate_dock_devices() -> Result<Vec<HidDeviceInfo>, HidDeviceError> {
    // SAFETY: a null allocator asks for the default CFAllocator; kIOHIDOptionsTypeNone matches
    // the documented default for a manager that is never IOHIDManagerOpen'd (this module only
    // uses it to enumerate, never to receive events itself).
    let manager = unsafe { IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone) };
    if manager.is_null() {
        return Err(HidDeviceError::Other(
            "IOHIDManagerCreate returned null".to_string(),
        ));
    }
    // SAFETY: manager was just created above and is released on every path out of this
    // function; a null matching dictionary asks for every HID device, the same breadth
    // `SetupDiGetClassDevsW(..., DIGCF_PRESENT)` asks for on Windows - the VID/PID/interface
    // filter runs in Rust afterwards, same as the Windows path.
    unsafe {
        IOHIDManagerSetDeviceMatching(manager, ptr::null());
    }
    // SAFETY: manager is a valid, just-created IOHIDManagerRef.
    let device_set: CFSetRef = unsafe { IOHIDManagerCopyDevices(manager) };
    if device_set.is_null() {
        // SAFETY: manager is released exactly once, here, since no devices were returned.
        unsafe {
            CFRelease(manager as CFTypeRef);
        }
        return Ok(Vec::new());
    }

    // SAFETY: device_set was just confirmed non-null above.
    let count = unsafe { CFSetGetCount(device_set) } as usize;
    let mut raw_devices: Vec<*const c_void> = vec![ptr::null(); count];
    // SAFETY: raw_devices has exactly count slots, matching what CFSetGetCount reported for
    // this same, still-live set.
    unsafe {
        CFSetGetValues(device_set, raw_devices.as_mut_ptr());
    }

    let vendor_key = CString::new("VendorID").unwrap();
    let product_key = CString::new("ProductID").unwrap();
    // SAFETY: both keys are valid NUL-terminated C strings kept alive for the calls below.
    let (vendor_key_ref, product_key_ref) = unsafe {
        (
            CFStringCreateWithCString(
                kCFAllocatorDefault,
                vendor_key.as_ptr(),
                kCFStringEncodingUTF8,
            ),
            CFStringCreateWithCString(
                kCFAllocatorDefault,
                product_key.as_ptr(),
                kCFStringEncodingUTF8,
            ),
        )
    };

    let mut devices = Vec::with_capacity(count);
    for raw in raw_devices {
        if raw.is_null() {
            continue;
        }
        let device = raw as IOHIDDeviceRef;
        let vendor = property_i32(|| unsafe { IOHIDDeviceGetProperty(device, vendor_key_ref) });
        let product = property_i32(|| unsafe { IOHIDDeviceGetProperty(device, product_key_ref) });
        let (Some(vendor), Some(product)) = (vendor, product) else {
            continue; // Not a well-formed USB HID device: no concern of this driver.
        };
        // SAFETY: device is one of the live members of device_set, valid for the duration of
        // this loop iteration.
        let service = unsafe { IOHIDDeviceGetService(device) };
        if service == 0 {
            continue;
        }
        let interface_number = match read_interface_number(service) {
            Some(n) => n,
            None => continue, // Not backed by a USB interface this driver can address.
        };
        let mut entry_id: u64 = 0;
        // SAFETY: service was returned live by IOHIDDeviceGetService above.
        let kr = unsafe { IORegistryEntryGetRegistryEntryID(service, &mut entry_id) };
        if kr != 0 {
            continue;
        }
        devices.push(HidDeviceInfo {
            vendor_id: vendor as u16,
            product_id: product as u16,
            interface_number,
            path: format!("macos-registry-entry:{entry_id:016x}"),
        });
    }

    // SAFETY: both key refs and the device set and manager were all created above in this
    // function and are released exactly once, here, on every path that reaches this point.
    unsafe {
        CFRelease(vendor_key_ref as CFTypeRef);
        CFRelease(product_key_ref as CFTypeRef);
        CFRelease(device_set as CFTypeRef);
        CFRelease(manager as CFTypeRef);
    }
    Ok(devices)
}

/// Parses a `"macos-registry-entry:<hex>"` path produced by [`enumerate_dock_devices`] back
/// into the registry entry ID it encodes.
fn parse_registry_entry_id(path: &str) -> Result<u64, HidDeviceError> {
    path.strip_prefix("macos-registry-entry:")
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
        .ok_or_else(|| HidDeviceError::Other(format!("not a macOS HID device path: {path:?}")))
}

/// Takes a non-blocking advisory exclusive `flock` on a sentinel file named after the device's
/// registry entry ID, under the user's cache directory - see this module's doc comment for why
/// an `IOHIDDeviceRef` needs a stand-in file for this rather than locking the device itself.
fn lock_exclusive(entry_id: u64) -> Result<std::fs::File, HidDeviceError> {
    let mut dir = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    dir.push("screendock-link");
    std::fs::create_dir_all(&dir)
        .map_err(|e| HidDeviceError::Other(format!("couldn't create {dir:?}: {e}")))?;
    let path: PathBuf = dir.join(format!("macos-hid-{entry_id:016x}.lock"));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| HidDeviceError::Other(format!("couldn't open {path:?}: {e}")))?;
    loop {
        // SAFETY: the descriptor is open for the whole call; flock reads no memory.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc == 0 {
            return Ok(file);
        }
        let err = io::Error::last_os_error();
        match err.kind() {
            io::ErrorKind::Interrupted => continue,
            io::ErrorKind::WouldBlock => return Err(HidDeviceError::Busy),
            _ => return Err(HidDeviceError::Other(format!("flock {path:?}: {err}"))),
        }
    }
}

/// State a pending input report callback writes into, shared with the device's owning
/// [`MacosHidDevice`] so [`MacosHidDevice::read_timeout`] can hand the bytes back once the run
/// loop that dispatched the callback returns.
#[derive(Default)]
struct ReportSlot {
    report: Option<Vec<u8>>,
}

/// One open macOS HID device, scheduled on the run loop of whichever thread calls
/// [`MacosHidDevice::open`] - `IOHIDDeviceRegisterInputReportCallback` only fires while that
/// same thread later calls [`MacosHidDevice::read_timeout`], which runs the run loop itself in
/// bounded slices; a thread that opens a device and never calls `read_timeout` on it simply
/// never receives its input reports, same as hidraw's `wait_readable`/`read_report` needing to
/// be called on *some* thread to make progress.
pub struct MacosHidDevice {
    device: IOHIDDeviceRef,
    // Kept open for this device's whole lifetime; the lock is released when the file (and so
    // the flock-holding descriptor) is dropped.
    _lock: std::fs::File,
    slot: Arc<Mutex<ReportSlot>>,
    // Never read through this field directly: IOKit writes into it through the raw pointer
    // handed to IOHIDDeviceRegisterInputReportCallback in open(), and input_report_callback
    // copies out of that same memory into `slot`. Kept here only so the buffer's address stays
    // valid for as long as the callback registration that uses it (the device's own lifetime).
    #[allow(dead_code)]
    report_buf: Box<[u8; MAX_REPORT_LEN]>,
}

// SAFETY: IOHIDDeviceRef is an opaque, retained CoreFoundation reference, not a raw pointer
// this module dereferences without going through the IOKit API; HidapiHandle already
// serializes every access to the device behind a RefCell, so no two threads ever touch the
// same MacosHidDevice at once regardless. The run loop registration is thread-affine by
// construction (see this type's doc comment), not by anything Send/Sync would catch.
unsafe impl Send for MacosHidDevice {}

/// Receives one input report from IOKit and stores it in the slot its `context` points at, so
/// the thread blocked in `CFRunLoopRunInMode` (inside `read_timeout`) can retrieve it once the
/// run loop call returns.
unsafe extern "C" fn input_report_callback(
    context: *mut c_void,
    _result: io_kit_sys::ret::IOReturn,
    _sender: *mut c_void,
    _report_type: u32,
    _report_id: u32,
    report: *mut u8,
    report_length: isize,
) {
    if context.is_null() || report.is_null() || report_length <= 0 {
        return;
    }
    // SAFETY: context was set from an Arc<Mutex<ReportSlot>>::as_ptr equivalent in `open`,
    // kept alive for exactly as long as the device (and so this callback registration) lives.
    let slot = unsafe { &*(context as *const Mutex<ReportSlot>) };
    // SAFETY: report points at report_length initialized bytes for the duration of this
    // callback, per IOHIDDeviceRegisterInputReportCallback's contract.
    let bytes = unsafe { std::slice::from_raw_parts(report, report_length as usize) };
    if let Ok(mut guard) = slot.lock() {
        guard.report = Some(bytes.to_vec());
    }
}

impl MacosHidDevice {
    fn open(path: &str) -> Result<Self, HidDeviceError> {
        let entry_id = parse_registry_entry_id(path)?;
        let lock = lock_exclusive(entry_id)?;

        let matching = unsafe { IORegistryEntryIDMatching(entry_id) };
        if matching.is_null() {
            return Err(HidDeviceError::Other(
                "IORegistryEntryIDMatching returned null".to_string(),
            ));
        }
        // SAFETY: kIOMasterPortDefault is a static the io-kit-sys crate exposes; matching was
        // just created above and is consumed (released) by this call per IOKit convention.
        let service = unsafe { IOServiceGetMatchingService(kIOMasterPortDefault, matching) };
        if service == 0 {
            return Err(HidDeviceError::Gone); // No service with this registry entry ID exists anymore.
        }
        // SAFETY: service is a valid, just-looked-up io_service_t.
        let device = unsafe { IOHIDDeviceCreate(kCFAllocatorDefault, service) };
        // SAFETY: service was retained by IOServiceGetMatchingService above and must be
        // released exactly once regardless of whether IOHIDDeviceCreate succeeded.
        unsafe {
            IOObjectRelease(service);
        }
        if device.is_null() {
            return Err(HidDeviceError::Other(
                "IOHIDDeviceCreate returned null".to_string(),
            ));
        }
        // SAFETY: device was just created above; kIOHIDOptionsTypeNone is the documented
        // non-seizing open (this module's own flock above is what provides exclusivity).
        let opened = unsafe { IOHIDDeviceOpen(device, kIOHIDOptionsTypeNone) };
        if opened != kIOReturnSuccess {
            return Err(io_return_message("IOHIDDeviceOpen", opened));
        }

        let slot = Arc::new(Mutex::new(ReportSlot::default()));
        let mut report_buf = Box::new([0u8; MAX_REPORT_LEN]);
        // SAFETY: device is open; report_buf is boxed so its address stays fixed for as long
        // as this MacosHidDevice (and so this registration) lives; slot's Arc is leaked into a
        // raw pointer and reclaimed by Self::drop, kept alive exactly as long as the callback
        // registration that uses it.
        unsafe {
            IOHIDDeviceRegisterInputReportCallback(
                device,
                report_buf.as_mut_ptr(),
                MAX_REPORT_LEN as isize,
                Some(input_report_callback),
                Arc::as_ptr(&slot) as *mut c_void,
            );
            IOHIDDeviceScheduleWithRunLoop(device, CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
        }

        Ok(Self {
            device,
            _lock: lock,
            slot,
            report_buf,
        })
    }
}

impl HidDevice for MacosHidDevice {
    fn write(&mut self, report: &[u8]) -> Result<usize, HidDeviceError> {
        if report.is_empty() {
            return Ok(0);
        }
        // IOHIDDeviceSetReport wants the report ID passed separately from the buffer, but the
        // dock's firmware (R-015) reads the Report ID as the first byte of the data itself, the
        // same split hidraw's plain write(2) and the Windows WriteFile path never make: both
        // write the whole chunk, Report ID byte included, as one write. Passing report[0] as
        // the ID here while still writing the whole buffer (ID byte included) matches that:
        // IOKit uses the ID argument for routing only, and still expects report[0] as part of
        // the payload for a device like this one with the ID baked into the data itself.
        let report_id = report[0] as isize;
        // SAFETY: self.device is open for the lifetime of self; report outlives the call.
        let result = unsafe {
            IOHIDDeviceSetReport(
                self.device,
                kIOHIDReportTypeOutput,
                report_id,
                report.as_ptr(),
                report.len() as isize,
            )
        };
        if result != kIOReturnSuccess {
            return Err(io_return_message("IOHIDDeviceSetReport", result));
        }
        Ok(report.len())
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HidDeviceError> {
        let deadline = if timeout_ms < 0 {
            None
        } else {
            Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
        };
        loop {
            if let Some(report) = self.slot.lock().unwrap().report.take() {
                let n = report.len().min(buf.len());
                buf[..n].copy_from_slice(&report[..n]);
                return Ok(n);
            }
            let remaining = match deadline {
                Some(d) => {
                    let now = Instant::now();
                    if now >= d {
                        return Ok(0);
                    }
                    (d - now).as_secs_f64()
                }
                // CFRunLoopRunInMode treats a negative interval as "no timeout" the same way
                // the Windows path treats a negative timeout_ms as "block forever".
                None => -1.0,
            };
            // SAFETY: the current thread's run loop is the one this device was scheduled on in
            // open(), which only ever happens on the thread that calls this function (see this
            // type's doc comment); returnAfterSourceHandled = true so one dispatched callback
            // is enough to return early instead of waiting out the whole slice.
            let result = unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, remaining, 1) };
            if result == kCFRunLoopRunTimedOut && deadline.is_some() {
                return Ok(0);
            }
        }
    }
}

impl Drop for MacosHidDevice {
    fn drop(&mut self) {
        // SAFETY: self.device was opened by Self::open and is never used again after this.
        unsafe {
            IOHIDDeviceUnscheduleFromRunLoop(
                self.device,
                CFRunLoopGetCurrent(),
                kCFRunLoopDefaultMode,
            );
            IOHIDDeviceClose(self.device, kIOHIDOptionsTypeNone);
            CFRelease(self.device as CFTypeRef);
        }
    }
}

/// Opens a [`MacosHidDevice`] by registry entry ID every time, so `HidapiHandle::try_clone` can
/// hand a reader thread and a writer each their own handle to the same device.
#[derive(Clone)]
pub struct MacosHidOpener {
    path: String,
}

impl MacosHidOpener {
    pub fn new(path: String) -> Self {
        Self { path }
    }
}

impl HidDeviceOpener for MacosHidOpener {
    type Device = MacosHidDevice;

    fn open(&self) -> Result<MacosHidDevice, HidDeviceError> {
        MacosHidDevice::open(&self.path)
    }
}

// This module itself only builds under cfg(target_os = "macos"), so these tests run on the
// macos-latest CI job and need no further gating. They exercise the parts that need no real
// HID device at all: the path encoding round trip and the sentinel lock's busy semantics,
// proving the lock without needing an attached dock (the same split device_windows.rs's own
// tests make for LockFileEx).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registry_entry_path_round_trips_through_parse() {
        let path = format!("macos-registry-entry:{:016x}", 0x1de1_f201_u64);
        assert_eq!(parse_registry_entry_id(&path).unwrap(), 0x1de1_f201);
    }

    #[test]
    fn a_non_macos_path_is_rejected() {
        assert!(parse_registry_entry_id(r"\\?\HID#VID_1DE1&PID_F201&MI_00#1").is_err());
    }

    #[test]
    fn a_second_lock_of_the_same_entry_id_reports_it_busy() {
        // A fixed, unlikely-to-collide entry id for this test's own sentinel file.
        let entry_id = 0xdead_beef_0000_0001_u64 ^ (std::process::id() as u64);
        let _first = lock_exclusive(entry_id).unwrap();
        let err = match lock_exclusive(entry_id) {
            Ok(_) => panic!("expected the locked sentinel file to be refused"),
            Err(e) => e,
        };
        assert_eq!(err, HidDeviceError::Busy);
    }

    #[test]
    fn the_lock_is_released_when_the_handle_is_dropped() {
        let entry_id = 0xdead_beef_0000_0002_u64 ^ (std::process::id() as u64);
        let first = lock_exclusive(entry_id).unwrap();
        drop(first);
        lock_exclusive(entry_id).unwrap();
    }
}
