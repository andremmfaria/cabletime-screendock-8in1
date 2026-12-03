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
//! Access control: every instance is created with an explicit `SECURITY_ATTRIBUTES` whose DACL
//! grants `GENERIC_ALL` to the current process token's user SID only, matching the single
//! owning user the Unix socket's `0600` mode achieves ([`PipeSecurityDescriptor`]). The DACL is
//! built as an SDDL string (`pipe_security::current_user_only_sddl`, a pure, non-`cfg(windows)`
//! helper unit tested on every platform) fed to
//! `ConvertStringSecurityDescriptorToSecurityDescriptorW`, rather than hand-built with
//! `InitializeAcl`/`AddAccessAllowedAce`, since the SID-to-SDDL string formatting is the only
//! part of that chain worth testing without a live Windows host; the SID lookup
//! (`OpenProcessToken` + `GetTokenInformation(TokenUser)` + `ConvertSidToStringSidW`) and the
//! conversion call itself stay `cfg(windows)`. The very first instance additionally sets
//! `FILE_FLAG_FIRST_PIPE_INSTANCE`, so starting the server fails loudly if a pipe instance
//! under this name already exists (another daemon instance, or a squatted/stale name) instead
//! of silently joining it. See `docs/project/decisions.md` D-019 and D-023.

use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING,
    ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE,
    HANDLE, HLOCAL, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE,
    FILE_FLAG_OVERLAPPED, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcessToken, WaitForSingleObject,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::pipe_security::current_user_only_sddl;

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

/// Reads a NUL terminated wide string (as `ConvertSidToStringSidW` returns) into an owned
/// `String`. A SID string is plain ASCII, so lossy UTF-16 decoding never actually loses
/// anything here; it is only the simplest correct way to read a string of unknown length.
///
/// # Safety
/// `ptr` must point at a NUL terminated, valid `u16` string for at least as long as this
/// function runs.
unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}

/// The string form (e.g. `S-1-5-21-...-1001`) of the current process token's user SID, the
/// principal every `PipeSecurityDescriptor` grants access to.
fn current_user_sid_string() -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing of its own;
    // token is checked and closed below regardless of the rest of this function's outcome.
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if opened == 0 {
        return Err(last_error("OpenProcessToken"));
    }
    let result = (|| -> io::Result<String> {
        let mut needed: u32 = 0;
        // SAFETY: a null, zero-length buffer only asks for the size GetTokenInformation needs;
        // this is documented to fail (ERROR_INSUFFICIENT_BUFFER) while still writing `needed`.
        unsafe {
            GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut needed);
        }
        if needed == 0 {
            return Err(last_error("GetTokenInformation (size probe)"));
        }
        let mut buf = vec![0u8; needed as usize];
        // SAFETY: buf is sized exactly to `needed`, the size the probe call above reported.
        let filled = unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                buf.as_mut_ptr() as *mut _,
                needed,
                &mut needed,
            )
        };
        if filled == 0 {
            return Err(last_error("GetTokenInformation"));
        }
        // SAFETY: buf holds a TOKEN_USER the call above just filled in, sized for exactly one;
        // TOKEN_USER::User.Sid points inside the same allocation and stays valid as long as
        // buf is.
        let token_user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
        let mut sid_string: *mut u16 = ptr::null_mut();
        // SAFETY: token_user.User.Sid was just read from buf above and is valid for this call;
        // sid_string is checked below and, once non-null, freed with LocalFree (it is
        // allocated with LocalAlloc, documented on ConvertSidToStringSidW, not CloseHandle).
        let converted = unsafe { ConvertSidToStringSidW(token_user.User.Sid, &mut sid_string) };
        if converted == 0 {
            return Err(last_error("ConvertSidToStringSidW"));
        }
        // SAFETY: sid_string was just checked non-null and is NUL terminated by contract.
        let sid = unsafe { pwstr_to_string(sid_string) };
        // SAFETY: sid_string was allocated by ConvertSidToStringSidW above and not used again.
        unsafe {
            LocalFree(sid_string as HLOCAL);
        }
        Ok(sid)
    })();
    // SAFETY: token was opened by OpenProcessToken above and is not used again on any path.
    unsafe {
        CloseHandle(token);
    }
    result
}

/// Owns a `SECURITY_DESCRIPTOR` built by `ConvertStringSecurityDescriptorToSecurityDescriptorW`
/// from the current user's SDDL (see the module doc comment). Windows allocates this with
/// `LocalAlloc` internally (documented on the conversion function), so the matching
/// deallocator is `LocalFree`, not `CloseHandle`.
struct PipeSecurityDescriptor(PSECURITY_DESCRIPTOR);

// SAFETY: a `PSECURITY_DESCRIPTOR` is an opaque pointer into memory the OS allocated once and
// never mutates afterward; every `CreateNamedPipeW` call only reads it during that call, and
// this type's `Drop` is the only thing that ever frees it, so moving the pointer to the accept
// thread (which outlives every read of it) is sound even though raw pointers are not `Send` by
// default.
unsafe impl Send for PipeSecurityDescriptor {}

impl PipeSecurityDescriptor {
    /// Builds the descriptor once; the same value is reused (via [`Self::attributes`]) for
    /// every pipe instance the server creates, since `CreateNamedPipeW` copies what it needs
    /// from a `SECURITY_ATTRIBUTES` during the call and keeps no reference to it afterward.
    fn for_current_user() -> io::Result<Self> {
        let sid = current_user_sid_string()?;
        let sddl = to_wide(&current_user_only_sddl(&sid));
        let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
        // SAFETY: sddl is NUL-terminated and kept alive for the call; descriptor is checked
        // below and, from here on, owned and freed only by this type's Drop.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(last_error(
                "ConvertStringSecurityDescriptorToSecurityDescriptorW",
            ));
        }
        Ok(Self(descriptor))
    }

    /// A `SECURITY_ATTRIBUTES` pointing at this descriptor, valid for as long as `self` is and
    /// cheap to rebuild, so callers can hand a fresh one to any number of `CreateNamedPipeW`
    /// calls without this type needing to store it itself.
    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        }
    }
}

impl Drop for PipeSecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: self.0 was allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW
        // in for_current_user, which the Win32 docs require freeing with LocalFree, and this
        // is the only place that ever frees it.
        unsafe {
            LocalFree(self.0 as HLOCAL);
        }
    }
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

/// Creates one server instance of the named pipe, ready for `ConnectNamedPipe`, restricted to
/// `sa`'s security descriptor (the current user only, see the module doc comment). `first`
/// sets `FILE_FLAG_FIRST_PIPE_INSTANCE`, which this call needs to be the only one ever using
/// it for this name, since `CreateNamedPipeW` fails it with `ERROR_ACCESS_DENIED` whenever any
/// instance under the name already exists, including ones this same process already holds.
fn create_instance(wide_path: &[u16], sa: &SECURITY_ATTRIBUTES, first: bool) -> io::Result<HANDLE> {
    let mut flags = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first {
        flags |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: wide_path is NUL-terminated and kept alive for the call; sa is kept alive by the
    // caller for at least the duration of this call, and CreateNamedPipeW only reads it during
    // the call itself (the Win32 docs for every *Attributes-taking create function agree: the
    // security descriptor's data is copied into the object, not referenced afterward); the
    // returned handle is checked by the caller.
    let handle = unsafe {
        CreateNamedPipeW(
            wide_path.as_ptr(),
            flags,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            IO_BUFFER as u32,
            IO_BUFFER as u32,
            0,
            sa as *const SECURITY_ATTRIBUTES,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        // SAFETY: GetLastError reads the error set by the CreateNamedPipeW call immediately
        // above.
        let err = unsafe { GetLastError() };
        if first && err == ERROR_ACCESS_DENIED {
            return Err(io::Error::other(format!(
                "CreateNamedPipeW failed with error {err}: a pipe instance with this name \
                 already exists (another instance of the daemon, or a stale/squatted name)"
            )));
        }
        return Err(io::Error::other(format!(
            "CreateNamedPipeW failed with error {err}"
        )));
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
/// and this loop's first `ConnectNamedPipe`. `security` is held for the whole loop (not just
/// the first instance): every instance this loop creates afterward reuses the same descriptor,
/// and dropping it here, when the loop (and so the server) exits, is what finally frees it.
fn accept_loop(
    wide_path: &[u16],
    sink: &Arc<dyn ControlSink>,
    stop: &AtomicBool,
    first_end: PipeEnd,
    security: PipeSecurityDescriptor,
) {
    let sa = security.attributes();
    let mut pending_end = Some(first_end);
    while !stop.load(Ordering::Relaxed) {
        let end = match pending_end.take() {
            Some(end) => end,
            None => {
                let handle = match create_instance(wide_path, &sa, false) {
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
                pending_end = match create_instance(wide_path, &sa, false) {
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
        // Built once and reused for every instance (see PipeSecurityDescriptor::attributes);
        // restricts the pipe's DACL to the current user only instead of CreateNamedPipeW's
        // default descriptor, which Windows grants to every interactively logged on user in
        // the session, not just this one (D-019, D-023).
        let security = PipeSecurityDescriptor::for_current_user().map_err(ControlError::Io)?;
        let sa = security.attributes();
        // The first instance is created and kept here (not closed and recreated) so the pipe
        // name exists continuously from the moment `start` returns through the accept thread's
        // first `ConnectNamedPipe`; a client connecting in that gap would otherwise see
        // CreateFileW fail with ERROR_FILE_NOT_FOUND. FILE_FLAG_FIRST_PIPE_INSTANCE (via
        // `first: true`) also surfaces a squatted or already-running name as a clear error
        // here, instead of this server silently joining an instance it does not control the
        // security descriptor of.
        let first_handle = create_instance(&wide_path, &sa, true).map_err(ControlError::Io)?;
        let first_end = PipeEnd::from_handle(first_handle).map_err(ControlError::Io)?;
        info!(path = %path, "control pipe listening");

        let stop = Arc::new(AtomicBool::new(false));
        let sink: Arc<dyn ControlSink> = Arc::new(sink);
        let thread = {
            let stop = Arc::clone(&stop);
            let wide_path = wide_path.clone();
            std::thread::Builder::new()
                .name("control-pipe-accept".into())
                .spawn(move || accept_loop(&wide_path, &sink, &stop, first_end, security))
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

    #[test]
    fn current_user_security_descriptor_builds_and_still_round_trips() {
        // Exercises the real OpenProcessToken + GetTokenInformation(TokenUser) +
        // ConvertSidToStringSidW + ConvertStringSecurityDescriptorToSecurityDescriptorW chain
        // end to end; a failure anywhere in it would otherwise only show up indirectly, as
        // every PipeControlServer::start() failing.
        PipeSecurityDescriptor::for_current_user().unwrap();

        let name = unique_name("restricted-roundtrip");
        let (tx, daemon) = answering_daemon();
        let server = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        match PipeControlClient::new(&name)
            .send(&ControlRequest::Status {})
            .unwrap()
        {
            ControlResponse::Status { fields } => assert_eq!(fields["request"], "Status"),
            other => panic!("{other:?}"),
        }
        drop(server);
        assert_eq!(daemon.join().unwrap(), 1);
    }

    #[test]
    fn a_second_server_cannot_squat_an_already_running_pipe_name() {
        let name = unique_name("squat");
        let (tx, _daemon) = answering_daemon();
        // Holding the first instance (FILE_FLAG_FIRST_PIPE_INSTANCE already used by this one)
        // means a second start() for the same name must fail: its own first-instance create
        // call sees an instance already exists and gets ERROR_ACCESS_DENIED, rather than
        // silently joining a pipe this process does not own the security descriptor of.
        let _first = PipeControlServer::start(&name, forwarding(tx)).unwrap();
        let (tx2, rx2) = mpsc::channel::<ControlCall>();
        drop(rx2);
        assert!(PipeControlServer::start(&name, forwarding(tx2)).is_err());
    }
}
