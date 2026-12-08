use soksak_host_test_support::folder;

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
            (
                "sidecars/scope-sidecar-worker/0.1.2/darwin-arm64/sidecar.json",
                r#"{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}"#,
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

// contract: installed.grants.refuses-invalid-grants
#[test]
fn installed_grants_refuses_the_grants_that_are_not_servable_or_not_well_formed() {
    let config = folder::Folder::new();
    let setting = r#""settings": [{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{"id": "s", "label": "S",
        "items": [{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}]}]}]"#;
    write_installed(
        config.path(),
        &[
            (
                "plugins/installed.json",
                r#"{"format": 3, "plugins": {
                    "beta": {"version": "1.0.0", "path": "plugins/beta/1.0.0", "enabled": true, "sidecars": {"@scope/quiet": "^0.1.0"}},
                    "delta": {"version": "1.0.0", "path": "plugins/delta/1.0.0", "enabled": true, "sidecars": {}},
                    "gamma": {"version": "1.0.0", "path": "plugins/gamma/1.0.0", "enabled": true, "sidecars": {}},
                    "tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {"@scope/worker": "^0.1.0"}}},
                    "sidecars": {"@scope/quiet": {"version": "0.1.0", "path": "sidecars/scope-quiet/0.1.0/darwin-arm64"},
                    "@scope/worker": {"version": "0.1.2", "path": "sidecars/scope-worker/0.1.2/darwin-arm64"}}}"#,
            ),
            (
                "plugins/beta/1.0.0/package.json",
                r#"{"name": "plugin-beta"}"#,
            ),
            (
                "plugins/delta/1.0.0/package.json",
                r#"{"name": "plugin-delta"}"#,
            ),
            (
                "plugins/gamma/1.0.0/package.json",
                r#"{"name": "plugin-gamma"}"#,
            ),
            (
                "plugins/tty/0.1.0/package.json",
                r#"{"name": "@scope/plugin-tty"}"#,
            ),
            (
                "plugins/beta/1.0.0/plugin.json",
                &format!(
                    r#"{{"id": "beta", "dependencies": {{"@scope/quiet": "^0.1.0"}}, {setting}, "grants": [{{"sidecar": "@scope/quiet", "setting": "assets"}}]}}"#
                ),
            ),
            (
                "plugins/delta/1.0.0/plugin.json",
                &format!(r#"{{"id": "delta", {setting}, "grants": ["assets"]}}"#),
            ),
            (
                "plugins/gamma/1.0.0/plugin.json",
                &format!(r#"{{"id": "gamma", {setting}, "grants": null}}"#),
            ),
            (
                "plugins/tty/0.1.0/plugin.json",
                &format!(
                    r#"{{"id": "tty", "dependencies": {{"@scope/worker": "^0.1.0"}}, {setting}, "grants": [{{"sidecar": "@scope/worker", "setting": "assets"}}]}}"#
                ),
            ),
            (
                "sidecars/scope-quiet/0.1.0/darwin-arm64/sidecar.json",
                r#"{"executable": "build/quiet", "protocol": 1, "displayName": "soksak://sidecar/quiet"}"#,
            ),
            (
                "sidecars/scope-worker/0.1.2/darwin-arm64/sidecar.json",
                r#"{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}"#,
            ),
        ],
    );
    let grants = installed::installed_grants(config.path()).unwrap();
    let want = vec![
        PluginGrants {
            plugin: "beta".into(),
            grants: vec![],
            error: Some("sidecar @scope/quiet: does not serve folder grant requests".into()),
        },
        PluginGrants {
            plugin: "delta".into(),
            grants: vec![],
            error: Some("plugin delta: grant must be an object".into()),
        },
        PluginGrants {
            plugin: "gamma".into(),
            grants: vec![],
            error: Some("plugin gamma: grants must be an array".into()),
        },
        PluginGrants {
            plugin: "tty".into(),
            grants: vec![PluginGrant {
                sidecar: "@scope/worker".into(),
                setting: "assets".into(),
            }],
            error: None,
        },
    ];
    assert_eq!(grants, want);
}

// contract: installed.grants.refuses-invalid-grants
#[test]
fn installed_grants_fails_the_read_of_a_plugin_json_that_does_not_parse() {
    let config = folder::Folder::new();
    write_installed(
        config.path(),
        &[
            (
                "plugins/installed.json",
                r#"{"format": 3, "plugins": {"tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}"#,
            ),
            (
                "plugins/tty/0.1.0/package.json",
                r#"{"name": "@scope/plugin-tty"}"#,
            ),
            (
                "plugins/tty/0.1.0/plugin.json",
                r#"{"id": "tty", "settings": "not a list"}"#,
            ),
        ],
    );
    let error = installed::installed_grants(config.path()).unwrap_err();
    let want = format!(
        "{}: plugin.json does not parse: ",
        config
            .path()
            .join("plugins")
            .join("tty")
            .join("0.1.0")
            .join("plugin.json")
            .display()
    );
    assert!(error.starts_with(&want), "error = {error}, want {want}");
}
