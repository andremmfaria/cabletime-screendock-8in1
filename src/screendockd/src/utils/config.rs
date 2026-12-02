//! Config loading: a personal/user-specified project convention, binding project-wide.
//!
//! ## Library choice: `serde` + `toml`, not the `config` crate
//!
//! Two real options were evaluated:
//! - **`serde` + `toml`**: simple, idiomatic `Deserialize`-derive loading of a single TOML
//!   file into a plain Rust struct. No source-layering/merging machinery of its own.
//! - **`config` crate**: layered configuration - merges multiple sources (files, env vars,
//!   defaults) with built-in precedence rules and env-var overrides.
//!
//! **Decision: `serde` + `toml`.** This project's resolution order (below) is explicit,
//! hand-written, and already does exactly the kind of override logic the `config` crate would
//! otherwise provide generically (env var > XDG user path > system path > repo-root dev path).
//! Pulling in `config` would mean using it for only the single-file-deserialization half of
//! its job while reimplementing the precedence logic ourselves anyway - redundant dependency
//! weight for a daemon with one config file and one owner. `serde`/`toml` is the simpler,
//! smaller, and more idiomatic choice for "deserialize one TOML file into a struct", which is
//! all this module actually needs.
//!
//! ## Path resolution order (the "repo root vs. installed-system path" wrinkle)
//!
//! A packaged `.deb`/`.rpm` (built by the existing packaging workflow) cannot assume the config
//! lives at a path relative to the compiled binary's `CARGO_MANIFEST_DIR` - that directory only
//! exists in a development checkout, not on a system where the package was installed. Nor can
//! a system package pre-populate every future user's `$XDG_CONFIG_HOME` at install time, since
//! that directory belongs to a specific user account that may not even exist yet when the
//! package is installed. The resolution order below accounts for both constraints explicitly,
//! checked in this order, first match wins:
//!
//! 1. **`SCREENDOCK_CONFIG_PATH` environment variable**, if set - an explicit, unambiguous
//!    override for testing, scripting, or non-standard layouts. Always wins if present.
//! 2. **`$XDG_CONFIG_HOME/screendockd/screendock_cfg.toml`**, defaulting to
//!    `~/.config/screendockd/screendock_cfg.toml` per the XDG Base Directory spec, resolved via
//!    the `dirs` crate rather than hand-rolled `HOME`-env-var string concatenation (`dirs`
//!    handles the XDG spec's defaulting/override rules correctly, including on platforms where
//!    the convention differs). This is the real per-user installed-system path: the existing
//!    `[package.metadata.deb]`/`[package.metadata.generate-rpm]` asset lists in
//!    `src/screendockd/Cargo.toml` ship `deploy/screendockd.service` as a **per-user** systemd
//!    unit (`usr/lib/systemd/user/`), not a system unit - so the natural "installed" config
//!    home is the user's own XDG config dir, not a single shared system file.
//! 3. **`/etc/screendockd/screendock_cfg.toml`** - a system-wide default/template. This exists
//!    specifically because a `.deb`/`.rpm` install happens once, system-wide, at package-install
//!    time, before any particular user account necessarily exists or has ever run the daemon;
//!    the package cannot write into `~/.config` for users it doesn't know about yet. Shipping a
//!    template to `/etc` gives every user a working default until they choose to copy/customize
//!    their own `~/.config/screendockd/screendock_cfg.toml`. This path is wired into the
//!    packaging asset lists in `src/screendockd/Cargo.toml` (both `[package.metadata.deb]` and
//!    `[package.metadata.generate-rpm]`), which now ship `config/screendock_cfg.toml` from the
//!    repo there.
//! 4. **`CARGO_MANIFEST_DIR/../../config/screendock_cfg.toml`** - the repo-root dev-convenience
//!    path, resolving to `<repo root>/config/screendock_cfg.toml` from this crate's location
//!    at `src/screendockd/` (one level below the repo root). Last-resort fallback, only useful
//!    when running straight out of a git checkout with no installed config anywhere.
//!
//! This module is a from-scratch implementation; it has no bearing on and does not reference
//! any decompiled vendor code.

use std::env;
use std::path::PathBuf;

pub use super::types::{
    CaptureBackendChoice, CaptureConfig, Config, ConfigError, ControlConfig, DaemonConfig,
    DeviceConfig, DisplayConfig, DisplayMode, EdidSource, EncodeConfig, FallbackPolicy, Placement,
    VirtualDisplayConfig, WaylandBackend, X264Preset,
};
use super::types::{CONFIG_DIR_NAME, CONFIG_FILE_NAME, CONFIG_PATH_ENV_VAR, SYSTEM_CONFIG_PATH};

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

// Virtual monitor settings: the impls of the types only the daemon reads.

impl DisplayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Extend => "extend",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "mirror" => Some(Self::Mirror),
            "extend" => Some(Self::Extend),
            _ => None,
        }
    }
}

impl Placement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RightOf => "right-of",
            Self::LeftOf => "left-of",
            Self::Above => "above",
            Self::Below => "below",
            Self::At => "at",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "right-of" => Self::RightOf,
            "left-of" => Self::LeftOf,
            "above" => Self::Above,
            "below" => Self::Below,
            "at" => Self::At,
            _ => return None,
        })
    }
}

impl WaylandBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mutter => "mutter",
            Self::Portal => "portal",
            Self::Wlroots => "wlroots",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "mutter" => Self::Mutter,
            "portal" => Self::Portal,
            "wlroots" => Self::Wlroots,
            _ => return None,
        })
    }
}

/// Resolves the config file path per the 4-step order documented at the top of this module,
/// without reading or parsing it. Exposed separately from `load()` so callers/tests can inspect
/// which path would be used without requiring a file to actually exist there.
pub fn resolve_config_path() -> Option<PathBuf> {
    // 1. Explicit environment variable override - always wins if set.
    if let Ok(path) = env::var(CONFIG_PATH_ENV_VAR) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }

    // 2. $XDG_CONFIG_HOME/screendockd/screendock_cfg.toml (default ~/.config/...), via the
    //    `dirs` crate rather than hand-rolled HOME concatenation.
    if let Some(xdg_config_home) = dirs::config_dir() {
        let path = xdg_config_home.join(CONFIG_DIR_NAME).join(CONFIG_FILE_NAME);
        if path.is_file() {
            return Some(path);
        }
    }

    // 3. System-wide default/template, as shipped by the .deb/.rpm packaging.
    let system_path = PathBuf::from(SYSTEM_CONFIG_PATH);
    if system_path.is_file() {
        return Some(system_path);
    }

    // 4. Repo-root dev-convenience path: CARGO_MANIFEST_DIR/../../config/screendock_cfg.toml.
    //    CARGO_MANIFEST_DIR is only set at compile time (baked in via env!), which is fine
    //    since this fallback only makes sense when running a binary built from this checkout.
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dev_path = manifest_dir
        .join("..")
        .join("..")
        .join("config")
        .join(CONFIG_FILE_NAME);
    if dev_path.is_file() {
        return Some(dev_path);
    }

    None
}

/// Loads and parses the config file resolved by `resolve_config_path`.
pub fn load() -> Result<Config, ConfigError> {
    let path = resolve_config_path().ok_or(ConfigError::NotFound)?;
    load_from_path(&path)
}

/// Loads and parses a specific config path directly, bypassing resolution - used by `load()`
/// and directly by tests that want to load a known fixture path.
pub fn load_from_path(path: &std::path::Path) -> Result<Config, ConfigError> {
    let contents = std::fs::read_to_string(path).map_err(|source| ConfigError::Unreadable {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&contents).map_err(|source| ConfigError::InvalidToml {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loads the real repo-root config/screendock_cfg.toml directly (not via resolution, so
    /// this test doesn't depend on environment state) and asserts on its parsed values,
    /// proving the loader and the `Config` struct's shape actually match the shipped file.
    #[test]
    fn loads_repo_root_config_and_matches_expected_values() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_root_config = manifest_dir
            .join("..")
            .join("..")
            .join("config")
            .join(CONFIG_FILE_NAME);

        let config = load_from_path(&repo_root_config).unwrap();

        assert_eq!(config.display.width, 1280);
        assert_eq!(config.display.height, 720);
        assert_eq!(config.display.orientation, "landscape");
        assert_eq!(config.capture.backend, CaptureBackendChoice::Auto);
        assert_eq!(config.capture.x11_display, None);
        assert_eq!(config.encode, EncodeConfig::default());
        assert_eq!(config.capture.fps, 25);
        assert_eq!(config.daemon.log_level, "info");
        assert_eq!(config.daemon.heartbeat_interval_ms, 1000);
        assert_eq!(config.device.vendor_id_hex, "1de1");
        assert_eq!(config.device.product_id_hex, "f201");
        assert_eq!(config.virtual_display, VirtualDisplayConfig::default());
        assert_eq!(config.control, ControlConfig::default());
    }

    const MINIMAL: &str = "[display]\nwidth = 1\nheight = 2\norientation = \"landscape\"\n\
                           [daemon]\nlog_level = \"info\"\nheartbeat_interval_ms = 1000\n\
                           [device]\nvendor_id_hex = \"1de1\"\nproduct_id_hex = \"f201\"\n";

    #[test]
    fn virtual_display_and_control_sections_default_when_absent() {
        let config: Config = toml::from_str(MINIMAL).unwrap();
        let virtual_display = &config.virtual_display;
        assert_eq!(virtual_display.mode, DisplayMode::Mirror);
        assert_eq!(virtual_display.placement, Placement::RightOf);
        assert_eq!(virtual_display.anchor, "primary");
        assert_eq!((virtual_display.x, virtual_display.y), (0, 0));
        assert_eq!(virtual_display.name, "");
        assert_eq!(virtual_display.fallback, FallbackPolicy::Mirror);
        assert_eq!(virtual_display.wayland_backend, WaylandBackend::Auto);
        assert!(virtual_display.follow_system_changes);
        assert_eq!(virtual_display.edid, EdidSource::Dock);
        assert!(virtual_display.restore_on_exit);
        assert!(config.control.enabled);
        assert_eq!(config.control.socket, "");
    }

    #[test]
    fn virtual_display_and_control_sections_parse_overrides() {
        let text = format!(
            "{MINIMAL}[virtual_display]\nmode = \"extend\"\nplacement = \"left-of\"\nanchor = \"HDMI-1\"\n\
             x = -5\ny = 7\nname = \"Dock\"\nfallback = \"fail\"\nwayland_backend = \"wlroots\"\n\
             follow_system_changes = false\nedid = \"synthetic\"\nrestore_on_exit = false\n\
             [control]\nenabled = false\nsocket = \"/tmp/c.sock\"\n"
        );
        let config: Config = toml::from_str(&text).unwrap();
        let virtual_display = &config.virtual_display;
        assert_eq!(virtual_display.mode, DisplayMode::Extend);
        assert_eq!(virtual_display.placement, Placement::LeftOf);
        assert_eq!(virtual_display.anchor, "HDMI-1");
        assert_eq!((virtual_display.x, virtual_display.y), (-5, 7));
        assert_eq!(virtual_display.name, "Dock");
        assert_eq!(virtual_display.fallback, FallbackPolicy::Fail);
        assert_eq!(virtual_display.wayland_backend, WaylandBackend::Wlroots);
        assert!(!virtual_display.follow_system_changes);
        assert_eq!(virtual_display.edid, EdidSource::Synthetic);
        assert!(!virtual_display.restore_on_exit);
        assert!(!config.control.enabled);
        assert_eq!(config.control.socket, "/tmp/c.sock");
    }

    #[test]
    fn unknown_virtual_display_values_are_config_errors() {
        for bad in [
            "mode = \"clone\"",
            "placement = \"beside\"",
            "wayland_backend = \"kwin\"",
            "fallback = \"retry\"",
            "edid = \"off\"",
        ] {
            let text = format!("{MINIMAL}[virtual_display]\n{bad}\n");
            assert!(toml::from_str::<Config>(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn env_var_override_takes_precedence_over_everything_else() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_root_config = manifest_dir
            .join("..")
            .join("..")
            .join("config")
            .join(CONFIG_FILE_NAME);

        // Serialized access to the shared process environment variable: Rust runs tests in
        // parallel threads within one process, so this test sets and clears the var around its
        // own assertion to avoid leaking state into other tests.
        env::set_var(CONFIG_PATH_ENV_VAR, &repo_root_config);
        let resolved = resolve_config_path();
        env::remove_var(CONFIG_PATH_ENV_VAR);

        assert_eq!(resolved, Some(repo_root_config));
    }

    #[test]
    fn capture_section_is_optional_and_parses_overrides() {
        let base = "[display]\nwidth = 1\nheight = 2\norientation = \"landscape\"\n\
                    [daemon]\nlog_level = \"info\"\nheartbeat_interval_ms = 1000\n\
                    [device]\nvendor_id_hex = \"1de1\"\nproduct_id_hex = \"f201\"\n";
        let without: Config = toml::from_str(base).unwrap();
        assert_eq!(without.capture, CaptureConfig::default());

        let with: Config = toml::from_str(&format!(
            "{base}[capture]\nbackend = \"x11\"\nx11_display = \":7\"\nfps = 10\n"
        ))
        .unwrap();
        assert_eq!(with.capture.backend, CaptureBackendChoice::X11);
        assert_eq!(with.capture.x11_display.as_deref(), Some(":7"));
        assert_eq!(with.capture.fps, 10);
    }

    #[test]
    fn missing_file_reports_unreadable() {
        let err = load_from_path(std::path::Path::new(
            "/nonexistent/screendockd/screendock_cfg.toml",
        ))
        .unwrap_err();
        match err {
            ConfigError::Unreadable { .. } => {}
            other => panic!("expected Unreadable, got {other:?}"),
        }
    }

    #[test]
    fn encode_section_accepts_the_tuning_knobs_and_rejects_unknown_presets() {
        let full = r#"
[display]
width = 1280
height = 720
orientation = "landscape"
[capture]
backend = "auto"
fps = 25
[daemon]
log_level = "info"
heartbeat_interval_ms = 1000
[device]
vendor_id_hex = "1de1"
product_id_hex = "f201"
[encode]
preset = "veryfast"
tune_zerolatency = false
bitrate_kbps = 2500
keyframe_interval = 25
vbv_buffer_ms = 0
"#;
        let config: Config = toml::from_str(full).unwrap();
        assert_eq!(config.encode.preset, X264Preset::Veryfast);
        assert!(!config.encode.tune_zerolatency);
        assert_eq!(config.encode.bitrate_kbps, 2500);
        assert_eq!(config.encode.keyframe_interval, 25);
        assert_eq!(config.encode.vbv_buffer_ms, 0);
        let bad = full.replace("veryfast", "turbo");
        assert!(toml::from_str::<Config>(&bad).is_err());
    }
}
