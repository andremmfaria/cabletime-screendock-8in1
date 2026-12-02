use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use super::types::BUILT;

/// The profile directory the running test executable sits in, for example `target/debug`. The
/// executable lives below it, in `deps` or, with a separate build directory layout, in
/// `build/<package>/<hash>`, so the nearest ancestor named after a profile is taken.
fn profile_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("path of the test executable");
    exe.ancestors()
        .skip(1)
        .find(|dir| {
            dir.file_name()
                .is_some_and(|name| name == "debug" || name == "release")
        })
        .expect("test executable inside target/<profile>")
        .to_path_buf()
}

/// Builds the binary of the package `package` (its binary has the package's name) into the
/// profile directory of the running test, once per process, and returns its path.
///
/// The build uses the default features of the package and the profile of the test run, so the
/// binary is the one a plain `cargo build -p <package>` would leave there.
pub fn locate(package: &str) -> PathBuf {
    let built = BUILT.get_or_init(|| Mutex::new(HashMap::new()));
    let mut built = built.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(path) = built.get(package) {
        return path.clone();
    }
    let profile = profile_dir();
    let target = profile.parent().expect("target directory");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("Cargo.toml");
    let mut build = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    build
        .args(["build", "--quiet", "-p", package, "--manifest-path"])
        .arg(&manifest)
        .arg("--target-dir")
        .arg(target);
    if profile.file_name().is_some_and(|name| name == "release") {
        build.arg("--release");
    }
    let status = build.status().expect("run cargo build");
    assert!(status.success(), "cargo build -p {package} failed");
    let path = profile.join(package);
    assert!(path.is_file(), "{} was not built", path.display());
    built.insert(package.to_string(), path.clone());
    path
}
