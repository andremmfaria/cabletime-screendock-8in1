//! Types of the utils layer: the configuration sections the link crate reads, plus the plain
//! value types shared by several layers (picture size newtypes).

use serde::Deserialize;

/// Picture width in pixels, as carried in header bytes 8..11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelWidth(pub u32);

/// Picture height in pixels, as carried in header bytes 12..15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelHeight(pub u32);

/// Picture size carried in the header of a video message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureSize {
    pub width: PixelWidth,
    pub height: PixelHeight,
}

impl PictureSize {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: PixelWidth(width),
            height: PixelHeight(height),
        }
    }

    /// The size field values of a control message: both zero.
    pub fn zero() -> Self {
        Self::new(0, 0)
    }
}

/// Display/capture target settings.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DisplayConfig {
    /// Target capture/output width in pixels.
    pub width: u32,
    /// Target capture/output height in pixels.
    pub height: u32,
    /// `"landscape"` or `"portrait"`.
    pub orientation: String,
}

/// libx264 speed preset. Slower presets spend more CPU for better quality at one bit rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum X264Preset {
    Ultrafast,
    Superfast,
    Veryfast,
    Faster,
    Fast,
    Medium,
}

/// H.264 encoder settings. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct EncodeConfig {
    /// libx264 preset.
    pub preset: X264Preset,
    /// Apply libx264's `zerolatency` tune (no lookahead, no frame delay).
    pub tune_zerolatency: bool,
    /// Target bit rate in kilobits per second. It is also the VBV maximum rate.
    pub bitrate_kbps: u32,
    /// Frames between keyframes.
    pub keyframe_interval: u32,
    /// VBV buffer size in milliseconds of `bitrate_kbps`. It bounds how large one frame can
    /// get, keyframes included. 0 turns the VBV cap off.
    pub vbv_buffer_ms: u32,
}

/// Where the virtual monitor's identity data comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdidSource {
    /// The dock's own EDID, with synthetic values when the dock sent none.
    #[default]
    Dock,
    /// Always synthetic values.
    Synthetic,
}

/// Control socket settings. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ControlConfig {
    /// Serve the control socket while the daemon runs.
    pub enabled: bool,
    /// Socket path; empty selects `$XDG_RUNTIME_DIR/screendockd/control.sock`.
    pub socket: String,
}

/// Device identification override, for testing against a non-standard hidraw setup without
/// recompiling.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceConfig {
    /// Lowercase hex USB vendor ID, overriding `discovery::VENDOR_ID_HEX`.
    pub vendor_id_hex: String,
    /// Lowercase hex USB product ID, overriding `discovery::PRODUCT_ID_HEX`.
    pub product_id_hex: String,
}

/// Environment variable `tracing-subscriber`'s `EnvFilter` reads for a level override - the
/// same `RUST_LOG` convention `log`/`env_logger` users already expect, so this isn't a new
/// environment variable to document.
pub(super) const LOG_LEVEL_ENV_VAR: &str = "RUST_LOG";

impl Default for EncodeConfig {
    fn default() -> Self {
        Self {
            preset: X264Preset::Ultrafast,
            tune_zerolatency: true,
            bitrate_kbps: 4000,
            keyframe_interval: 50,
            vbv_buffer_ms: 100,
        }
    }
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            socket: String::new(),
        }
    }
}
