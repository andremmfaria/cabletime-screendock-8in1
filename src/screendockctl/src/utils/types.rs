//! Types of the control client's configuration: where the file is looked for and what can go
//! wrong reading it.

use std::path::PathBuf;

use serde::Deserialize;
use thiserror::Error;

use screendock_link::utils::config::ControlConfig;

/// Directory of the daemon's config file under the XDG config home.
pub(super) const CONFIG_DIR_NAME: &str = "screendockd";
/// File name of the daemon's config file.
pub(super) const CONFIG_FILE_NAME: &str = "screendock_cfg.toml";
/// Environment variable that names the config file.
pub(super) const CONFIG_PATH_ENV_VAR: &str = "SCREENDOCK_CONFIG_PATH";
/// System wide config file shipped by the packages.
pub(super) const SYSTEM_CONFIG_PATH: &str = "/etc/screendockd/screendock_cfg.toml";

/// The places the daemon's config file is looked for, in order. Each is a field so a test can
/// point them at paths that do not exist.
#[derive(Debug, Clone)]
pub struct ConfigLocation {
    /// The file named by `SCREENDOCK_CONFIG_PATH`.
    pub env_path: Option<PathBuf>,
    /// The file under the XDG config home.
    pub user_path: Option<PathBuf>,
    /// The system wide file.
    pub system_path: PathBuf,
    /// The file of a source checkout.
    pub dev_path: PathBuf,
}

/// The one section the control client reads; every other section of the file is ignored.
#[derive(Debug, Default, Deserialize)]
pub(super) struct ControlSection {
    #[serde(default)]
    pub(super) control: ControlConfig,
}

/// Errors from resolving or reading the config file.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// None of the places holds a file.
    #[error(
        "no config file found: checked ${CONFIG_PATH_ENV_VAR}, $XDG_CONFIG_HOME/{CONFIG_DIR_NAME}/{CONFIG_FILE_NAME}, {SYSTEM_CONFIG_PATH}, and the repo-root dev path"
    )]
    NotFound,
    /// The file exists but cannot be read.
    #[error("couldn't read config file {path:?}: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The file is not valid TOML, or its `[control]` section has the wrong shape.
    #[error("couldn't parse config file {path:?} as TOML: {source}")]
    InvalidToml {
        path: PathBuf,
        source: toml::de::Error,
    },
}
