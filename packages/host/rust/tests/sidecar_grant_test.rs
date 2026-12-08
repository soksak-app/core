//! Checks the folder that a grant request reads, resolved from the setting of the plugin in the common settings
//! (docs/spec/sidecars.md#requests). The same cases run in the Go host.

use std::path::Path;

use soksak_host::sidecar_grant::resolve_grant_folder;

const SIDECAR: &str = "@scope/sidecar-worker";

/// Writes a configuration folder with the enabled plugin tty, whose plugin.json grants the folder setting assets to the sidecar,
/// and the common settings with the value of tty.assets; an empty value leaves the setting unset.
fn grant_fixture(config: &Path, value: &str) {
    let path = "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64";
    let files = [
        (
            "plugins/installed.json".to_string(),
            format!(
                r#"{{"format": 3, "plugins": {{"tty": {{"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {{"{SIDECAR}": "^0.1.0"}}}}}},
                "sidecars": {{"{SIDECAR}": {{"version": "0.1.2", "path": "{path}"}}}}}}"#
            ),
        ),
        (
            "plugins/tty/0.1.0/package.json".to_string(),
            r#"{"name": "@scope/plugin-tty"}"#.to_string(),
        ),
        (
            "plugins/tty/0.1.0/plugin.json".to_string(),
            format!(
                r#"{{"id": "tty", "dependencies": {{"{SIDECAR}": "^0.1.0"}},
                "settings": [{{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{{"id": "s", "label": "S",
                "items": [{{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}}]}}]}}],
                "grants": [{{"sidecar": "{SIDECAR}", "setting": "assets"}}]}}"#
            ),
        ),
        (
            format!("{path}/sidecar.json"),
            r#"{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}"#.to_string(),
        ),
        (
            "settings.json".to_string(),
            if value.is_empty() {
                r#"{"format": 1}"#.to_string()
            } else {
                format!(r#"{{"format": 1, "tty.assets": {value}}}"#)
            },
        ),
    ];
    for (name, content) in files {
        let file = config.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }
}

// contract: sidecars.requests.resolves-grant-folder
// contract: sidecars.requests.refuses-grant-folder
#[test]
fn resolve_grant_folder_names_the_folder_or_refuses_it() {
    let home = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let folder_text = folder.path().display().to_string();
    let missing = folder.path().join("missing").display().to_string();
    // A value of settings.json is JSON text, which writes each backslash of a Windows path as an escape.
    let folder_value = serde_json::to_string(&folder_text).unwrap();
    let missing_value = serde_json::to_string(&missing).unwrap();
    // The long value is an absolute path of the system, so only its length refuses it.
    let long =
        serde_json::to_string(&folder.path().join("a".repeat(2048)).display().to_string()).unwrap();
    let cases: [(&str, &str, &str, &str); 11] = [
        (
            "undeclared key",
            &folder_value,
            "nothere",
            "plugin tty grant nothere: not declared",
        ),
        (
            "unset value",
            "",
            "assets",
            "plugin tty grant assets: folder is not set",
        ),
        (
            "empty value",
            "\"\"",
            "assets",
            "plugin tty grant assets: folder is not set",
        ),
        (
            "relative value",
            "\"relative/dir\"",
            "assets",
            "plugin tty grant assets: relative/dir is not an absolute path",
        ),
        (
            "user of another account",
            "\"~other/dir\"",
            "assets",
            "plugin tty grant assets: ~other/dir is not an absolute path",
        ),
        (
            "value longer than 2048 characters",
            &long,
            "assets",
            "plugin tty grant assets: folder value is longer than 2048 characters",
        ),
        (
            "missing folder",
            &missing_value,
            "assets",
            &format!("plugin tty grant assets: {missing} is not a directory"),
        ),
        (
            "home folder",
            "\"~/\"",
            "assets",
            &format!(
                "plugin tty grant assets: {} is not grantable",
                home.path().display()
            ),
        ),
        (
            "number value",
            "5",
            "assets",
            "plugin tty grant assets: number is not an absolute path",
        ),
        (
            "array value",
            "[]",
            "assets",
            "plugin tty grant assets: array is not an absolute path",
        ),
        ("folder", &folder_value, "assets", ""),
    ];
    for (name, value, key, want) in cases {
        let config = tempfile::tempdir().unwrap();
        grant_fixture(config.path(), value);
        let got = resolve_grant_folder(config.path(), home.path(), "tty", SIDECAR, key);
        if want.is_empty() {
            let real = dunce::canonicalize(&folder_text).unwrap();
            assert_eq!(got, Ok(real), "{name}");
        } else {
            assert_eq!(got, Err(want.to_string()), "{name}");
        }
    }
    let config = tempfile::tempdir().unwrap();
    let config_text = config.path().display().to_string();
    grant_fixture(config.path(), &serde_json::to_string(&config_text).unwrap());
    assert_eq!(
        resolve_grant_folder(config.path(), home.path(), "tty", SIDECAR, "assets"),
        Err(format!(
            "plugin tty grant assets: {config_text} is not grantable"
        ))
    );
}

// contract: sidecars.requests.refuses-grant-folder
#[test]
fn resolve_grant_folder_names_a_folder_that_cannot_be_read() {
    let platform = soksak_host::platform::current().unwrap();
    let config = tempfile::tempdir().unwrap();
    // The user has no access to the parent of the folder: on macOS and Linux its mode is 0000, and on Windows its access list
    // holds no entry of the user, which the folder in it takes as well.
    let parent = tempfile::tempdir().unwrap();
    std::fs::create_dir(parent.path().join("assets")).unwrap();
    platform.set_file_mode(parent.path(), 0o000).unwrap();
    let folder = parent.path().join("assets").display().to_string();
    grant_fixture(config.path(), &serde_json::to_string(&folder).unwrap());
    let home = tempfile::tempdir().unwrap();
    // A process of uid 0 passes the mode, so the read runs bound by the file permission bits.
    let got = soksak_host_test_support::test_system::with_file_permissions(|| {
        resolve_grant_folder(config.path(), home.path(), "tty", SIDECAR, "assets")
    });
    platform.set_file_mode(parent.path(), 0o755).unwrap();
    let want = format!("plugin tty grant assets: {folder} cannot be read: ");
    match got {
        Err(error) => assert!(
            error.starts_with(&want),
            "error = {error}, want the prefix {want}"
        ),
        Ok(real) => panic!("granted {real:?} although the parent folder is unreadable"),
    }
}

// contract: sidecars.requests.refuses-grant-folder
#[test]
fn resolve_grant_folder_refuses_the_root_of_the_file_system() {
    let home = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    // The root of the file system of a temporary folder: `/` on macOS and Linux, the root of its volume on Windows.
    let real = dunce::canonicalize(folder.path()).unwrap();
    let root = real.ancestors().last().unwrap().display().to_string();
    let config = tempfile::tempdir().unwrap();
    grant_fixture(config.path(), &serde_json::to_string(&root).unwrap());
    assert_eq!(
        resolve_grant_folder(config.path(), home.path(), "tty", SIDECAR, "assets"),
        Err(format!("plugin tty grant assets: {root} is not grantable"))
    );
}
