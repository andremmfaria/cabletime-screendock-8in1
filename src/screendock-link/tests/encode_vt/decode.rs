//! Decodes the encoder's Annex-B output for the PSNR check in `videotoolbox.rs`, using the
//! `ffmpeg` command line tool rather than a hand-built `VTDecompressionSession`: the
//! `macos-encode-vt` CI job installs `ffmpeg` with `brew` specifically for this, mirroring how
//! the `encode-ffmpeg` tests already decode their own output on Linux (see
//! `tests/encode/ffmpeg.rs`). `cfg(target_os = "macos")` only (gated by `main.rs`'s `mod`
//! declaration).
//!
//! Unlike the Linux `encode-ffmpeg` tests, this does not skip when `ffmpeg` is missing: CI is
//! the only feedback loop for this module, and the job that runs it always installs `ffmpeg`
//! first, so a missing binary here means the job itself is broken, not that the check should
//! be silently skipped.

use std::process::Command;

/// Decodes one Annex-B H.264 stream (every encoded message concatenated, in order) back to its
/// Y (luma) plane only, one `width * height` byte chunk per decoded frame, in decode order.
pub fn decode_annex_b_to_luma_planes(annex_b: &[u8], width: u32, height: u32) -> Vec<Vec<u8>> {
    let dir = tempfile::tempdir().expect("create a temp dir for the encoded stream");
    let path = dir.path().join("out.h264");
    std::fs::write(&path, annex_b).expect("write the encoded Annex-B stream to a temp file");

    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&path)
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "could not run ffmpeg to decode the VideoToolbox output ({e}); the \
                 macos-encode-vt CI job must install it with brew before running this test"
            )
        });
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "ffmpeg decode reported: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let plane_size = (width * height) as usize;
    assert_eq!(
        output.stdout.len() % plane_size,
        0,
        "ffmpeg produced {} bytes, not a multiple of the {plane_size} byte Y plane",
        output.stdout.len()
    );
    output
        .stdout
        .chunks(plane_size)
        .map(|chunk| chunk.to_vec())
        .collect()
}
