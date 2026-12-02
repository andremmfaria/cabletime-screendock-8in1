//! Types of the daemon's utils layer: the aggregate configuration, the sections only the
//! daemon reads and the config errors.

use std::path::PathBuf;

use serde::Deserialize;
use thiserror::Error;

use screendock_link::utils::types::{
    ControlConfig, DeviceConfig, DisplayConfig, EdidSource, EncodeConfig,
};

/// Subdirectory name used under both `$XDG_CONFIG_HOME` and `/etc` for this daemon's config.
pub(super) const CONFIG_DIR_NAME: &str = "screendockd";

/// Config file name, consistent across every resolved location.
pub(super) const CONFIG_FILE_NAME: &str = "screendock_cfg.toml";

/// Environment variable that, if set, overrides every other resolution step.
pub(super) const CONFIG_PATH_ENV_VAR: &str = "SCREENDOCK_CONFIG_PATH";

/// System-wide fallback config path, as shipped by the `.deb`/`.rpm` packaging asset lists.
pub(super) const SYSTEM_CONFIG_PATH: &str = "/etc/screendockd/screendock_cfg.toml";

/// Whether the dock shows a copy of an existing screen or its own monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Capture an existing screen or region and scale it to the dock.
    #[default]
    Mirror,
    /// Create a virtual monitor for the dock and capture exactly that monitor.
    Extend,
}

/// Where the virtual monitor sits relative to its anchor output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Placement {
    #[default]
    #[serde(rename = "right-of")]
    RightOf,
    #[serde(rename = "left-of")]
    LeftOf,
    #[serde(rename = "above")]
    Above,
    #[serde(rename = "below")]
    Below,
    /// At the configured `x` and `y`.
    #[serde(rename = "at")]
    At,
}

/// Which Wayland mechanism provides the virtual monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaylandBackend {
    /// Pick by the compositor: Mutter on GNOME, wlroots headless output on sway, else the portal.
    #[default]
    Auto,
    Mutter,
    Portal,
    Wlroots,
}

/// Which capture backend to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureBackendChoice {
    /// Follow the detected session type (`$XDG_SESSION_TYPE`, `$WAYLAND_DISPLAY`, `$DISPLAY`).
    #[default]
    Auto,
    /// XShm capture of an X11 display.
    X11,
    /// xdg-desktop-portal ScreenCast over PipeWire (needs the `capture-wayland` build feature).
    Wayland,
}

/// Screen capture settings. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CaptureConfig {
    /// Backend selection; `auto` follows the detected session.
    pub backend: CaptureBackendChoice,
    /// X11 display to capture, for example `":0"`. Unset means `$DISPLAY`.
    pub x11_display: Option<String>,
    /// Capture frame rate. Zero captures as fast as the backend allows.
    pub fps: u32,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            backend: CaptureBackendChoice::Auto,
            x11_display: None,
            fps: 25,
        }
    }
}

/// What the daemon does when the virtual monitor cannot be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FallbackPolicy {
    /// Continue in mirror mode and report the reason.
    #[default]
    Mirror,
    /// End startup with an error.
    Fail,
}

/// Virtual monitor settings. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct VirtualDisplayConfig {
    /// `mirror` captures an existing screen; `extend` creates a monitor for the dock.
    pub mode: DisplayMode,
    /// Where the monitor sits relative to `anchor`.
    pub placement: Placement,
    /// Output name the placement is relative to, or `primary`.
    pub anchor: String,
    /// Monitor position when `placement` is `at`.
    pub x: i32,
    pub y: i32,
    /// Monitor name; empty selects the name from the dock's EDID, else `ScreenDock`.
    pub name: String,
    /// What to do when the monitor cannot be created.
    pub fallback: FallbackPolicy,
    /// Wayland mechanism that provides the monitor.
    pub wayland_backend: WaylandBackend,
    /// Follow size, rotation and position changes made outside the daemon.
    pub follow_system_changes: bool,
    /// Where the monitor's identity data comes from.
    pub edid: EdidSource,
    /// Restore the previous layout when the daemon exits.
    pub restore_on_exit: bool,
}

impl Default for VirtualDisplayConfig {
    fn default() -> Self {
        Self {
            mode: DisplayMode::Mirror,
            placement: Placement::RightOf,
            anchor: "primary".into(),
            x: 0,
            y: 0,
            name: String::new(),
            fallback: FallbackPolicy::Mirror,
            wayland_backend: WaylandBackend::Auto,
            follow_system_changes: true,
            edid: EdidSource::Dock,
            restore_on_exit: true,
        }
    }
}

/// Daemon-level runtime settings.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DaemonConfig {
    /// Default log level (`"trace"`/`"debug"`/`"info"`/`"warn"`/`"error"`), used by
    /// `utils::logging::init_logging` unless overridden by the `RUST_LOG` environment variable.
    pub log_level: String,
    /// Heartbeat tick interval for the MI_00 control channel, in milliseconds.
    pub heartbeat_interval_ms: u64,
}

/// Top-level daemon configuration, deserialized directly from `screendock_cfg.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Config {
    pub display: DisplayConfig,
    #[serde(default)]
    pub capture: CaptureConfig,
    #[serde(default)]
    pub encode: EncodeConfig,
    #[serde(default)]
    pub virtual_display: VirtualDisplayConfig,
    #[serde(default)]
    pub control: ControlConfig,
    pub daemon: DaemonConfig,
    pub device: DeviceConfig,
}

/// Errors from resolving or loading the config file.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// None of the four resolution steps found an existing file.
    #[error(
        "no config file found: checked ${CONFIG_PATH_ENV_VAR}, $XDG_CONFIG_HOME/{CONFIG_DIR_NAME}/{CONFIG_FILE_NAME}, {SYSTEM_CONFIG_PATH}, and the repo-root dev path"
    )]
    NotFound,
    /// The resolved file existed but couldn't be read.
    #[error("couldn't read config file {path:?}: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The resolved file's contents weren't valid TOML matching `Config`'s shape.
    #[error("couldn't parse config file {path:?} as TOML: {source}")]
    InvalidToml {
        path: PathBuf,
        source: toml::de::Error,
    },
}
