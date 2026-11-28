#[path = "support/folder.rs"]
mod folder;

use std::path::Path;

use soksak_host::installed::{self, PluginGrant, PluginGrants};

fn write_installed(config: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let file = config.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }
}

// contract: installed.grants.reads-folder-grants, installed.grants.refuses-invalid-grants
#[test]
fn installed_grants_reads_the_valid_grants_and_refuses_the_invalid_ones() {
    let config = folder::Folder::new();
    write_installed(
        config.path(),
        &[
            (
                "plugins/installed.json",
                r#"{"format": 3, "plugins": {
                    "tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {"@scope/sidecar-worker": "^0.1.0"}},
                    "alpha": {"version": "1.0.0", "path": "plugins/alpha/1.0.0", "enabled": true, "sidecars": {}}},
                    "sidecars": {"@scope/sidecar-worker": {"version": "0.1.2", "path": "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64"}}}"#,
            ),
            (
                "plugins/tty/0.1.0/package.json",
                r#"{"name": "@scope/plugin-tty"}"#,
            ),
            (
                "plugins/alpha/1.0.0/package.json",
                r#"{"name": "plugin-alpha"}"#,
            ),
            (
                "plugins/tty/0.1.0/plugin.json",
                r#"{"id": "tty", "dependencies": {"@scope/sidecar-worker": "^0.1.0"},
                    "settings": [{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{"id": "s", "label": "S",
                        "items": [{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}]}]}],
                    "grants": [{"sidecar": "@scope/sidecar-worker", "setting": "assets"}]}"#,
            ),
            (
                "plugins/alpha/1.0.0/plugin.json",
                r#"{"id": "alpha", "grants": [{"sidecar": "@scope/other", "setting": "assets"}]}"#,
            ),
        ],
    );
    let grants = installed::installed_grants(config.path()).unwrap();
    let want = vec![
        PluginGrants {
            plugin: "alpha".into(),
            grants: vec![],
            error: Some("plugin alpha: grant sidecar @scope/other is not a dependency".into()),
        },
        PluginGrants {
            plugin: "tty".into(),
            grants: vec![PluginGrant {
                sidecar: "@scope/sidecar-worker".into(),
                setting: "assets".into(),
            }],
            error: None,
        },
    ];
    assert_eq!(grants, want);
}
