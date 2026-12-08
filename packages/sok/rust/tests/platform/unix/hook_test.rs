#![cfg(unix)]
//! Checks that the hook command of macOS and Linux runs the sok that the host of the configuration directory links there
//! (docs/spec/agent-roles.md#session-restart-hook). The Windows host writes no such link, and its hook entries run the sok of PATH.

#[path = "../../support/folder.rs"]
mod folder;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use folder::Folder;

/// The command of the hook of docs/spec/cases/setup/hook-files.json.
fn shared_hook_command() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../docs/spec/cases/setup/hook-files.json");
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("hook-files.json"))
            .expect("json");
    document["command"].as_str().expect("command").to_string()
}

/// Writes an executable at path that prints its name and its arguments, standing in for the sok that the hook runs.
fn recording_sok(path: &Path, name: &str) {
    std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
    std::fs::write(path, format!("#!/bin/sh\necho {name} \"$@\"\n")).expect("sok");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("mode");
}

// contract: cli.role.hook-runs-the-sok-of-the-configuration-directory
#[test]
fn hook_command_runs_the_sok_of_the_configuration_directory() {
    let root = Folder::new("hook-config-sok");
    let config = root.path().join("Application Support").join("app");
    let on_path = root.path().join("bin");
    recording_sok(&on_path.join("sok"), "path");
    // The sok of the configuration directory runs, and not the sok of PATH.
    recording_sok(&config.join("sok"), "config");
    let output = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(shared_hook_command())
        .env_clear()
        .env("HOME", root.path())
        .env("PATH", format!("{}:/usr/bin:/bin", on_path.display()))
        .env("SOKSAK_CONFIG_DIR", &config)
        .output()
        .expect("hook command");
    assert_eq!(
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned()
        ),
        (
            true,
            "config role identity --soksak-hook\n".to_string(),
            String::new()
        )
    );
}
