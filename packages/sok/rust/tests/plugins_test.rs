//! Checks that plugin installation (docs/spec/cli.md) verifies and unpacks a release and changes installed.json once.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[path = "support/platform/system.rs"]
mod system;

#[path = "support/access_denied.rs"]
mod access_denied;
#[path = "support/file_url.rs"]
mod file_url;
use file_url::file_url;
#[path = "support/folder.rs"]
mod folder;
#[path = "support/package_release.rs"]
mod package_release;

use folder::Folder;
use soksak_sok::release_server;

fn run(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let options = soksak_sok::Options {
        identifier: "com.soksak.test",
        core_version: "0.0.2",
        config_dir_variable: None,
    };
    let code = soksak_sok::run(&args, &mut stdout, &mut stderr, &options);
    (
        code,
        String::from_utf8(stdout).expect("stdout"),
        String::from_utf8(stderr).expect("stderr"),
    )
}

fn run_json(args: &[&str]) -> Value {
    let (code, stdout, stderr) = run(args);
    assert_eq!(code, 0, "{args:?}: {stderr}");
    serde_json::from_str(&stdout).expect("JSON result")
}

/// Writes the contents of each path. When the name ends with *, it sets the execute bit.
fn write_tree(dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let (name, mode) = match name.strip_suffix('*') {
            Some(name) => (name, 0o755),
            None => (*name, 0o644),
        };
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        crate::system::set_mode(&path, mode).unwrap();
    }
}

fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Builds a registry for each version of plugin probe from its packed release and the release of sidecar 0.1.0.
struct Registry {
    dir: Folder,
    _work: Vec<Folder>,
}

impl Registry {
    fn index(&self) -> String {
        self.dir
            .path()
            .join("index.json")
            .to_str()
            .unwrap()
            .to_string()
    }
}

fn plugin_versions(versions: &[&str]) -> Registry {
    plugin_versions_for("0.0.2", versions)
}

/// A registry whose plugin requires core version core.
fn plugin_versions_for(core: &str, versions: &[&str]) -> Registry {
    let platform = soksak_sok::current_platform().expect("platform");
    let releases = Folder::new("plugins");
    let mut work = vec![];
    let mut entries = vec![];
    for version in versions {
        let dir = Folder::new("plugins");
        let package = format!(
            r#"{{"name": "@scope/plugin-probe", "version": "{version}", "engines": {{"soksak": "^{core}"}},
            "files": ["plugin.json", "ui"]}}"#
        );
        let content = format!("b {version}");
        write_tree(
            dir.path(),
            &[
                ("package.json", &package),
                (
                    "plugin.json",
                    r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}"#,
                ),
                ("ui/b.js", &content),
            ],
        );
        let result = package_release::pack(dir.path(), releases.path());
        entries.push(format!(
            r#"{{"version": "{version}", "release": {{"url": "{}", "sha256": "{}"}},
            "engines": {{"soksak": "^{core}"}}, "sidecars": {{"@scope/sidecar-worker": "^0.1.0"}}}}"#,
            file_url(&result["release"].as_str().unwrap()),
            result["sha256"].as_str().unwrap()
        ));
        work.push(dir);
    }
    let sidecar = Folder::new("plugins");
    write_tree(
        sidecar.path(),
        &[
            (
                "package.json",
                &format!(
                    r#"{{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "{}"]}}"#,
                    crate::system::executable_path("build/worker")
                ),
            ),
            (
                "sidecar.json",
                r#"{"executable": "build/worker", "displayName":"soksak://sidecar/probe","protocol": 1}"#,
            ),
            (
                &format!("{}*", crate::system::executable_path("build/worker")),
                "binary 0.1.0",
            ),
        ],
    );
    let released = package_release::pack(sidecar.path(), releases.path());
    let dir = Folder::new("plugins");
    let owner = release_server::register(dir.path());
    let plugin_entry = format!(
        r#"{{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
        "license": "MIT", "repository": "https://github.com/{owner}/probe", "versions": [{}]}}"#,
        entries.join(",")
    );
    let sidecar_entry = format!(
        r#"{{"name": "@scope/sidecar-worker", "repository": "https://github.com/{owner}/worker",
        "versions": [{{"version": "0.1.0", "protocol": 1, "releases": {{"{platform}":
        {{"url": "{}", "sha256": "{}"}}}}}}]}}"#,
        file_url(&released["release"].as_str().unwrap()),
        released["sha256"].as_str().unwrap()
    );
    write_tree(
        dir.path(),
        &[
            ("plugins/probe.json", &plugin_entry),
            ("sidecars/scope-sidecar-worker.json", &sidecar_entry),
            ("revoked.json", r#"{"plugins": [], "sidecars": []}"#),
        ],
    );
    run_json(&["registry", "build", dir.text()]);
    work.push(releases);
    work.push(sidecar);
    Registry { dir, _work: work }
}

// contract: cli.plugin.install-extracts-and-records
#[test]
fn plugin_install_extracts_checked_releases_and_records_the_state() {
    let platform = soksak_sok::current_platform().expect("platform");
    let registry = plugin_versions_for("0.0.2", &["0.2.0"]);
    let index = registry.index();
    let config = Folder::new("plugins");
    let used = run_json(&["registry", "use", &index, "--config-dir", config.text()]);
    assert_eq!(used["index"], file_url(&index).as_str());
    assert_eq!(
        read_text(&config.path().join("plugins/registry.json")),
        format!("{{\"format\":1,\"index\":\"{}\"}}\n", file_url(&index))
    );
    let (code, stdout, stderr) =
        run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    let want = r#"{
  "plugin": {
    "version": "0.2.0",
    "path": "plugins/probe/0.2.0",
    "enabled": true,
    "sidecars": {
      "@scope/sidecar-worker": "^0.1.0"
    }
  },
  "sidecars": {
    "@scope/sidecar-worker": "0.1.0"
  }
}
"#;
    assert_eq!((code, stdout.as_str()), (0, want), "{stderr}");
    assert_eq!(
        read_text(&config.path().join("plugins/probe/0.2.0/ui/b.js")),
        "b 0.2.0"
    );
    let worker = config
        .path()
        .join("sidecars/scope-sidecar-worker/0.1.0")
        .join(&platform)
        .join(crate::system::executable_path("build/worker"));
    assert!(worker.is_file(), "{}", worker.display());
    // Windows keeps no Unix mode, so there the file is checked without it.
    if crate::system::unix_modes().is_ok() {
        assert_eq!(crate::system::mode(&worker).unwrap() & 0o777, 0o755);
    }
    let installed = read_text(&config.path().join("plugins").join("installed.json"));
    let sidecar_path = format!(r#""path": "sidecars/scope-sidecar-worker/0.1.0/{platform}""#);
    assert!(installed.contains(&sidecar_path), "{installed}");
    assert!(installed.contains(r#""version": "0.2.0""#), "{installed}");
    // Installing the same version again changes nothing.
    let (code, again, _) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_eq!((code, again), (0, stdout));
    assert_eq!(
        read_text(&config.path().join("plugins").join("installed.json")),
        installed
    );
}

/// Writes a release that holds a path outside the folder next to package.json and plugin.json, and returns its sha256.
fn unsafe_release(path: &Path) -> String {
    let mut data = vec![];
    {
        let zipped = flate2::write::GzEncoder::new(&mut data, flate2::Compression::default());
        let mut release = tar::Builder::new(zipped);
        for (name, content) in [
            (
                "package/package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}"#,
            ),
            (
                "package/plugin.json",
                r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}"#,
            ),
            ("../escape.txt", "outside"),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            // The tar crate rejects a name that holds .. in set_path, so the check writes it directly into the name field.
            header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_cksum();
            release.append(&header, content.as_bytes()).unwrap();
        }
        release.into_inner().unwrap().finish().unwrap();
    }
    std::fs::write(path, &data).unwrap();
    Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn replace_in(path: &Path, old: &str, replacement: &str) {
    let text = read_text(path);
    assert!(text.contains(old), "{} has no {old:?}", path.display());
    std::fs::write(path, text.replacen(old, replacement, 1)).unwrap();
}

// contract: cli.plugin.install-failure-keeps-state
#[test]
fn plugin_install_failure_keeps_the_previous_state() {
    let config = Folder::new("plugins");
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    let want = format!(
        "sok: {} does not exist; run sok registry use <index.json>\n",
        config.path().join("plugins/registry.json").display()
    );
    assert_eq!((code, stderr), (1, want));
    // When the release changes after the index was written, the hash comparison stops the installation.
    let registry = plugin_versions(&["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let index: Value = serde_json::from_str(&read_text(Path::new(&registry.index()))).unwrap();
    let url = index["plugins"][0]["versions"][0]["release"]["url"]
        .as_str()
        .unwrap();
    let release = PathBuf::from(soksak_sok::install::file_path(url).expect("a file: URL"));
    std::fs::write(&release, "changed").unwrap();
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_eq!(code, 1);
    assert!(
        stderr.starts_with(&format!(
            "sok: plugin probe 0.2.0 package: {} has sha256 ",
            release.display()
        )),
        "{stderr}"
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
            && !config.path().join("plugins/probe/0.2.0").exists()
    );
    // A release that holds a path outside the folder is not unpacked.
    let sum = unsafe_release(&release);
    let entry = registry.dir.path().join("plugins/probe.json");
    replace_in(
        &entry,
        r#""sidecars": {"@scope/sidecar-worker": "^0.1.0"}}]"#,
        r#""sidecars": {}}]"#,
    );
    let text = read_text(&entry);
    let old = text
        .split(r#""sha256": ""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    replace_in(&entry, &old, &sum);
    run_json(&["registry", "build", registry.dir.text()]);
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: release entry ../escape.txt leaves the folder\n"
        )
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
    assert!(!config.path().join("plugins/probe/0.2.0").exists());
    assert!(!config.path().join("plugins/probe/escape.txt").exists());
}

/// Points the probe 0.2.0 entry of registry at the release built from items, without sidecars, rebuilds the index and installs
/// probe in a new configuration; returns the configuration, the exit status and stderr.
fn install_release(
    registry: &Registry,
    items: Vec<(String, Vec<u8>, u32)>,
) -> (Folder, i32, String) {
    let release = registry.dir.path().join("custom.tgz");
    package_release::entries(&release, items);
    let sum: String = Sha256::digest(std::fs::read(&release).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let entry = registry.dir.path().join("plugins/probe.json");
    replace_in(
        &entry,
        r#""sidecars": {"@scope/sidecar-worker": "^0.1.0"}}]"#,
        r#""sidecars": {}}]"#,
    );
    let text = read_text(&entry);
    let url = text
        .split(r#""url": ""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    replace_in(&entry, &url, &file_url(&release));
    let old = text
        .split(r#""sha256": ""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    replace_in(&entry, &old, &sum);
    run_json(&["registry", "build", registry.dir.text()]);
    let config = Folder::new("plugins");
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    (config, code, stderr)
}

/// The release entries of probe 0.2.0 with manifest as plugin.json and the extra files.
fn probe_items(manifest: &str, extra: &[(&str, &str)]) -> Vec<(String, Vec<u8>, u32)> {
    let mut items = vec![
        ("package/package.json".to_string(), br#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json", "ui"]}"#.to_vec(), 0o644),
        ("package/plugin.json".to_string(), manifest.as_bytes().to_vec(), 0o644),
    ];
    items.extend(
        extra
            .iter()
            .map(|(name, content)| (name.to_string(), content.as_bytes().to_vec(), 0o644)),
    );
    items
}

const PROBE_MANIFEST: &str = r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}"#;
const VIEW_MANIFEST: &str = r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "mark": "P", "icon": "<svg></svg>", "surface": {"composition": {"kind": "view", "page": "ui/page.html"}}}"#;

// contract: cli.plugin.install-refuses-entry-outside-package
// A plugin release is the pnpm pack file (docs/spec/installation.md#plugin-release), so an entry that does not start with package/
// is refused and nothing is installed (F355-2).
#[test]
fn plugin_install_refuses_a_release_entry_outside_package() {
    let registry = plugin_versions_for("0.0.2", &["0.2.0"]);
    let (config, code, stderr) = install_release(
        &registry,
        probe_items(PROBE_MANIFEST, &[("stray.txt", "outside")]),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: entry stray.txt is outside package/\n"
        )
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
    assert!(!config.path().join("plugins/probe/0.2.0").exists());
}

// contract: cli.plugin.install-requires-loaded-modules
// The surface module, the view page, the dialog pages, the service page and the tab overlay pages that plugin.json loads are files of the release,
// so a release without one is refused before anything is installed (F355-2, F1129-1, F1831-1, F1844-1).
#[test]
fn plugin_install_refuses_a_release_without_the_view_page() {
    let registry = plugin_versions_for("0.0.2", &["0.2.0"]);
    let (config, code, stderr) = install_release(
        &registry,
        probe_items(VIEW_MANIFEST, &[("package/ui/b.js", "b")]),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin.json: view page ui/page.html is not in the release\n"
        )
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            VIEW_MANIFEST,
            &[("package/ui/page.html", "<!doctype html>")],
        ),
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    let dialog_manifest = VIEW_MANIFEST.replacen(
        r#""surface":"#,
        r#""dialogs": {"edit": {"page": "ui/edit.html"}}, "surface":"#,
        1,
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            &dialog_manifest,
            &[("package/ui/page.html", "<!doctype html>")],
        ),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin.json: dialog page ui/edit.html is not in the release\n"
        )
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            &dialog_manifest,
            &[
                ("package/ui/page.html", "<!doctype html>"),
                ("package/ui/edit.html", "<!doctype html>"),
            ],
        ),
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    // The service page is a page of the plugin like a dialog page (docs/spec/plugins.md#services).
    let service_manifest = r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "service": {"page": "ui/service.html"}}"#;
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            service_manifest,
            &[("package/ui/page.html", "<!doctype html>")],
        ),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin.json: service page ui/service.html is not in the release\n"
        )
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            service_manifest,
            &[("package/ui/service.html", "<!doctype html>")],
        ),
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    // The page of a tab overlay is a page of the plugin like a dialog page (docs/spec/plugins.md#tab-overlays).
    let overlay_manifest = r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "ui/gui.html"}}]}"#;
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            overlay_manifest,
            &[("package/ui/page.html", "<!doctype html>")],
        ),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin.json: tab overlay page ui/gui.html is not in the release\n"
        )
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            overlay_manifest,
            &[("package/ui/gui.html", "<!doctype html>")],
        ),
    );
    assert_eq!((code, stderr.as_str()), (0, ""));
    // The settings view is removed: a plugin declares its settings, which the settings tab draws (docs/spec/settings.md#controls).
    let settings_manifest = VIEW_MANIFEST.replacen(
        r#""surface":"#,
        r#""settingsView": {"page": "ui/settings.html"}, "surface":"#,
        1,
    );
    let (_, code, stderr) = install_release(
        &plugin_versions_for("0.0.2", &["0.2.0"]),
        probe_items(
            &settings_manifest,
            &[("package/ui/page.html", "<!doctype html>")],
        ),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin.json: plugin probe: settingsView is removed; a plugin declares its settings\n"
        )
    );
}

// contract: cli.plugin.install-requires-sidecar-executable
// A sidecar release is the npm pack file of the sidecar folder (docs/spec/installation.md#sidecar-release), so the installer
// refuses a release that does not hold the executable that its sidecar.json names (F355-5).
#[test]
fn plugin_install_refuses_a_sidecar_release_without_its_executable() {
    let platform = soksak_sok::current_platform().expect("platform");
    let registry = plugin_versions_for("0.0.2", &["0.2.0"]);
    let release = registry.dir.path().join("sidecar.tgz");
    package_release::entries(
        &release,
        [
            ("package/package.json".to_string(), br#"{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "build/worker"]}"#.to_vec(), 0o644),
            ("package/sidecar.json".to_string(), br#"{"executable": "build/worker", "displayName": "soksak://sidecar/probe", "protocol": 1}"#.to_vec(), 0o644),
        ],
    );
    let sum: String = Sha256::digest(std::fs::read(&release).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let entry = registry
        .dir
        .path()
        .join("sidecars/scope-sidecar-worker.json");
    let text = read_text(&entry);
    let url = text
        .split(r#""url": ""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    replace_in(&entry, &url, &file_url(&release));
    let old = text
        .split(r#""sha256": ""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    replace_in(&entry, &old, &sum);
    run_json(&["registry", "build", registry.dir.text()]);
    let config = Folder::new("plugins");
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr),
        (
            1,
            format!(
                "sok: sidecar @scope/sidecar-worker 0.1.0 {platform}: sidecar.json: executable {} is not in the release\n",
                crate::system::executable_path("build/worker")
            )
        )
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
}

// contract: cli.plugin.install-refuses-binary-path
// The .binary path segment is reserved for the binary store of a page, so a release that holds a file under it is refused (F355-2).
#[test]
fn plugin_install_refuses_a_release_with_a_binary_path() {
    let registry = plugin_versions_for("0.0.2", &["0.2.0"]);
    let (config, code, stderr) = install_release(
        &registry,
        probe_items(PROBE_MANIFEST, &[("package/ui/.binary/x", "x")]),
    );
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin probe 0.2.0 package: plugin release holds ui/.binary/x: the .binary path is reserved for the binary store\n"
        )
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
}

// contract: cli.plugin.update-remove-enable-list
#[test]
fn plugin_update_keeps_only_the_version_in_use_and_remove_deletes_the_folders() {
    let config = Folder::new("plugins");
    let first = plugin_versions(&["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &first.index(),
        "--config-dir",
        config.text(),
    ]);
    let (code, _, stderr) = run(&["plugin", "update", "probe", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (1, "sok: plugin probe is not installed\n")
    );
    run_json(&["plugin", "install", "probe", "--config-dir", config.text()]);
    let disabled = run_json(&["plugin", "disable", "probe", "--config-dir", config.text()]);
    assert_eq!(disabled["enabled"], false);
    let mut registries = vec![first];
    for version in ["0.3.0", "0.4.0"] {
        let registry = plugin_versions(&["0.2.0", version]);
        run_json(&[
            "registry",
            "use",
            &registry.index(),
            "--config-dir",
            config.text(),
        ]);
        let updated = run_json(&["plugin", "update", "probe", "--config-dir", config.text()]);
        assert_eq!(updated["plugin"]["version"], version);
        assert!(updated["plugin"].get("previous").is_none(), "{updated}");
        assert_eq!(updated["plugin"]["enabled"], false);
        registries.push(registry);
    }
    let mut names: Vec<String> = std::fs::read_dir(config.path().join("plugins/probe"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["0.4.0"]);
    let (code, stdout, _) = run(&["plugin", "list", "--config-dir", config.text()]);
    assert!(
        code == 0 && stdout.contains(r#""probe": {"#) && stdout.contains(r#""format": 3"#),
        "{stdout}"
    );
    let enabled = run_json(&["plugin", "enable", "probe", "--config-dir", config.text()]);
    assert_eq!(enabled["enabled"], true);
    let (code, stdout, _) = run(&["plugin", "remove", "probe", "--config-dir", config.text()]);
    assert_eq!((code, stdout.as_str()), (0, "null\n"));
    assert!(
        !config.path().join("plugins/probe").exists()
            && !config.path().join("sidecars/scope-sidecar-worker").exists()
    );
    assert_eq!(
        read_text(&config.path().join("plugins").join("installed.json")),
        "{\n  \"format\": 3,\n  \"plugins\": {},\n  \"sidecars\": {}\n}\n"
    );
    let (code, _, stderr) = run(&["plugin", "remove", "probe", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (1, "sok: plugin probe is not installed\n")
    );
}

/// Converts the result of read_plugins_state to a JSON text.
fn state_json(config: &Folder) -> String {
    let state =
        soksak_sok::plugins::read_plugins_state(config.path(), soksak_sok::version::CORE_VERSION)
            .expect("plugins state");
    serde_json::to_string(&state).expect("state JSON")
}

// contract: cli.plugin.state-reads-registry-and-installed
#[test]
fn plugins_state_reports_the_registry_and_the_installation() {
    let config = Folder::new("plugins");
    assert_eq!(
        state_json(&config),
        format!(r#"{{"core":"{}","#, soksak_sok::version::CORE_VERSION)
            + r#""registry":null,"index":null,"installed":{"format":3,"plugins":{},"sidecars":{}},"folders":0,"firstRun":true,"starter":null,"held":[]}"#
    );
    let registry = plugin_versions(&["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let platform = soksak_sok::current_platform().expect("platform");
    soksak_sok::plugins::run_plugin_action(
        config.path(),
        "install",
        "probe",
        "0.0.2",
        &platform,
        &Default::default(),
    )
    .expect("install");
    let state: Value = serde_json::from_str(&state_json(&config)).unwrap();
    assert_eq!(state["registry"], file_url(&registry.index()));
    assert_eq!(state["index"]["plugins"][0]["id"], "probe");
    assert_eq!(state["installed"]["plugins"]["probe"]["version"], "0.2.0");
    assert_eq!(state["installed"]["plugins"]["probe"]["enabled"], true);
    assert_eq!(state["firstRun"], false);
    // An index that could not be read puts its error in the index field, and the installation state is reported unchanged.
    std::fs::remove_file(registry.index()).unwrap();
    let state: Value = serde_json::from_str(&state_json(&config)).unwrap();
    let error = state["index"]["error"].as_str().expect("index error");
    assert!(error.contains(&registry.index()), "{error}");
    assert_eq!(state["installed"]["plugins"]["probe"]["version"], "0.2.0");
    std::fs::write(config.path().join("plugins").join("installed.json"), "{").unwrap();
    let error =
        soksak_sok::plugins::read_plugins_state(config.path(), soksak_sok::version::CORE_VERSION)
            .err()
            .expect("invalid installed.json fails");
    assert!(
        error.contains("installed.json is not valid JSON"),
        "{error}"
    );
}

// contract: cli.plugin.state-reads-and-rejects-starter-job
#[test]
fn plugins_state_reads_and_rejects_invalid_starter_job() {
    let config = Folder::new("plugins");
    let path = config.path().join("plugins/starter.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        r#"{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","beta"]}"#,
    )
    .unwrap();
    assert_eq!(
        state_json(&config),
        format!(r#"{{"core":"{}","#, soksak_sok::version::CORE_VERSION)
            + r#""registry":null,"index":null,"installed":{"format":3,"plugins":{},"sidecars":{}},"folders":0,"firstRun":true,"starter":{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","beta"]},"held":[]}"#
    );
    for invalid in [
        r#"{"format":2,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha"]}"#,
        r#"{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","alpha"]}"#,
        r#"{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha"],"extra":true}"#,
        r#"{"format":1,"state":"pending","pack":"starter","registry":"sok://registry","plugins":["alpha"]}"#,
    ] {
        std::fs::write(&path, invalid).unwrap();
        let error = soksak_sok::plugins::read_plugins_state(
            config.path(),
            soksak_sok::version::CORE_VERSION,
        )
        .err()
        .expect("invalid starter job fails");
        assert!(error.contains(&path.display().to_string()), "{error}");
    }
}

// contract: cli.plugin.starter-job-transitions-are-bound-to-snapshot
#[test]
fn starter_job_transitions_are_durable_and_bound_to_the_snapshot() {
    use soksak_sok::plugins::{StarterJobRequest, write_starter_job};

    let config = Folder::new("plugins");
    let registry = plugin_versions_for(soksak_sok::version::CORE_VERSION, &["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let request = StarterJobRequest {
        state: "pending".into(),
        pack: "starter".into(),
        registry: file_url(&registry.index()),
        plugins: vec!["probe".into()],
    };
    let job = write_starter_job(config.path(), request.clone()).expect("pending job");
    assert_eq!(job.state, "pending");
    let path = config.path().join("plugins/starter.json");
    let before = read_text(&path);
    let mut wrong = request.clone();
    wrong.state = "complete".into();
    wrong.plugins = vec!["other".into()];
    assert!(write_starter_job(config.path(), wrong).is_err());
    assert_eq!(read_text(&path), before);

    let complete = StarterJobRequest {
        state: "complete".into(),
        ..request.clone()
    };
    assert!(write_starter_job(config.path(), complete.clone()).is_err());
    let platform = soksak_sok::current_platform().expect("platform");
    soksak_sok::plugins::run_plugin_action(
        config.path(),
        "install",
        "probe",
        soksak_sok::version::CORE_VERSION,
        &platform,
        &Default::default(),
    )
    .expect("install starter plugin");
    let resumed_state =
        soksak_sok::plugins::read_plugins_state(config.path(), soksak_sok::version::CORE_VERSION)
            .expect("restart state");
    assert!(!resumed_state.first_run);
    assert_eq!(resumed_state.starter.expect("pending job").state, "pending");
    let other = plugin_versions_for(soksak_sok::version::CORE_VERSION, &["0.2.0"]);
    soksak_sok::plugins::use_registry(
        config.path(),
        &other.index(),
        &soksak_sok::fetch::Fetcher::default(),
    )
    .expect("change registry");
    assert!(write_starter_job(config.path(), complete.clone()).is_err());
    assert_eq!(read_text(&path), before);
    soksak_sok::plugins::use_registry(
        config.path(),
        &request.registry,
        &soksak_sok::fetch::Fetcher::default(),
    )
    .expect("restore registry");
    soksak_sok::plugins::run_plugin_action(
        config.path(),
        "disable",
        "probe",
        soksak_sok::version::CORE_VERSION,
        "",
        &Default::default(),
    )
    .expect("disable starter plugin");
    assert_eq!(
        write_starter_job(config.path(), complete.clone())
            .unwrap()
            .state,
        "complete"
    );
    assert_eq!(
        write_starter_job(config.path(), complete).unwrap().state,
        "complete"
    );
    assert!(write_starter_job(config.path(), request).is_err());

    let legacy = Folder::new("plugins");
    soksak_sok::plugins::use_registry(
        legacy.path(),
        &registry.index(),
        &soksak_sok::fetch::Fetcher::default(),
    )
    .expect("configure legacy profile");
    soksak_sok::plugins::run_plugin_action(
        legacy.path(),
        "install",
        "probe",
        soksak_sok::version::CORE_VERSION,
        &platform,
        &Default::default(),
    )
    .expect("install legacy plugin");
    let pending = StarterJobRequest {
        state: "pending".into(),
        pack: "starter".into(),
        registry: file_url(&registry.index()),
        plugins: vec!["probe".into()],
    };
    assert!(write_starter_job(legacy.path(), pending).is_err());
    assert!(!legacy.path().join("plugins/starter.json").exists());
}

// contract: cli.plugin.action-runs-the-command
#[test]
fn run_plugin_action_matches_the_plugin_commands() {
    let config = Folder::new("plugins");
    let registry = plugin_versions(&["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let platform = soksak_sok::current_platform().expect("platform");
    soksak_sok::plugins::run_plugin_action(
        config.path(),
        "install",
        "probe",
        "0.0.2",
        &platform,
        &Default::default(),
    )
    .expect("install");
    let disabled = soksak_sok::plugins::run_plugin_action(
        config.path(),
        "disable",
        "probe",
        "0.0.2",
        "",
        &Default::default(),
    )
    .expect("disable");
    assert_eq!(serde_json::to_value(&disabled).unwrap()["enabled"], false);
    let (_, stdout, _) = run(&["plugin", "list", "--config-dir", config.text()]);
    assert!(stdout.contains(r#""enabled": false"#), "{stdout}");
    let error = soksak_sok::plugins::run_plugin_action(
        config.path(),
        "rename",
        "probe",
        "0.0.2",
        "",
        &Default::default(),
    )
    .err()
    .expect("unknown action fails");
    assert_eq!(error, r#"unknown plugin action "rename""#);
    let removed = soksak_sok::plugins::run_plugin_action(
        config.path(),
        "remove",
        "probe",
        "0.0.2",
        "",
        &Default::default(),
    )
    .expect("remove");
    assert_eq!(serde_json::to_string(&removed).unwrap(), "null");
    assert!(!config.path().join("plugins/probe").exists());
}

// contract: cli.file.errors-name-the-path-and-the-reason
#[test]
fn file_errors_name_the_path_and_the_reason() {
    let config = Folder::new("plugins");
    let missing = config.path().join("missing.json");
    let error = soksak_sok::plugins::use_registry(
        config.path(),
        missing.to_str().unwrap(),
        &soksak_sok::fetch::Fetcher::default(),
    )
    .unwrap_err();
    let absent = std::fs::metadata(&missing).expect_err("the file is missing");
    assert_eq!(
        error,
        format!(
            "{}: {}",
            missing.display(),
            access_denied::error_reason(&absent)
        )
    );
    let installed = config.path().join("plugins").join("installed.json");
    std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/installed.json"),
        &installed,
    )
    .unwrap();
    // The reader is a process of the built sok, because the mode cannot stop a read of this process when it overrides the
    // permissions.
    let mut reader = access_denied::lock_file(&installed, Path::new(env!("CARGO_BIN_EXE_sok")));
    let output = reader
        .args(["plugin", "list", "--config-dir", config.text()])
        .env_clear()
        .stdin(std::process::Stdio::null())
        .output()
        .expect("sok runs");
    access_denied::unlock_file(&installed);
    assert_eq!(
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        (
            Some(1),
            "".into(),
            format!(
                "sok: {}: {}\n",
                installed.display(),
                access_denied::denied_read_reason()
            )
            .into()
        )
    );
}

// contract: install.installed.rejects-another-format
#[test]
fn an_installed_file_of_another_format_is_rejected() {
    let config = Folder::new("plugins");
    let file = config.path().join("plugins").join("installed.json");
    std::fs::create_dir_all(file.parent().expect("plugins")).expect("plugins folder");
    let former = r#"{"format": 1, "plugins": {}, "sidecars": {}}"#;
    std::fs::write(&file, former).expect("format 1");
    let (code, _, stderr) = run(&["plugin", "list", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr),
        (
            1,
            format!(
                "sok: {}: plugins/installed.json: format must be 3\n",
                file.display()
            )
        )
    );
    assert_eq!(read_text(&file), former);
}

// contract: install.installed.rejects-another-format
#[test]
fn an_installed_file_of_the_released_format_2_is_rejected() {
    let config = Folder::new("plugins");
    let file = config.path().join("plugins").join("installed.json");
    std::fs::create_dir_all(file.parent().expect("plugins")).expect("plugins folder");
    let released = r#"{"format": 2, "plugins": {}, "sidecars": {}}"#;
    std::fs::write(&file, released).expect("format 2");
    let (code, _, stderr) = run(&["plugin", "list", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr),
        (
            1,
            format!(
                "sok: {}: plugins/installed.json: format must be 3\n",
                file.display()
            )
        )
    );
    assert_eq!(read_text(&file), released);
}

// contract: cli.plugin.install-modes-ignore-the-umask
#[test]
fn plugin_install_sets_the_modes_whatever_the_umask() {
    if let Err(reason) = crate::system::unix_modes() {
        eprintln!("skipped: {reason}");
        return;
    }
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

/// A test plugin version with plugin.json dependencies. Its package is @scope/plugin-<id>.
struct Dependent {
    id: &'static str,
    version: &'static str,
    dependencies: Vec<(&'static str, &'static str)>,
    categories: Vec<&'static str>,
    requires: Vec<&'static str>,
}

fn base(version: &'static str) -> Dependent {
    Dependent {
        id: "base",
        version,
        dependencies: vec![("@scope/sidecar-worker", "^0.1.0")],
        categories: vec![],
        requires: vec![],
    }
}

fn ext(range: &'static str) -> Dependent {
    Dependent {
        id: "ext",
        version: "1.0.0",
        dependencies: vec![("@scope/plugin-base", range)],
        categories: vec![],
        requires: vec![],
    }
}

/// A test plugin version that serves the plugin categories and requires the plugin categories given.
fn category_plugin(
    id: &'static str,
    version: &'static str,
    categories: &[&'static str],
    requires: &[&'static str],
) -> Dependent {
    Dependent {
        id,
        version,
        dependencies: vec![],
        categories: categories.to_vec(),
        requires: requires.to_vec(),
    }
}

/// Writes the entry files of a registry folder with a packed release of each version and the release of sidecar
/// worker 0.1.0, and writes index.json from the same entries. The sidecars of the index hold only the dependencies
/// that start with @scope/sidecar-.
fn dependency_registry(versions: &[Dependent]) -> Registry {
    let platform = soksak_sok::current_platform().expect("platform");
    let registry = Folder::new("plugins");
    let owner = release_server::register(registry.path());
    let releases = Folder::new("plugins");
    let mut work = vec![];
    let mut plugins: BTreeMap<&str, Value> = BTreeMap::new();
    for item in versions {
        let dir = Folder::new("plugins");
        let dependencies: serde_json::Map<String, Value> = item
            .dependencies
            .iter()
            .map(|(name, range)| (name.to_string(), Value::from(*range)))
            .collect();
        let mut package = json!({"name": format!("@scope/plugin-{}", item.id), "version": item.version,
            "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]});
        let mut manifest = json!({"maker": "soksak", "id": item.id, "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": dependencies});
        let mut files: Vec<(&str, String)> = vec![];
        // A plugin that serves or requires a category has a view surface, which the reader requires for both members.
        if !item.categories.is_empty() || !item.requires.is_empty() {
            manifest["mark"] = json!("P");
            manifest["icon"] = json!("<svg></svg>");
            manifest["surface"] = json!({"composition": {"kind": "view", "page": "ui/page.html"}});
            manifest["categories"] = json!(item.categories);
            manifest["requires"] = json!(item.requires);
            package["files"] = json!(["plugin.json", "ui/page.html"]);
            files.push(("ui/page.html", "<!doctype html>".to_string()));
        }
        files.push(("package.json", package.to_string()));
        files.push(("plugin.json", manifest.to_string()));
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        write_tree(dir.path(), &files);
        let result = package_release::pack(dir.path(), releases.path());
        let sidecars: serde_json::Map<String, Value> = dependencies
            .into_iter()
            .filter(|(name, _)| name.starts_with("@scope/sidecar-"))
            .collect();
        let entry = plugins.entry(item.id).or_insert_with(|| {
            json!({"id": item.id, "package": format!("@scope/plugin-{}", item.id), "name": item.id,
                "description": "검사용 plugin.", "license": "MIT",
                "repository": format!("https://github.com/{owner}/{}", item.id), "versions": []})
        });
        entry["versions"].as_array_mut().unwrap().push(json!({"version": item.version,
            "release": {"url": file_url(&result["release"].as_str().unwrap()), "sha256": result["sha256"]},
            "engines": {"soksak": "^0.0.2"}, "sidecars": sidecars}));
        work.push(dir);
    }
    let sidecar = Folder::new("plugins");
    write_tree(
        sidecar.path(),
        &[
            (
                "package.json",
                &format!(
                    r#"{{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "{}"]}}"#,
                    crate::system::executable_path("build/worker")
                ),
            ),
            (
                "sidecar.json",
                r#"{"executable": "build/worker", "displayName":"soksak://sidecar/probe","protocol": 1}"#,
            ),
            (
                &format!("{}*", crate::system::executable_path("build/worker")),
                "binary 0.1.0",
            ),
        ],
    );
    let released = package_release::pack(sidecar.path(), releases.path());
    let worker = json!({"name": "@scope/sidecar-worker", "repository": format!("https://github.com/{owner}/worker"),
        "versions": [{"version": "0.1.0", "protocol": 1, "releases": {platform.as_str():
        {"url": file_url(&released["release"].as_str().unwrap()), "sha256": released["sha256"]}}}]});
    let revoked = json!({"plugins": [], "sidecars": []});
    let mut files = vec![
        (
            "sidecars/scope-sidecar-worker.json".to_string(),
            worker.to_string(),
        ),
        ("revoked.json".to_string(), revoked.to_string()),
    ];
    for (id, entry) in &plugins {
        files.push((format!("plugins/{id}.json"), entry.to_string()));
    }
    // The index records the plugin dependencies of each version; the entries of the plugin folder do not hold them.
    let indexed: Vec<Value> = plugins
        .iter()
        .map(|(id, entry)| {
            let mut entry = entry.clone();
            for version in entry["versions"].as_array_mut().unwrap() {
                let item = versions
                    .iter()
                    .find(|item| {
                        item.id == *id && Some(item.version) == version["version"].as_str()
                    })
                    .unwrap();
                version["plugins"] = item
                    .dependencies
                    .iter()
                    .filter(|(name, _)| !name.starts_with("@scope/sidecar-"))
                    .map(|(name, range)| (name.to_string(), Value::from(*range)))
                    .collect::<serde_json::Map<String, Value>>()
                    .into();
            }
            entry["maker"] = json!("soksak");
            entry["categories"] = json!([]);
            entry["updated"] = json!("2026-11-28");
            entry["installs"] = json!(7);
            entry
        })
        .collect();
    let index = json!({"format": 4, "plugins": indexed, "sidecars": [worker],
        "packs": [], "revoked": revoked});
    files.push(("index.json".to_string(), index.to_string()));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_str()))
        .collect();
    write_tree(registry.path(), &files);
    work.push(releases);
    work.push(sidecar);
    Registry {
        dir: registry,
        _work: work,
    }
}

/// Makes the configuration directory use the index.json of the registry folder.
fn use_registry(config: &Folder, registry: &Registry) {
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
}

fn installed_of(config: &Folder) -> soksak_sok::install::InstalledState {
    soksak_sok::plugins::read_installed(config.path()).expect("installed state")
}

/// Runs a sok command and stops the test when it fails.
fn succeeds(args: &[&str]) -> String {
    let (code, stdout, stderr) = run(args);
    assert_eq!(code, 0, "{args:?}: {stderr}");
    stdout
}

// contract: cli.plugin.dependencies-install
#[test]
fn plugin_install_installs_the_plugin_dependencies() {
    let full = dependency_registry(&[base("1.0.0"), base("1.1.0"), base("2.0.0"), ext("^1.0.0")]);
    // A provider that is not installed gets the newest version that satisfies the range.
    let config = Folder::new("plugins");
    use_registry(&config, &full);
    let stdout = succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let want = r#"{
  "plugin": {
    "version": "1.0.0",
    "path": "plugins/ext/1.0.0",
    "enabled": true,
    "sidecars": {}
  },
  "sidecars": {}
}
"#;
    assert_eq!(stdout, want);
    let state = installed_of(&config);
    let provider = &state.plugins["base"];
    assert_eq!(
        (provider.version.as_str(), provider.enabled),
        ("1.1.0", true)
    );
    assert_eq!(
        serde_json::to_string(&provider.sidecars).unwrap(),
        r#"{"@scope/sidecar-worker":"^0.1.0"}"#
    );
    assert_eq!(state.sidecars["@scope/sidecar-worker"].version, "0.1.0");
    assert!(
        config
            .path()
            .join("plugins/base/1.1.0/plugin.json")
            .exists()
            && config.path().join("plugins/ext/1.0.0/plugin.json").exists(),
        "install ext did not extract both plugins"
    );
    // An installed provider that satisfies the range is kept and enabled.
    let config = Folder::new("plugins");
    let small = dependency_registry(&[base("1.0.0")]);
    use_registry(&config, &small);
    succeeds(&["plugin", "install", "base", "--config-dir", config.text()]);
    succeeds(&["plugin", "disable", "base", "--config-dir", config.text()]);
    use_registry(&config, &full);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let provider = &installed_of(&config).plugins["base"];
    assert_eq!(
        (provider.version.as_str(), provider.enabled),
        ("1.0.0", true)
    );
    // An installed provider that does not satisfy the range gets the newest version that satisfies it.
    let config = Folder::new("plugins");
    use_registry(&config, &full);
    succeeds(&["plugin", "install", "base", "--config-dir", config.text()]);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let provider = &installed_of(&config).plugins["base"];
    assert_eq!(provider.version, "1.1.0");
}

// contract: cli.plugin.dependencies-install
#[test]
fn plugin_install_reads_a_union_in_the_plugin_dependencies() {
    // The provider gets the newest version inside one part of the union, and the installed record keeps the text of a
    // sidecar range.
    let registry = dependency_registry(&[
        base("1.0.0"),
        base("1.1.0"),
        base("2.0.0"),
        base("3.0.0"),
        Dependent {
            id: "ext",
            version: "1.0.0",
            dependencies: vec![
                ("@scope/plugin-base", "1.0.0 || ^2.0.0"),
                ("@scope/sidecar-worker", "^0.3.0 || ^0.1.0"),
            ],
            categories: vec![],
            requires: vec![],
        },
    ]);
    let config = Folder::new("plugins");
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let state = installed_of(&config);
    assert_eq!(state.plugins["base"].version, "2.0.0");
    assert_eq!(
        serde_json::to_string(&state.plugins["ext"].sidecars).unwrap(),
        r#"{"@scope/sidecar-worker":"^0.3.0 || ^0.1.0"}"#
    );
    assert_eq!(state.sidecars["@scope/sidecar-worker"].version, "0.1.0");
}

/// The names in the plugins folder of the configuration directory.
fn plugin_folders(config: &Folder) -> String {
    let mut names: Vec<String> = std::fs::read_dir(config.path().join("plugins"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names.join(" ")
}

// contract: cli.plugin.dependencies-reject
#[test]
fn plugin_install_rejects_unresolvable_plugin_dependencies() {
    let cases = [
        (
            "ext",
            vec![Dependent {
                id: "ext",
                version: "1.0.0",
                dependencies: vec![("@scope/plugin-gone", "^1.0.0")],
                categories: vec![],
                requires: vec![],
            }],
            "sok: ext 1.0.0: dependency @scope/plugin-gone is neither a plugin nor a sidecar of the registry\n",
        ),
        (
            "ext",
            vec![base("1.0.0"), ext("^2.0.0")],
            "sok: plugin base has no version for core 0.0.2 that satisfies every installed plugin: ext 1.0.0 needs ^2.0.0\n",
        ),
        (
            "first",
            vec![
                Dependent {
                    id: "first",
                    version: "1.0.0",
                    dependencies: vec![("@scope/plugin-second", "^1.0.0")],
                    categories: vec![],
                    requires: vec![],
                },
                Dependent {
                    id: "second",
                    version: "1.0.0",
                    dependencies: vec![("@scope/plugin-first", "^1.0.0")],
                    categories: vec![],
                    requires: vec![],
                },
            ],
            "sok: plugin dependency cycle: first -> second -> first\n",
        ),
    ];
    for (plugin, versions, want) in cases {
        let config = Folder::new("plugins");
        let registry = dependency_registry(&versions);
        use_registry(&config, &registry);
        let (code, _, stderr) = run(&["plugin", "install", plugin, "--config-dir", config.text()]);
        assert_eq!((code, stderr.as_str()), (1, want), "install {plugin}");
        assert_eq!(
            plugin_folders(&config),
            "registry.json",
            "install {plugin} changed the installation"
        );
    }
    // A provider that the index does not list is not a plugin dependency, even when it is installed.
    let config = Folder::new("plugins");
    let small = dependency_registry(&[base("1.0.0")]);
    use_registry(&config, &small);
    succeeds(&["plugin", "install", "base", "--config-dir", config.text()]);
    let before = read_text(&config.path().join("plugins").join("installed.json"));
    let only_ext = dependency_registry(&[ext("^1.0.0")]);
    use_registry(&config, &only_ext);
    let (code, _, stderr) = run(&["plugin", "install", "ext", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: ext 1.0.0: dependency @scope/plugin-base is neither a plugin nor a sidecar of the registry\n"
        )
    );
    assert_eq!(
        read_text(&config.path().join("plugins").join("installed.json")),
        before
    );
    assert!(!config.path().join("plugins/ext").exists());
}

// contract: cli.plugin.dependencies-update
#[test]
fn plugin_update_selects_a_provider_version_that_satisfies_every_dependent() {
    let config = Folder::new("plugins");
    let first = dependency_registry(&[base("1.0.0"), ext("^1.0.0")]);
    use_registry(&config, &first);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let full = dependency_registry(&[base("1.0.0"), base("1.1.0"), base("2.0.0"), ext("^1.0.0")]);
    use_registry(&config, &full);
    succeeds(&["plugin", "update", "base", "--config-dir", config.text()]);
    let provider = &installed_of(&config).plugins["base"];
    assert_eq!(provider.version, "1.1.0");
    // A disabled dependent also names a range.
    succeeds(&["plugin", "disable", "ext", "--config-dir", config.text()]);
    succeeds(&["plugin", "update", "base", "--config-dir", config.text()]);
    assert_eq!(installed_of(&config).plugins["base"].version, "1.1.0");
    succeeds(&["plugin", "remove", "ext", "--config-dir", config.text()]);
    succeeds(&["plugin", "update", "base", "--config-dir", config.text()]);
    let provider = &installed_of(&config).plugins["base"];
    assert_eq!(provider.version, "2.0.0");
}

// contract: cli.plugin.dependencies-required
#[test]
fn plugin_remove_and_disable_refuse_a_plugin_that_an_enabled_plugin_requires() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[base("1.0.0"), ext("^1.0.0")]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let before = read_text(&config.path().join("plugins").join("installed.json"));
    for action in ["remove", "disable"] {
        let (code, _, stderr) = run(&["plugin", action, "base", "--config-dir", config.text()]);
        assert_eq!(
            (code, stderr.as_str()),
            (1, "sok: plugin base is required by ext ^1.0.0\n"),
            "{action} base"
        );
        assert_eq!(
            read_text(&config.path().join("plugins").join("installed.json")),
            before
        );
        assert!(
            config
                .path()
                .join("plugins/base/1.0.0/plugin.json")
                .exists()
        );
    }
    // A disabled plugin does not require its provider.
    succeeds(&["plugin", "disable", "ext", "--config-dir", config.text()]);
    succeeds(&["plugin", "disable", "base", "--config-dir", config.text()]);
    assert_eq!(
        succeeds(&["plugin", "remove", "base", "--config-dir", config.text()]),
        "null\n"
    );
}

// contract: cli.plugin.dependencies-required
#[test]
fn plugin_remove_uses_the_manifest_that_the_reader_returned() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[base("1.0.0"), ext("^1.0.0")]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let dependent = config.path().join("plugins/ext/1.0.0/plugin.json");
    soksak_sok::plugins::set_after_plugin_file_read(Some(Box::new(move |file: &Path| {
        if file.ends_with("ext/1.0.0/plugin.json") {
            std::fs::remove_file(&dependent).expect("remove the dependent plugin.json");
        }
    })));
    let result =
        soksak_sok::plugins::change_plugin(config.path(), "base", "remove", &Default::default());
    soksak_sok::plugins::set_after_plugin_file_read(None);
    assert_eq!(
        result.expect_err("base is required by ext"),
        "plugin base is required by ext ^1.0.0"
    );
}

// contract: cli.plugin.installed-reads-name-from-package-json
#[test]
fn plugin_dependents_read_the_name_from_the_package_json_of_the_installed_plugin() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[base("1.0.0"), ext("^1.0.0")]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "ext", "--config-dir", config.text()]);
    let text = read_text(&config.path().join("plugins").join("installed.json"));
    assert!(
        !text.contains("\"package\""),
        "installed.json holds package: {text}"
    );
    let file = config.path().join("plugins/base/1.0.0/package.json");
    let data = read_text(&file);
    let renamed = data.replacen("@scope/plugin-base", "@scope/plugin-renamed", 1);
    assert_ne!(
        renamed, data,
        "package.json does not name the plugin: {data}"
    );
    std::fs::write(&file, renamed).expect("write package.json");
    succeeds(&["plugin", "disable", "base", "--config-dir", config.text()]);
    assert!(!installed_of(&config).plugins["base"].enabled);
}

// contract: cli.plugin.installed-refuses-package
#[test]
fn read_installed_refuses_a_package_field() {
    let config = Folder::new("plugins");
    let installed = config.path().join("plugins").join("installed.json");
    std::fs::create_dir_all(installed.parent().unwrap()).expect("create plugins");
    std::fs::write(
        &installed,
        r#"{"format": 3, "plugins": {"side": {"package": "plugin-side", "version": "1.0.0", "path": "plugins/side/1.0.0", "enabled": false, "sidecars": {}}}, "sidecars": {}}"#,
    )
    .expect("write installed.json");
    let error = soksak_sok::plugins::read_installed(config.path()).expect_err("package field");
    assert_eq!(
        error,
        format!(
            "{}: plugins/installed.json side: unknown field package",
            installed.display()
        )
    );
}

/// An index.json written without `registry build`, whose plugin probe has one release of version 0.2.0. The release
/// holds a plugin.json that names the plugin other, so the index does not match the release.
fn mismatched_index() -> Registry {
    let releases = Folder::new("plugins");
    let dir = Folder::new("plugins");
    write_tree(
        dir.path(),
        &[
            (
                "package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}"#,
            ),
            (
                "plugin.json",
                r#"{"maker": "soksak", "id": "other", "name": "Other", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}"#,
            ),
        ],
    );
    let result = package_release::pack(dir.path(), releases.path());
    let index = Folder::new("plugins");
    let owner = release_server::register(index.path());
    let plugin = json!({"id": "probe", "package": "@scope/plugin-probe", "name": "Probe",
        "description": "검사용 plugin.", "license": "MIT", "repository": format!("https://github.com/{owner}/probe"), "maker": "soksak", "categories": [], "updated": "2026-11-28", "installs": 7,
        "versions": [{"version": "0.2.0",
            "release": {"url": file_url(&result["release"].as_str().unwrap()), "sha256": result["sha256"]},
            "engines": {"soksak": "^0.0.2"}, "sidecars": {}, "plugins": {}}]});
    let index_json = json!({"format": 4, "plugins": [plugin], "sidecars": [], "packs": [],
        "revoked": {"plugins": [], "sidecars": []}});
    write_tree(index.path(), &[("index.json", &index_json.to_string())]);
    Registry {
        dir: index,
        _work: vec![dir, releases],
    }
}

// contract: install.plugin-id.mismatch-refused
#[test]
fn plugin_install_refuses_a_release_whose_plugin_id_differs() {
    let registry = mismatched_index();
    let config = Folder::new("plugins");
    use_registry(&config, &registry);
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_ne!(code, 0, "install succeeded");
    assert!(
        stderr.contains("plugin.json id other differs from the installed plugin probe"),
        "{stderr}"
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
    assert!(!config.path().join("plugins/probe").exists());
}

// contract: install.plugin-id.mismatch-refused
#[test]
fn read_installed_refuses_a_plugin_whose_plugin_id_differs() {
    let config = Folder::new("plugins");
    write_tree(
        config.path(),
        &[
            (
                "plugins/installed.json",
                r#"{"format": 3, "plugins": {"probe": {"version": "0.2.0", "path": "plugins/probe/0.2.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}"#,
            ),
            (
                "plugins/probe/0.2.0/package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}"#,
            ),
            (
                "plugins/probe/0.2.0/plugin.json",
                r#"{"maker": "soksak", "id": "other", "name": "Other", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}"#,
            ),
        ],
    );
    let error = soksak_sok::plugins::read_installed(config.path()).expect_err("plugin id");
    assert!(
        error.contains("plugin.json id other differs from the installed plugin probe"),
        "{error}"
    );
}

/// An index.json written without `registry build` whose plugin probe has one release of version 0.2.0. The release
/// is not read: the test extracts its folder first, so installation reads its plugin.json.
fn schema_outside_subset_index() -> Registry {
    let dir = Folder::new("plugins");
    let owner = release_server::register(dir.path());
    let plugin = json!({"id": "probe", "package": "@scope/plugin-probe", "name": "Probe",
        "description": "검사용 plugin.", "license": "MIT", "repository": format!("https://github.com/{owner}/probe"), "maker": "soksak", "categories": [], "updated": "2026-11-28", "installs": 7,
        "versions": [{"version": "0.2.0",
            "release": {"url": "file:///nonexistent/probe-0.2.0.tgz", "sha256": "0".repeat(64)},
            "engines": {"soksak": "^0.0.2"}, "sidecars": {}, "plugins": {}}]});
    let index_json = json!({"format": 4, "plugins": [plugin], "sidecars": [], "packs": [],
        "revoked": {"plugins": [], "sidecars": []}});
    write_tree(dir.path(), &[("index.json", &index_json.to_string())]);
    Registry { dir, _work: vec![] }
}

// contract: install.plugin-json.refuses-schema-outside-subset
#[test]
fn plugin_install_refuses_a_manifest_with_a_schema_outside_the_subset() {
    let registry = schema_outside_subset_index();
    let config = Folder::new("plugins");
    use_registry(&config, &registry);
    write_tree(
        config.path(),
        &[
            (
                "plugins/probe/0.2.0/package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}"#,
            ),
            (
                "plugins/probe/0.2.0/plugin.json",
                r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "surface": {"params": {"type": "object", "additionalProperties": false}}}"#,
            ),
        ],
    );
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_ne!(code, 0, "install succeeded");
    assert!(
        stderr.contains("plugin probe surface params: unknown field additionalProperties"),
        "{stderr}"
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
}

// contract: install.stored.no-migration
#[test]
fn manifest_declaring_migrations_is_refused_as_an_unknown_member() {
    let registry = schema_outside_subset_index();
    let config = Folder::new("plugins");
    use_registry(&config, &registry);
    write_tree(
        config.path(),
        &[
            (
                "plugins/probe/0.2.0/package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}"#,
            ),
            (
                "plugins/probe/0.2.0/plugin.json",
                r#"{"maker": "soksak", "id": "probe", "name": "Probe", "description": "Sample.", "migrations": [{"from": "0.1.0", "module": "ui/migrate.js"}]}"#,
            ),
        ],
    );
    let (code, _, stderr) = run(&["plugin", "install", "probe", "--config-dir", config.text()]);
    assert_ne!(code, 0, "install succeeded");
    assert!(
        stderr.contains("plugin.json: unknown field migrations"),
        "{stderr}"
    );
    assert!(
        !config
            .path()
            .join("plugins")
            .join("installed.json")
            .exists()
    );
}

// A plugin that requires a category that no installed and enabled plugin serves installs and is enabled; the workbench does not
// load it until a plugin of the category is enabled (docs/spec/plugins.md#plugin-categories).
// contract: plugins.install.installs-a-plugin-whose-required-category-no-plugin-serves
#[test]
fn plugin_install_installs_a_plugin_whose_required_category_no_enabled_plugin_serves() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("shell", "1.0.0", &[], &["terminal"]),
        category_plugin("term", "1.0.0", &["terminal"], &[]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "shell", "--config-dir", config.text()]);
    let state = installed_of(&config);
    assert!(state.plugins["shell"].enabled);
    assert!(!state.plugins.contains_key("term"));
}

// Disabling or removing the last enabled plugin of a category that an enabled plugin requires is refused, and the refusal
// names the requirers in the order of their ids. The provider leaves once the requirers are disabled.
// contract: plugins.disable.refuses-the-last-plugin-of-a-required-category
#[test]
fn plugin_remove_and_disable_refuse_the_last_plugin_of_a_required_category() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("term", "1.0.0", &["terminal"], &[]),
        category_plugin("zed", "1.0.0", &[], &["terminal"]),
        category_plugin("alpha", "1.0.0", &[], &["terminal"]),
    ]);
    use_registry(&config, &registry);
    for id in ["term", "zed", "alpha"] {
        succeeds(&["plugin", "install", id, "--config-dir", config.text()]);
    }
    let before = read_text(&config.path().join("plugins").join("installed.json"));
    for action in ["remove", "disable"] {
        let (code, _, stderr) = run(&["plugin", action, "term", "--config-dir", config.text()]);
        assert_eq!(
            (code, stderr.as_str()),
            (
                1,
                "sok: plugin term is the last terminal plugin, which alpha, zed requires\n"
            ),
            "{action} term"
        );
        assert_eq!(
            read_text(&config.path().join("plugins").join("installed.json")),
            before
        );
        assert!(
            config
                .path()
                .join("plugins/term/1.0.0/plugin.json")
                .exists()
        );
    }
    for id in ["zed", "alpha"] {
        succeeds(&["plugin", "disable", id, "--config-dir", config.text()]);
    }
    let (code, _, stderr) = run(&["plugin", "disable", "term", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (0, ""),
        "term has no enabled requirer"
    );
}

// Enabling a disabled plugin that requires a category with no enabled plugin of it enables the plugin.
// contract: plugins.enable.enables-a-plugin-whose-required-category-no-plugin-serves
#[test]
fn plugin_enable_enables_a_plugin_whose_required_category_no_enabled_plugin_serves() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("shell", "1.0.0", &[], &["terminal"]),
        category_plugin("term", "1.0.0", &["terminal"], &[]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "shell", "--config-dir", config.text()]);
    succeeds(&["plugin", "disable", "shell", "--config-dir", config.text()]);
    succeeds(&["plugin", "enable", "shell", "--config-dir", config.text()]);
    assert!(installed_of(&config).plugins["shell"].enabled);
}

// An update that removes the category of the last enabled plugin that a plugin requires is refused, and an update that keeps
// the category is accepted.
// contract: plugins.update.refuses-a-drop-of-a-required-category
#[test]
fn plugin_update_refuses_to_remove_the_last_plugin_of_a_required_category() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("term", "1.0.0", &["terminal"], &[]),
        category_plugin("zed", "1.0.0", &[], &["terminal"]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "term", "--config-dir", config.text()]);
    succeeds(&["plugin", "install", "zed", "--config-dir", config.text()]);
    let before = read_text(&config.path().join("plugins").join("installed.json"));
    let registry = dependency_registry(&[
        category_plugin("term", "1.0.0", &["terminal"], &[]),
        category_plugin("term", "2.0.0", &[], &[]),
        category_plugin("zed", "1.0.0", &[], &["terminal"]),
    ]);
    use_registry(&config, &registry);
    let (code, _, stderr) = run(&["plugin", "update", "term", "--config-dir", config.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: plugin term is the last terminal plugin, which zed requires\n"
        )
    );
    assert_eq!(
        read_text(&config.path().join("plugins").join("installed.json")),
        before
    );
    assert_eq!(installed_of(&config).plugins["term"].version, "1.0.0");
    let registry = dependency_registry(&[
        category_plugin("term", "1.0.0", &["terminal"], &[]),
        category_plugin("term", "1.1.0", &["terminal"], &[]),
        category_plugin("zed", "1.0.0", &[], &["terminal"]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "update", "term", "--config-dir", config.text()]);
    assert_eq!(installed_of(&config).plugins["term"].version, "1.1.0");
}

// An update to a version that requires a category with no enabled plugin of it updates the plugin.
// contract: plugins.update.updates-to-a-version-whose-required-category-no-plugin-serves
#[test]
fn plugin_update_updates_to_a_version_whose_required_category_no_enabled_plugin_serves() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("shell", "1.0.0", &[], &[]),
        category_plugin("term", "1.0.0", &["terminal"], &[]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "shell", "--config-dir", config.text()]);
    let registry = dependency_registry(&[
        category_plugin("shell", "1.0.0", &[], &[]),
        category_plugin("shell", "2.0.0", &[], &["terminal"]),
        category_plugin("term", "1.0.0", &["terminal"], &[]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "update", "shell", "--config-dir", config.text()]);
    assert_eq!(installed_of(&config).plugins["shell"].version, "2.0.0");
}

// Disabling the last enabled plugin of a category that no enabled plugin requires succeeds.
// contract: plugins.disable.allows-the-last-plugin-of-a-category-without-requirers
#[test]
fn plugin_disable_allows_the_last_plugin_of_a_category_without_requirers() {
    let config = Folder::new("plugins");
    let registry = dependency_registry(&[
        category_plugin("shell", "1.0.0", &["terminal"], &[]),
        category_plugin("alpha", "1.0.0", &[], &["terminal"]),
    ]);
    use_registry(&config, &registry);
    succeeds(&["plugin", "install", "shell", "--config-dir", config.text()]);
    succeeds(&["plugin", "install", "alpha", "--config-dir", config.text()]);
    succeeds(&["plugin", "disable", "alpha", "--config-dir", config.text()]);
    succeeds(&["plugin", "disable", "shell", "--config-dir", config.text()]);
    assert!(!installed_of(&config).plugins["shell"].enabled);
}

// contract: cli.plugin.state-index-fields
#[test]
fn plugins_state_carries_the_maker_categories_and_updated_of_each_plugin() {
    let config = Folder::new("plugins");
    let registry = plugin_versions(&["0.2.0"]);
    run_json(&[
        "registry",
        "use",
        &registry.index(),
        "--config-dir",
        config.text(),
    ]);
    let state: Value = serde_json::from_str(&state_json(&config)).unwrap();
    let entry = &state["index"]["plugins"][0];
    assert_eq!(entry["maker"], "soksak");
    assert_eq!(entry["categories"], json!([]));
    let updated = entry["updated"].as_str().expect("updated");
    let shape = updated.len() == 10
        && updated.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    assert!(shape, "updated is {updated}");
}

// contract: cli.plugin.state-index-format-error
#[test]
fn plugins_state_holds_the_format_error_of_an_index_of_another_format() {
    let config = Folder::new("plugins");
    let index = config.path().join("index.json");
    std::fs::write(
        &index,
        r#"{"format":2,"plugins":[],"sidecars":[],"packs":[],"revoked":{"plugins":[],"sidecars":[]}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(config.path().join("plugins")).unwrap();
    std::fs::write(
        config.path().join("plugins/registry.json"),
        format!(r#"{{"format":1,"index":"{}"}}"#, file_url(&index)),
    )
    .unwrap();
    let state: Value = serde_json::from_str(&state_json(&config)).unwrap();
    assert_eq!(
        state["index"]["error"],
        format!(
            "{}: registry index: format must be 4, found 2",
            index.display()
        )
    );
}
