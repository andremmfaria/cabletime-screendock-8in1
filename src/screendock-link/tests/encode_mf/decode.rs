//! Media Foundation H.264 decoder test helper, used only by the PSNR check in
//! `media_foundation.rs`. Decodes Annex-B dock messages back to tightly packed NV12 frames
//! with `CLSID_MSH264DecoderMFT`, the software H.264 decoder every Windows install ships.
//! Test-only: every unexpected Media Foundation failure panics with the call that failed and
//! its `HRESULT`/message, since a test has no caller to hand a `Result` to.

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MSH264DecoderMFT, IMFMediaType, IMFTransform, MFCreateMediaType, MFCreateMemoryBuffer,
    MFCreateSample, MFMediaType_Video, MFVideoFormat_H264, MFVideoFormat_NV12,
    MFVideoInterlace_Progressive, MFT_MESSAGE_COMMAND_DRAIN, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES,
    MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, MF_MT_FRAME_SIZE,
    MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};

/// `CoCreateInstance` (unlike Media Foundation's own `IMFActivate::ActivateObject`, which the
/// encoder side uses) needs COM initialized on the calling thread. Cargo runs each test on its
/// own thread, and this is safe to call more than once per thread: `RPC_E_CHANGED_MODE` means
/// something else already initialized COM with a different concurrency model on this thread,
/// which this decoder does not care about either way.
fn ensure_com() {
    // SAFETY: `pvreserved` is reserved and must be null; this call only touches this thread's
    // own COM state.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if let Err(e) = hr.ok() {
        assert_eq!(e.code(), RPC_E_CHANGED_MODE, "CoInitializeEx failed: {e}");
    }
}

fn packed(hi: u32, lo: u32) -> u64 {
    (u64::from(hi) << 32) | u64::from(lo)
}

fn input_media_type(width: u32, height: u32) -> IMFMediaType {
    // SAFETY: documented IMFMediaType setters on a type this function owns exclusively until
    // it returns it.
    unsafe {
        let media_type = MFCreateMediaType().expect("MFCreateMediaType (decoder input)");
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .expect("SetGUID major type (decoder input)");
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
            .expect("SetGUID subtype (decoder input)");
        media_type
            .SetUINT64(&MF_MT_FRAME_SIZE, packed(width, height))
            .expect("SetUINT64 frame size (decoder input)");
        media_type
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .expect("SetUINT32 interlace mode (decoder input)");
        media_type
    }
}

/// Picks the decoder's own NV12 output type from `GetOutputAvailableType` rather than
/// building one by hand, so its stride and plane layout stay whatever the decoder itself
/// produces.
fn select_nv12_output_type(transform: &IMFTransform) -> IMFMediaType {
    for index in 0u32.. {
        // SAFETY: documented IMFTransform method; the documented end of enumeration
        // (`MF_E_NO_MORE_TYPES`) is handled by the panic below if NV12 is never offered, which
        // is the only outcome this test helper treats as a real failure.
        let candidate = match unsafe { transform.GetOutputAvailableType(0, index) } {
            Ok(candidate) => candidate,
            Err(e) => {
                panic!("no NV12 output type offered by the decoder after {index} candidates: {e}")
            }
        };
        // SAFETY: documented IMFAttributes getter.
        let subtype = unsafe { candidate.GetGUID(&MF_MT_SUBTYPE) }
            .expect("GetGUID subtype on a candidate decoder output type");
        if subtype == MFVideoFormat_NV12 {
            return candidate;
        }
    }
    unreachable!("0u32.. never ends")
}

/// Decodes Annex-B H.264 back to NV12, one frame at a time, through
/// [`feed`](Mf264Decoder::feed) and [`drain`](Mf264Decoder::drain).
pub struct Mf264Decoder {
    transform: IMFTransform,
    output_provides_samples: bool,
    output_buffer_size: u32,
    pts: i64,
}

impl Mf264Decoder {
    /// Opens the software H.264 decoder MFT for Annex-B input of the given picture size,
    /// decoding to NV12.
    pub fn new(width: u32, height: u32) -> Self {
        ensure_com();
        // SAFETY: documented in-process COM activation of a fixed, well-known CLSID.
        let transform: IMFTransform =
            unsafe { CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER) }
                .expect("CoCreateInstance CLSID_MSH264DecoderMFT");

        let in_type = input_media_type(width, height);
        // SAFETY: documented IMFTransform method on a transform this function owns.
        unsafe { transform.SetInputType(0, &in_type, 0) }
            .expect("IMFTransform::SetInputType (decoder)");

        let out_type = select_nv12_output_type(&transform);
        // SAFETY: see above.
        unsafe { transform.SetOutputType(0, &out_type, 0) }
            .expect("IMFTransform::SetOutputType (decoder)");

        // SAFETY: documented IMFTransform lifecycle messages; both take no payload.
        unsafe {
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .expect("ProcessMessage BEGIN_STREAMING (decoder)");
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .expect("ProcessMessage START_OF_STREAM (decoder)");
        }

        // SAFETY: documented IMFTransform method; `info` is a plain-data out parameter.
        let output_info =
            unsafe { transform.GetOutputStreamInfo(0) }.expect("GetOutputStreamInfo (decoder)");
        let output_provides_samples =
            (output_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;

        Self {
            transform,
            output_provides_samples,
            output_buffer_size: output_info.cbSize.max(width * height * 3 / 2),
            pts: 0,
        }
    }

    /// Feeds one Annex-B input message (a single NAL or an SPS/PPS/IDR bundle, exactly as the
    /// dock's own messages carry it) and returns every NV12 frame the decoder produced for it.
    /// Usually zero or one: the decoder may hold a frame back and return it from a later call
    /// to `feed`, or from [`drain`](Mf264Decoder::drain) once there is no more input.
    pub fn feed(&mut self, annexb: &[u8]) -> Vec<Vec<u8>> {
        // SAFETY: plain sample/buffer creation and a memcpy into the buffer's own storage.
        let sample = unsafe {
            let buffer = MFCreateMemoryBuffer(annexb.len() as u32)
                .expect("MFCreateMemoryBuffer (decoder input)");
            let mut ptr: *mut u8 = std::ptr::null_mut();
            buffer
                .Lock(&mut ptr, None, None)
                .expect("Lock (decoder input)");
            std::ptr::copy_nonoverlapping(annexb.as_ptr(), ptr, annexb.len());
            buffer.Unlock().expect("Unlock (decoder input)");
            buffer
                .SetCurrentLength(annexb.len() as u32)
                .expect("SetCurrentLength (decoder input)");
            let sample = MFCreateSample().expect("MFCreateSample (decoder input)");
            sample
                .AddBuffer(&buffer)
                .expect("AddBuffer (decoder input)");
            sample
                .SetSampleTime(self.pts)
                .expect("SetSampleTime (decoder input)");
            sample
        };
        self.pts += 1;

        // SAFETY: documented IMFTransform method; `sample` holds the whole Annex-B message.
        unsafe { self.transform.ProcessInput(0, &sample, 0) }
            .expect("IMFTransform::ProcessInput (decoder)");
        self.drain_ready()
    }

    /// Flushes whatever the decoder still holds after the last input message.
    pub fn drain(&mut self) -> Vec<Vec<u8>> {
        // SAFETY: documented IMFTransform lifecycle message.
        unsafe {
            self.transform
                .ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)
                .expect("ProcessMessage DRAIN (decoder)");
        }
        self.drain_ready()
    }

    /// Calls `ProcessOutput` until the decoder reports it needs more input, collecting every
    /// NV12 frame produced; a `MF_E_TRANSFORM_STREAM_CHANGE` re-selects the (possibly new)
    /// NV12 output type and retries rather than being treated as a failure, the documented way
    /// to handle it.
    fn drain_ready(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        loop {
            // A caller-allocated output buffer is only needed when the decoder does not
            // provide its own samples (`MFT_OUTPUT_STREAM_PROVIDES_SAMPLES` unset).
            let own_sample = if self.output_provides_samples {
                None
            } else {
                // SAFETY: plain sample/buffer creation, sized by the decoder's own report.
                Some(unsafe {
                    let buffer = MFCreateMemoryBuffer(self.output_buffer_size)
                        .expect("MFCreateMemoryBuffer (decoder output)");
                    let sample = MFCreateSample().expect("MFCreateSample (decoder output)");
                    sample
                        .AddBuffer(&buffer)
                        .expect("AddBuffer (decoder output)");
                    sample
                })
            };
            let mut output_buffer = MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: ManuallyDrop::new(own_sample),
                dwStatus: 0,
                pEvents: ManuallyDrop::new(None),
            };
            // SAFETY: a single, correctly initialized output buffer element, exactly as
            // `ProcessOutput` documents.
            let result = unsafe {
                self.transform
                    .ProcessOutput(0, std::slice::from_mut(&mut output_buffer), &mut 0)
            };
            match result {
                Ok(()) => {
                    if let Some(sample) = ManuallyDrop::into_inner(output_buffer.pSample) {
                        // SAFETY: documented IMFSample/IMFMediaBuffer accessors.
                        let data = unsafe {
                            let buffer = sample
                                .ConvertToContiguousBuffer()
                                .expect("ConvertToContiguousBuffer (decoder output)");
                            let mut ptr: *mut u8 = std::ptr::null_mut();
                            let mut len: u32 = 0;
                            buffer
                                .Lock(&mut ptr, None, Some(&mut len))
                                .expect("Lock (decoder output)");
                            let data = std::slice::from_raw_parts(ptr, len as usize).to_vec();
                            buffer.Unlock().expect("Unlock (decoder output)");
                            data
                        };
                        frames.push(data);
                    }
                    if let Some(events) = ManuallyDrop::into_inner(output_buffer.pEvents) {
                        drop(events);
                    }
                }
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    let out_type = select_nv12_output_type(&self.transform);
                    // SAFETY: documented IMFTransform method.
                    unsafe { self.transform.SetOutputType(0, &out_type, 0) }
                        .expect("IMFTransform::SetOutputType after a stream change (decoder)");
                    // SAFETY: documented IMFTransform method.
                    let info = unsafe { self.transform.GetOutputStreamInfo(0) }
                        .expect("GetOutputStreamInfo after a stream change (decoder)");
                    self.output_buffer_size = info.cbSize.max(self.output_buffer_size);
                    self.output_provides_samples =
                        (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;
                    // Retry immediately: output may already be ready under the new type.
                }
                Err(e) => panic!("IMFTransform::ProcessOutput failed (decoder): {e}"),
            }
        }
        frames
    }
}
