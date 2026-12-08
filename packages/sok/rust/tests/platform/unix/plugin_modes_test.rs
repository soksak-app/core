#![cfg(unix)]
//! Checks that a plugin installation sets the Unix modes of the installed files whatever the umask of sok is (docs/spec/cli.md).
//! Windows keeps no Unix mode of a file, and a process there has no umask.

#[path = "../../support/platform/system.rs"]
mod system;

#[path = "../../support/file_url.rs"]
mod file_url;
#[path = "../../support/folder.rs"]
mod folder;
#[path = "../../support/package_release.rs"]
mod package_release;
#[path = "../../support/plugin_registry.rs"]
mod plugin_registry;

use folder::Folder;
use plugin_registry::{plugin_versions_for, run_json};

// contract: cli.plugin.install-modes-ignore-the-umask
#[test]
fn plugin_install_sets_the_modes_whatever_the_umask() {
    let platform = soksak_sok::current_platform().expect("platform");
    // The executable sok chooses plugins with the core version of this crate.
    let registry = plugin_versions_for(soksak_sok::version::CORE_VERSION, &["0.2.0"]);
    let config = Folder::new("plugins");
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    // The umask of a process applies per executable, so the check runs sok in a shell with umask 077.
    let output = std::process::Command::new("sh")
        .args([
            "-c",
            r#"umask 077 && exec "$0" "$@""#,
            env!("CARGO_BIN_EXE_sok"),
        ])
        .args(["plugin", "install", "probe", "--config-dir", config.text()])
        .output()
        .expect("sok");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (path, want) in [
        (
            config
                .path()
                .join("sidecars/scope-sidecar-worker/0.1.0")
                .join(&platform)
                .join("build/worker"),
            0o755,
        ),
        (config.path().join("plugins/probe/0.2.0/ui/b.js"), 0o644),
    ] {
        let mode = crate::system::mode(&path).expect("installed file") & 0o777;
        assert_eq!(mode, want, "{}", path.display());
    }
}
