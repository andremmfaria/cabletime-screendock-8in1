//! Types of the binary locator: the cache of binaries already built in this process.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Binaries this process has already built, by package name.
pub(super) static BUILT: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
