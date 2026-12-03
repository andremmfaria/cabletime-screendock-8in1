//! Encodes synthetic frames with the real Media Foundation H.264 encoder and checks the shape
//! of the output: the first message is a keyframe bundle carrying SPS and PPS, and every
//! message is non-empty Annex-B. `cfg(windows)` only (gated by `main.rs`'s `mod` declaration),
//! so this never runs on the Linux or macOS cross-checks.
//!
//! If no `MFT_CATEGORY_VIDEO_ENCODER` transform can be opened at all, this fails loudly with
//! every MFT name the host enumerated, rather than silently passing: a `windows-latest` runner
//! always ships the software Microsoft H.264 Video Encoder MFT, so an empty or all-failing
//! list means something is wrong with the job, not with the encoder.
//!
//! A decode of the produced stream with the Media Foundation H.264 decoder MFT and a PSNR
//! check against the source frames, on the Y plane, lives in
//! `decoded_output_matches_the_source_above_the_psnr_threshold` below (decoder helper in
//! `decode.rs`, the pure PSNR arithmetic in
//! `screendock_link::adapters::encode::common::psnr`).

use screendock_link::adapters::encode::common::nv12::frame_to_nv12;
use screendock_link::adapters::encode::common::psnr::psnr;
use screendock_link::adapters::encode::media_foundation::MediaFoundationEncoder;
use screendock_link::ports::encode::{Encoder, EncoderSettings, VideoMessage};
use screendock_link::ports::frame_source::{Frame, PixelFormat};
use screendock_link::protocol::annexb::split_nals;
use screendock_link::protocol::display::{DisplayGeometry, Orientation};
use screendock_link::utils::config::X264Preset;

use crate::decode::Mf264Decoder;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FRAMES: usize = 30;
/// 30 dB is the usual "visibly compressed but not broken" floor PSNR literature uses for lossy
/// video (high quality broadcast/streaming H.264 is typically 35 to 45 dB; this crate's CBR
/// bitrate for a 640x360 test stream is deliberately modest, and a wrong decode, a swapped
/// plane, or a badly built NV12 buffer would land far below this, not just slightly under it).
const PSNR_THRESHOLD_DB: f64 = 30.0;
/// Side length, in pixels, of the static block `synthetic_frame` draws in one corner: content
/// that never moves gives the decoder something unambiguous to reproduce exactly, next to the
/// moving gradient that exercises real motion.
const STATIC_BLOCK_SIZE: usize = 64;

fn settings() -> EncoderSettings {
    EncoderSettings {
        geometry: DisplayGeometry::new(WIDTH, HEIGHT, Orientation::Landscape).unwrap(),
        fps: 30,
        keyframe_interval: 30,
        bitrate_kbps: 2000,
        // Not read by the Media Foundation path (it has no libx264 preset concept); the field
        // is part of the shared `EncoderSettings` every encoder adapter takes.
        preset: X264Preset::Ultrafast,
        zerolatency: true,
        vbv_buffer_ms: 200,
    }
}

/// A moving gradient (matching the pattern the `encode-ffmpeg` tests use) plus a static block
/// of fixed color in the top-left corner that never changes across frames, so the decode and
/// PSNR check exercises both real motion and content the encoder should reproduce exactly.
fn synthetic_frame(n: usize) -> Frame {
    let stride = WIDTH as usize * 4;
    let mut data = vec![0u8; stride * HEIGHT as usize];
    for y in 0..HEIGHT as usize {
        for x in 0..WIDTH as usize {
            let at = y * stride + x * 4;
            if x < STATIC_BLOCK_SIZE && y < STATIC_BLOCK_SIZE {
                data[at] = 20;
                data[at + 1] = 200;
                data[at + 2] = 60;
            } else {
                data[at] = ((x + n * 8) % 256) as u8;
                data[at + 1] = ((y + n * 4) % 256) as u8;
                data[at + 2] = ((x + y) % 256) as u8;
            }
            data[at + 3] = 255;
        }
    }
    Frame::new(WIDTH, HEIGHT, PixelFormat::Bgra8888, stride, data).unwrap()
}

fn nal_types(message: &VideoMessage) -> Vec<u8> {
    split_nals(message.as_bytes())
        .unwrap()
        .iter()
        .map(|nal| {
            let header = if nal.starts_with(&[0, 0, 0, 1]) { 4 } else { 3 };
            nal[header] & 0x1F
        })
        .collect()
}

fn open_or_fail_loudly() -> MediaFoundationEncoder {
    match MediaFoundationEncoder::new(settings()) {
        Ok(encoder) => encoder,
        Err(open_err) => {
            let names = MediaFoundationEncoder::list_h264_encoder_names()
                .unwrap_or_else(|list_err| vec![format!("<enumeration also failed: {list_err}>")]);
            panic!(
                "could not open any H.264 encoder MFT on this host (enumerated: {names:?}): \
                 {open_err}"
            );
        }
    }
}

#[test]
fn the_first_message_is_a_keyframe_bundle_with_sps_and_pps() {
    let mut encoder = open_or_fail_loudly();
    let mut messages = Vec::new();
    for n in 0..FRAMES {
        messages.extend(encoder.encode(&synthetic_frame(n)).expect("encode"));
    }
    assert!(
        !messages.is_empty(),
        "the encoder produced no messages at all"
    );

    let first = &messages[0];
    assert!(first.is_keyframe(), "the first message must be a keyframe");
    let types = nal_types(first);
    assert!(types.contains(&7), "first message has no SPS: {types:?}");
    assert!(types.contains(&8), "first message has no PPS: {types:?}");
    assert!(
        types.contains(&5),
        "first message has no IDR slice: {types:?}"
    );
}

#[test]
fn every_message_is_non_empty_annex_b() {
    let mut encoder = open_or_fail_loudly();
    for n in 0..FRAMES {
        for message in encoder.encode(&synthetic_frame(n)).expect("encode") {
            assert!(
                !message.as_bytes().is_empty(),
                "frame {n} produced an empty message"
            );
            // Every message parses as at least one NAL unit; an error here means the output
            // was not Annex-B at all.
            split_nals(message.as_bytes()).expect("message must be Annex-B");
        }
    }
}

/// The Y plane of `frame`, using the same BT.601 conversion the encoder's own NV12 input
/// uses (`frame_to_nv12`'s luma plane is the first `width * height` bytes), so the source side
/// of the PSNR comparison is derived exactly the way the encoder saw it.
fn source_luma(frame: &Frame) -> Vec<u8> {
    let plane_size = (frame.width * frame.height) as usize;
    frame_to_nv12(frame)[..plane_size].to_vec()
}

/// Minimum number of encoder output messages this test still accepts as "the encoder worked":
/// below this, something is actually wrong with the encoder, not just CBR rate control
/// skipping an occasional frame.
const MIN_ENCODED_MESSAGES: usize = 25;

#[test]
fn decoded_output_matches_the_source_above_the_psnr_threshold() {
    let mut encoder = open_or_fail_loudly();
    let mut decoder = Mf264Decoder::new(WIDTH, HEIGHT);

    let plane_size = (WIDTH * HEIGHT) as usize;
    let mut source_lumas = Vec::with_capacity(FRAMES);
    let mut encoded_messages = Vec::with_capacity(FRAMES);

    for n in 0..FRAMES {
        let frame = synthetic_frame(n);
        source_lumas.push(source_luma(&frame));
        encoded_messages.extend(encoder.encode(&frame).expect("encode"));
    }
    let before_flush = encoded_messages.len();
    // The software H.264 encoder MFT holds a few frames' worth of internal latency; without an
    // explicit flush those last frames never reach `encode`'s return value at all (the bug
    // this test and `MediaFoundationEncoder::flush` exist to catch: 30 submitted, 25 out).
    let flushed = encoder.flush().expect("flush");
    let after_flush_count = flushed.len();
    encoded_messages.extend(flushed);
    eprintln!(
        "submitted {FRAMES} frames; encoder emitted {before_flush} messages before flush, \
         {after_flush_count} more after flushing, {} total",
        encoded_messages.len()
    );
    assert!(
        encoded_messages.len() >= MIN_ENCODED_MESSAGES,
        "encoder emitted only {} messages for {FRAMES} submitted frames (even after flushing), \
         expected at least {MIN_ENCODED_MESSAGES}",
        encoded_messages.len()
    );

    let mut decoded_frames = Vec::with_capacity(encoded_messages.len());
    for message in &encoded_messages {
        decoded_frames.extend(decoder.feed(message.as_bytes()));
    }
    decoded_frames.extend(decoder.drain());
    eprintln!(
        "decoded {} frames from {} encoded messages",
        decoded_frames.len(),
        encoded_messages.len()
    );
    assert_eq!(
        decoded_frames.len(),
        encoded_messages.len(),
        "decoded frame count must match the number of encoded access units once the decoder \
         has been drained (got {} decoded for {} encoded)",
        decoded_frames.len(),
        encoded_messages.len()
    );

    // When the encoder legitimately emits fewer messages than source frames (CBR rate control
    // skipping a frame, for instance), there is no per-message record of which source frame it
    // started from; the only thing this test can still check is that the kept messages decode
    // correctly, in their original order, against the same-indexed prefix of source frames.
    // `zip` naturally compares exactly that many pairs and no more.
    let mut compared = 0usize;
    for (n, (source_y, decoded)) in source_lumas.iter().zip(&decoded_frames).enumerate() {
        assert!(
            decoded.len() >= plane_size,
            "frame {n}: decoded NV12 buffer is {} bytes, smaller than the {plane_size} byte Y plane",
            decoded.len()
        );
        let decoded_y = &decoded[..plane_size];
        let value = psnr(source_y, decoded_y);
        assert!(
            value >= PSNR_THRESHOLD_DB,
            "frame {n}: PSNR {value:.2} dB is below the {PSNR_THRESHOLD_DB} dB threshold"
        );
        compared += 1;
    }
    eprintln!("compared PSNR for {compared} frame(s) in order");
}
