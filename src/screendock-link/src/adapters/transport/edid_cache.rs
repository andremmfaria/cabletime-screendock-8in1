//! The dock EDID cache: one file in the state directory, written atomically.
//!
//! On `cfg(unix)` the directory and file get owner-only permissions (0700/0600), matching
//! every other state file this crate writes. On `cfg(windows)` the per-user directory under
//! `%LOCALAPPDATA%` already restricts access to the owning user through its inherited ACL, so
//! no extra permission call is made there - there is no Windows equivalent of a Unix file mode
//! this module would otherwise set.

use std::fs;
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub use super::types::FileEdidStore;
use super::types::MAX_CACHED_EDID;
use crate::ports::transport::EdidStore;

/// The cache file below the user's state directory: `$XDG_STATE_HOME` (else `~/.local/state`)
/// on `cfg(unix)`, `%LOCALAPPDATA%` on `cfg(windows)`.
#[cfg(unix)]
pub fn default_path() -> Option<PathBuf> {
    dirs::state_dir().map(|dir| dir.join("screendockd").join("dock-edid.bin"))
}

/// See [`default_path`] above; `dirs::data_local_dir` resolves to `%LOCALAPPDATA%` on Windows,
/// which is the state-like per-user directory the platform itself expects local app data in -
/// there is no separate "state" directory convention on Windows the way XDG defines one.
#[cfg(windows)]
pub fn default_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("screendockd").join("dock-edid.bin"))
}

impl FileEdidStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl EdidStore for FileEdidStore {
    fn load(&self) -> Option<Vec<u8>> {
        let meta = fs::metadata(&self.path).ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_CACHED_EDID {
            return None;
        }
        fs::read(&self.path).ok()
    }

    fn save(&self, bytes: &[u8]) -> io::Result<()> {
        let dir = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "cache path has no directory")
        })?;
        make_private_dir(dir)?;
        let temp = self.path.with_extension("tmp");
        let mut file = open_private(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, &self.path)
    }
}

#[cfg(unix)]
fn make_private_dir(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(windows)]
fn make_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

#[cfg(unix)]
fn open_private(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

#[cfg(windows)]
fn open_private(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    #[test]
    fn saved_bytes_load_back_and_the_file_is_private() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileEdidStore::new(dir.path().join("state/screendockd/dock-edid.bin"));
        assert_eq!(store.load(), None);
        store.save(&[1, 2, 3]).unwrap();
        assert_eq!(store.load(), Some(vec![1, 2, 3]));
        store.save(&[9]).unwrap();
        assert_eq!(store.load(), Some(vec![9]));
        let mode = fs::metadata(store.path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    // The Windows build has no file mode to assert on (see this module's doc comment), so this
    // covers the same round trip without that check; it runs on the windows-latest CI job.
    #[cfg(windows)]
    #[test]
    fn saved_bytes_load_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileEdidStore::new(dir.path().join("state/screendockd/dock-edid.bin"));
        assert_eq!(store.load(), None);
        store.save(&[1, 2, 3]).unwrap();
        assert_eq!(store.load(), Some(vec![1, 2, 3]));
        store.save(&[9]).unwrap();
        assert_eq!(store.load(), Some(vec![9]));
    }

    #[test]
    fn empty_oversized_and_non_file_entries_load_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("edid.bin");
        let store = FileEdidStore::new(&path);
        fs::write(&path, []).unwrap();
        assert_eq!(store.load(), None);
        fs::write(&path, vec![0u8; MAX_CACHED_EDID as usize + 1]).unwrap();
        assert_eq!(store.load(), None);
        let as_dir = FileEdidStore::new(dir.path());
        assert_eq!(as_dir.load(), None);
    }
}
