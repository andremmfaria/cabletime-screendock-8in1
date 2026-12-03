//! Control named pipe on Windows: `\\.\pipe\screendock-<name>`, the Windows equivalent of the
//! Unix control socket (`server.rs`/`client.rs`). One newline delimited JSON request and one
//! response per connection, the same wire format `protocol::control` already defines, so
//! neither it nor a `ControlSink`/`ControlClient` caller needs to know which platform it is on.
//!
//! The server accepts one client at a time per `ConnectNamedPipe` call and serves it on its own
//! thread, same as `server.rs`'s accept loop. A synchronous named pipe has no non-blocking
//! accept to poll a stop flag against, so the accept loop instead polls a short-timeout
//! overlapped connect (the same wait-with-timeout shape `device_windows`'s HID reads use) and
//! checks the stop flag between polls; `Drop` sets the flag and, if a connect is still pending,
//! cancels it directly rather than relying on a dummy client connection.
//!
//! Access control: this module relies on the default pipe security descriptor (no explicit
//! `SECURITY_ATTRIBUTES`), which Windows restricts to the creating session's users rather than
//! to the single owning user the Unix socket's `0600` mode achieves; tightening this to the
//! current user only needs a `SECURITY_DESCRIPTOR` built from a SID this module does not yet
//! have a seam to test offline, so it is tracked as a decision (see `docs/project/decisions.md`
//! D-019) rather than implemented speculatively here.

use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::types::{
    PipeControlClient, PipeControlServer, PIPE_ACCEPT_POLL, PIPE_CLIENT_IO_TIMEOUT,
    PIPE_PATH_PREFIX,
};
use crate::ports::control::{ControlCall, ControlClient, ControlError, ControlSink};
use crate::protocol::control::{
    ControlRequest, ControlResponse, MAX_REQUEST_LINE, MAX_RESPONSE_LINE,
};

/// Largest single report-equivalent buffer this module hands the OS per read, generous for one
/// newline delimited JSON request or response line.
const IO_BUFFER: usize = 64 * 1024;

/// The pipe path for a given control name, e.g. `screendock_pipe_name("default")` returns
/// `\\.\pipe\screendock-default`.
pub fn screendock_pipe_name(name: &str) -> String {
    format!("{PIPE_PATH_PREFIX}{name}")
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error(context: &str) -> io::Error {
    // SAFETY: GetLastError reads thread-local state set by the immediately preceding call.
    let code = unsafe { GetLastError() };
    io::Error::other(format!("{context} failed with error {code}"))
}

/// True for the two error codes a read sees when the other end of the pipe is gone (closed its
/// handle, or never finished connecting): the normal end of a connection, not a read failure.
fn is_peer_gone(err: u32) -> bool {
    err == ERROR_PIPE_NOT_CONNECTED || err == ERROR_BROKEN_PIPE
}

/// One open, connected end of the pipe (server or client side); both read and write through
/// overlapped I/O with a wait that can time out, mirroring `device_windows::WindowsHidDevice`.
struct PipeEnd {
    handle: HANDLE,
    io_event: HANDLE,
}

// SAFETY: see `WindowsHidDevice`'s identical justification in `device_windows.rs`: a `HANDLE`
// is an opaque, process-wide reference, and every access to one `PipeEnd` is already
// serialized by the single thread that owns it (the accept loop hands each connection to
// exactly one `serve_client` call).
unsafe impl Send for PipeEnd {}

impl PipeEnd {
    fn from_handle(handle: HANDLE) -> io::Result<Self> {
        // SAFETY: no security attributes, manual reset, not initially signaled, unnamed; the
        // returned handle is checked and closed in Drop.
        let io_event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if io_event.is_null() {
            // SAFETY: handle is owned by the caller and not used again on this path.
            unsafe {
                CloseHandle(handle);
            }
            return Err(last_error("CreateEventW"));
        }
        Ok(Self { handle, io_event })
    }

    fn read_with_timeout(&self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let mut overlapped = OVERLAPPED {
            hEvent: self.io_event,
            ..Default::default()
        };
        let mut read: u32 = 0;
        // SAFETY: self.handle and self.io_event are open for the lifetime of self; buf and read
        // outlive the call.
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
        let err = unsafe { GetLastError() };
        if is_peer_gone(err) {
            // The other end disconnected before or during this read; the same as reading 0
            // bytes on a socket, a normal end of this connection rather than a read failure.
            return Ok(0);
        }
        if err != ERROR_IO_PENDING {
            return Err(io::Error::other(format!(
                "ReadFile failed with error {err}"
            )));
        }
        let wait_ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: self.io_event is signaled by the OS when the overlapped read completes.
        let wait_result = unsafe { WaitForSingleObject(self.io_event, wait_ms) };
        if wait_result != WAIT_OBJECT_0 {
            // SAFETY: self.handle and overlapped refer to the still-pending read started above.
            unsafe {
                CancelIoEx(self.handle, &overlapped);
            }
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "pipe read timed out",
            ));
        }
        // SAFETY: the wait above confirmed completion; bWait = FALSE only retrieves the result.
        let completed = unsafe { GetOverlappedResult(self.handle, &overlapped, &mut read, 0) };
        if completed == 0 {
            // SAFETY: GetLastError reads the error set by the GetOverlappedResult call above.
            let err = unsafe { GetLastError() };
            if is_peer_gone(err) {
                // Same as the synchronous ReadFile case above: the peer went away while this
                // read was pending, a normal end of connection rather than a server fault.
                return Ok(0);
            }
            return Err(io::Error::other(format!(
                "GetOverlappedResult (read) failed with error {err}"
            )));
        }
        Ok(read as usize)
    }

    fn write_all_with_timeout(&self, data: &[u8], timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        let mut offset = 0;
        while offset < data.len() {
            let mut overlapped = OVERLAPPED {
                hEvent: self.io_event,
                ..Default::default()
            };
            let mut written: u32 = 0;
            let chunk = &data[offset..];
            // SAFETY: self.handle and self.io_event are open for the lifetime of self; chunk
            // and written outlive the call.
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    chunk.as_ptr(),
                    chunk.len() as u32,
                    &mut written,
                    &mut overlapped,
                )
            };
            if ok == 0 {
                // SAFETY: GetLastError reads the error set by the WriteFile call immediately above.
                if unsafe { GetLastError() } != ERROR_IO_PENDING {
                    return Err(last_error("WriteFile"));
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                let wait_ms = u32::try_from(remaining.as_millis()).unwrap_or(0);
                // SAFETY: self.io_event is signaled by the OS when the overlapped write completes.
                let wait_result = unsafe { WaitForSingleObject(self.io_event, wait_ms) };
                if wait_result != WAIT_OBJECT_0 {
                    // SAFETY: self.handle and overlapped refer to the still-pending write.
                    unsafe {
                        CancelIoEx(self.handle, &overlapped);
                    }
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "pipe write timed out",
                    ));
                }
                // SAFETY: the wait above confirmed completion; bWait = FALSE only retrieves it.
                let completed =
                    unsafe { GetOverlappedResult(self.handle, &overlapped, &mut written, 0) };
                if completed == 0 {
                    return Err(last_error("GetOverlappedResult (write)"));
                }
            }
            offset += written as usize;
        }
        Ok(())
    }

    /// Reads one newline terminated line of at most `max` bytes (the newline itself is not
    /// included), one byte at a time. A pipe in byte mode has no "read until delimiter"
    /// primitive of its own, the same reason `server.rs`'s `BufReader::read_until` exists on
    /// the Unix side; `max` keeps a hostile or broken client from forcing an unbounded read.
    fn read_line(&self, max: usize, timeout: Duration) -> io::Result<Vec<u8>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            let n = self.read_with_timeout(&mut byte, timeout)?;
            if n == 0 {
                return Ok(line); // peer closed without a newline
            }
            if byte[0] == b'\n' {
                return Ok(line);
            }
            if line.len() >= max {
                return Ok(line); // caller's parser rejects an over-length line
            }
            line.push(byte[0]);
        }
    }
}

impl Drop for PipeEnd {
    fn drop(&mut self) {
        // SAFETY: both handles were opened by this type's constructors and are never closed
        // anywhere else; DisconnectNamedPipe on a client-side handle (not a pipe server
        // instance) is a documented no-op rather than an error.
        unsafe {
            FlushFileBuffers(self.handle);
            DisconnectNamedPipe(self.handle);
            CloseHandle(self.io_event);
            CloseHandle(self.handle);
        }
    }
}

/// Creates one server instance of the named pipe, ready for `ConnectNamedPipe`.
fn create_instance(wide_path: &[u16]) -> io::Result<HANDLE> {
    // SAFETY: wide_path is NUL-terminated and kept alive for the call; a null security
    // descriptor applies the default (same-session) access this module's doc comment flags as
    // an open item; the returned handle is checked by the caller.
    let handle = unsafe {
        CreateNamedPipeW(
            wide_path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            IO_BUFFER as u32,
            IO_BUFFER as u32,
            0,
            ptr::null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(last_error("CreateNamedPipeW"));
    }
    Ok(handle)
}

/// Waits for one client to connect, polling so the accept loop can notice a stop request
/// between polls instead of blocking forever in `ConnectNamedPipe`.
fn connect_with_poll(end: &PipeEnd, stop: &AtomicBool) -> io::Result<bool> {
    let mut overlapped = OVERLAPPED {
        hEvent: end.io_event,
        ..Default::default()
    };
    // SAFETY: end.handle is a freshly created pipe instance not yet connected; overlapped is
    // valid for the duration of the pending connect this function waits on below.
    let ok = unsafe { ConnectNamedPipe(end.handle, &mut overlapped) };
    if ok != 0 {
        return Ok(true); // a client was already waiting
    }
    // SAFETY: GetLastError reads the error set by the ConnectNamedPipe call immediately above.
    let err = unsafe { GetLastError() };
    if err == ERROR_PIPE_CONNECTED {
        // A client connected between CreateNamedPipeW and this call; despite ConnectNamedPipe
        // returning FALSE, this is documented success, not an error to report or retry.
        return Ok(true);
    }
    if err != ERROR_IO_PENDING {
        return Err(io::Error::other(format!(
            "ConnectNamedPipe failed with error {err}"
        )));
    }
    loop {
        if stop.load(Ordering::Relaxed) {
            // SAFETY: end.handle and overlapped refer to the still-pending connect above.
            unsafe {
                CancelIoEx(end.handle, &overlapped);
            }
            return Ok(false);
        }
        // SAFETY: end.io_event is signaled by the OS when the overlapped connect completes.
        let wait_result =
            unsafe { WaitForSingleObject(end.io_event, PIPE_ACCEPT_POLL.as_millis() as u32) };
        if wait_result == WAIT_OBJECT_0 {
            let mut unused = 0u32;
            // SAFETY: the wait above confirmed completion; bWait = FALSE only retrieves it.
            let completed = unsafe { GetOverlappedResult(end.handle, &overlapped, &mut unused, 0) };
            return if completed != 0 {
                Ok(true)
            } else {
                Err(last_error("GetOverlappedResult (connect)"))
            };
        }
    }
}

/// Runs the accept loop, starting from `first_end`, an instance already created (and not yet
/// connected) by the caller so the pipe name exists for the whole gap between `start` returning
/// and this loop's first `ConnectNamedPipe`.
fn accept_loop(
    wide_path: &[u16],
    sink: &Arc<dyn ControlSink>,
    stop: &AtomicBool,
    first_end: PipeEnd,
) {
    let mut pending_end = Some(first_end);
    while !stop.load(Ordering::Relaxed) {
        let end = match pending_end.take() {
            Some(end) => end,
            None => {
                let handle = match create_instance(wide_path) {
                    Ok(h) => h,
                    Err(e) => {
                        warn!(error = %e, "could not create a pipe instance");
                        std::thread::sleep(PIPE_ACCEPT_POLL);
                        continue;
                    }
                };
                match PipeEnd::from_handle(handle) {
                    Ok(end) => end,
                    Err(e) => {
                        warn!(error = %e, "could not prepare a pipe instance for connect");
                        continue;
                    }
                }
            }
        };
        match connect_with_poll(&end, stop) {
            Ok(true) => {
                // The next instance is created before `end` (now connected) is handed to a
                // worker thread, so the pipe name always has an instance waiting to accept;
                // without this, a client racing to connect right after this accept would see
                // ERROR_FILE_NOT_FOUND until the top of the next loop iteration got to it.
                pending_end = match create_instance(wide_path) {
                    Ok(h) => match PipeEnd::from_handle(h) {
                        Ok(next) => Some(next),
                        Err(e) => {
                            warn!(error = %e, "could not prepare the next pipe instance");
                            None
                        }
                    },
                    Err(e) => {
                        warn!(error = %e, "could not create the next pipe instance");
                        None
                    }
                };
                let sink = Arc::clone(sink);
                let spawned = std::thread::Builder::new()
                    .name("control-pipe-client".into())
                    .spawn(move || serve_client(end, sink.as_ref()));
                if let Err(e) = spawned {
                    warn!(error = %e, "could not start a control pipe client thread");
                }
            }
            Ok(false) => {} // stop requested while waiting; end is dropped and the loop exits
            Err(e) => {
                warn!(error = %e, "control pipe accept failed");
                std::thread::sleep(PIPE_ACCEPT_POLL);
            }
        }
    }
    // pending_end (if any) is dropped here, closing its still-unconnected instance.
}

fn serve_client(end: PipeEnd, sink: &dyn ControlSink) {
    let line = match end.read_line(MAX_REQUEST_LINE, PIPE_CLIENT_IO_TIMEOUT) {
        Ok(line) if line.is_empty() => return,
        Ok(line) => line,
        Err(e) => {
            debug!(error = %e, "control pipe client sent no request");
            return;
        }
    };
    let response = match ControlRequest::from_line(&line) {
        Ok(request) => ask_daemon(sink, request),
        Err(e) => ControlResponse::invalid(e.to_string()),
    };
    if let Err(e) = end.write_all_with_timeout(&response.to_line(), PIPE_CLIENT_IO_TIMEOUT) {
        debug!(error = %e, "control pipe client went away before the answer");
    }
}

fn ask_daemon(sink: &dyn ControlSink, request: ControlRequest) -> ControlResponse {
    let (reply, answer) = mpsc::channel();
    if sink(ControlCall { request, reply }).is_err() {
        return ControlResponse::rejected("the daemon is shutting down");
    }
    answer
        .recv_timeout(PIPE_CLIENT_IO_TIMEOUT)
        .unwrap_or_else(|_: mpsc::RecvTimeoutError| {
            ControlResponse::rejected("the daemon did not answer in time")
        })
}

impl PipeControlServer {
    /// Starts serving `\\.\pipe\screendock-<name>` on a background thread. Every valid request
    /// goes to `sink` as a [`ControlCall`], the same contract `ControlServer::start` keeps on
    /// Unix.
    pub fn start(name: &str, sink: impl ControlSink) -> Result<Self, ControlError> {
        let path = screendock_pipe_name(name);
        let wide_path = to_wide(&path);
        // The first instance is created and kept here (not closed and recreated) so the pipe
        // name exists continuously from the moment `start` returns through the accept thread's
        // first `ConnectNamedPipe`; a client connecting in that gap would otherwise see
        // CreateFileW fail with ERROR_FILE_NOT_FOUND. This also surfaces a configuration error
        // (e.g. an invalid name) to the caller immediately, instead of only inside the thread.
        let first_handle = create_instance(&wide_path).map_err(ControlError::Io)?;
        let first_end = PipeEnd::from_handle(first_handle).map_err(ControlError::Io)?;
        info!(path = %path, "control pipe listening");

        let stop = Arc::new(AtomicBool::new(false));
        let sink: Arc<dyn ControlSink> = Arc::new(sink);
        let thread = {
            let stop = Arc::clone(&stop);
            let wide_path = wide_path.clone();
            std::thread::Builder::new()
                .name("control-pipe-accept".into())
                .spawn(move || accept_loop(&wide_path, &sink, &stop, first_end))
                .map_err(ControlError::Io)?
        };
        Ok(Self {
            name: name.to_string(),
            stop,
            thread: Some(thread),
        })
    }

    /// The pipe name this server was started with (not the full `\\.\pipe\...` path).
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for PipeControlServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl PipeControlClient {
    /// A client for the daemon's pipe `name`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            timeout: super::types::PIPE_CLIENT_REPLY_TIMEOUT,
        }
    }

    fn connect(&self) -> io::Result<PipeEnd> {
        let path = screendock_pipe_name(&self.name);
        let wide_path = to_wide(&path);
        let deadline = Instant::now() + self.timeout;
        loop {
            // SAFETY: wide_path is NUL-terminated and kept alive for the call; no security
            // attributes or template file are needed for an existing named pipe.
            let handle = unsafe {
                CreateFileW(
                    wide_path.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    ptr::null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                return PipeEnd::from_handle(handle);
            }
            // SAFETY: GetLastError reads the error set by the CreateFileW call immediately above.
            if unsafe { GetLastError() } != ERROR_PIPE_BUSY {
                return Err(last_error("CreateFileW"));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(last_error("CreateFileW"));
            }
            let wait_ms = u32::try_from(remaining.as_millis()).unwrap_or(u32::MAX);
            // WaitNamedPipeW blocks until an instance becomes free to connect to (or the wait
            // itself times out), the documented way to wait out ERROR_PIPE_BUSY rather than
            // polling CreateFileW on a fixed sleep.
            let available = unsafe { WaitNamedPipeW(wide_path.as_ptr(), wait_ms) };
            if available == 0 {
                return Err(last_error("WaitNamedPipeW"));
            }
        }
    }
}

impl ControlClient for PipeControlClient {
    fn send(&self, request: &ControlRequest) -> Result<ControlResponse, ControlError> {
        let path = screendock_pipe_name(&self.name);
        let end = self.connect().map_err(|source| ControlError::Unreachable {
            path: path.clone().into(),
            source,
        })?;
        end.write_all_with_timeout(&request.to_line(), self.timeout)?;
        let line = end.read_line(MAX_RESPONSE_LINE, self.timeout)?;
        if line.is_empty() {
            return Err(ControlError::Wire(
                "the daemon closed without an answer".into(),
            ));
        }
        Ok(ControlResponse::from_line(&line)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn answering_daemon() -> (mpsc::Sender<ControlCall>, std::thread::JoinHandle<usize>) {
        let (tx, rx) = mpsc::channel::<ControlCall>();
        let handle = std::thread::spawn(move || {
            let mut served = 0;
            while let Ok(call) = rx.recv_timeout(Duration::from_secs(5)) {
                served += 1;
                let mut fields = BTreeMap::new();
                fields.insert("request".to_string(), format!("{:?}", call.request));
                let _ = call.reply.send(ControlResponse::Status { fields });
            }
            served
        });
        (tx, handle)
    }

    fn forwarding(tx: mpsc::Sender<ControlCall>) -> impl ControlSink {
        move |call| tx.send(call).map_err(|e| e.0)
    }

    fn unique_name(tag: &str) -> String {
        format!("test-{tag}-{}", std::process::id())
    }

    #[test]
    fn client_gets_the_daemons_answer() {
        let name = unique_name("roundtrip");
        let (tx, daemon) = answering_daemon();
        let server = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        let client = PipeControlClient::new(&name);
        match client.send(&ControlRequest::Status {}).unwrap() {
            ControlResponse::Status { fields } => assert_eq!(fields["request"], "Status"),
            other => panic!("{other:?}"),
        }
        drop(server);
        assert_eq!(daemon.join().unwrap(), 1);
    }

    #[test]
    fn malformed_requests_get_invalid_answers() {
        let name = unique_name("malformed");
        let (tx, _daemon) = answering_daemon();
        let _server = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        let end = PipeControlClient::new(&name).connect().unwrap();
        end.write_all_with_timeout(b"garbage\n", Duration::from_secs(5))
            .unwrap();
        let line = end
            .read_line(MAX_RESPONSE_LINE, Duration::from_secs(5))
            .unwrap();
        assert!(matches!(
            ControlResponse::from_line(&line).unwrap(),
            ControlResponse::Invalid { .. }
        ));
    }

    #[test]
    fn requests_are_rejected_when_the_daemon_is_gone() {
        let name = unique_name("gone");
        let (tx, rx) = mpsc::channel::<ControlCall>();
        drop(rx);
        let _server = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        assert!(matches!(
            PipeControlClient::new(&name)
                .send(&ControlRequest::Status {})
                .unwrap(),
            ControlResponse::Rejected { .. }
        ));
    }

    #[test]
    fn concurrent_clients_each_get_their_own_answer() {
        let name = unique_name("concurrent");
        let (tx, daemon) = answering_daemon();
        let server = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        let threads: Vec<_> = (0..4)
            .map(|n| {
                let name = name.clone();
                std::thread::spawn(move || {
                    let key = format!("key{n}");
                    let request = ControlRequest::Get {
                        key: Some(key.clone()),
                    };
                    match PipeControlClient::new(&name).send(&request).unwrap() {
                        ControlResponse::Status { fields } => {
                            assert!(fields["request"].contains(&key), "{fields:?}")
                        }
                        other => panic!("{other:?}"),
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        drop(server);
        assert_eq!(daemon.join().unwrap(), 4);
    }

    #[test]
    fn missing_pipe_is_unreachable() {
        let client = PipeControlClient::new(&unique_name("missing"));
        assert!(matches!(
            client.send(&ControlRequest::Status {}),
            Err(ControlError::Unreachable { .. })
        ));
    }
}
