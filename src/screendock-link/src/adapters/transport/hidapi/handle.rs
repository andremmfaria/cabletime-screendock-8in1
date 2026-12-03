//! The hidapi-style transport adapter: [`HidapiHandle`], a [`DockTransport`] implementation
//! backed by a [`HidDevice`] rather than a `/dev/hidrawN` node (compare
//! `adapters::transport::hidraw::HidrawHandle`).
//!
//! Design notes:
//! - Framing is never duplicated here: every chunk this module writes or reads is produced by,
//!   or handed to, `protocol::framing::frame_message`/`parse_chunks`, exactly as `hidraw` uses
//!   them.
//! - Report ID handling: the Report ID is the first byte of an already-framed chunk
//!   (`protocol::framing`'s header layout). R-015 found the real Windows driver writes it as
//!   part of the HID report's data, not through a separate "set report id" call, so this
//!   module does the same: [`HidDevice::write`] gets the whole chunk, Report ID byte included,
//!   and this module never strips or re-adds it.
//! - Error mapping: a [`HidDeviceError`] from the device seam is mapped onto the existing
//!   `TransportError` variants (`Open`, `Write`, `ShortWrite`, `Read`, `Poll`, `UnexpectedEof`)
//!   rather than new ones, so a caller matching on `TransportError` behaves the same whether
//!   the transport is `hidraw` or this one. A write that returns fewer bytes than were given to
//!   it is a short write (`TransportError::ShortWrite`) whether the device seam reports it as
//!   an `Ok(fewer bytes)` or the backend would otherwise have to invent a distinct error for it;
//!   this module only needs the one check.

use std::io;
use std::time::{Duration, Instant};

use super::types::{HidDevice, HidDeviceError, HidDeviceOpener, HidapiHandle};
use crate::ports::transport::{DockTransport, TransportError, WriteTimings};
use crate::protocol::framing::{
    parse_chunks, FrameHeader, FramingError, ParsedMessage, ReportId,
    CONTINUATION_CHUNK_PAYLOAD_MAX, FIRST_CHUNK_PAYLOAD_MAX, HEADER_SIZE, REPORT_SIZE,
};

/// How long [`HidapiHandle::read_report`]/[`read_message`](HidapiHandle::read_message) wait for
/// a continuation report before giving up: a message that stops partway through should fail,
/// not block the caller forever.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

fn to_io_error(err: HidDeviceError) -> io::Error {
    match err {
        HidDeviceError::Gone => io::Error::new(io::ErrorKind::BrokenPipe, "the HID device is gone"),
        HidDeviceError::Timeout => io::Error::new(io::ErrorKind::TimedOut, "read timed out"),
        HidDeviceError::Busy => io::Error::new(
            io::ErrorKind::WouldBlock,
            "the HID device is in use by another process",
        ),
        HidDeviceError::Other(message) => io::Error::other(message),
    }
}

fn timeout_ms(timeout: Duration) -> i32 {
    i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX)
}

impl<O: HidDeviceOpener> HidapiHandle<O> {
    /// Opens a device through `opener` for the given channel. A device another process already
    /// holds exclusively (the Windows path's `LockFileEx`, see `device_windows`) surfaces as
    /// [`TransportError::Busy`], the same variant `HidrawHandle::open`'s `flock` failure uses,
    /// so a caller matching on it behaves the same regardless of which transport is in use.
    pub fn open(opener: O, channel: ReportId) -> Result<Self, TransportError> {
        let device = opener.open().map_err(|source| match source {
            HidDeviceError::Busy => TransportError::Busy {
                path: std::path::PathBuf::from(format!("<hidapi:{channel:?}>")),
            },
            other => TransportError::Open {
                path: std::path::PathBuf::from(format!("<hidapi:{channel:?}>")),
                source: to_io_error(other),
            },
        })?;
        Ok(Self {
            opener,
            device: std::cell::RefCell::new(device),
            channel,
            pending: std::cell::RefCell::new(None),
        })
    }

    /// The channel this handle was opened for.
    pub fn channel(&self) -> ReportId {
        self.channel
    }

    /// Writes each chunk with one device write, in order, validating every chunk's size and
    /// Report ID before the first byte of the message is written - the same whole-message-or-
    /// nothing rule `HidrawHandle::write_chunks` applies.
    pub fn write_chunks(&mut self, chunks: &[Vec<u8>]) -> Result<WriteTimings, TransportError> {
        for (index, chunk) in chunks.iter().enumerate() {
            if chunk.len() != REPORT_SIZE {
                return Err(TransportError::BadChunkSize {
                    index,
                    len: chunk.len(),
                });
            }
            if chunk[0] != self.channel.as_u8() {
                return Err(TransportError::WrongChannel {
                    index,
                    channel: self.channel,
                    got: chunk[0],
                });
            }
        }

        let mut per_chunk = Vec::with_capacity(chunks.len());
        let message_start = Instant::now();
        let mut device = self.device.borrow_mut();
        for (index, chunk) in chunks.iter().enumerate() {
            let start = Instant::now();
            let written = device
                .write(chunk)
                .map_err(|source| TransportError::Write {
                    index,
                    source: to_io_error(source),
                })?;
            per_chunk.push(start.elapsed());
            if written != chunk.len() {
                return Err(TransportError::ShortWrite {
                    index,
                    written,
                    expected: chunk.len(),
                });
            }
        }
        Ok(WriteTimings {
            per_chunk,
            total: message_start.elapsed(),
        })
    }

    /// Reads one report, taking it from `pending` first when `wait_readable` already read one
    /// ahead (see this type's doc comment for why).
    fn read_chunk(&mut self, index: usize) -> Result<Vec<u8>, TransportError> {
        if let Some(buf) = self.pending.borrow_mut().take() {
            return Ok(buf);
        }
        let mut buf = vec![0u8; REPORT_SIZE];
        let n = self
            .device
            .borrow_mut()
            .read_timeout(&mut buf, timeout_ms(READ_TIMEOUT))
            .map_err(|source| TransportError::Read(to_io_error(source)))?;
        if n == 0 {
            return Err(TransportError::UnexpectedEof { index });
        }
        buf.truncate(n);
        Ok(buf)
    }

    /// Reads one raw report without interpreting it.
    pub fn read_report(&mut self) -> Result<Vec<u8>, TransportError> {
        self.read_chunk(0)
    }

    /// Reads and parses one complete message: the same assembly
    /// `HidrawHandle::read_message` does - the first report's header says how many
    /// continuation reports follow, so exactly that many more are read before the whole set is
    /// handed to `parse_chunks`.
    pub fn read_message(&mut self) -> Result<ParsedMessage, TransportError> {
        let mut first = self.read_chunk(0)?;
        if first.len() < HEADER_SIZE {
            return Err(FramingError::HeaderTooShort { len: first.len() }.into());
        }
        let header = FrameHeader::from_bytes(&first)?;
        let total_len = header.payload_len as usize;
        let first_payload = total_len.min(FIRST_CHUNK_PAYLOAD_MAX);
        if first.len() < HEADER_SIZE + first_payload {
            first.resize(HEADER_SIZE + first_payload, 0);
        }

        let mut chunks = vec![first];
        let mut remaining = total_len - first_payload;
        while remaining > 0 {
            let index = chunks.len();
            let mut chunk = self.read_chunk(index)?;
            let take = remaining.min(CONTINUATION_CHUNK_PAYLOAD_MAX);
            if chunk.len() < HEADER_SIZE + take {
                chunk.resize(HEADER_SIZE + take, 0);
            }
            remaining -= take;
            chunks.push(chunk);
        }
        Ok(parse_chunks(&chunks)?)
    }

    /// Reads one report ahead with `timeout` and holds it in `pending` for the next
    /// `read_report`/`read_message` call to return without reading again - see this type's doc
    /// comment for why a hidapi-style device cannot answer "would a read block" without reading.
    pub fn wait_readable(&self, timeout: Duration) -> Result<bool, TransportError> {
        if self.pending.borrow().is_some() {
            return Ok(true);
        }
        let mut buf = vec![0u8; REPORT_SIZE];
        let n = self
            .device
            .borrow_mut()
            .read_timeout(&mut buf, timeout_ms(timeout))
            .map_err(|source| TransportError::Poll(to_io_error(source)))?;
        if n == 0 {
            return Ok(false);
        }
        buf.truncate(n);
        *self.pending.borrow_mut() = Some(buf);
        Ok(true)
    }

    /// Opens a second device bound to the same path, through the same opener, so a reader
    /// thread and a writer can each own one - see [`HidDeviceOpener`].
    pub fn try_clone(&self) -> Result<Self, TransportError> {
        Self::open(self.opener.clone(), self.channel)
    }
}

impl<O: HidDeviceOpener> DockTransport for HidapiHandle<O> {
    fn channel(&self) -> ReportId {
        HidapiHandle::channel(self)
    }

    fn write_chunks(&mut self, chunks: &[Vec<u8>]) -> Result<WriteTimings, TransportError> {
        HidapiHandle::write_chunks(self, chunks)
    }

    fn read_report(&mut self) -> Result<Vec<u8>, TransportError> {
        HidapiHandle::read_report(self)
    }

    fn read_message(&mut self) -> Result<ParsedMessage, TransportError> {
        HidapiHandle::read_message(self)
    }

    fn wait_readable(&self, timeout: Duration) -> Result<bool, TransportError> {
        HidapiHandle::wait_readable(self, timeout)
    }

    fn try_clone(&self) -> Result<Box<dyn DockTransport>, TransportError> {
        Ok(Box::new(HidapiHandle::try_clone(self)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::framing::{frame_message, MessageBuilder, PictureSize};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockState {
        writes: Vec<Vec<u8>>,
        write_error: Option<HidDeviceError>,
        write_short_by: usize,
        reads: VecDeque<Vec<u8>>,
        read_error: Option<HidDeviceError>,
    }

    /// A mock HID device whose write/read behaviour is set per test: every accepted write is
    /// recorded, reads come from a queue, and either call can be told to fail or short-write
    /// once.
    #[derive(Clone, Default)]
    struct MockDevice {
        state: Arc<Mutex<MockState>>,
    }

    impl MockDevice {
        fn fail_next_write(&self, err: HidDeviceError) {
            self.state.lock().unwrap().write_error = Some(err);
        }

        fn short_next_write_by(&self, by: usize) {
            self.state.lock().unwrap().write_short_by = by;
        }

        fn fail_next_read(&self, err: HidDeviceError) {
            self.state.lock().unwrap().read_error = Some(err);
        }

        fn push_read(&self, report: Vec<u8>) {
            self.state.lock().unwrap().reads.push_back(report);
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.state.lock().unwrap().writes.clone()
        }
    }

    impl HidDevice for MockDevice {
        fn write(&mut self, report: &[u8]) -> Result<usize, HidDeviceError> {
            let mut state = self.state.lock().unwrap();
            if let Some(err) = state.write_error.take() {
                return Err(err);
            }
            state.writes.push(report.to_vec());
            let short = std::mem::take(&mut state.write_short_by);
            Ok(report.len() - short)
        }

        fn read_timeout(
            &mut self,
            buf: &mut [u8],
            _timeout_ms: i32,
        ) -> Result<usize, HidDeviceError> {
            let mut state = self.state.lock().unwrap();
            if let Some(err) = state.read_error.take() {
                return Err(err);
            }
            match state.reads.pop_front() {
                Some(report) => {
                    let n = report.len().min(buf.len());
                    buf[..n].copy_from_slice(&report[..n]);
                    Ok(n)
                }
                None => Ok(0),
            }
        }
    }

    #[derive(Clone, Default)]
    struct MockOpener {
        device: MockDevice,
        open_error: Option<HidDeviceError>,
    }

    impl HidDeviceOpener for MockOpener {
        type Device = MockDevice;

        fn open(&self) -> Result<MockDevice, HidDeviceError> {
            match &self.open_error {
                Some(err) => Err(err.clone()),
                None => Ok(self.device.clone()),
            }
        }
    }

    fn payload(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    fn open_handle(channel: ReportId) -> (HidapiHandle<MockOpener>, MockDevice) {
        let opener = MockOpener::default();
        let device = opener.device.clone();
        let handle = HidapiHandle::open(opener, channel).unwrap();
        (handle, device)
    }

    #[test]
    fn writes_the_exact_framed_bytes_the_protocol_layer_produced() {
        let (mut handle, device) = open_handle(ReportId::Video);
        let data = payload(9_000);
        let chunks = MessageBuilder::video(PictureSize::new(1280, 720))
            .payload(&data)
            .build();
        handle.write_chunks(&chunks).unwrap();
        assert_eq!(
            device.writes(),
            chunks,
            "no byte of the framed chunks was altered"
        );
    }

    #[test]
    fn report_id_one_is_written_for_the_control_channel_and_two_for_video() {
        let (mut control, control_device) = open_handle(ReportId::Control);
        let control_chunks = MessageBuilder::control().payload(b"{}").build();
        control.write_chunks(&control_chunks).unwrap();
        assert_eq!(control_device.writes()[0][0], 1);

        let (mut video, video_device) = open_handle(ReportId::Video);
        let video_chunks = MessageBuilder::video(PictureSize::new(16, 16))
            .payload(b"x")
            .build();
        video.write_chunks(&video_chunks).unwrap();
        assert_eq!(video_device.writes()[0][0], 2);
    }

    #[test]
    fn read_message_round_trips_a_multi_chunk_message_through_the_mock_device() {
        let (mut handle, device) = open_handle(ReportId::Video);
        let data = payload(9_000);
        let chunks = MessageBuilder::video(PictureSize::new(1280, 720))
            .payload(&data)
            .build();
        for chunk in &chunks {
            device.push_read(chunk.clone());
        }
        let parsed = handle.read_message().unwrap();
        assert_eq!(parsed.report_id, ReportId::Video);
        assert_eq!(parsed.size, PictureSize::new(1280, 720));
        assert_eq!(parsed.payload, data);
    }

    #[test]
    fn wait_readable_buffers_the_report_for_the_next_read() {
        let (mut handle, device) = open_handle(ReportId::Control);
        let chunks = frame_message(ReportId::Control, PictureSize::zero(), &payload(100));
        device.push_read(chunks[0].clone());

        assert!(handle.wait_readable(Duration::from_millis(10)).unwrap());
        // Calling it again must not read a second time: nothing else is queued.
        assert!(handle.wait_readable(Duration::from_millis(10)).unwrap());

        let report = handle.read_report().unwrap();
        assert_eq!(report, chunks[0]);
    }

    #[test]
    fn wait_readable_reports_false_on_a_timeout_with_no_data() {
        let (handle, _device) = open_handle(ReportId::Control);
        assert!(!handle.wait_readable(Duration::from_millis(1)).unwrap());
    }

    #[test]
    fn a_device_gone_write_maps_to_transport_error_write() {
        let (mut handle, device) = open_handle(ReportId::Control);
        device.fail_next_write(HidDeviceError::Gone);
        let chunks = MessageBuilder::control().payload(b"{}").build();
        let err = handle.write_chunks(&chunks).unwrap_err();
        match err {
            TransportError::Write { index: 0, source } => {
                assert_eq!(source.kind(), io::ErrorKind::BrokenPipe);
            }
            other => panic!("expected TransportError::Write, got {other:?}"),
        }
    }

    #[test]
    fn a_short_write_maps_to_transport_error_short_write() {
        let (mut handle, device) = open_handle(ReportId::Control);
        device.short_next_write_by(1);
        let chunks = MessageBuilder::control().payload(b"{}").build();
        let err = handle.write_chunks(&chunks).unwrap_err();
        assert!(matches!(
            err,
            TransportError::ShortWrite {
                index: 0,
                written,
                expected
            } if written + 1 == expected
        ));
    }

    #[test]
    fn a_read_timeout_maps_to_transport_error_read() {
        let (mut handle, device) = open_handle(ReportId::Control);
        device.fail_next_read(HidDeviceError::Timeout);
        let err = handle.read_report().unwrap_err();
        match err {
            TransportError::Read(source) => assert_eq!(source.kind(), io::ErrorKind::TimedOut),
            other => panic!("expected TransportError::Read, got {other:?}"),
        }
    }

    #[test]
    fn a_device_gone_poll_maps_to_transport_error_poll() {
        let (handle, device) = open_handle(ReportId::Control);
        device.fail_next_read(HidDeviceError::Gone);
        let err = handle.wait_readable(Duration::from_millis(10)).unwrap_err();
        match err {
            TransportError::Poll(source) => assert_eq!(source.kind(), io::ErrorKind::BrokenPipe),
            other => panic!("expected TransportError::Poll, got {other:?}"),
        }
    }

    #[test]
    fn rejects_wrong_channel_before_writing_anything() {
        let (mut handle, device) = open_handle(ReportId::Control);
        let mut chunks = MessageBuilder::control().payload(&payload(5_000)).build();
        chunks[1][0] = ReportId::Video.as_u8();
        let err = handle.write_chunks(&chunks).unwrap_err();
        assert!(matches!(err, TransportError::WrongChannel { index: 1, .. }));
        assert!(device.writes().is_empty());
    }

    #[test]
    fn rejects_wrong_sized_chunk() {
        let (mut handle, _device) = open_handle(ReportId::Control);
        let err = handle.write_chunks(&[vec![1u8; 10]]).unwrap_err();
        assert!(matches!(
            err,
            TransportError::BadChunkSize { index: 0, len: 10 }
        ));
    }

    #[test]
    fn a_busy_open_maps_to_transport_error_busy() {
        let opener = MockOpener {
            open_error: Some(HidDeviceError::Busy),
            ..MockOpener::default()
        };
        let err = match HidapiHandle::open(opener, ReportId::Control) {
            Ok(_) => panic!("expected the busy device to be refused"),
            Err(e) => e,
        };
        assert!(matches!(err, TransportError::Busy { .. }), "{err}");
    }

    #[test]
    fn try_clone_opens_a_second_handle_that_shares_the_mock_device() {
        let (handle, device) = open_handle(ReportId::Video);
        let mut clone: HidapiHandle<MockOpener> = handle.try_clone().unwrap();
        let chunks = MessageBuilder::video(PictureSize::new(16, 16))
            .payload(b"x")
            .build();
        clone.write_chunks(&chunks).unwrap();
        assert_eq!(device.writes(), chunks);
    }
}
