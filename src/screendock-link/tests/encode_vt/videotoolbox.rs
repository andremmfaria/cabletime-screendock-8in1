//! Encodes synthetic frames with the real VideoToolbox H.264 compression session and checks
//! the shape of the output: the first message is a keyframe bundle carrying SPS and PPS, and
//! every message is non-empty Annex-B. `cfg(target_os = "macos")` only (gated by `main.rs`'s
//! `mod` declaration), so this never runs on the Linux or Windows cross-checks.
//!
//! If no compression session can be created at all, this fails loudly with the `OSStatus` the
//! session create call returned, rather than silently passing: a `macos-latest` runner always
//! has at least the software H.264 encoder available.
//!
//! A full decode of the produced stream and a PSNR check against the source frames is tracked
//! as P-001-T53 (see `docs/project/plans/P-001-hub/remaining-tasks.md`); this test only checks
//! the message shape and the parameter sets.

use screendock_link::adapters::encode::videotoolbox::VideoToolboxEncoder;
use screendock_link::ports::encode::{Encoder, EncoderSettings, VideoMessage};
use screendock_link::ports::frame_source::{Frame, PixelFormat};
use screendock_link::protocol::annexb::split_nals;
use screendock_link::protocol::display::{DisplayGeometry, Orientation};
use screendock_link::utils::config::X264Preset;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FRAMES: usize = 30;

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

/// A moving gradient, matching the pattern the `encode-ffmpeg` and `encode-mf` tests use.
fn synthetic_frame(n: usize) -> Frame {
    let stride = WIDTH as usize * 4;
    let mut data = vec![0u8; stride * HEIGHT as usize];
    for y in 0..HEIGHT as usize {
        for x in 0..WIDTH as usize {
            let at = y * stride + x * 4;
            data[at] = ((x + n * 8) % 256) as u8;
            data[at + 1] = ((y + n * 4) % 256) as u8;
            data[at + 2] = ((x + y) % 256) as u8;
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
