//! The plugin registry of the checks (docs/spec/cli.md): the run of a command of sok in the test process, a tree of files, and a
//! registry of plugin versions that the command registry build builds. A test that includes it declares the modules system,
//! folder, file_url and package_release of the support.

#![allow(dead_code)]

use std::path::Path;

use serde_json::Value;

pub fn run(args: &[&str]) -> (i32, String, String) {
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

pub fn run_json(args: &[&str]) -> Value {
    let (code, stdout, stderr) = run(args);
    assert_eq!(code, 0, "{args:?}: {stderr}");
    serde_json::from_str(&stdout).expect("JSON result")
}

/// Writes the contents of each path. When the name ends with *, it sets the execute bit.
pub fn write_tree(dir: &Path, files: &[(&str, &str)]) {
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

/// Builds a registry for each version of plugin probe from its packed release and the release of sidecar 0.1.0.
pub struct Registry {
    pub dir: crate::folder::Folder,
    pub _work: Vec<crate::folder::Folder>,
}

impl Registry {
    pub fn index(&self) -> String {
        self.dir
            .path()
            .join("index.json")
            .to_str()
            .unwrap()
            .to_string()
    }
}

/// A registry whose plugin requires core version core.
pub fn plugin_versions_for(core: &str, versions: &[&str]) -> Registry {
    let platform = soksak_sok::current_platform().expect("platform");
    let releases = crate::folder::Folder::new("plugins");
    let mut work = vec![];
    let mut entries = vec![];
    for version in versions {
        let dir = crate::folder::Folder::new("plugins");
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
        let result = crate::package_release::pack(dir.path(), releases.path());
        entries.push(format!(
            r#"{{"version": "{version}", "release": {{"url": "{}", "sha256": "{}"}},
            "engines": {{"soksak": "^{core}"}}, "sidecars": {{"@scope/sidecar-worker": "^0.1.0"}}}}"#,
            crate::file_url::file_url(result["release"].as_str().unwrap()),
            result["sha256"].as_str().unwrap()
        ));
        work.push(dir);
    }
    let sidecar = crate::folder::Folder::new("plugins");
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
    let released = crate::package_release::pack(sidecar.path(), releases.path());
    let dir = crate::folder::Folder::new("plugins");
    let owner = soksak_sok::release_server::register(dir.path());
    let plugin_entry = format!(
        r#"{{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "寃?ъ슜 plugin.",
        "license": "MIT", "repository": "https://github.com/{owner}/probe", "versions": [{}]}}"#,
        entries.join(",")
    );
    let sidecar_entry = format!(
        r#"{{"name": "@scope/sidecar-worker", "repository": "https://github.com/{owner}/worker",
        "versions": [{{"version": "0.1.0", "protocol": 1, "releases": {{"{platform}":
        {{"url": "{}", "sha256": "{}"}}}}}}]}}"#,
        crate::file_url::file_url(released["release"].as_str().unwrap()),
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
