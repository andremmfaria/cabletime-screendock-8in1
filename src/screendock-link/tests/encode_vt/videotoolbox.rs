//! Encodes synthetic frames with the real VideoToolbox H.264 compression session and checks
//! the shape of the output: the first message is a keyframe bundle carrying SPS and PPS, and
//! every message is non-empty Annex-B. `cfg(target_os = "macos")` only (gated by `main.rs`'s
//! `mod` declaration), so this never runs on the Linux or Windows cross-checks.
//!
//! If no compression session can be created at all, this fails loudly with the `OSStatus` the
//! session create call returned, rather than silently passing: a `macos-latest` runner always
//! has at least the software H.264 encoder available.
//!
//! A decode of the produced stream with `ffmpeg` and a PSNR check against the source frames,
//! on the Y plane, lives in `decoded_output_matches_the_source_above_the_psnr_threshold` below
//! (decoder helper in `decode.rs`, the pure PSNR arithmetic in
//! `screendock_link::adapters::encode::common::psnr`).

use screendock_link::adapters::encode::common::nv12::frame_to_nv12;
use screendock_link::adapters::encode::common::psnr::psnr;
use screendock_link::adapters::encode::videotoolbox::VideoToolboxEncoder;
use screendock_link::ports::encode::{Encoder, EncoderSettings, VideoMessage};
use screendock_link::ports::frame_source::{Frame, PixelFormat};
use screendock_link::protocol::annexb::split_nals;
use screendock_link::protocol::display::{DisplayGeometry, Orientation};
use screendock_link::utils::config::X264Preset;

use crate::decode::decode_annex_b_to_luma_planes;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FRAMES: usize = 30;
/// 30 dB is the usual "visibly compressed but not broken" floor PSNR literature uses for lossy
/// video; see `tests/encode_mf/media_foundation.rs`'s identical constant for the full
/// reasoning, which applies the same way here.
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
        // Not read by the VideoToolbox path (it has no libx264 preset concept); the field is
        // part of the shared `EncoderSettings` every encoder adapter takes.
        preset: X264Preset::Ultrafast,
        zerolatency: true,
        vbv_buffer_ms: 200,
    }
}

/// A moving gradient (matching the pattern the `encode-ffmpeg` tests use) plus a static block
/// of fixed color in the top-left corner that never changes across frames, so the decode and
/// PSNR check exercises both real motion and content the encoder should reproduce exactly;
/// mirrors `tests/encode_mf/media_foundation.rs`'s generator exactly.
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

/// The Y plane of `frame`, using the same BT.601 conversion the encoder's own NV12 input uses
/// (`frame_to_nv12`'s luma plane is the first `width * height` bytes), so the source side of
/// the PSNR comparison is derived exactly the way the encoder saw it.
fn source_luma(frame: &Frame) -> Vec<u8> {
    let plane_size = (frame.width * frame.height) as usize;
    frame_to_nv12(frame)[..plane_size].to_vec()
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

fn open_or_fail_loudly() -> VideoToolboxEncoder {
    VideoToolboxEncoder::new(settings()).unwrap_or_else(|e| {
        panic!("could not create a VideoToolbox compression session on this host: {e}")
    })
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

/// Counts messages that carry a VCL NAL (type 1, a non-IDR slice, or type 5, an IDR slice):
/// one access unit's worth of picture data. A keyframe's SPS/PPS may travel in their own
/// message rather than bundled with the IDR slice, so the raw message count is not an access
/// unit count; this is.
fn count_access_units(messages: &[VideoMessage]) -> usize {
    messages
        .iter()
        .filter(|m| nal_types(m).iter().any(|&t| t == 1 || t == 5))
        .count()
}

/// Encodes 30 frames, flushes, decodes the resulting Annex-B stream with `ffmpeg` (see
/// `decode.rs`) and checks the decoded output's Y plane against the source frames with PSNR.
/// Catches the same class of bug a missing flush produced on the Media Foundation side: the
/// session holding frames back internally with no way for a caller to recover them.
#[test]
fn decoded_output_matches_the_source_above_the_psnr_threshold() {
    let mut encoder = open_or_fail_loudly();

    let mut source_lumas = Vec::with_capacity(FRAMES);
    let mut encoded_messages = Vec::with_capacity(FRAMES);
    for n in 0..FRAMES {
        let frame = synthetic_frame(n);
        source_lumas.push(source_luma(&frame));
        encoded_messages.extend(encoder.encode(&frame).expect("encode"));
    }
    let before_flush = encoded_messages.len();
    let flushed = encoder.flush().expect("flush");
    let after_flush_count = flushed.len();
    encoded_messages.extend(flushed);
    let access_units = count_access_units(&encoded_messages);
    eprintln!(
        "submitted {FRAMES} frames; encoder emitted {before_flush} messages before flush, \
         {after_flush_count} more after flushing, {} total, {access_units} access units",
        encoded_messages.len()
    );
    assert_eq!(
        access_units, FRAMES,
        "encoder produced {access_units} access units (messages carrying a VCL NAL) for \
         {FRAMES} submitted frames, even after flushing; expected exactly {FRAMES}"
    );

    let mut annex_b = Vec::new();
    for message in &encoded_messages {
        annex_b.extend_from_slice(message.as_bytes());
    }
    let decoded_frames = decode_annex_b_to_luma_planes(&annex_b, WIDTH, HEIGHT);
    eprintln!(
        "decoded {} frames from {access_units} access units",
        decoded_frames.len()
    );
    assert_eq!(
        decoded_frames.len(),
        access_units,
        "decoded frame count must match the number of access units (got {} decoded for {} \
         access units)",
        decoded_frames.len(),
        access_units
    );

    // access_units == FRAMES == source_lumas.len() (asserted above), so this zips exactly one
    // decoded frame against the source frame it started from, in order.
    let plane_size = (WIDTH * HEIGHT) as usize;
    let mut compared = 0usize;
    for (n, (source_y, decoded)) in source_lumas.iter().zip(&decoded_frames).enumerate() {
        assert_eq!(
            decoded.len(),
            plane_size,
            "frame {n}: decoded Y plane is {} bytes, expected {plane_size}",
            decoded.len()
        );
        let value = psnr(source_y, decoded);
        assert!(
            value >= PSNR_THRESHOLD_DB,
            "frame {n}: PSNR {value:.2} dB is below the {PSNR_THRESHOLD_DB} dB threshold"
        );
        compared += 1;
    }
    eprintln!("compared PSNR for {compared} frame(s) in order");
}
