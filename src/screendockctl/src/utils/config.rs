//! Reads the `[control]` section of the daemon's config file.
//!
//! The client needs only the control socket, so it parses that one section and ignores the rest
//! of the file: a broken `[daemon]` or `[device]` section does not stop it. The file is found in
//! the same order the daemon uses (see `docs/project/reference/dev/configuration.md`): the `SCREENDOCK_CONFIG_PATH`
//! variable, the XDG config home, the system wide file and the file of a source checkout. When
//! no file exists at all, that is not an error: the client falls back to the default socket.

use std::path::{Path, PathBuf};

pub use super::types::{ConfigError, ConfigLocation};
use super::types::{
    ControlSection, CONFIG_DIR_NAME, CONFIG_FILE_NAME, CONFIG_PATH_ENV_VAR, SYSTEM_CONFIG_PATH,
};
use screendock_link::utils::config::ControlConfig;

impl ConfigLocation {
    /// The places of this process: its environment, the user's config home, the system file and
    /// the checkout the binary was built from.
    pub fn current() -> Self {
        Self {
            env_path: std::env::var_os(CONFIG_PATH_ENV_VAR).map(PathBuf::from),
            user_path: dirs::config_dir()
                .map(|dir| dir.join(CONFIG_DIR_NAME).join(CONFIG_FILE_NAME)),
            system_path: PathBuf::from(SYSTEM_CONFIG_PATH),
            dev_path: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("config")
                .join(CONFIG_FILE_NAME),
        }
    }

    /// The first existing file, in the order of the daemon.
    pub fn resolve(&self) -> Option<PathBuf> {
        self.env_path
            .iter()
            .chain(self.user_path.iter())
            .chain([&self.system_path, &self.dev_path])
            .find(|path| path.is_file())
            .cloned()
    }
}

/// Reads the `[control]` section of the file at `path`.
fn load_control(path: &Path) -> Result<ControlConfig, ConfigError> {
    let contents = std::fs::read_to_string(path).map_err(|source| ConfigError::Unreadable {
        path: path.to_path_buf(),
        source,
    })?;
    let section: ControlSection =
        toml::from_str(&contents).map_err(|source| ConfigError::InvalidToml {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(section.control)
}

/// The control settings of the file named by `explicit`, or else of the first file `location`
/// finds. Only a missing file (`ConfigError::NotFound`, which an explicit path never gives)
/// selects the defaults; an unreadable or invalid file is an error.
pub fn control_or_default(
    explicit: Option<&Path>,
    location: &ConfigLocation,
) -> Result<ControlConfig, ConfigError> {
    let path = match explicit {
        Some(path) => Ok(path.to_path_buf()),
        None => location.resolve().ok_or(ConfigError::NotFound),
    };
    match path.and_then(|path| load_control(&path)) {
        Err(ConfigError::NotFound) => Ok(ControlConfig::default()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screendock_link::adapters::control::socket_path;

    fn nowhere(dir: &Path) -> ConfigLocation {
        ConfigLocation {
            env_path: None,
            user_path: Some(dir.join("user.toml")),
            system_path: dir.join("system.toml"),
            dev_path: dir.join("dev.toml"),
        }
    }

    #[test]
    fn without_a_config_file_the_control_socket_defaults_to_the_runtime_directory() {
        let dir = tempfile::tempdir().unwrap();
        let control = control_or_default(None, &nowhere(dir.path())).unwrap();
        assert_eq!(control, ControlConfig::default());
        std::env::set_var("XDG_RUNTIME_DIR", dir.path());
        assert_eq!(
            socket_path(&control),
            Some(dir.path().join("screendockd").join("control.sock"))
        );
    }

    #[test]
    fn a_broken_config_file_is_still_an_error_for_the_control_client() {
        let dir = tempfile::tempdir().unwrap();
        let location = nowhere(dir.path());
        std::fs::write(location.user_path.clone().unwrap(), "[control\nsocket =").unwrap();
        let error = control_or_default(None, &location).unwrap_err();
        assert!(matches!(error, ConfigError::InvalidToml { .. }), "{error}");
    }

    #[test]
    fn an_explicit_config_path_that_cannot_be_read_is_an_error_for_the_control_client() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("absent.toml");
        let error = control_or_default(Some(&missing), &nowhere(dir.path())).unwrap_err();
        assert!(matches!(error, ConfigError::Unreadable { .. }), "{error}");
    }

    #[test]
    fn only_the_control_section_of_the_config_file_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cfg.toml");
        std::fs::write(
            &file,
            "[daemon]\nlog_level = 7\n\n[control]\nenabled = false\nsocket = \"/run/x.sock\"\n",
        )
        .unwrap();
        let control = control_or_default(Some(&file), &nowhere(dir.path())).unwrap();
        assert!(!control.enabled);
        assert_eq!(control.socket, "/run/x.sock");
    }
}
