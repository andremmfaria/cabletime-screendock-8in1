//! The Unix fake dock backend: MI_00 and an optional MI_01 are Unix datagram socket pairs
//! (datagrams keep report boundaries like a real hidraw read does), wrapped in a
//! [`HidrawHandle`] on the host side, exactly as before this module was split out of a single
//! `dock.rs`. All of the scripted protocol behaviour now lives in `common.rs`; this file only
//! supplies the socket plumbing `common::DockLink` abstracts over.

use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixDatagram;
use std::sync::Arc;
use std::time::Duration;

use super::common::{self, DockLink};
use super::types::{FakeDock, FakeDockConfig};
use screendock_link::adapters::transport::hidraw::HidrawHandle;
use screendock_link::protocol::framing::ReportId;

/// Comfortably above the largest single report chunk this crate ever writes, so a socket
/// buffer sized this way never caps a write on its own.
const SOCKET_BUFFER_BYTES: libc::c_int = 256 * 1024;

/// Raises a loopback `AF_UNIX`/`SOCK_DGRAM` socket's send and receive buffers past the
/// platform default. The default is plenty on Linux (around 208 KiB), but on macOS it is only
/// 2 KiB, well under one `REPORT_SIZE` (4096 byte) chunk - `sendto` on an oversized datagram
/// fails with `EMSGSIZE` ("Message too long") there instead of ever reaching the dock, a
/// macOS-only failure this hidraw-node stand-in has no real counterpart for. Best effort: a
/// failed `setsockopt` is not fatal here, since the OS default already works on Linux.
fn widen_socket_buffers(sock: &UnixDatagram) {
    for option in [libc::SO_SNDBUF, libc::SO_RCVBUF] {
        let value = SOCKET_BUFFER_BYTES;
        // SAFETY: sock is open for the duration of this call; value is a live, correctly
        // sized i32 matching the socklen_t passed below.
        unsafe {
            libc::setsockopt(
                sock.as_raw_fd(),
                libc::SOL_SOCKET,
                option,
                &value as *const libc::c_int as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            );
        }
    }
}

impl DockLink for UnixDatagram {
    fn recv(&self, buf: &mut [u8]) -> Option<usize> {
        self.recv(buf).ok()
    }

    fn send(&self, chunk: &[u8]) {
        let _ = UnixDatagram::send(self, chunk);
    }
}

impl FakeDock {
    /// Starts a fake dock and returns the host's MI_00 handle.
    pub fn spawn(config: FakeDockConfig) -> (Self, HidrawHandle) {
        let (dock, mi00, _) = Self::start(config, false);
        (dock, mi00)
    }

    /// Starts a fake dock that also drains and checks a simulated MI_01. Returns the host's
    /// MI_00 and MI_01 handles.
    pub fn spawn_with_video(config: FakeDockConfig) -> (Self, HidrawHandle, HidrawHandle) {
        let (dock, mi00, mi01) = Self::start(config, true);
        (dock, mi00, mi01.expect("video requested"))
    }

    fn start(
        config: FakeDockConfig,
        with_video: bool,
    ) -> (Self, HidrawHandle, Option<HidrawHandle>) {
        let (host0, dock0) = UnixDatagram::pair().expect("socketpair for MI_00");
        widen_socket_buffers(&host0);
        widen_socket_buffers(&dock0);
        dock0
            .set_read_timeout(Some(Duration::from_millis(10)))
            .expect("read timeout");
        let (host1, dock1) = if with_video {
            let (h, d) = UnixDatagram::pair().expect("socketpair for MI_01");
            widen_socket_buffers(&h);
            widen_socket_buffers(&d);
            d.set_nonblocking(true).expect("nonblocking MI_01");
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
        let handle = |sock: UnixDatagram, channel| {
            HidrawHandle::from_file(std::fs::File::from(OwnedFd::from(sock)), channel)
        };
        (
            Self {
                inner,
                thread: Some(thread),
            },
            handle(host0, ReportId::Control),
            host1.map(|s| handle(s, ReportId::Video)),
        )
    }
}
