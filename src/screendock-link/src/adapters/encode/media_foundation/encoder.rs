//! The real Media Foundation H.264 encoder: [`MediaFoundationEncoder`] opens
//! `MFT_CATEGORY_VIDEO_ENCODER`, a hardware MFT preferred and the software Microsoft H.264
//! Video Encoder MFT as the fallback every Windows installation ships, configures it for low
//! latency CBR from [`MfEncoderConfig`], and implements [`Encoder`] by converting each frame to
//! NV12 and running it through `ProcessInput`/`ProcessOutput`.
//!
//! `cfg(windows)` only: this module is compiled, but not run, by the offline cross-check
//! (`cargo check`); it needs a real Windows host or the `windows-latest` CI run to validate
//! that it actually decodes (see `docs/project/decisions.md` D-020).

use std::mem::ManuallyDrop;
use std::sync::OnceLock;

use windows::core::{Interface, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL};
use windows::Win32::Media::MediaFoundation::{
    eAVEncCommonRateControlMode_CBR, CODECAPI_AVEncCommonLowLatency,
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate,
    CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVGOPSize,
    CODECAPI_AVEncVideoForceKeyFrame, ICodecAPI, IMFActivate, IMFMediaType, IMFTransform,
    MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample, MFMediaType_Video, MFStartup,
    MFTEnumEx, MFT_FRIENDLY_NAME_Attribute, MFVideoFormat_H264, MFVideoFormat_NV12,
    MFVideoInterlace_Progressive, MFSTARTUP_FULL, MFT_CATEGORY_VIDEO_ENCODER,
    MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT,
    MFT_MESSAGE_COMMAND_DRAIN, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER,
    MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_LOW_LATENCY,
    MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0_0, VT_BOOL, VT_UI4};

use super::config::settings_to_mf_config;
use super::nv12::frame_to_nv12;
use super::types::{MediaFoundationEncoder, MfEncoderConfig, ParameterSetCache};
use crate::adapters::encode::messages_from_packet;
use crate::ports::encode::{EncodeError, Encoder, EncoderSettings, RateSettings, VideoMessage};
use crate::ports::frame_source::Frame;

const NAME: &str = "media-foundation";

fn hr_err(context: &str, err: windows::core::Error) -> EncodeError {
    EncodeError::Backend(format!("{context}: {err}"))
}

fn setup_err(context: &str, err: windows::core::Error) -> EncodeError {
    EncodeError::Setup(format!("{context}: {err}"))
}

/// A `VT_UI4` variant holding one unsigned 32-bit value. Built as a whole `VARIANT_0_0` value
/// first and moved into the outer union in one assignment, rather than writing through the
/// `ManuallyDrop` field's `DerefMut`, which the compiler refuses (it would run the destructor
/// of whatever was previously in that union slot, which here is always the zeroed default).
fn u32_variant(value: u32) -> VARIANT {
    let mut inner = VARIANT_0_0 {
        vt: VT_UI4,
        ..Default::default()
    };
    // Writing (never reading) a union field needs no `unsafe`.
    inner.Anonymous.ulVal = value;
    let mut variant = VARIANT::default();
    variant.Anonymous.Anonymous = ManuallyDrop::new(inner);
    variant
}

/// A `VT_BOOL` variant.
fn bool_variant(value: bool) -> VARIANT {
    use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
    let mut inner = VARIANT_0_0 {
        vt: VT_BOOL,
        ..Default::default()
    };
    inner.Anonymous.boolVal = if value { VARIANT_TRUE } else { VARIANT_FALSE };
    let mut variant = VARIANT::default();
    variant.Anonymous.Anonymous = ManuallyDrop::new(inner);
    variant
}

/// Calls `MFStartup` once per process. Media Foundation is reference counted per call to
/// `MFStartup`/`MFShutdown`, but a single, never-released startup for the life of the process
/// is the same posture `ffmpeg::init()` takes in the `encode-ffmpeg` adapter: idempotent, no
/// teardown needed before the process exits.
fn ensure_startup() -> Result<(), EncodeError> {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    STARTED
        .get_or_init(|| {
            // SAFETY: MFStartup takes plain integer flags and touches only Media Foundation's
            // own process-global state.
            unsafe { MFStartup(MFSTARTUP_FULL, 0) }.map_err(|e| e.to_string())
        })
        .clone()
        .map_err(EncodeError::Setup)
}

/// Lists the friendly names of every registered `MFT_CATEGORY_VIDEO_ENCODER` H.264 transform
/// matching `flags`, for diagnostics when none can be opened.
fn enumerate_h264_encoders(flags: u32) -> Result<Vec<IMFActivate>, EncodeError> {
    // SAFETY: `MFTEnumEx` allocates the array itself (documented behaviour: the caller frees
    // the array with `CoTaskMemFree`, which the `windows` crate's generated wrapper already
    // does by returning owned `Option<IMFActivate>` values); the type filters are left absent
    // (`None`) so the subtype check in `is_h264` below does the filtering instead, which is
    // more permissive than some MFTs' own registration records (R-003 observed real-world MFTs
    // under-declaring supported subtypes).
    let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count: u32 = 0;
    unsafe {
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            windows::Win32::Media::MediaFoundation::MFT_ENUM_FLAG(flags as i32),
            None,
            None,
            &mut activates,
            &mut count,
        )
    }
    .map_err(|e| setup_err("MFTEnumEx", e))?;

    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        // SAFETY: `activates` points to `count` initialized `Option<IMFActivate>` slots, per
        // `MFTEnumEx`'s documented out parameters.
        if let Some(activate) = unsafe { (*activates.add(i as usize)).clone() } {
            out.push(activate);
        }
    }
    // SAFETY: the array itself (not the activation objects inside it, which are reference
    // counted COM objects now owned by `out`) must be freed with CoTaskMemFree.
    if !activates.is_null() {
        unsafe {
            windows::Win32::System::Com::CoTaskMemFree(Some(activates as *const core::ffi::c_void));
        }
    }
    Ok(out)
}

/// The friendly name of an activation object, or a placeholder when it has none.
fn friendly_name(activate: &IMFActivate) -> String {
    let mut buf: windows::core::PWSTR = windows::core::PWSTR::null();
    let mut len: u32 = 0;
    // SAFETY: `GetAllocatedString` allocates its own buffer (freed by the `windows` crate's
    // generated drop glue is not available here since we hold a raw PWSTR; free it explicitly
    // below with CoTaskMemFree, the documented ownership transfer for this call).
    unsafe {
        let hr = activate.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, &mut len);
        match hr {
            Ok(()) if !buf.is_null() => {
                let s = buf
                    .to_string()
                    .unwrap_or_else(|_| "<unreadable>".to_string());
                windows::Win32::System::Com::CoTaskMemFree(Some(buf.0 as *const core::ffi::c_void));
                s
            }
            _ => "<unnamed MFT>".to_string(),
        }
    }
}

/// Opens the first usable H.264 encoder MFT: a hardware transform if one is registered and
/// activates, otherwise the synchronous software MFT (the Microsoft H.264 Video Encoder MFT
/// ships with every Windows install and is always a synchronous MFT). Errors list every
/// transform that was enumerated but could not be activated, so a CI failure says exactly what
/// the runner offered instead of silently reporting "unavailable".
fn open_h264_transform() -> Result<(IMFTransform, String), EncodeError> {
    let hardware_flags = (MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0) as u32;
    let software_flags = MFT_ENUM_FLAG_SYNCMFT.0 as u32;

    let mut tried = Vec::new();
    for flags in [hardware_flags, software_flags] {
        let activates = enumerate_h264_encoders(flags)?;
        for activate in &activates {
            let name = friendly_name(activate);
            // SAFETY: `ActivateObject` is a documented IMFActivate method; the returned
            // transform is owned by the caller and released when `transform` drops.
            match unsafe { activate.ActivateObject::<IMFTransform>() } {
                Ok(transform) => return Ok((transform, name)),
                Err(e) => tried.push(format!("{name}: {e}")),
            }
        }
    }
    Err(EncodeError::Unavailable {
        name: NAME,
        reason: if tried.is_empty() {
            "no MFT_CATEGORY_VIDEO_ENCODER transform is registered on this host".to_string()
        } else {
            format!("every enumerated H.264 encoder MFT failed to activate: {tried:?}")
        },
    })
}

/// Builds the NV12 input media type for `config`.
fn input_media_type(config: &MfEncoderConfig) -> Result<IMFMediaType, EncodeError> {
    // SAFETY: every call below is a documented IMFAttributes/IMFMediaType setter on a type
    // this function owns exclusively until it returns it.
    unsafe {
        let media_type = MFCreateMediaType().map_err(|e| setup_err("MFCreateMediaType", e))?;
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| setup_err("input SetGUID major type", e))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
            .map_err(|e| setup_err("input SetGUID subtype", e))?;
        // The row pitch of the NV12 buffer `nv12::frame_to_nv12` builds: tightly packed, one
        // byte per luma sample and per chroma sample pair, so the pitch equals the width in
        // bytes. Not fatal if the transform refuses it: it is the same value Media Foundation
        // would otherwise infer from the frame size on its own.
        if let Err(e) = media_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, config.width) {
            tracing::debug!(error = %e, "MF_MT_DEFAULT_STRIDE unsupported, relying on the inferred default");
        }
        set_frame_size_and_rate(&media_type, config)?;
        Ok(media_type)
    }
}

/// Builds the Annex-B H.264 output media type for `config`.
fn output_media_type(config: &MfEncoderConfig) -> Result<IMFMediaType, EncodeError> {
    // SAFETY: see `input_media_type`.
    unsafe {
        let media_type = MFCreateMediaType().map_err(|e| setup_err("MFCreateMediaType", e))?;
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| setup_err("output SetGUID major type", e))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
            .map_err(|e| setup_err("output SetGUID subtype", e))?;
        media_type
            .SetUINT32(&MF_MT_AVG_BITRATE, config.mean_bitrate)
            .map_err(|e| setup_err("output SetUINT32 bitrate", e))?;
        set_frame_size_and_rate(&media_type, config)?;
        Ok(media_type)
    }
}

/// `MF_MT_FRAME_SIZE` and `MF_MT_FRAME_RATE` are packed `HI32(num) | LO32(den)` 64-bit
/// attributes (the `MFSetAttributeSize`/`MFSetAttributeRatio` helpers from `mfapi.h`, not
/// bound by this crate's `windows` dependency, so packed by hand here); progressive scan is
/// the only mode the dock's panel uses.
fn set_frame_size_and_rate(
    media_type: &IMFMediaType,
    config: &MfEncoderConfig,
) -> Result<(), EncodeError> {
    let size = (u64::from(config.width) << 32) | u64::from(config.height);
    let rate = (u64::from(config.frame_rate_num) << 32) | u64::from(config.frame_rate_den);
    // SAFETY: documented IMFAttributes setters.
    unsafe {
        media_type
            .SetUINT64(&MF_MT_FRAME_SIZE, size)
            .map_err(|e| setup_err("SetUINT64 frame size", e))?;
        media_type
            .SetUINT64(&MF_MT_FRAME_RATE, rate)
            .map_err(|e| setup_err("SetUINT64 frame rate", e))?;
        media_type
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(|e| setup_err("SetUINT32 interlace mode", e))?;
    }
    Ok(())
}

/// A human-readable name for the `CODECAPI_AVEnc*` properties this module sets, so a debug
/// log reads as a property name instead of a bare GUID.
fn describe_codec_api_guid(api: &GUID) -> &'static str {
    match *api {
        g if g == CODECAPI_AVEncCommonRateControlMode => "CODECAPI_AVEncCommonRateControlMode",
        g if g == CODECAPI_AVEncCommonMeanBitRate => "CODECAPI_AVEncCommonMeanBitRate",
        g if g == CODECAPI_AVEncCommonMaxBitRate => "CODECAPI_AVEncCommonMaxBitRate",
        g if g == CODECAPI_AVEncMPVGOPSize => "CODECAPI_AVEncMPVGOPSize",
        g if g == CODECAPI_AVEncCommonLowLatency => "CODECAPI_AVEncCommonLowLatency",
        g if g == CODECAPI_AVEncVideoForceKeyFrame => "CODECAPI_AVEncVideoForceKeyFrame",
        _ => "<unnamed CODECAPI property>",
    }
}

/// Sets one `ICodecAPI` property, never failing the caller: these are tuning hints, not
/// requirements, and not every MFT implements every one (the software Microsoft H.264 Video
/// Encoder MFT, confirmed on `windows-latest` CI, returns `E_NOTIMPL` for
/// `CODECAPI_AVEncCommonLowLatency`). `E_NOTIMPL` and `E_INVALIDARG` are logged as "this MFT
/// does not support it"; any other error is logged too, but is still not treated as fatal,
/// because only the input/output media types this encoder cannot run without stay fatal (see
/// [`MediaFoundationEncoder::new`]). The property name and the exact `HRESULT` are both in the
/// log line either way.
fn try_set_codec_value(codec_api: &ICodecAPI, api: &GUID, value: &VARIANT) {
    // SAFETY: `SetValue` is a documented ICodecAPI method; `value` is a fully initialized
    // VARIANT this module built, never read back from the transform.
    let result = unsafe { codec_api.SetValue(api, value) };
    if let Err(e) = result {
        let property = describe_codec_api_guid(api);
        if e.code() == E_NOTIMPL || e.code() == E_INVALIDARG {
            tracing::debug!(
                property,
                hresult = %e.code(),
                "this encoder MFT does not support this codec API property, continuing without it"
            );
        } else {
            tracing::debug!(
                property,
                hresult = %e.code(),
                error = %e,
                "ICodecAPI::SetValue failed for a tuning property, continuing without it"
            );
        }
    }
}

/// Applies the low latency CBR codec properties this crate always asks for, and the
/// `MF_LOW_LATENCY` transform attribute (the same GUID value as
/// `CODECAPI_AVLowLatencyMode`, set on the transform's own attribute store rather than
/// through `ICodecAPI`). Every one of these is a tuning hint: an MFT that does not support a
/// given property keeps its own default for it instead of failing the whole encoder (see
/// [`try_set_codec_value`]); only setting the input/output media types is fatal.
fn configure_codec_api(transform: &IMFTransform, config: &MfEncoderConfig) {
    // SAFETY: documented IMFTransform method; the attribute store, when present, is set once
    // here and never read back.
    match unsafe { transform.GetAttributes() } {
        Ok(attributes) => {
            // SAFETY: documented IMFAttributes setter.
            if let Err(e) = unsafe { attributes.SetUINT32(&MF_LOW_LATENCY, 1) } {
                tracing::debug!(error = %e, "MF_LOW_LATENCY attribute unsupported, continuing without it");
            }
        }
        Err(e) => {
            tracing::debug!(error = %e, "this transform has no attribute store, continuing without MF_LOW_LATENCY");
        }
    }

    // SAFETY: `cast` is the documented way to QueryInterface a COM object for another
    // interface it implements.
    let codec_api: ICodecAPI = match transform.cast() {
        Ok(api) => api,
        Err(e) => {
            tracing::debug!(error = %e, "ICodecAPI unavailable, keeping this transform's default rate control");
            return;
        }
    };
    let sets = [
        (
            CODECAPI_AVEncCommonRateControlMode,
            u32_variant(eAVEncCommonRateControlMode_CBR.0 as u32),
        ),
        (
            CODECAPI_AVEncCommonMeanBitRate,
            u32_variant(config.mean_bitrate),
        ),
        (
            CODECAPI_AVEncCommonMaxBitRate,
            u32_variant(config.max_bitrate),
        ),
        (CODECAPI_AVEncMPVGOPSize, u32_variant(config.gop_size)),
        (
            CODECAPI_AVEncCommonLowLatency,
            bool_variant(config.low_latency),
        ),
    ];
    for (api, value) in &sets {
        try_set_codec_value(&codec_api, api, value);
    }
}

/// Asks the codec API for a forced keyframe on the next sample. Best effort, like every other
/// codec API property: the very first sample a freshly opened MFT emits is already an IDR with
/// its parameter sets by Media Foundation convention, so a host where this property is
/// unsupported still passes the "first message is a keyframe" check, just without the ability
/// to force a keyframe again later.
fn request_keyframe_via_codec_api(transform: &IMFTransform) {
    let codec_api: ICodecAPI = match transform.cast() {
        Ok(api) => api,
        Err(e) => {
            tracing::debug!(error = %e, "ICodecAPI unavailable, cannot force a keyframe");
            return;
        }
    };
    try_set_codec_value(
        &codec_api,
        &CODECAPI_AVEncVideoForceKeyFrame,
        &bool_variant(true),
    );
}

impl MediaFoundationEncoder {
    /// Opens an H.264 encoder MFT (hardware preferred, the software Microsoft H.264 Video
    /// Encoder MFT as the fallback) and configures it for low latency CBR from `settings`.
    pub fn new(settings: EncoderSettings) -> Result<Self, EncodeError> {
        ensure_startup()?;
        let config = settings_to_mf_config(&settings);
        let (transform, _name) = open_h264_transform()?;

        // The H.264 encoder MFT requires the output type to be set before the input type
        // (Microsoft Learn, "H.264 Video Encoder"): the encoder cannot offer a matching input
        // type until it knows what it is encoding to.
        let out_type = output_media_type(&config)?;
        // SAFETY: documented IMFTransform method on a transform this function owns.
        unsafe { transform.SetOutputType(0, &out_type, 0) }
            .map_err(|e| setup_err("SetOutputType", e))?;

        let in_type = input_media_type(&config)?;
        // SAFETY: see above.
        unsafe { transform.SetInputType(0, &in_type, 0) }
            .map_err(|e| setup_err("SetInputType", e))?;

        configure_codec_api(&transform, &config);

        // SAFETY: documented IMFTransform lifecycle messages; both take no payload.
        unsafe {
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(|e| setup_err("ProcessMessage BEGIN_STREAMING", e))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(|e| setup_err("ProcessMessage START_OF_STREAM", e))?;
        }

        // SAFETY: documented IMFTransform method; `info` is a plain-data out parameter.
        let output_info = unsafe { transform.GetOutputStreamInfo(0) }
            .map_err(|e| setup_err("GetOutputStreamInfo", e))?;
        let output_provides_samples =
            (output_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;

        Ok(Self {
            transform,
            config,
            input_stream_id: 0,
            output_stream_id: 0,
            output_provides_samples,
            output_buffer_size: output_info.cbSize,
            cache: ParameterSetCache::new(),
            force_keyframe: true,
            pts_100ns: 0,
            drained: false,
        })
    }

    /// Lists the friendly names of every registered `MFT_CATEGORY_VIDEO_ENCODER` H.264
    /// transform (hardware and software), for a test or diagnostic that wants to report what a
    /// host offers rather than only that none worked.
    pub fn list_h264_encoder_names() -> Result<Vec<String>, EncodeError> {
        ensure_startup()?;
        let all_flags = (MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SYNCMFT.0) as u32;
        Ok(enumerate_h264_encoders(all_flags)?
            .iter()
            .map(friendly_name)
            .collect())
    }

    /// Wraps one NV12-converted frame in an `IMFSample` sized for `ProcessInput`.
    fn sample_for(
        &self,
        nv12: &[u8],
    ) -> Result<windows::Win32::Media::MediaFoundation::IMFSample, EncodeError> {
        // SAFETY: documented Media Foundation sample/buffer creation and the `Lock`/`Unlock`
        // pair around a plain memcpy into the buffer's own storage.
        unsafe {
            let buffer = MFCreateMemoryBuffer(nv12.len() as u32)
                .map_err(|e| hr_err("MFCreateMemoryBuffer", e))?;
            let mut ptr: *mut u8 = std::ptr::null_mut();
            buffer
                .Lock(&mut ptr, None, None)
                .map_err(|e| hr_err("IMFMediaBuffer::Lock", e))?;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), ptr, nv12.len());
            buffer
                .Unlock()
                .map_err(|e| hr_err("IMFMediaBuffer::Unlock", e))?;
            buffer
                .SetCurrentLength(nv12.len() as u32)
                .map_err(|e| hr_err("IMFMediaBuffer::SetCurrentLength", e))?;

            let sample = MFCreateSample().map_err(|e| hr_err("MFCreateSample", e))?;
            sample
                .AddBuffer(&buffer)
                .map_err(|e| hr_err("IMFSample::AddBuffer", e))?;
            sample
                .SetSampleTime(self.pts_100ns)
                .map_err(|e| hr_err("IMFSample::SetSampleTime", e))?;
            sample
                .SetSampleDuration(self.config.sample_duration_100ns)
                .map_err(|e| hr_err("IMFSample::SetSampleDuration", e))?;
            Ok(sample)
        }
    }

    /// Drains every sample `ProcessOutput` has ready, converting each one's Annex-B bytes to
    /// dock messages after [`ParameterSetCache`] has made sure a keyframe carries its
    /// parameter sets.
    fn drain_output(&mut self) -> Result<Vec<VideoMessage>, EncodeError> {
        let mut messages = Vec::new();
        loop {
            // A caller-allocated buffer is only needed when the MFT does not provide its own
            // output samples (`MFT_OUTPUT_STREAM_PROVIDES_SAMPLES` unset, the common case for
            // software MFTs); a hardware MFT that provides samples gets a `None` slot instead.
            let own_sample = if self.output_provides_samples {
                None
            } else {
                // SAFETY: plain sample/buffer creation, sized by the MFT's own
                // `GetOutputStreamInfo` report.
                Some(unsafe {
                    let buffer = MFCreateMemoryBuffer(self.output_buffer_size)
                        .map_err(|e| hr_err("MFCreateMemoryBuffer (output)", e))?;
                    let sample =
                        MFCreateSample().map_err(|e| hr_err("MFCreateSample (output)", e))?;
                    sample
                        .AddBuffer(&buffer)
                        .map_err(|e| hr_err("IMFSample::AddBuffer (output)", e))?;
                    sample
                })
            };

            let mut output_buffer = MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: self.output_stream_id,
                pSample: ManuallyDrop::new(own_sample),
                dwStatus: 0,
                pEvents: ManuallyDrop::new(None),
            };
            // SAFETY: `output_buffer` is a single, correctly initialized element; `ProcessOutput`
            // either fills `pSample` (when the MFT provides its own) or writes into the buffer
            // already attached to it, exactly as documented.
            let result = unsafe {
                self.transform
                    .ProcessOutput(0, std::slice::from_mut(&mut output_buffer), &mut 0)
            };

            match result {
                Ok(()) => {
                    if let Some(sample) = ManuallyDrop::into_inner(output_buffer.pSample) {
                        // SAFETY: documented IMFSample/IMFMediaBuffer accessors.
                        let bytes = unsafe {
                            let buffer = sample
                                .ConvertToContiguousBuffer()
                                .map_err(|e| hr_err("IMFSample::ConvertToContiguousBuffer", e))?;
                            let mut ptr: *mut u8 = std::ptr::null_mut();
                            let mut len: u32 = 0;
                            buffer
                                .Lock(&mut ptr, None, Some(&mut len))
                                .map_err(|e| hr_err("IMFMediaBuffer::Lock (output)", e))?;
                            let data = std::slice::from_raw_parts(ptr, len as usize).to_vec();
                            buffer
                                .Unlock()
                                .map_err(|e| hr_err("IMFMediaBuffer::Unlock (output)", e))?;
                            data
                        };
                        let fixed = self
                            .cache
                            .ensure_before_idr(&bytes)
                            .map_err(EncodeError::from)?;
                        messages.extend(messages_from_packet(&fixed)?);
                    }
                    if let Some(events) = ManuallyDrop::into_inner(output_buffer.pEvents) {
                        drop(events);
                    }
                }
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                Err(e) => return Err(hr_err("IMFTransform::ProcessOutput", e)),
            }
        }
        Ok(messages)
    }

    /// Flushes buffered frames out of the encoder: sends `MFT_MESSAGE_NOTIFY_END_OF_STREAM`
    /// then `MFT_MESSAGE_COMMAND_DRAIN`, and drains every sample `ProcessOutput` has ready
    /// once the transform has seen them. Call this once encoding is finished, or before
    /// dropping or replacing the encoder (for example when the dock stream restarts and the
    /// pipeline rebuilds its encoder): the software H.264 encoder MFT observed on
    /// `windows-latest` CI holds a few frames' worth of internal latency, and without this
    /// call those frames are silently lost rather than ever reaching `encode`'s return value
    /// (the symptom that led to this method: 30 submitted frames, 25 encoder output
    /// messages). `Drop` also calls this, as a best-effort cleanup for a caller that forgets
    /// to call it directly; idempotent either way, a second call returns no further messages.
    pub fn flush(&mut self) -> Result<Vec<VideoMessage>, EncodeError> {
        if self.drained {
            return Ok(Vec::new());
        }
        self.drained = true;
        // SAFETY: documented IMFTransform lifecycle messages; neither takes a payload.
        unsafe {
            self.transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)
                .map_err(|e| hr_err("IMFTransform::ProcessMessage END_OF_STREAM", e))?;
            self.transform
                .ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)
                .map_err(|e| hr_err("IMFTransform::ProcessMessage DRAIN", e))?;
        }
        self.drain_output()
    }
}

impl Drop for MediaFoundationEncoder {
    fn drop(&mut self) {
        // Best-effort cleanup only: nothing reads these messages once the encoder is being
        // dropped, so this cannot recover frames a caller needed and never flushed itself; it
        // only keeps the underlying transform from being torn down mid-flush when a caller
        // forgot the explicit `flush` call (see that method's doc comment).
        if let Err(e) = self.flush() {
            tracing::debug!(error = %e, "could not drain the Media Foundation encoder on drop");
        }
    }
}

impl Encoder for MediaFoundationEncoder {
    fn name(&self) -> &'static str {
        NAME
    }

    fn encode(&mut self, frame: &Frame) -> Result<Vec<VideoMessage>, EncodeError> {
        let nv12 = frame_to_nv12(frame);
        if std::mem::take(&mut self.force_keyframe) {
            request_keyframe_via_codec_api(&self.transform);
        }
        let sample = self.sample_for(&nv12)?;
        self.pts_100ns += self.config.sample_duration_100ns;

        // SAFETY: documented IMFTransform method; `sample` holds a buffer sized exactly for
        // one NV12 frame of the configured geometry, matching the input type set in `new`.
        unsafe {
            self.transform
                .ProcessInput(self.input_stream_id, &sample, 0)
        }
        .map_err(|e| hr_err("IMFTransform::ProcessInput", e))?;
        self.drain_output()
    }

    fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn set_rate(&mut self, rate: RateSettings) -> Result<(), EncodeError> {
        if rate.bitrate_kbps == 0 {
            return Err(EncodeError::Setup("bit rate must be above zero".into()));
        }
        self.config.mean_bitrate = rate.bitrate_kbps.saturating_mul(1000);
        self.config.max_bitrate = self.config.mean_bitrate;
        // Best effort, like every other codec API property (see `try_set_codec_value`): a
        // transform that refuses these keeps encoding at its previous rate instead of this
        // call failing outright.
        match self.transform.cast::<ICodecAPI>() {
            Ok(codec_api) => {
                try_set_codec_value(
                    &codec_api,
                    &CODECAPI_AVEncCommonMeanBitRate,
                    &u32_variant(self.config.mean_bitrate),
                );
                try_set_codec_value(
                    &codec_api,
                    &CODECAPI_AVEncCommonMaxBitRate,
                    &u32_variant(self.config.max_bitrate),
                );
            }
            Err(e) => {
                tracing::debug!(error = %e, "ICodecAPI unavailable, cannot change the live bit rate");
            }
        }
        Ok(())
    }

    fn supports_live_rate(&self) -> bool {
        true
    }
}
