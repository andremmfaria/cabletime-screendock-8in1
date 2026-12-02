//! The shipped config file builds the live settings the capture tests assume.

use screendock_capture::core::reconfig::{LiveSettings, LiveSources};
use screendock_link::utils::config::DisplayConfig;
use screendockd::utils::config::load_from_path;

fn shipped() -> LiveSettings {
    LiveSettings::from_sources(include!(
        "../../../screendock-capture/tests/fixtures/shipped_sources.expr"
    ))
    .unwrap()
}

#[test]
fn the_repo_config_file_builds_the_sources_the_capture_tests_assume() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/screendock_cfg.toml");
    let from_file = LiveSettings::try_from(&load_from_path(&path).unwrap()).unwrap();
    assert_eq!(from_file, shipped());
}
