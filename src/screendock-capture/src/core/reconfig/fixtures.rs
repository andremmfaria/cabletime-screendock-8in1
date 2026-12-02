//! Settings the unit tests of the layers above share, built without reading a file.

use super::types::{LiveSettings, LiveSources};
use screendock_link::utils::config::DisplayConfig;

/// The live settings of the shipped config file. The file states the defaults of the capture,
/// encode and virtual display sections and the panel size, so the sources are written out here.
pub(crate) fn shipped_settings() -> LiveSettings {
    LiveSettings::from_sources(include!("../../../tests/fixtures/shipped_sources.expr")).unwrap()
}
