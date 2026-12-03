//! Types of the hidapi-style transport adapter: the HID device seam (`HidDevice`,
//! `HidDeviceOpener`), the device info used by the enumeration filter (`HidDeviceInfo`), the
//! device-level error type (`HidDeviceError`) and the handle (`HidapiHandle`).
//!
//! This module does not depend on the `hidapi` crate. That crate's build script compiles its
//! bundled C hidapi library unconditionally for macOS (no feature turns this off) and the crate
//! depends on `libc` unconditionally for every target; both break this crate's rules: a
//! `cargo check` for `aarch64-apple-darwin` needs a macOS SDK this repo's build hosts don't
//! carry, and `screendock-link` must never pull `libc` outside the `cfg(unix)` table (see
//! `docs/project/decisions.md` D-006 and `deploy/check-trees.sh`). The real device access on
//! Windows (`device_windows`) is written directly against `windows-sys`, which ships no build
//! script and no dependencies, kept under `[target.'cfg(windows)'.dependencies]` so it never
//! reaches a non-Windows build's dependency tree.

use std::cell::RefCell;

use thiserror::Error;

use crate::protocol::framing::ReportId;

/// One HID write or read failure, from the device seam, before
/// [`handle`](super::handle)'s functions map it to the existing
/// [`TransportError`](crate::ports::transport::TransportError) variants.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum HidDeviceError {
    /// The device was unplugged, closed by the OS, or otherwise gone.
    #[error("the HID device is gone")]
    Gone,
    /// A read timed out with no data.
    #[error("read timed out")]
    Timeout,
    /// Another process already holds the device open exclusively (the Windows path takes an
    /// exclusive `LockFileEx` lock on open for the same reason `hidraw::lock_exclusive` takes
    /// an advisory `flock` on Linux: a second daemon, hub or validation tool must not share the
    /// dock).
    #[error("the HID device is in use by another process")]
    Busy,
    /// Any other device failure, with the OS or library message.
    #[error("{0}")]
    Other(String),
}

/// What the enumeration filter needs from one entry of a HID device list: the OS-reported
/// vendor and product IDs, the USB interface number the collection belongs to, and the path a
/// device open call would take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidDeviceInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface_number: i32,
    pub path: String,
}

/// Lists the HID devices currently present. The real implementation asks the OS; tests give it
/// a fixed list.
pub trait HidEnumerator {
    fn enumerate(&self) -> Vec<HidDeviceInfo>;
}

/// One open HID device: write one report, read one report with a timeout. Mirrors the two
/// calls the real `hid_write`/`hid_read_timeout` functions provide (see R-015) - the minimum
/// surface [`handle`](super::handle) needs; nothing above this trait knows whether the device
/// is real or a mock.
pub trait HidDevice: Send {
    /// Writes one report. The report already carries its Report ID as its first byte (see
    /// `protocol::framing`): the dock's firmware reads the Report ID as part of the data, not
    /// as a separate argument (R-015), so this call never splits it out or adds it back.
    fn write(&mut self, report: &[u8]) -> Result<usize, HidDeviceError>;

    /// Reads one report into `buf`, blocking up to `timeout_ms` (negative blocks forever).
    /// Returns the number of bytes read, or zero when the timeout elapses with no data.
    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HidDeviceError>;
}

/// Opens a fresh [`HidDevice`] bound to the same path every time, so
/// [`HidapiHandle::try_clone`](super::handle) can give a reader thread and a writer their own
/// device object. A hidapi-style device is not meant to be shared or duplicated the way a
/// hidraw file descriptor is dup'd; opening a second handle to the same path is what the real
/// OS HID APIs expect instead.
pub trait HidDeviceOpener: Send + Sync + Clone + 'static {
    type Device: HidDevice + 'static;

    fn open(&self) -> Result<Self::Device, HidDeviceError>;
}

/// A [`DockTransport`](crate::ports::transport::DockTransport) backed by a [`HidDevice`] opened
/// through a [`HidDeviceOpener`], rather than a `/dev/hidrawN` node. Generic over the opener so
/// tests drive it with a mock device, and the real (Windows only) build drives it with the real
/// one.
///
/// `device` and `pending` sit behind a `RefCell` rather than a plain field because
/// [`wait_readable`](crate::ports::transport::DockTransport::wait_readable) takes `&self`: a
/// hidapi-style read has no way to check for data without reading it, so `wait_readable` reads
/// one report ahead and holds it in `pending` for the next
/// [`read_report`](super::handle)/[`read_message`](super::handle) call to return without
/// reading again.
pub struct HidapiHandle<O: HidDeviceOpener> {
    pub(super) opener: O,
    pub(super) device: RefCell<O::Device>,
    pub(super) channel: ReportId,
    pub(super) pending: RefCell<Option<Vec<u8>>>,
}
