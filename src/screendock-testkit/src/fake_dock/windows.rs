//! The Windows fake dock backend: an in-memory duplex stand-in for MI_00/MI_01, replacing the
//! Unix datagram socket pair `unix.rs` uses, since there is no hidraw-equivalent loopback node
//! on Windows worth wrapping. One `std::sync::mpsc` channel per direction per interface carries
//! whole reports exactly like a socketpair's datagrams do (one `send` is one message, never
//! split or merged), and the dock thread runs the same platform-neutral script in `common.rs`
//! that `unix.rs` does.
//!
//! The host side is exposed as a `HidapiHandle<InMemoryOpener>`, the same transport seam the
//! real Windows device (`adapters::transport::hidapi::device_windows`) implements, so a session
//! test built for Windows exercises exactly the code path the real dock goes through, not a
//! shortcut around it. Gated on the `transport-hidapi` feature (forwarded to
//! `screendock-link/transport-hidapi` by this crate's own `[features]` table), since that is
//! the feature the hidapi-style transport seam itself lives behind.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use screendock_link::adapters::transport::hidapi::types::{
    HidDevice, HidDeviceError, HidDeviceOpener, HidapiHandle,
};
use screendock_link::protocol::framing::ReportId;

use super::common::{self, DockLink};
use super::types::{FakeDock, FakeDockConfig};

/// One whole report, exactly as a socket datagram arrives as one `recv`'s worth of bytes.
type Report = Vec<u8>;

/// The host side's `HidDevice`: writes push onto `outgoing`, reads pop from `incoming`.
/// `incoming` sits behind `Arc<Mutex<_>>`, not a plain `Receiver` (which is not `Clone`), so
/// `HidapiHandle::try_clone`'s reader/writer split still shares one real queue - the same
/// thing two `CreateFileW` handles to the same real device path would give the real Windows
/// device, rather than each clone getting its own, disconnected view of the traffic.
pub struct InMemoryHidDevice {
    outgoing: Sender<Report>,
    incoming: Arc<Mutex<Receiver<Report>>>,
}

impl HidDevice for InMemoryHidDevice {
    fn write(&mut self, report: &[u8]) -> Result<usize, HidDeviceError> {
        self.outgoing
            .send(report.to_vec())
            .map_err(|_| HidDeviceError::Gone)?;
        Ok(report.len())
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HidDeviceError> {
        // Negative means block forever on the real device; an hour is "forever" for a test.
        let timeout = if timeout_ms < 0 {
            Duration::from_secs(3600)
        } else {
            Duration::from_millis(timeout_ms as u64)
        };
        let incoming = self.incoming.lock().unwrap_or_else(|e| e.into_inner());
        match incoming.recv_timeout(timeout) {
            Ok(report) => {
                let n = report.len().min(buf.len());
                buf[..n].copy_from_slice(&report[..n]);
                Ok(n)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(0),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(HidDeviceError::Gone),
        }
    }
}

/// Opens a fresh [`InMemoryHidDevice`] sharing the same channel every time, the in-memory
/// equivalent of `WindowsHidOpener` reopening the same device path. `pub`, not `pub(super)`:
/// it is the generic parameter of the `HidapiHandle<InMemoryOpener>` [`FakeDock::spawn`] and
/// [`FakeDock::spawn_with_video`] hand back, so callers outside this crate need to name it.
#[derive(Clone)]
pub struct InMemoryOpener {
    outgoing: Sender<Report>,
    incoming: Arc<Mutex<Receiver<Report>>>,
}

impl HidDeviceOpener for InMemoryOpener {
    type Device = InMemoryHidDevice;

    fn open(&self) -> Result<InMemoryHidDevice, HidDeviceError> {
        Ok(InMemoryHidDevice {
            outgoing: self.outgoing.clone(),
            incoming: Arc::clone(&self.incoming),
        })
    }
}

/// The dock thread's end of one interface: the mirror image of `InMemoryOpener`/
/// `InMemoryHidDevice`. `poll_timeout` reproduces `unix.rs`'s two socket configurations:
/// `Some` blocks briefly like MI_00's `set_read_timeout`, `None` never blocks like MI_01's
/// nonblocking socket, so `common::drain_video`'s "read until nothing is left" loop still
/// terminates instead of blocking on an empty video channel.
struct DockSideLink {
    incoming: Receiver<Report>,
    outgoing: Sender<Report>,
    poll_timeout: Option<Duration>,
}

impl DockLink for DockSideLink {
    fn recv(&self, buf: &mut [u8]) -> Option<usize> {
        let report = match self.poll_timeout {
            Some(timeout) => self.incoming.recv_timeout(timeout).ok(),
            None => self.incoming.try_recv().ok(),
        }?;
        let n = report.len().min(buf.len());
        buf[..n].copy_from_slice(&report[..n]);
        Some(n)
    }

    fn send(&self, chunk: &[u8]) {
        let _ = self.outgoing.send(chunk.to_vec());
    }
}

/// Builds one interface's pair: the host's `HidapiHandle` and the dock thread's
/// `DockSideLink`, wired to the same two channels so a write on one side always shows up as a
/// read on the other, matching a socketpair's behaviour with no sockets involved.
fn interface(
    poll_timeout: Option<Duration>,
    channel: ReportId,
) -> (HidapiHandle<InMemoryOpener>, DockSideLink) {
    let (host_tx, dock_rx) = mpsc::channel::<Report>();
    let (dock_tx, host_rx) = mpsc::channel::<Report>();
    let opener = InMemoryOpener {
        outgoing: host_tx,
        incoming: Arc::new(Mutex::new(host_rx)),
    };
    let handle =
        HidapiHandle::open(opener, channel).expect("an in-memory HID device never fails to open");
    let link = DockSideLink {
        incoming: dock_rx,
        outgoing: dock_tx,
        poll_timeout,
    };
    (handle, link)
}

impl FakeDock {
    /// Starts a fake dock and returns the host's MI_00 handle.
    pub fn spawn(config: FakeDockConfig) -> (Self, HidapiHandle<InMemoryOpener>) {
        let (dock, mi00, _) = Self::start(config, false);
        (dock, mi00)
    }

    /// Starts a fake dock that also drains and checks a simulated MI_01. Returns the host's
    /// MI_00 and MI_01 handles.
    pub fn spawn_with_video(
        config: FakeDockConfig,
    ) -> (
        Self,
        HidapiHandle<InMemoryOpener>,
        HidapiHandle<InMemoryOpener>,
    ) {
        let (dock, mi00, mi01) = Self::start(config, true);
        (dock, mi00, mi01.expect("video requested"))
    }

    fn start(
        config: FakeDockConfig,
        with_video: bool,
    ) -> (
        Self,
        HidapiHandle<InMemoryOpener>,
        Option<HidapiHandle<InMemoryOpener>>,
    ) {
        // MI_00's 10ms poll matches unix.rs's set_read_timeout(10ms); MI_01 never blocks,
        // matching unix.rs's nonblocking video socket.
        let (host0, dock0) = interface(Some(Duration::from_millis(10)), ReportId::Control);
        let (host1, dock1) = if with_video {
            let (h, d) = interface(None, ReportId::Video);
            (Some(h), Some(d))
        } else {
            (None, None)
        };
        let inner = common::new_inner(config);
        let thread_inner = Arc::clone(&inner);
        let thread = std::thread::Builder::new()
            .name("fake-dock".into())
            .spawn(move || common::run(&thread_inner, &dock0, dock1.as_ref()))
            .expect("spawn fake dock");
        (
            Self {
                inner,
                thread: Some(thread),
            },
            host0,
            host1,
        )
    }
}
