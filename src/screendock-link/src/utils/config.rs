//! Configuration sections the link crate reads. The aggregate file and its loading belong to
//! the program that owns the config file.

pub use super::types::{
    ControlConfig, DeviceConfig, DisplayConfig, EdidSource, EncodeConfig, X264Preset,
};

// Encoder settings: the impls of the types the encoder port uses.

impl X264Preset {
    /// The name libx264 knows the preset by.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ultrafast => "ultrafast",
            Self::Superfast => "superfast",
            Self::Veryfast => "veryfast",
            Self::Faster => "faster",
            Self::Fast => "fast",
            Self::Medium => "medium",
        }
    }
}

impl X264Preset {
    /// Parses a preset name as written in the config file.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ultrafast" => Self::Ultrafast,
            "superfast" => Self::Superfast,
            "veryfast" => Self::Veryfast,
            "faster" => Self::Faster,
            "fast" => Self::Fast,
            "medium" => Self::Medium,
            _ => return None,
        })
    }
}
