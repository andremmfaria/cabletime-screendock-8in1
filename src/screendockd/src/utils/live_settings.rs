//! The live settings a config file describes.

use screendock_capture::core::reconfig::{LiveSettings, LiveSources, SettingsError};

use super::types::Config;

impl TryFrom<&Config> for LiveSettings {
    type Error = SettingsError;

    fn try_from(config: &Config) -> Result<Self, Self::Error> {
        Self::from_sources(LiveSources {
            display: config.display.clone(),
            capture: config.capture.clone(),
            encode: config.encode.clone(),
            virtual_display: config.virtual_display.clone(),
        })
    }
}
