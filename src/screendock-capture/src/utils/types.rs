//! Types of the capture crate's configuration sections: the capture and virtual monitor settings
//! and the enums they use.

use serde::Deserialize;

use screendock_link::utils::types::EdidSource;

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
