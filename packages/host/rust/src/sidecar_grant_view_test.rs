//! A view grant request sends the folder of the setting of its plugin as root with the grant member, through the mounted view of
//! the plugin (docs/spec/sidecars.md#requests). The same case runs in the Go host.
use std::sync::Arc;

use super::view_sidecar_project_test::{MountedOwner, mount};
use crate::framework::Channel;
use crate::sidecars::session_retention_test::mounted_grant_project_wire;
use crate::windows::WindowData;

const SIDECAR: &str = "fixture-sidecar";

/// Writes the installed plugin probe, whose plugin.json grants the folder setting assets to the sidecar, and the common settings
/// with the folder of the setting.
fn grant_fixture(config: &std::path::Path, folder: &str) {
    let path = "sidecars/fixture-sidecar/0.1.2/darwin-arm64";
    let files = [
        (
            "plugins/installed.json".to_string(),
            format!(
                r#"{{"format": 3, "plugins": {{"probe": {{"version": "0.1.0", "path": "plugins/probe/0.1.0", "enabled": true, "sidecars": {{"{SIDECAR}": "^0.1.0"}}}}}},
                "sidecars": {{"{SIDECAR}": {{"version": "0.1.2", "path": "{path}"}}}}}}"#
            ),
        ),
        (
            "plugins/probe/0.1.0/package.json".to_string(),
            r#"{"name": "plugin-probe"}"#.to_string(),
        ),
        (
            "plugins/probe/0.1.0/plugin.json".to_string(),
            format!(
                r#"{{"id": "probe", "dependencies": {{"{SIDECAR}": "^0.1.0"}},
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
            format!(
                r#"{{"format": 1, "probe.assets": {}}}"#,
                serde_json::to_string(folder).unwrap()
            ),
        ),
    ];
    for (name, content) in files {
        let file = config.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }
}

// contract: sidecars.requests.sends-grant-root
#[test]
fn view_grant_request_sends_the_setting_folder_as_root() {
    let config = crate::test_folder::Folder::new();
    let folder = crate::test_folder::Folder::new();
    let folder_text = folder.path().display().to_string();
    grant_fixture(config.path(), &folder_text);
    let data = Arc::new(WindowData::default());
    data.view_source_events.install(Channel::new(|_| Ok(())));
    *data.root.lock().unwrap() = "/fixture/project-a".into();
    mount(&data, "/fixture/project-a");
    let generation = data
        .view_source_origins
        .current_view("probe-surface")
        .unwrap();
    let (sidecars, read) = mounted_grant_project_wire::<MountedOwner>(config.path());
    let request = serde_json::from_value(serde_json::json!({"source": "probe-surface", "generation": generation,
        "sidecar": SIDECAR, "surface": "probe-surface", "body": {"operation": "list"}, "cids": [], "grant": "assets"}))
    .unwrap();
    super::view_sidecar_send(&data, &sidecars, &MountedOwner(data.clone()), request).unwrap();
    let sent = read();
    let real = dunce::canonicalize(&folder_text).unwrap();
    assert_eq!(sent["root"], real.display().to_string().as_str());
    assert_eq!(sent["grant"], true);
}
