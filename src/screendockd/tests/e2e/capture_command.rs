//! The `capture` subcommand: it writes numbered PNG files of the captured screen.

use std::process::Command;

use crate::support::{require_xvfb, Painter, HEIGHT, WIDTH};

#[test]
fn capture_subcommand_writes_png_files() {
    let Some(xvfb) = require_xvfb() else { return };
    let painter = Painter::connect(&xvfb.display);
    painter.fill(0x0000_00ff, 0, 0, WIDTH, HEIGHT);
    painter.sync();

    let out = tempfile::tempdir().unwrap();
    let config = format!(
        "{}/../../config/screendock_cfg.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let status = Command::new(env!("CARGO_BIN_EXE_screendockd"))
        .args([
            "--config",
            &config,
            "capture",
            "--frames",
            "2",
            "--backend",
            "x11",
            "--out-dir",
        ])
        .arg(out.path())
        .env("DISPLAY", &xvfb.display)
        .env_remove("WAYLAND_DISPLAY")
        .status()
        .expect("run screendockd capture");
    assert!(status.success());

    for name in ["frame-0000.png", "frame-0001.png"] {
        let decoder = png::Decoder::new(std::fs::File::open(out.path().join(name)).unwrap());
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(
            (info.width, info.height),
            (u32::from(WIDTH), u32::from(HEIGHT))
        );
        assert_eq!(&buf[..3], &[0, 0, 255], "{name} first pixel should be blue");
    }
}
