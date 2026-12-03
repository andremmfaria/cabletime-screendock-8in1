//! The real VideoToolbox H.264 encoder: [`VideoToolboxEncoder`] opens one
//! `VTCompressionSession` configured for low latency CBR from [`VtEncoderConfig`], feeds it
//! NV12-converted frames wrapped in a `CVPixelBuffer`, and implements [`Encoder`] by draining
//! whatever the output callback has collected after each frame: each sample's AVCC NAL units
//! (plus the format description's SPS/PPS on a keyframe) converted to Annex-B before the usual
//! `messages_from_packet` bundling policy. VideoToolbox is free to hold frames back internally
//! (lookahead, an async hardware path); [`VideoToolboxEncoder::flush`] forces the session to
//! emit everything still pending, the same latency the Media Foundation MFT showed on
//! `windows-latest` CI.
//!
//! Every VideoToolbox session property this module sets beyond input/output geometry is best
//! effort: `VTSessionSetProperty` returning anything other than `noErr` is logged and ignored,
//! never fatal, matching `media_foundation::encoder`'s `try_set_codec_value` posture. No
//! `kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder` key is set at session
//! creation (in fact no encoder specification is passed at all), so VideoToolbox is free to
//! pick a software encoder when no hardware one is available or usable - the fallback this
//! crate needs on a CI runner, see `docs/project/decisions.md` D-022.
//!
//! `cfg(target_os = "macos")` only: this module is compiled, but not run, by the offline
//! cross-check (`cargo check`); it needs the `macos-encode-vt` CI job or a real Mac host to
//! validate that it actually decodes.

use std::ffi::c_void;
use std::ptr;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};

use core_foundation_sys::base::{kCFAllocatorDefault, CFRelease, CFTypeRef};
use core_foundation_sys::dictionary::{
    kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks, CFDictionaryAddValue,
    CFDictionaryCreateMutable,
};
use core_foundation_sys::number::{
    kCFBooleanFalse, kCFBooleanTrue, kCFNumberSInt32Type, CFNumberCreate,
};

use objc2_core_foundation::{CFDictionary, CFRetained, CFType};
use objc2_core_media::{
    kCMTimeInvalid, kCMVideoCodecType_H264, CMBlockBuffer, CMSampleBuffer,
    CMVideoFormatDescriptionGetH264ParameterSetAtIndex,
};
use objc2_core_video::{
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, CVImageBuffer, CVPixelBuffer,
};
use objc2_video_toolbox::{
    kVTCompressionPropertyKey_AllowFrameReordering, kVTCompressionPropertyKey_AverageBitRate,
    kVTCompressionPropertyKey_MaxKeyFrameInterval, kVTCompressionPropertyKey_ProfileLevel,
    kVTCompressionPropertyKey_RealTime, kVTEncodeFrameOptionKey_ForceKeyFrame,
    kVTProfileLevel_H264_Baseline_AutoLevel, VTCompressionSession, VTEncodeInfoFlags, VTSession,
};

use super::avcc::{avcc_to_annex_b, parameter_sets_to_annex_b};
use super::config::settings_to_vt_config;
use super::types::{VideoToolboxEncoder, VtEncoderConfig};
use crate::adapters::encode::common::types::ParameterSetCache;
use crate::adapters::encode::messages_from_packet;
use crate::ports::encode::{EncodeError, Encoder, EncoderSettings, RateSettings, VideoMessage};
use crate::ports::frame_source::Frame;

const NAME: &str = "videotoolbox";
/// VideoToolbox's AVCC output always uses a 4-byte NAL length prefix for H.264.
const NAL_LENGTH_SIZE: usize = 4;

fn setup_err(context: &str, status: i32) -> EncodeError {
    EncodeError::Setup(format!("{context} failed with OSStatus {status}"))
}

/// Compressed messages the output callback has produced, plus any encode-time error it hit, so
/// [`VideoToolboxEncoder::encode`] can surface a failure from inside a callback it cannot
/// return a `Result` from directly.
#[derive(Default)]
pub(super) struct Pending {
    messages: Vec<Vec<u8>>,
    error: Option<String>,
}

/// Builds a one-entry `CFDictionary` mapping `key` to `value`, with the same raw
/// `core-foundation-sys` calls `adapters::transport::hidapi::device_macos` already uses for its
/// own matching dictionaries, then hands back a pointer typed for the `objc2-video-toolbox`
/// APIs, which expect `objc2_core_foundation::CFDictionary` rather than
/// `core_foundation_sys::dictionary::CFDictionaryRef`. Both wrap the exact same `CFDictionaryRef`
/// C type; CoreFoundation itself has no notion of which Rust binding crate built a given
/// dictionary, so casting between the two crates' marker types over the same pointer is the
/// documented way two independent bindings for one C ABI interoperate.
fn one_entry_dict(key: *const c_void, value: *const c_void) -> CFRetained<CFDictionary> {
    // SAFETY: a capacity of 1 with the standard CFType key/value callbacks is the documented
    // shape for a dictionary whose keys and values are both already-retained CF objects.
    let dict = unsafe {
        CFDictionaryCreateMutable(
            kCFAllocatorDefault,
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
    };
    // SAFETY: dict was just created above and is still a valid mutable dictionary; key and
    // value are both live CFType objects for the duration of this call, and
    // CFDictionaryAddValue retains them itself.
    unsafe {
        CFDictionaryAddValue(dict, key, value);
    }
    // SAFETY: dict is a non-null, newly created (and so already +1 retained) CFDictionaryRef;
    // CFRetained::from_raw takes ownership of that one reference without retaining again,
    // exactly like a CF "Create" rule object everywhere else in this crate.
    unsafe { CFRetained::from_raw(NonNull::new(dict as *mut CFDictionary).expect("just created")) }
}

/// Casts a VideoToolbox session reference to `&VTSession`, the type `VTSessionSetProperty`
/// takes. `VTSession` is `objc2-video-toolbox`'s own type alias for `CFType` (see that crate's
/// `VTSession.rs`: "a reference to either a Video Toolbox Decompression Session, Compression
/// Session or Pixel Transfer Session"), and every Video Toolbox session kind shares that same
/// underlying CoreFoundation object layout, exactly as `VTCompressionSession`'s own
/// `pixel_buffer_pool` accessor already casts `CVPixelBufferPool` without a dedicated
/// conversion function.
fn as_session(session: &VTCompressionSession) -> &VTSession {
    // SAFETY: VTSession = CFType (a type alias, not a distinct struct), and every CF object
    // VideoToolbox hands out, compression sessions included, is a `CFTypeRef`-compatible
    // object; this is the same cast VTSessionSetProperty's own callers are expected to make.
    unsafe { &*(session as *const VTCompressionSession as *const CFType) }
}

/// Builds a `core-foundation-sys` `CFBoolean`, cast to the `objc2_core_foundation::CFType`
/// `VTSessionSetProperty` expects; see [`one_entry_dict`]'s doc comment for why that cast is
/// the documented way two independent bindings for one C ABI interoperate. `kCFBooleanTrue`
/// and `kCFBooleanFalse` are process-lifetime singletons, never released.
fn cf_bool(value: bool) -> &'static CFType {
    let b = if value {
        unsafe { kCFBooleanTrue }
    } else {
        unsafe { kCFBooleanFalse }
    };
    // SAFETY: b is one of CoreFoundation's two boolean singletons, never deallocated for the
    // life of the process.
    unsafe { &*(b as *const c_void as *const CFType) }
}

/// Builds a `core-foundation-sys` `CFNumber` holding one signed 32-bit value, calls `with_value`
/// with it cast to `&CFType`, then releases the number - it is a fresh "Create Rule" object
/// `VTSessionSetProperty` only reads from, never retains past the call.
fn with_cf_i32<R>(value: i32, with_value: impl FnOnce(&CFType) -> R) -> R {
    // SAFETY: value is a valid, live i32 for the duration of the call; CFNumberCreate copies
    // it rather than borrowing it.
    let number = unsafe {
        CFNumberCreate(
            kCFAllocatorDefault,
            kCFNumberSInt32Type,
            &value as *const i32 as *const c_void,
        )
    };
    // SAFETY: number was just created above and is non-null on any realistic allocator.
    let as_cftype = unsafe { &*(number as *const c_void as *const CFType) };
    let result = with_value(as_cftype);
    // SAFETY: number is the same, still-live CFNumberRef created above, released exactly once.
    unsafe {
        CFRelease(number as CFTypeRef);
    }
    result
}

/// Sets one VideoToolbox session property, never failing the caller: these are tuning hints,
/// not requirements, and the CI runner's VideoToolbox hardware path is unverified, so a
/// property this host's encoder refuses must not take down setup. Mirrors
/// `media_foundation::encoder::try_set_codec_value`'s posture exactly.
fn try_set_property(
    session: &VTCompressionSession,
    key: &'static objc2_core_foundation::CFString,
    value: &CFType,
) {
    // SAFETY: session is open for the duration of this call; key is one of the static
    // kVTCompressionPropertyKey_* constants; value is a live CFType for the call's duration.
    let status =
        unsafe { objc2_video_toolbox::VTSessionSetProperty(as_session(session), key, Some(value)) };
    if status != 0 {
        tracing::debug!(
            status,
            "this VideoToolbox session does not support a tuning property, continuing without it"
        );
    }
}

/// Extracts every SPS/PPS NAL unit a `CMFormatDescription` carries for its AVC decoder
/// configuration record, as raw NAL bodies (no start code, no length prefix).
fn extract_parameter_sets(
    format_description: &objc2_core_media::CMFormatDescription,
) -> Vec<Vec<u8>> {
    let mut sets = Vec::new();
    let mut index = 0usize;
    loop {
        let mut pointer: *const u8 = ptr::null();
        let mut size: usize = 0;
        let mut count: usize = 0;
        let mut nal_header_len: i32 = 0;
        // SAFETY: format_description is a live, valid CMFormatDescription for the duration of
        // this call; every out parameter is a valid pointer to stack storage this function
        // owns.
        let status = unsafe {
            CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                format_description,
                index,
                &mut pointer,
                &mut size,
                &mut count,
                &mut nal_header_len,
            )
        };
        if status != 0 || pointer.is_null() {
            break;
        }
        // SAFETY: a successful call guarantees `size` bytes are readable at `pointer`, owned
        // by format_description and valid at least as long as it is retained; copying them out
        // immediately avoids any lifetime entanglement with that retain.
        let set = unsafe { std::slice::from_raw_parts(pointer, size) }.to_vec();
        sets.push(set);
        index += 1;
        if index >= count {
            break;
        }
    }
    sets
}

/// The output callback VideoToolbox invokes (on its own thread, possibly asynchronously) for
/// every compressed frame. Converts the sample's AVCC payload to Annex-B, prepends the format
/// description's SPS/PPS when the sample's attachments mark it as a keyframe, and pushes the
/// bytes into `context`'s pending queue for `VideoToolboxEncoder::encode` to drain once
/// `complete_frames` returns.
unsafe extern "C-unwind" fn output_callback(
    output_callback_ref_con: *mut c_void,
    _source_frame_ref_con: *mut c_void,
    status: i32,
    _info_flags: VTEncodeInfoFlags,
    sample_buffer: *mut CMSampleBuffer,
) {
    if output_callback_ref_con.is_null() {
        return;
    }
    // SAFETY: output_callback_ref_con was set from an `Arc<Mutex<Pending>>::as_ptr`-style raw
    // pointer in `VideoToolboxEncoder::new`, kept alive for exactly as long as the session (and
    // so this callback registration) lives.
    let pending = unsafe { &*(output_callback_ref_con as *const Mutex<Pending>) };

    if status != 0 {
        if let Ok(mut guard) = pending.lock() {
            guard.error = Some(format!(
                "VideoToolbox output callback reported OSStatus {status}"
            ));
        }
        return;
    }
    let Some(sample) = NonNull::new(sample_buffer) else {
        return; // A dropped frame: nothing to collect.
    };
    // SAFETY: sample is a valid, non-null CMSampleBuffer for the duration of this callback, per
    // VTCompressionOutputCallback's documented contract.
    let sample: &CMSampleBuffer = unsafe { sample.as_ref() };

    // SAFETY: documented CMSampleBuffer accessor.
    let Some(block_buffer) = (unsafe { sample.data_buffer() }) else {
        return;
    };
    let mut length_at_offset: usize = 0;
    let mut total_length: usize = 0;
    let mut data_pointer: *mut std::ffi::c_char = ptr::null_mut();
    // SAFETY: block_buffer is a live, retained CMBlockBuffer; every out parameter is a valid
    // pointer to stack storage this function owns.
    let status = unsafe {
        CMBlockBuffer::data_pointer(
            &block_buffer,
            0,
            &mut length_at_offset,
            &mut total_length,
            &mut data_pointer,
        )
    };
    if status != 0 || data_pointer.is_null() {
        return;
    }
    // SAFETY: a successful call guarantees total_length bytes are readable at data_pointer, for
    // at least as long as block_buffer is retained; copying them out immediately avoids any
    // lifetime entanglement with that retain.
    let avcc = unsafe { std::slice::from_raw_parts(data_pointer as *const u8, total_length) };
    let mut annex_b = avcc_to_annex_b(avcc, NAL_LENGTH_SIZE);

    // SAFETY: documented CMSampleBuffer accessor.
    if let Some(format_description) = unsafe { sample.format_description() } {
        let sets = extract_parameter_sets(&format_description);
        if !sets.is_empty() {
            let refs: Vec<&[u8]> = sets.iter().map(|s| s.as_slice()).collect();
            let mut prefixed = parameter_sets_to_annex_b(&refs);
            prefixed.append(&mut annex_b);
            annex_b = prefixed;
        }
    }

    if let Ok(mut guard) = pending.lock() {
        guard.messages.push(annex_b);
    }
}

impl VideoToolboxEncoder {
    /// Opens a VideoToolbox H.264 compression session and configures it for low latency CBR
    /// from `settings`. No encoder specification is passed, so VideoToolbox is free to choose
    /// hardware or software on its own (see this module's doc comment and
    /// `docs/project/decisions.md` D-022).
    pub fn new(settings: EncoderSettings) -> Result<Self, EncodeError> {
        let config = settings_to_vt_config(&settings);
        let pending = Arc::new(Mutex::new(Pending::default()));

        let mut session_out: *mut VTCompressionSession = ptr::null_mut();
        // SAFETY: every argument is either a documented-optional None or owned, live data for
        // the duration of the call; session_out is a valid out pointer this function owns.
        // Arc::as_ptr keeps a raw pointer into `pending`'s heap allocation, valid for as long as
        // `pending` itself (held by the returned Self) is alive.
        let status = unsafe {
            VTCompressionSession::create(
                None,
                config.width as i32,
                config.height as i32,
                kCMVideoCodecType_H264,
                None,
                None,
                None,
                Some(output_callback),
                Arc::as_ptr(&pending) as *mut c_void,
                NonNull::new(&mut session_out).expect("stack pointer is never null"),
            )
        };
        if status != 0 || session_out.is_null() {
            return Err(setup_err("VTCompressionSessionCreate", status));
        }
        // SAFETY: session_out is non-null (checked above) and already carries the one
        // reference VTCompressionSessionCreate's "Create Rule" documents; CFRetained::from_raw
        // takes ownership of exactly that reference without retaining again.
        let session: CFRetained<VTCompressionSession> =
            unsafe { CFRetained::from_raw(NonNull::new(session_out).unwrap()) };

        configure_properties(&session, &config);

        Ok(Self {
            session,
            config,
            cache: ParameterSetCache::new(),
            force_keyframe: true,
            pts: 0,
            pending,
            flushed: false,
        })
    }

    /// Drains whatever the output callback has collected so far, converting each sample's
    /// Annex-B bytes to dock messages after [`ParameterSetCache`] has made sure a keyframe
    /// carries its parameter sets. Used by both `encode` (after each frame) and `flush` (after
    /// forcing the session to emit every pending sample).
    fn drain_pending(&mut self) -> Result<Vec<VideoMessage>, EncodeError> {
        let (packets, error) = {
            let mut guard = self.pending.lock().unwrap();
            (std::mem::take(&mut guard.messages), guard.error.take())
        };
        if let Some(error) = error {
            return Err(EncodeError::Backend(error));
        }

        let mut messages = Vec::new();
        for packet in packets {
            let fixed = self
                .cache
                .ensure_before_idr(&packet)
                .map_err(EncodeError::from)?;
            messages.extend(messages_from_packet(&fixed)?);
        }
        Ok(messages)
    }

    /// Flushes buffered frames out of the session: calls `VTCompressionSessionCompleteFrames`
    /// with `kCMTimeInvalid` (force every pending frame to be emitted) and drains whatever the
    /// output callback produced. Call this once encoding is finished, or before dropping or
    /// replacing the encoder: VideoToolbox is free to hold frames back internally (the same
    /// latency the Media Foundation MFT showed on `windows-latest` CI, see
    /// `media_foundation::encoder::flush`'s doc comment), and without this call those frames
    /// never reach `encode`'s return value at all. Idempotent: a second call returns no further
    /// messages. `Drop` also calls this as a best-effort cleanup for a caller that forgets to
    /// call it directly. Invalidates the session once done, matching VideoToolbox's documented
    /// teardown order (`VTCompressionSessionInvalidate` before the session is released); no
    /// further `encode` call is valid on this encoder afterward.
    pub fn flush(&mut self) -> Result<Vec<VideoMessage>, EncodeError> {
        if self.flushed {
            return Ok(Vec::new());
        }
        self.flushed = true;
        // SAFETY: session is live for the call; kCMTimeInvalid asks for every pending frame to
        // be emitted before this returns.
        let status = unsafe { self.session.complete_frames(kCMTimeInvalid) };
        if status != 0 {
            return Err(setup_err(
                "VTCompressionSessionCompleteFrames (flush)",
                status,
            ));
        }
        let messages = self.drain_pending()?;
        // SAFETY: the session has just completed every pending frame and this encoder will not
        // call encode_frame or complete_frames on it again (flushed is now set); invalidate is
        // documented to be safe to call on an already-completed session and must be called
        // before the session's own CFRelease (handled by CFRetained's Drop impl on `self.session`).
        unsafe {
            self.session.invalidate();
        }
        Ok(messages)
    }

    /// Wraps one NV12-converted frame in a `CVPixelBuffer` the compression session can read
    /// directly, with no extra copy: `data` is boxed and its ownership transferred to the
    /// pixel buffer, freed by the release callback when VideoToolbox is done with it.
    fn pixel_buffer_for(&self, data: Vec<u8>) -> Result<CFRetained<CVPixelBuffer>, EncodeError> {
        let width = self.config.width as usize;
        let height = self.config.height as usize;
        let y_size = width * height;
        let uv_size = data.len() - y_size;
        let boxed: Box<[u8]> = data.into_boxed_slice();
        let base_ptr = boxed.as_ptr();
        let total_len = boxed.len();
        // Ownership of `boxed` moves into the release callback's ref_con; it is reclaimed and
        // dropped there, never freed anywhere else.
        let owner = Box::into_raw(Box::new(boxed));

        let mut plane_base_address: [*mut c_void; 2] = [
            base_ptr as *mut c_void,
            // SAFETY: base_ptr points at total_len initialized bytes; y_size is at most
            // total_len (it is the luma plane size, strictly smaller than the whole NV12
            // buffer), so this stays within the allocation.
            unsafe { base_ptr.add(y_size) as *mut c_void },
        ];
        let mut plane_width: [usize; 2] = [width, width / 2];
        let mut plane_height: [usize; 2] = [height, height / 2];
        let mut plane_bytes_per_row: [usize; 2] = [width, width];
        let _ = uv_size; // only used to document the split above; the real size is width/height derived.

        let mut pixel_buffer_out: *mut CVPixelBuffer = ptr::null_mut();
        // SAFETY: every array is exactly 2 entries long, matching number_of_planes; the
        // release callback reclaims `owner` and is never called more than once per buffer, per
        // CVPixelBufferCreateWithPlanarBytes's documented contract.
        let status = unsafe {
            objc2_core_video::CVPixelBufferCreateWithPlanarBytes(
                None,
                width,
                height,
                kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
                ptr::null_mut(),
                total_len,
                2,
                NonNull::new(plane_base_address.as_mut_ptr()).unwrap(),
                NonNull::new(plane_width.as_mut_ptr()).unwrap(),
                NonNull::new(plane_height.as_mut_ptr()).unwrap(),
                NonNull::new(plane_bytes_per_row.as_mut_ptr()).unwrap(),
                Some(release_planar_bytes),
                owner as *mut c_void,
                None,
                NonNull::new(&mut pixel_buffer_out).expect("stack pointer is never null"),
            )
        };
        if status != 0 || pixel_buffer_out.is_null() {
            // The release callback is only invoked by a successfully created pixel buffer; on
            // failure, nothing owns `owner` yet, so this function must reclaim it itself.
            // SAFETY: owner was allocated by Box::into_raw above and nothing else has taken
            // ownership of it when creation failed.
            unsafe {
                drop(Box::from_raw(owner));
            }
            return Err(setup_err("CVPixelBufferCreateWithPlanarBytes", status));
        }
        // SAFETY: pixel_buffer_out is non-null (checked above) and already carries the one
        // reference the "Create Rule" documents.
        Ok(unsafe { CFRetained::from_raw(NonNull::new(pixel_buffer_out).unwrap()) })
    }
}

/// Frees the boxed NV12 buffer a `CVPixelBuffer` was created from, once VideoToolbox is done
/// with it. `release_ref_con` is the raw pointer `pixel_buffer_for` boxed its owner into.
unsafe extern "C-unwind" fn release_planar_bytes(
    release_ref_con: *mut c_void,
    _data_ptr: *const c_void,
    _data_size: usize,
    _number_of_planes: usize,
    _plane_addresses: *mut *const c_void,
) {
    if release_ref_con.is_null() {
        return;
    }
    // SAFETY: release_ref_con was produced by Box::into_raw in pixel_buffer_for and is never
    // passed to any other release call; CVPixelBufferCreateWithPlanarBytes documents calling
    // this exactly once, when the pixel buffer is destroyed.
    unsafe {
        drop(Box::from_raw(release_ref_con as *mut Box<[u8]>));
    }
}

/// Applies the low latency CBR properties this crate always asks for. Every one is a tuning
/// hint set through [`try_set_property`]; none of them fail session creation on their own.
fn configure_properties(session: &VTCompressionSession, config: &VtEncoderConfig) {
    // SAFETY: every kVTCompressionPropertyKey_* / kVTProfileLevel_* name below is a
    // process-lifetime CFString constant objc2-video-toolbox exposes as an `extern "C"`
    // static; reading it only copies the pointer, never mutates anything.
    unsafe {
        try_set_property(
            session,
            kVTCompressionPropertyKey_RealTime,
            cf_bool(config.low_latency),
        );
        try_set_property(
            session,
            kVTCompressionPropertyKey_AllowFrameReordering,
            cf_bool(false),
        );
        try_set_property(
            session,
            kVTCompressionPropertyKey_ProfileLevel,
            &*(kVTProfileLevel_H264_Baseline_AutoLevel as *const _ as *const CFType),
        );
        with_cf_i32(config.bitrate_bps as i32, |value| {
            try_set_property(session, kVTCompressionPropertyKey_AverageBitRate, value)
        });
        with_cf_i32(config.gop_size as i32, |value| {
            try_set_property(
                session,
                kVTCompressionPropertyKey_MaxKeyFrameInterval,
                value,
            )
        });
    }
}

impl Encoder for VideoToolboxEncoder {
    fn name(&self) -> &'static str {
        NAME
    }

    fn encode(&mut self, frame: &Frame) -> Result<Vec<VideoMessage>, EncodeError> {
        let nv12 = crate::adapters::encode::common::nv12::frame_to_nv12(frame);
        let pixel_buffer = self.pixel_buffer_for(nv12)?;
        let image_buffer: &CVImageBuffer =
            // SAFETY: CVPixelBuffer is a CVImageBuffer subtype; every CVPixelBuffer this crate
            // creates is a valid CVImageBuffer for VideoToolbox's purposes, the same assumption
            // VTCompressionSession::encode_frame's own signature documents by accepting
            // &CVImageBuffer for any pixel buffer passed to it.
            unsafe { &*(&*pixel_buffer as *const CVPixelBuffer as *const CVImageBuffer) };

        let timescale = self.config.frame_rate_num.max(1) as i32;
        // SAFETY: CMTime::new is a pure arithmetic constructor with no precondition beyond a
        // nonzero timescale, guaranteed by the max(1) above.
        let pts = unsafe { objc2_core_media::CMTime::new(self.pts, timescale) };
        self.pts += i64::from(self.config.frame_rate_den.max(1));

        let frame_properties = std::mem::take(&mut self.force_keyframe).then(|| {
            // SAFETY: both are process-lifetime CoreFoundation/VideoToolbox statics; reading
            // either only copies a pointer, never mutates anything.
            let key = unsafe { kVTEncodeFrameOptionKey_ForceKeyFrame as *const _ as *const c_void };
            let value = unsafe { kCFBooleanTrue } as *const c_void;
            one_entry_dict(key, value)
        });

        // SAFETY: image_buffer and session are both live for the call; frame_properties, when
        // present, is a live CFDictionary for the call's duration.
        let status = unsafe {
            self.session.encode_frame(
                image_buffer,
                pts,
                kCMTimeInvalid,
                frame_properties.as_deref(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status != 0 {
            return Err(setup_err("VTCompressionSessionEncodeFrame", status));
        }
        // VideoToolbox is free to hold this frame's output back internally (lookahead, an
        // async hardware path); whatever the output callback has produced so far is drained
        // here, and anything still held back is only recovered by an explicit `flush` call.
        self.drain_pending()
    }

    fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn set_rate(&mut self, rate: RateSettings) -> Result<(), EncodeError> {
        if rate.bitrate_kbps == 0 {
            return Err(EncodeError::Setup("bit rate must be above zero".into()));
        }
        self.config.bitrate_bps = rate.bitrate_kbps.saturating_mul(1000);
        with_cf_i32(self.config.bitrate_bps as i32, |value| {
            try_set_property(
                &self.session,
                unsafe { kVTCompressionPropertyKey_AverageBitRate },
                value,
            )
        });
        Ok(())
    }

    fn supports_live_rate(&self) -> bool {
        true
    }
}

impl Drop for VideoToolboxEncoder {
    fn drop(&mut self) {
        // Best-effort cleanup only: nothing reads these messages once the encoder is being
        // dropped, so this cannot recover frames a caller needed and never flushed itself; it
        // only keeps the session from being released while it might still be holding frames
        // back, mirroring `media_foundation::encoder`'s own `Drop` impl.
        if let Err(e) = self.flush() {
            tracing::debug!(error = %e, "could not flush the VideoToolbox encoder on drop");
        }
    }
}
