//! Checks that registry build (docs/spec/cli.md) checks the registry folder and writes index.json.
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

#[path = "support/platform/system.rs"]
mod system;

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

/// The registry folder and the address and hash of a release.
struct Registry {
    dir: Folder,
    _releases: Folder,
    /// The GitHub owner of the fixture repository of the plugin (release_server::register).
    owner: String,
    plugin: (String, String),
    sidecar: (String, String),
}

/// Creates a release from a pack and a release, and writes a registry folder that holds its address and hash.
const PROBE_PLUGIN_JSON: &str = r#"{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}"#;

fn registry_tree() -> Registry {
    registry_tree_with(PROBE_PLUGIN_JSON)
}

/// Writes the registry folder of registry_tree with the given plugin.json of the plugin release.
fn registry_tree_with(plugin_json: &str) -> Registry {
    let platform = soksak_sok::current_platform().expect("platform");
    let releases = Folder::new("registry");
    let plugin = Folder::new("registry");
    write_tree(
        plugin.path(),
        &[
            (
                "package.json",
                r#"{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"},
                "files": ["plugin.json", "ui"]}"#,
            ),
            ("plugin.json", plugin_json),
            ("ui/b.js", "b"),
        ],
    );
    let sidecar = Folder::new("registry");
    write_tree(
        sidecar.path(),
        &[
            (
                "package.json",
                r#"{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "build/worker"]}"#,
            ),
            (
                "sidecar.json",
                r#"{"executable": "build/worker", "displayName":"soksak://sidecar/probe","protocol": 1}"#,
            ),
            ("build/worker*", "binary 0.1.0"),
        ],
    );
    let mut results = vec![];
    for result in [
        package_release::pack(plugin.path(), releases.path()),
        package_release::pack(sidecar.path(), releases.path()),
    ] {
        results.push((
            result["release"].as_str().unwrap().to_string(),
            result["sha256"].as_str().unwrap().to_string(),
        ));
    }
    let dir = Folder::new("registry");
    let owner = release_server::register(dir.path());
    let (plugin, sidecar) = (results[0].clone(), results[1].clone());
    let plugin_entry = format!(
        r#"{{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
        "license": "MIT", "repository": "https://github.com/{owner}/probe", "versions": [{{"version": "0.2.0",
        "release": {{"url": "file://{}", "sha256": "{}"}},
        "engines": {{"soksak": "^0.0.2"}}, "sidecars": {{"@scope/sidecar-worker": "^0.1.0"}}}}]}}"#,
        plugin.0, plugin.1
    );
    let sidecar_entry = format!(
        r#"{{"name": "@scope/sidecar-worker", "repository": "https://example.invalid/worker",
        "versions": [{{"version": "0.1.0", "protocol": 1, "releases": {{"{platform}":
        {{"url": "file://{}", "sha256": "{}"}}}}}}]}}"#,
        sidecar.0, sidecar.1
    );
    write_tree(
        dir.path(),
        &[
            ("plugins/probe.json", &plugin_entry),
            ("sidecars/scope-sidecar-worker.json", &sidecar_entry),
            (
                "packs/starter.json",
                r#"{"name": "starter", "description": "처음 설치하는 plugin.", "plugins": ["probe"]}"#,
            ),
            ("revoked.json", r#"{"plugins": [], "sidecars": []}"#),
        ],
    );
    Registry {
        dir,
        _releases: releases,
        owner,
        plugin,
        sidecar,
    }
}

// contract: cli.registry.writes-checked-index
#[test]
fn registry_build_writes_the_installs_of_each_plugin_from_its_releases() {
    let registry = registry_tree();
    let path = registry.dir.path().to_str().expect("path").to_string();
    let (code, _, stderr) = run(&["registry", "build", &path]);
    assert_eq!(code, 0, "{stderr}");
    let index: Value = serde_json::from_str(
        &std::fs::read_to_string(registry.dir.path().join("index.json")).expect("index"),
    )
    .expect("index json");
    assert_eq!(index["format"], json!(4));
    assert_eq!(
        index["plugins"][0]["installs"],
        json!(release_server::FIXTURE_DOWNLOADS)
    );
}

// contract: cli.registry.writes-checked-index
#[test]
fn registry_build_names_the_plugin_the_read_and_what_it_listed_when_no_release_holds_a_file() {
    let registry = registry_tree();
    // The releases API lists the releases of a registry folder without plugins for this owner: one release with no file.
    let empty = Folder::new("registry");
    std::fs::create_dir(empty.path().join("plugins")).expect("plugins folder");
    let owner = release_server::register(empty.path());
    let entry = registry.dir.path().join("plugins/probe.json");
    let text = std::fs::read_to_string(&entry)
        .expect("plugin entry")
        .replace(
            &format!("https://github.com/{}/probe", registry.owner),
            &format!("https://github.com/{owner}/probe"),
        );
    std::fs::write(&entry, text).expect("plugin entry");
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    let file = registry.plugin.0.rsplit('/').next().expect("file name");
    let base = std::env::var("SOK_GITHUB_API").expect("the releases server address");
    assert_eq!(code, 1, "{stderr}");
    assert_eq!(
        stderr,
        format!(
            "sok: plugin probe: installs: no release of https://github.com/{owner}/probe holds {file}: {base}/repos/{owner}/probe/releases listed 1 releases with 0 files\n"
        )
    );
    assert!(!registry.dir.path().join("index.json").exists());
}

// contract: cli.registry.writes-checked-index
#[test]
fn registry_build_writes_the_index_after_checking_every_release() {
    let registry = registry_tree();
    let platform = soksak_sok::current_platform().expect("platform");
    let (code, stdout, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let index = registry.dir.path().join("index.json");
    let index_text = index.to_str().unwrap();
    // The summary is compared as JSON in its pretty form: the order of its members is not part of it.
    assert!(
        stdout.starts_with("{\n  \"") && stdout.ends_with("\n}\n"),
        "{stdout}"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).expect("the summary is JSON"),
        serde_json::from_str::<serde_json::Value>(&format!(
            "{{\n  \"carried\": 0,\n  \"core\": 0,\n  \"index\": \"{index_text}\",\n  \"packs\": 1,\n  \"plugins\": 1,\n  \"read\": 2,\n  \"sidecars\": 1\n}}\n"
        ))
        .unwrap()
    );
    let want = format!(
        r#"{{
  "format": 4,
  "plugins": [
    {{
      "id": "probe",
      "package": "@scope/plugin-probe",
      "name": "Probe",
      "description": "검사용 plugin.",
      "license": "MIT",
      "repository": "https://github.com/{owner}/probe",
      "maker": "soksak",
      "categories": [],
      "updated": "{updated}",
      "installs": 7,
      "versions": [
        {{
          "version": "0.2.0",
          "release": {{
            "url": "file://{}",
            "sha256": "{}"
          }},
          "engines": {{
            "soksak": "^0.0.2"
          }},
          "sidecars": {{
            "@scope/sidecar-worker": "^0.1.0"
          }},
          "plugins": {{}}
        }}
      ]
    }}
  ],
  "sidecars": [
    {{
      "name": "@scope/sidecar-worker",
      "repository": "https://example.invalid/worker",
      "versions": [
        {{
          "version": "0.1.0",
          "protocol": 1,
          "releases": {{
            "{platform}": {{
              "url": "file://{}",
              "sha256": "{}"
            }}
          }}
        }}
      ]
    }}
  ],
  "packs": [
    {{
      "name": "starter",
      "description": "처음 설치하는 plugin.",
      "plugins": [
        "probe"
      ]
    }}
  ],
  "revoked": {{
    "plugins": [],
    "sidecars": []
  }}
}}
"#,
        registry.plugin.0,
        registry.plugin.1,
        registry.sidecar.0,
        registry.sidecar.1,
        owner = registry.owner,
        platform = platform,
        updated = utc_today()
    );
    assert_eq!(std::fs::read_to_string(&index).unwrap(), want);
}

/// The UTC date of today as YYYY-MM-DD, computed from the system clock.
fn utc_today() -> String {
    let days = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86_400) as i64;
    // Howard Hinnant's civil-from-days algorithm for the proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The first plugin entry of the index in the registry folder.
fn index_plugin(index: &Path) -> Value {
    let document: Value = serde_json::from_slice(&std::fs::read(index).unwrap()).unwrap();
    document["plugins"][0].clone()
}

// contract: cli.registry.index-fields
#[test]
fn registry_build_refuses_a_plugin_without_a_maker_and_writes_no_index() {
    let registry = registry_tree_with(&PROBE_PLUGIN_JSON.replace("\"maker\": \"soksak\", ", ""));
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_ne!(code, 0);
    assert!(stderr.contains("plugin.json maker is required"), "{stderr}");
    assert!(!registry.dir.path().join("index.json").exists());
}

// contract: cli.registry.index-fields
#[test]
fn registry_build_copies_the_categories_of_the_newest_plugin_json() {
    let registry = registry_tree_with(&PROBE_PLUGIN_JSON.replace(
        "\"maker\": \"soksak\", ",
        "\"maker\": \"soksak\", \"categories\": [\"terminal\"], ",
    ));
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let entry = index_plugin(&registry.dir.path().join("index.json"));
    assert_eq!(entry["categories"], json!(["terminal"]));
    assert_eq!(entry["maker"], json!("soksak"));
}

// contract: cli.registry.index-fields
#[test]
fn registry_build_carries_the_updated_date_of_a_listed_version() {
    let registry = registry_tree();
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let index = registry.dir.path().join("index.json");
    // The previous index dates the listed version 2026-01-02. The plugin release is removed, so the version is carried and
    // the build keeps that date instead of dating it by today.
    let mut document: Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    document["plugins"][0]["updated"] = json!("2026-01-02");
    let previous = Folder::new("registry");
    let previous_path = previous.path().join("previous.json");
    std::fs::write(&previous_path, serde_json::to_vec(&document).unwrap()).unwrap();
    let location = format!("file://{}", previous_path.display());
    std::fs::remove_file(&registry.plugin.0).unwrap();
    let (code, _, stderr) = run(&[
        "registry",
        "build",
        registry.dir.text(),
        "--previous",
        &location,
    ]);
    assert_eq!(code, 0, "{stderr}");
    let entry = index_plugin(&index);
    assert_eq!(entry["updated"], json!("2026-01-02"));
}

fn replace_in(path: &Path, old: &str, replacement: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(old), "{} has no {old:?}", path.display());
    std::fs::write(path, text.replacen(old, replacement, 1)).unwrap();
}

/// The packages and ranges of the plugin.json dependencies of each plugin id.
type Plugins<'a> = &'a [(&'a str, &'a [(&'a str, &'a str)])];

/// Writes a registry folder with an release packed from the plugin.json dependencies of version 1.0.0 of each plugin
/// id and the release of sidecar worker 0.1.0. The sidecars of an entry hold only the dependencies that start with
/// @scope/sidecar-.
fn dependency_tree(plugins: Plugins) -> (Folder, Folder) {
    let platform = soksak_sok::current_platform().expect("platform");
    let releases = Folder::new("registry");
    let dir = Folder::new("registry");
    let owner = release_server::register(dir.path());
    for (id, dependencies) in plugins {
        let source = Folder::new("registry");
        let dependencies: serde_json::Map<String, Value> = dependencies
            .iter()
            .map(|(name, range)| (name.to_string(), Value::from(*range)))
            .collect();
        let package = json!({"name": format!("@scope/plugin-{id}"), "version": "1.0.0",
            "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]})
        .to_string();
        let manifest = json!({"id": id, "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": dependencies}).to_string();
        write_tree(
            source.path(),
            &[("package.json", &package), ("plugin.json", &manifest)],
        );
        let result = package_release::pack(source.path(), releases.path());
        let sidecars: serde_json::Map<String, Value> = dependencies
            .into_iter()
            .filter(|(name, _)| name.starts_with("@scope/sidecar-"))
            .collect();
        let entry = json!({"id": id, "package": format!("@scope/plugin-{id}"), "name": id,
            "description": "검사용 plugin.", "license": "MIT", "repository": format!("https://github.com/{owner}/{id}"),
            "versions": [{"version": "1.0.0", "release": {"url": format!("file://{}", result["release"].as_str().unwrap()),
            "sha256": result["sha256"]}, "engines": {"soksak": "^0.0.2"}, "sidecars": sidecars}]});
        write_tree(
            dir.path(),
            &[(&format!("plugins/{id}.json"), &entry.to_string())],
        );
    }
    let sidecar = Folder::new("registry");
    write_tree(
        sidecar.path(),
        &[
            (
                "package.json",
                r#"{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "build/worker"]}"#,
            ),
            (
                "sidecar.json",
                r#"{"executable": "build/worker", "displayName":"soksak://sidecar/probe","protocol": 1}"#,
            ),
            ("build/worker*", "binary 0.1.0"),
        ],
    );
    let released = package_release::pack(sidecar.path(), releases.path());
    let worker = json!({"name": "@scope/sidecar-worker", "repository": "https://example.invalid/worker",
        "versions": [{"version": "0.1.0", "protocol": 1, "releases": {platform.as_str():
        {"url": format!("file://{}", released["release"].as_str().unwrap()), "sha256": released["sha256"]}}}]});
    write_tree(
        dir.path(),
        &[
            ("sidecars/scope-sidecar-worker.json", &worker.to_string()),
            ("revoked.json", r#"{"plugins": [], "sidecars": []}"#),
        ],
    );
    (dir, releases)
}

// contract: cli.registry.checks-plugin-dependencies
#[test]
fn registry_build_checks_plugin_dependencies() {
    // A plugin dependency names the package of a listed plugin, and the sidecars of the index hold only sidecar
    // dependencies.
    let (dir, _releases) = dependency_tree(&[
        ("base", &[("@scope/sidecar-worker", "^0.1.0")]),
        (
            "ext",
            &[
                ("@scope/plugin-base", "^1.0.0"),
                ("@scope/sidecar-worker", "^0.1.0"),
            ],
        ),
    ]);
    let (code, _, stderr) = run(&["registry", "build", dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let built: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("index.json")).unwrap())
            .unwrap();
    assert_eq!(
        built["plugins"][1]["versions"][0]["sidecars"].to_string(),
        r#"{"@scope/sidecar-worker":"^0.1.0"}"#
    );
    let cases: [(Plugins, &str); 2] = [
        (
            &[("ext", &[("@scope/plugin-gone", "^1.0.0")])],
            "sok: ext 1.0.0: dependency @scope/plugin-gone is neither a plugin nor a sidecar of the registry\n",
        ),
        (
            &[
                ("base", &[("@scope/sidecar-worker", "^0.1.0")]),
                ("ext", &[("@scope/plugin-base", "^2.0.0")]),
            ],
            "sok: ext 1.0.0: plugin dependency @scope/plugin-base ^2.0.0 is satisfied by no listed version\n",
        ),
    ];
    for (plugins, want) in cases {
        let (dir, _releases) = dependency_tree(plugins);
        let (code, _, stderr) = run(&["registry", "build", dir.text()]);
        assert_eq!((code, stderr.as_str()), (1, want));
        assert!(
            !dir.path().join("index.json").exists(),
            "a failed build wrote index.json"
        );
    }
}

// contract: cli.registry.checks-plugin-dependencies
#[test]
fn registry_build_reads_a_union_in_the_plugin_dependencies() {
    // A union is satisfied when a listed version is inside one of its parts, and the index keeps its text.
    let (dir, _releases) = dependency_tree(&[
        ("base", &[("@scope/sidecar-worker", "^0.1.0")]),
        (
            "ext",
            &[
                ("@scope/plugin-base", "^2.0.0 || ^1.0.0"),
                ("@scope/sidecar-worker", "^0.3.0 || ^0.1.0"),
            ],
        ),
    ]);
    let (code, _, stderr) = run(&["registry", "build", dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let built: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("index.json")).unwrap())
            .unwrap();
    assert_eq!(
        built["plugins"][1]["versions"][0]["sidecars"].to_string(),
        r#"{"@scope/sidecar-worker":"^0.3.0 || ^0.1.0"}"#
    );
    // A union of which no part holds a listed version is refused with its text.
    let (dir, _releases) = dependency_tree(&[
        ("base", &[("@scope/sidecar-worker", "^0.1.0")]),
        ("ext", &[("@scope/plugin-base", "^2.0.0 || ^3.0.0")]),
    ]);
    let (code, _, stderr) = run(&["registry", "build", dir.text()]);
    assert_eq!(
        (code, stderr.as_str()),
        (
            1,
            "sok: ext 1.0.0: plugin dependency @scope/plugin-base ^2.0.0 || ^3.0.0 is satisfied by no listed version\n"
        )
    );
}

// contract: cli.registry.rejects-without-writing
#[test]
fn registry_build_rejects_a_mismatch_without_writing_the_index() {
    type Change = fn(&Registry);
    let cases: [(Change, &str); 7] = [
        (
            |r| {
                replace_in(
                    &r.dir.path().join("plugins/probe.json"),
                    r#""sha256": ""#,
                    r#""sha256": "0"#,
                )
            },
            "sha256 must be 64 lowercase hexadecimal digits",
        ),
        (
            |r| {
                replace_in(
                    &r.dir.path().join("plugins/probe.json"),
                    &r.plugin.1,
                    &"0".repeat(64),
                )
            },
            "plugin probe 0.2.0 package: ",
        ),
        (
            |r| {
                replace_in(
                    &r.dir.path().join("plugins/probe.json"),
                    r#""engines": {"soksak": "^0.0.2"}"#,
                    r#""engines": {"soksak": "^0.0.3"}"#,
                )
            },
            "plugin probe 0.2.0 package: package.json engines.soksak is ^0.0.2, the entry says ^0.0.3",
        ),
        (
            |r| {
                replace_in(
                    &r.dir.path().join("plugins/probe.json"),
                    r#""sidecars": {"@scope/sidecar-worker": "^0.1.0"}"#,
                    r#""sidecars": {"@scope/sidecar-worker": "~0.1.0"}"#,
                )
            },
            r#"plugin probe 0.2.0 package: plugin.json dependencies {"@scope/sidecar-worker":"^0.1.0"} differ from the entry {"@scope/sidecar-worker":"~0.1.0"}"#,
        ),
        (
            |r| {
                std::fs::rename(
                    r.dir.path().join("packs/starter.json"),
                    r.dir.path().join("packs/first.json"),
                )
                .unwrap()
            },
            "packs/first.json holds starter; its file name must be starter.json",
        ),
        (
            |r| std::fs::remove_file(r.dir.path().join("revoked.json")).unwrap(),
            "revoked.json: ",
        ),
        (
            |r| {
                replace_in(
                    &r.dir.path().join("packs/starter.json"),
                    r#"["probe"]"#,
                    r#"["probe", "missing"]"#,
                )
            },
            "registry index: pack starter names unknown plugin missing",
        ),
    ];
    for (change, want) in cases {
        let registry = registry_tree();
        change(&registry);
        let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
        assert!(
            code == 1 && stderr.contains(want),
            "code {code} stderr {stderr:?}, want {want:?}"
        );
        assert!(
            !registry.dir.path().join("index.json").exists(),
            "a failed build wrote index.json"
        );
    }
}

/// The sha256 of the bytes that core_tree writes as the zip of an application bundle.
const CORE_SUM: &str = "9a4ecbf3c69aa41b219ba50b64dc4dbdaa99ee57e6217a3b50598f498892786d";

/// Writes the registry of registry_tree with a core.json that lists one core release; returns the registry and the
/// path of the release.
fn core_tree() -> (Registry, PathBuf) {
    let registry = registry_tree();
    let release = registry
        .dir
        .path()
        .join("soksak-0.0.9-darwin-arm64-wailsv3.zip");
    std::fs::write(&release, "the zip of an application bundle").unwrap();
    let core = format!(
        r#"{{"versions": [{{"version": "0.0.9", "releases": {{"darwin-arm64-wailsv3": {{"url": "file://{}", "sha256": "{CORE_SUM}"}}}}}}]}}"#,
        release.display()
    );
    write_tree(registry.dir.path(), &[("core.json", &core)]);
    (registry, release)
}

// contract: cli.registry.lists-core-releases
#[test]
fn registry_build_lists_the_core_releases_after_checking_their_hashes() {
    let (registry, release) = core_tree();
    let (code, stdout, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.contains("\"core\": 1,"),
        "stdout {stdout:?} does not count the core release"
    );
    let index = std::fs::read_to_string(registry.dir.path().join("index.json")).unwrap();
    let want = format!(
        r#"  "core": {{
    "versions": [
      {{
        "version": "0.0.9",
        "releases": {{
          "darwin-arm64-wailsv3": {{
            "url": "file://{}",
            "sha256": "{CORE_SUM}"
          }}
        }}
      }}
    ]
  }},
"#,
        release.display()
    );
    assert!(index.contains(&want), "the index has no core list: {index}");
    // An index of a registry without core.json lists no core release.
    let plain = registry_tree();
    let (code, stdout, stderr) = run(&["registry", "build", plain.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\"core\": 0,"), "{stdout}");
    let index = std::fs::read_to_string(plain.dir.path().join("index.json")).unwrap();
    assert!(!index.contains("\"core\""), "{index}");
}

// contract: cli.registry.lists-core-releases
#[test]
fn registry_build_lists_the_core_key_of_each_host() {
    for host in ["tauriv2", "wailsv3", "mygo", "gpuikit"] {
        let (registry, _) = core_tree();
        let key = format!("darwin-arm64-{host}");
        replace_in(
            &registry.dir.path().join("core.json"),
            "darwin-arm64-wailsv3",
            &key,
        );
        let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
        assert_eq!(code, 0, "{key}: {stderr}");
        let index = std::fs::read_to_string(registry.dir.path().join("index.json")).unwrap();
        assert!(
            index.contains(&format!("\"{key}\": {{")),
            "the index lists no {key} release: {index}"
        );
    }
}

/// Writes a copy of the index whose version 1.0.0 of plugin ext records the plugin dependency name with range, and returns
/// the folder that holds it with its file: URL.
fn previous_with_dependency(index: &Path, name: &str, range: &str) -> (Folder, String) {
    let mut document: Value = serde_json::from_slice(&std::fs::read(index).unwrap()).unwrap();
    let plugin = document["plugins"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["id"] == "ext")
        .unwrap();
    plugin["versions"][0]["plugins"] = json!({ name: range });
    let folder = Folder::new("registry");
    let path = folder.path().join("previous.json");
    std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    (folder, format!("file://{}", path.display()))
}

// contract: cli.registry.carries-unchanged-releases
#[test]
fn registry_build_carries_the_releases_that_the_previous_index_lists_unchanged() {
    let registry = registry_tree();
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let index = registry.dir.path().join("index.json");
    let previous = Folder::new("registry");
    let previous_path = previous.path().join("previous.json");
    std::fs::copy(&index, &previous_path).unwrap();
    let location = format!("file://{}", previous_path.display());
    // The unchanged plugin release is removed, so a build that reads it fails. The sidecar release moves to a file of the
    // same bytes, so its entry changes and the build reads that release once.
    let moved = format!("{}.moved", registry.sidecar.0);
    std::fs::copy(&registry.sidecar.0, &moved).unwrap();
    std::fs::remove_file(&registry.plugin.0).unwrap();
    std::fs::remove_file(&registry.sidecar.0).unwrap();
    replace_in(
        &registry
            .dir
            .path()
            .join("sidecars/scope-sidecar-worker.json"),
        &registry.sidecar.0,
        &moved,
    );
    let (code, stdout, stderr) = run(&[
        "registry",
        "build",
        registry.dir.text(),
        "--previous",
        &location,
    ]);
    assert_eq!(code, 0, "{stderr}");
    let index_text = index.to_str().unwrap();
    // The summary is compared as JSON in its pretty form: the order of its members is not part of it.
    assert!(
        stdout.starts_with("{\n  \"") && stdout.ends_with("\n}\n"),
        "{stdout}"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).expect("the summary is JSON"),
        serde_json::from_str::<serde_json::Value>(&format!(
            "{{\n  \"carried\": 1,\n  \"core\": 0,\n  \"index\": \"{index_text}\",\n  \"packs\": 1,\n  \"plugins\": 1,\n  \"read\": 1,\n  \"sidecars\": 1\n}}\n"
        ))
        .unwrap()
    );
}

// contract: cli.registry.checks-carried-dependencies
#[test]
fn registry_build_judges_a_carried_plugin_version_by_its_recorded_dependencies() {
    let (dir, _releases) =
        dependency_tree(&[("base", &[]), ("ext", &[("@scope/plugin-base", "^1.0.0")])]);
    let (code, _, stderr) = run(&["registry", "build", dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let index = dir.path().join("index.json");
    let written = std::fs::read(&index).unwrap();
    // ext 1.0.0 is unchanged, so it is carried, and its recorded dependency no listed version satisfies.
    let (_unsatisfied, location) = previous_with_dependency(&index, "@scope/plugin-base", "^2.0.0");
    let (code, _, stderr) = run(&["registry", "build", dir.text(), "--previous", &location]);
    assert_eq!(code, 1);
    assert!(
        stderr.contains(
            "plugin dependency @scope/plugin-base ^2.0.0 is satisfied by no listed version"
        ),
        "{stderr}"
    );
    // ext 1.0.0 records a dependency that names neither a listed plugin nor a listed sidecar.
    let (_unknown, location) = previous_with_dependency(&index, "@scope/plugin-gone", "^1.0.0");
    let (code, _, stderr) = run(&["registry", "build", dir.text(), "--previous", &location]);
    assert_eq!(code, 1);
    assert!(
        stderr.contains(
            "dependency @scope/plugin-gone is neither a plugin nor a sidecar of the registry"
        ),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read(&index).unwrap(),
        written,
        "a failed build changed index.json"
    );
}

// contract: cli.registry.rejects-a-previous-index-without-writing
#[test]
fn registry_build_rejects_a_previous_index_that_is_missing_invalid_or_of_another_format() {
    let registry = registry_tree();
    let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
    assert_eq!(code, 0, "{stderr}");
    let index = registry.dir.path().join("index.json");
    let written = std::fs::read(&index).unwrap();
    let folder = Folder::new("registry");
    let write = |name: &str, text: String| -> String {
        let path = folder.path().join(name);
        std::fs::write(&path, text).unwrap();
        format!("file://{}", path.display())
    };
    // A format 2 index whose plugin version has no plugins member.
    let mut without_plugins: Value = serde_json::from_slice(&written).unwrap();
    without_plugins["plugins"][0]["versions"][0]
        .as_object_mut()
        .unwrap()
        .remove("plugins");
    let locations = [
        format!("file://{}", folder.path().join("missing.json").display()),
        write("invalid.json", r#"{"format": 1}"#.to_string()),
        write(
            "format1.json",
            r#"{"format": 1, "plugins": [], "sidecars": [], "packs": [], "revoked": {"plugins": [], "sidecars": []}}"#
                .to_string(),
        ),
        write("without-plugins.json", without_plugins.to_string()),
        "relative/index.json".to_string(),
    ];
    for location in locations {
        let (code, _, stderr) = run(&[
            "registry",
            "build",
            registry.dir.text(),
            "--previous",
            &location,
        ]);
        assert_eq!(code, 1, "{location}");
        assert!(
            stderr.contains(&location),
            "{stderr} does not name {location}"
        );
        assert_eq!(
            std::fs::read(&index).unwrap(),
            written,
            "{location}: a failed build changed index.json"
        );
    }
}

// contract: cli.registry.rejects-malformed-core-releases
#[test]
fn registry_build_rejects_malformed_core_releases_without_writing_the_index() {
    type Change = fn(&Registry, &Path);
    let cases: [(Change, &str); 7] = [
        (
            |r, _| {
                replace_in(
                    &r.dir.path().join("core.json"),
                    "darwin-arm64-wailsv3",
                    "darwin-arm64",
                )
            },
            "registry core 0.0.9: darwin-arm64 is not <platform>-<host>",
        ),
        (
            |r, _| {
                replace_in(
                    &r.dir.path().join("core.json"),
                    "darwin-arm64-wailsv3",
                    "darwin-arm64-electron",
                )
            },
            "registry core 0.0.9: unknown host electron",
        ),
        (
            |r, _| {
                replace_in(
                    &r.dir.path().join("core.json"),
                    "darwin-arm64-wailsv3",
                    "plan9-arm64-wailsv3",
                )
            },
            "registry core 0.0.9: unknown platform plan9-arm64",
        ),
        (
            |r, release| {
                let twice = format!(
                    r#""versions": [{{"version": "0.0.9", "releases": {{"darwin-arm64-tauriv2": {{"url": "file://{}", "sha256": "{}"}}}}}}, "#,
                    release.display(),
                    "a".repeat(64)
                );
                replace_in(&r.dir.path().join("core.json"), r#""versions": ["#, &twice)
            },
            "registry core: version 0.0.9 appears twice",
        ),
        (
            |r, _| {
                replace_in(
                    &r.dir.path().join("core.json"),
                    r#"{"versions""#,
                    r#"{"extra": 1, "versions""#,
                )
            },
            "registry core: unknown field extra",
        ),
        (
            |_, release| std::fs::write(release, "another zip").unwrap(),
            "core 0.0.9 darwin-arm64-wailsv3: ",
        ),
        (
            |r, _| {
                replace_in(
                    &r.dir.path().join("revoked.json"),
                    r#""sidecars": []"#,
                    r#""sidecars": [], "core": [{"version": "0.0.8", "reason": "broken"}]"#,
                )
            },
            "registry index: revoked core 0.0.8 is not listed",
        ),
    ];
    for (change, want) in cases {
        let (registry, release) = core_tree();
        change(&registry, &release);
        let (code, _, stderr) = run(&["registry", "build", registry.dir.text()]);
        assert!(
            code == 1 && stderr.contains(want),
            "code {code} stderr {stderr:?}, want {want:?}"
        );
        assert!(
            !registry.dir.path().join("index.json").exists(),
            "a failed build wrote index.json"
        );
    }
}
