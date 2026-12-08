//! The fixtures of the setup checks (docs/spec/cli.md#agents-in-the-application): the sok of the workspace, the program of the
//! external commands that the setup operations run, and the user variables of the system, which the checks keep apart from the
//! variables of the person.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub use crate::folder::setup_fixture_program;
pub use crate::platform::system::{
    UnwritableFolder, UserEnvironment, denied_reason, isolate_user_environment, unwritable_folder,
    user_path,
};

/// The sok of the workspace (the binary `sok` of soksak-sok), which cargo builds once for the test process into the target
/// folder of the test executable, as the Go checks build the sok of their module with go. A check calls it before it changes the
/// home or the user variables, so the build runs with the environment of the start of the process. It panics with the command
/// and the whole output of cargo when the build fails.
pub fn sok_program() -> PathBuf {
    static PROGRAM: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    PROGRAM
        .get_or_init(build_sok)
        .clone()
        .unwrap_or_else(|error| panic!("{error}"))
}

fn build_sok() -> Result<PathBuf, String> {
    let target = crate::folder::cache_root()?;
    let mut build = Command::new(env!("CARGO"));
    build
        .args([
            "build",
            "--locked",
            "--package",
            "soksak-sok",
            "--bin",
            "sok",
            "--message-format",
            "json-render-diagnostics",
            "--target-dir",
        ])
        .arg(&target)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")));
    let output = build
        .output()
        .map_err(|error| format!("cannot start {build:?}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{build:?}: {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    // The artifact message of the binary names the executable that the build wrote.
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact" && message["target"]["name"] == "sok"
        })
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .ok_or_else(|| format!("{build:?} named no executable of sok"))
}
