//! Checks the installation formats (docs/spec/installation.md) and the version selection.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use soksak_sok::install::{self, InstalledPlugin, InstalledSidecar, InstalledState, Selection};
use soksak_sok::platform;

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn release(name: &str) -> Value {
    json!({"url": format!("file:///releases/{name}"), "sha256": SHA})
}

fn plugin() -> Value {
    let version = |version: &str, core: &str| {
        json!({"version": version, "release": release(&format!("probe-{version}.tgz")), "engines": {"soksak": core},
            "sidecars": {"@scope/sidecar-worker": "^0.1.0"}})
    };
    json!({"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.", "license": "MIT",
        "repository": "https://example.invalid/probe",
        "versions": [version("0.1.0", "^0.0.1"), version("0.2.0", "^0.0.2"), version("0.3.0", "^0.0.2")]})
}

fn sidecar() -> Value {
    json!({"name": "@scope/sidecar-worker", "repository": "https://example.invalid/worker", "versions": [
        {"version": "0.1.0", "protocol": 1, "releases": {"darwin-arm64": release("a"), "darwin-x64": release("b")}},
        {"version": "0.1.1", "protocol": 1, "releases": {"darwin-arm64": release("c")}}]})
}

fn index() -> Value {
    // The index records the plugin dependencies of each version; a plugin entry does not hold them.
    let mut entry = plugin();
    for version in entry["versions"].as_array_mut().unwrap() {
        version["plugins"] = json!({});
    }
    entry["maker"] = json!("soksak");
    entry["categories"] = json!([]);
    entry["updated"] = json!("2026-11-28");
    entry["installs"] = json!(7);
    json!({"format": 4, "plugins": [entry], "sidecars": [sidecar()],
        "packs": [{"name": "starter", "description": "처음 설치하는 plugin.", "plugins": ["probe"]}],
        "revoked": {"plugins": [{"id": "probe", "version": "0.3.0", "reason": "breaks saved spaces"}], "sidecars": []}})
}

#[track_caller]
fn rejects<T: std::fmt::Debug>(result: Result<T, String>, want: &str) {
    match result {
        Err(error) if error.contains(want) => {}
        other => panic!("result {other:?}, want {want:?}"),
    }
}

// contract: install.version.ranges-and-order
#[test]
fn version_ranges_accept_exact_caret_tilde_and_bounded_forms() {
    for (text, min, below) in [
        ("0.0.2", "0.0.2", "0.0.3"),
        ("^0.0.2", "0.0.2", "0.1.0"),
        ("^0.2.3", "0.2.3", "0.3.0"),
        ("^1.2.3", "1.2.3", "2.0.0"),
        ("~1.2.3", "1.2.3", "1.3.0"),
        (">=0.0.2 <0.1.0", "0.0.2", "0.1.0"),
    ] {
        let range = install::parse_range(text).expect(text);
        assert_eq!(range.parts.len(), 1, "{text}");
        assert_eq!(
            (
                range.parts[0].min.to_string(),
                range.parts[0]
                    .below
                    .as_ref()
                    .map(|below| below.to_string())
                    .unwrap_or_default()
            ),
            (min.to_string(), below.to_string()),
            "{text}"
        );
    }
    assert!(install::satisfies("0.0.9", ">=0.0.2 <0.1.0"));
    assert!(!install::satisfies("0.1.0", ">=0.0.2 <0.1.0"));
    // A union has the bounds of each part in the order of the text.
    let union = install::parse_range("^0.0.39 || >=1.0.0 <2.0.0").expect("union");
    let bounds: Vec<(String, String)> = union
        .parts
        .iter()
        .map(|part| {
            (
                part.min.to_string(),
                part.below
                    .as_ref()
                    .map(|below| below.to_string())
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        bounds,
        [("0.0.39", "0.1.0"), ("1.0.0", "2.0.0")]
            .map(|(min, below)| (min.to_string(), below.to_string()))
    );
    // A part that is not one of the forms refuses the whole range, and the error names the range and the part.
    assert_eq!(
        install::parse_range("^0.0.1 || latest"),
        Err(r#"invalid version range "^0.0.1 || latest": invalid version range "latest": expected *, x.y.z, ^x.y.z, ~x.y.z, >=x.y.z, >=x.y.z <a.b.c or such ranges joined by " || ""#.to_string())
    );
    // * is >=0.0.0, that is, every version, with no upper bound.
    let any = install::parse_range("*").expect("*");
    assert_eq!(
        (
            any.parts.len(),
            any.parts[0].min.to_string(),
            any.parts[0].below.clone()
        ),
        (1, "0.0.0".to_string(), None)
    );
    for version in [
        "0.0.0",
        "0.0.4",
        "1.2.3",
        "4294967295.4294967295.4294967295",
    ] {
        assert!(
            install::satisfies(version, "*"),
            "* does not contain {version}"
        );
    }
    // >=x.y.z has only a lower bound and no upper bound.
    let lower = install::parse_range(">=0.0.6").expect(">=0.0.6");
    assert_eq!(
        (
            lower.parts.len(),
            lower.parts[0].min.to_string(),
            lower.parts[0].below.clone()
        ),
        (1, "0.0.6".to_string(), None)
    );
    assert!(install::satisfies("0.0.6", ">=0.0.6"));
    assert!(install::satisfies("0.1.0", ">=0.0.6"));
    assert!(!install::satisfies("0.0.5", ">=0.0.6"));
    assert!(
        install::parse_version("0.10.0").unwrap() > install::parse_version("0.9.9").unwrap(),
        "versions compare by number, not text"
    );
    for bad in [
        "**",
        "latest",
        "0.0",
        "01.0.0",
        ">=0.1.0 <0.1.0",
        "^0.0.2-beta",
        "4294967296.0.0",
        ">=",
        ">=0.0",
        ">= 0.0.6",
        ">=0.0.6 <",
    ] {
        rejects(install::parse_range(bad), "invalid version");
    }
}

// contract: install.version.ranges-and-order
#[test]
fn versions_and_ranges_refuse_the_forms_that_the_library_accepts() {
    for good in ["0.0.0", "4294967295.4294967295.4294967295"] {
        install::parse_version(good).expect(good);
    }
    for bad in [
        "1.2.3-beta",
        "1.2.3+build",
        "v1.2.3",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.02.3",
        "1.2.x",
        "1.2.3 ",
        "4294967296.0.0",
    ] {
        rejects(install::parse_version(bad), "invalid version");
    }
    for bad in [
        "1.x",
        "~>1.2",
        "1.2.3 - 2.3.4",
        ">1.2.3",
        "<2.0.0",
        "!=1.2.3",
        "=1.2.3",
        "1.2.3, 1.2.4",
        "*.*.*",
        "x",
        "~1.2.3-beta",
        ">=4294967296.0.0",
        "^4294967296.0.0",
        ">=1.0.0<2.0.0",
    ] {
        rejects(install::parse_range(bad), "invalid version");
    }
    assert!(!install::satisfies("1.2.3-beta", "*"));
    assert!(!install::satisfies("1.2.3", "1.x"));
}

// contract: install.package-json.fields-and-manifest
#[test]
fn package_json_declares_version_core_range_and_files_and_the_manifest_declares_sidecar_ranges() {
    let pkg = json!({"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"},
        "files": ["plugin.json", "ui"], "private": true});
    install::validate_package_json(&pkg).expect("package");
    let ranges = install::manifest_dependencies(
        &json!({"dependencies": {"@scope/sidecar-worker": "^0.1.0"}}),
    )
    .expect("manifest");
    assert_eq!(
        ranges.into_iter().collect::<Vec<_>>(),
        [("@scope/sidecar-worker".to_string(), "^0.1.0".to_string())]
    );
    assert!(
        install::manifest_dependencies(&json!({}))
            .expect("no dependencies")
            .is_empty()
    );
    rejects(
        install::manifest_dependencies(
            &json!({"dependencies": {"@scope/sidecar-worker": "latest"}}),
        ),
        "plugin.json dependencies @scope/sidecar-worker: invalid version range",
    );
    rejects(
        install::manifest_dependencies(&json!({"dependencies": ["@scope/sidecar-worker"]})),
        "plugin.json dependencies: expected an object",
    );
    for (field, value, want) in [
        (
            "engines",
            json!({}),
            "package.json engines.soksak: invalid version range null",
        ),
        (
            "files",
            json!(["ui"]),
            "package.json files: plugin.json is not listed",
        ),
        (
            "files",
            json!(["plugin.json", "../ui"]),
            "package.json files: expected paths inside the package",
        ),
        (
            "soksak",
            json!({"sidecars": {}}),
            "package.json soksak: the sidecars of a plugin and their ranges are the dependencies of plugin.json",
        ),
        (
            "version",
            json!("0.2"),
            r#"package.json version: invalid version "0.2": expected x.y.z"#,
        ),
        (
            "name",
            json!("Plugin"),
            "package.json name: expected a package.json name",
        ),
    ] {
        let mut changed = pkg.clone();
        changed[field] = value;
        rejects(install::validate_package_json(&changed), want);
    }
}

// contract: install.registry.entries
#[test]
fn registry_entries_reject_unknown_fields_bad_releases_and_repeated_versions() {
    install::validate_registry_plugin(&plugin()).expect("plugin");
    install::validate_registry_sidecar(&sidecar()).expect("sidecar");
    let mut extra = plugin();
    extra["homepage"] = json!("x");
    rejects(
        install::validate_registry_plugin(&extra),
        "registry plugin probe: unknown field homepage",
    );
    for (url, want) in [
        (
            "ftp://example.invalid/probe.tgz",
            "ftp://example.invalid/probe.tgz: the URL must be https: or an absolute file: URL",
        ),
        (
            "https:probe.tgz",
            "https:probe.tgz: the URL must be https: or an absolute file: URL",
        ),
        (
            "file:releases/probe.tgz",
            "file:releases/probe.tgz: url must be an absolute file: URL",
        ),
        (
            "file:///releases/probe.tgz?x=1",
            "file:///releases/probe.tgz?x=1: url must be an absolute file: URL without a query or fragment",
        ),
        (
            "file:///releases/%zz.tgz",
            "file:///releases/%zz.tgz: url has an invalid escape",
        ),
    ] {
        let mut changed = plugin();
        changed["versions"][0]["release"]["url"] = json!(url);
        rejects(
            install::validate_registry_plugin(&changed),
            &format!("registry plugin probe 0.1.0 release: {want}"),
        );
    }
    // The path of a file: URL, with its escapes read, names a file through the platform (docs/spec/installation.md#file-urls), and
    // the check of a location takes every absolute file: URL on every system.
    let system = platform::current().expect("the platform");
    for (url, unescaped) in [
        ("file:///srv/a%20b/probe.tgz", "/srv/a b/probe.tgz"),
        ("file:///C:/a%20b/probe.tgz", "/C:/a b/probe.tgz"),
    ] {
        assert_eq!(
            install::file_path(url),
            system.local_path(unescaped),
            "{url}"
        );
        assert_eq!(soksak_sok::fetch::check_location(url), Ok(()), "{url}");
    }
    // A location is a URL with a scheme of at least two characters, so a path on a drive letter of Windows is a path.
    for (location, want) in [
        ("https://example.invalid/index.json", true),
        ("file:///srv/index.json", true),
        ("ftp://example.invalid/x", true),
        (r"C:\registry\index.json", false),
        ("c:index.json", false),
        ("index.json", false),
        ("/srv/index.json", false),
    ] {
        assert_eq!(soksak_sok::fetch::is_url(location), want, "{location}");
    }
    let mut hash = plugin();
    hash["versions"][0]["release"]["sha256"] = json!("ABC");
    rejects(
        install::validate_registry_plugin(&hash),
        "sha256 must be 64 lowercase hexadecimal digits",
    );
    let mut twice = plugin();
    let first = twice["versions"][0].clone();
    twice["versions"].as_array_mut().unwrap().push(first);
    rejects(
        install::validate_registry_plugin(&twice),
        "registry plugin probe: version 0.1.0 appears twice",
    );
    let mut long = plugin();
    long["description"] = json!("가".repeat(201));
    rejects(
        install::validate_registry_plugin(&long),
        "description must be 1 to 200 characters",
    );
    long["description"] = json!("가".repeat(200));
    install::validate_registry_plugin(&long).expect("200 characters");
    let mut platform = sidecar();
    platform["versions"][0]["releases"]["darwin-ppc"] = release("x");
    rejects(
        install::validate_registry_sidecar(&platform),
        "registry sidecar @scope/sidecar-worker 0.1.0: unknown platform darwin-ppc",
    );
    let protocol: Value = serde_json::from_str(&sidecar().to_string().replacen(
        r#""protocol":1"#,
        r#""protocol":1.0"#,
        1,
    ))
    .unwrap();
    rejects(
        install::validate_registry_sidecar(&protocol),
        "registry sidecar @scope/sidecar-worker 0.1.0: protocol must be 1",
    );
    rejects(
        install::validate_registry_pack(
            &json!({"name": "starter", "description": "x", "plugins": []}),
        ),
        "registry pack starter: plugins must be plugin ids",
    );
    rejects(
        install::validate_revoked(
            &json!({"plugins": [{"id": "probe", "version": "0.1.0"}], "sidecars": []}),
        ),
        "registry revoked plugins probe: reason is required",
    );
}

// contract: install.registry.index-cross-checks
#[test]
fn registry_index_checks_names_packs_sidecar_ranges_and_revoked_versions() {
    install::validate_registry_index(&index()).expect("index");
    let mut pack = index();
    pack["packs"][0]["plugins"]
        .as_array_mut()
        .unwrap()
        .push(json!("missing"));
    rejects(
        install::validate_registry_index(&pack),
        "registry index: pack starter names unknown plugin missing",
    );
    let mut range = index();
    range["plugins"][0]["versions"][0]["sidecars"]["@scope/sidecar-worker"] = json!("^0.2.0");
    rejects(
        install::validate_registry_index(&range),
        "registry index: plugin probe 0.1.0 needs @scope/sidecar-worker ^0.2.0, which no version satisfies",
    );
    let mut unknown = index();
    unknown["plugins"][0]["versions"][0]["sidecars"] = json!({"@scope/sidecar-gone": "^0.1.0"});
    rejects(
        install::validate_registry_index(&unknown),
        "registry index: plugin probe 0.1.0 needs unknown sidecar @scope/sidecar-gone",
    );
    let mut revoked = index();
    revoked["revoked"]["plugins"][0]["version"] = json!("9.9.9");
    rejects(
        install::validate_registry_index(&revoked),
        "registry index: revoked plugin probe 9.9.9 is not listed",
    );
    let mut duplicate = index();
    let mut other = plugin();
    other["id"] = json!("other");
    other["maker"] = json!("soksak");
    other["categories"] = json!([]);
    other["updated"] = json!("2026-11-28");
    other["installs"] = json!(7);
    for version in other["versions"].as_array_mut().unwrap() {
        version["plugins"] = json!({});
    }
    duplicate["plugins"].as_array_mut().unwrap().push(other);
    rejects(
        install::validate_registry_index(&duplicate),
        "registry index: package @scope/plugin-probe appears twice",
    );
    let mut format = index();
    format["format"] = json!(1);
    rejects(
        install::validate_registry_index(&format),
        "registry index: format must be 4",
    );
}

fn versions(selection: &Selection) -> Vec<String> {
    selection
        .sidecars
        .iter()
        .map(|item| format!("{} {}", item.name, item.version))
        .collect()
}

// contract: install.select.newest-usable
#[test]
fn installation_resolves_newest_usable_plugin_and_sidecar_versions() {
    let index = install::validate_registry_index(&index()).expect("index");
    let empty = InstalledState::empty();
    // 0.3.0 is revoked, so the check selects 0.2.0, and for the sidecar it selects 0.1.1, the newest version that has a darwin-arm64 asset.
    let arm = install::resolve_install(&index, "probe", "0.0.2", "darwin-arm64", &empty, &[])
        .expect("darwin-arm64");
    assert_eq!(arm.version.version, "0.2.0");
    assert_eq!(versions(&arm), ["@scope/sidecar-worker 0.1.1"]);
    assert_eq!(arm.sidecars[0].release.url, "file:///releases/c");
    // The darwin-x64 asset exists only in 0.1.0.
    let x64 = install::resolve_install(&index, "probe", "0.0.2", "darwin-x64", &empty, &[])
        .expect("darwin-x64");
    assert_eq!(versions(&x64), ["@scope/sidecar-worker 0.1.0"]);
    let old = install::resolve_install(&index, "probe", "0.0.1", "darwin-arm64", &empty, &[])
        .expect("core 0.0.1");
    assert_eq!(old.version.version, "0.1.0");
    rejects(
        install::resolve_install(&index, "probe", "0.1.0", "darwin-arm64", &empty, &[]),
        "plugin probe has no version for core 0.1.0",
    );
    rejects(
        install::resolve_install(&index, "probe", "0.0.2", "linux-x64", &empty, &[]),
        "sidecar @scope/sidecar-worker has no version for linux-x64 that satisfies every installed plugin: probe 0.2.0 needs ^0.1.0",
    );
    rejects(
        install::resolve_install(&index, "gone", "0.0.2", "darwin-arm64", &empty, &[]),
        "plugin gone is not in the registry",
    );
    // A version that does not satisfy the range of an installed plugin that names the plugin is not selected.
    rejects(
        install::resolve_install(
            &index,
            "probe",
            "0.0.2",
            "darwin-arm64",
            &empty,
            &[install::Need {
                who: "ext 1.0.0".into(),
                range: "^0.3.0".into(),
            }],
        ),
        "plugin probe has no version for core 0.0.2 that satisfies every installed plugin: ext 1.0.0 needs ^0.3.0",
    );
}

fn installed(id: &str, version: &str, range: &str, used: &str) -> InstalledState {
    let mut state = InstalledState::empty();
    state.plugins.insert(
        id.into(),
        InstalledPlugin {
            version: version.into(),
            path: format!("/config/plugins/{id}/{version}"),
            enabled: true,
            sidecars: [("@scope/sidecar-worker".to_string(), range.to_string())].into(),
        },
    );
    state.sidecars.insert(
        "@scope/sidecar-worker".into(),
        InstalledSidecar {
            version: used.into(),
            path: format!("/config/sidecars/scope-sidecar-worker/{used}/darwin-arm64"),
        },
    );
    state
}

// contract: install.select.shared-sidecar
#[test]
fn installation_keeps_one_sidecar_version_that_satisfies_every_installed_plugin() {
    let index = install::validate_registry_index(&index()).expect("index");
    let other = |range: &str, used: &str| installed("other", "1.0.0", range, used);
    // Another plugin uses 0.1.0 and that version satisfies both ranges, so the check keeps 0.1.0 instead of the newer 0.1.1.
    let kept = install::resolve_install(
        &index,
        "probe",
        "0.0.2",
        "darwin-arm64",
        &other("^0.1.0", "0.1.0"),
        &[],
    )
    .expect("kept");
    assert_eq!(versions(&kept), ["@scope/sidecar-worker 0.1.0"]);
    // When the range of another plugin allows only 0.1.0, the check selects 0.1.0, which satisfies both ranges.
    let exact = install::resolve_install(
        &index,
        "probe",
        "0.0.2",
        "darwin-arm64",
        &other("0.1.0", "0.1.0"),
        &[],
    )
    .expect("exact");
    assert_eq!(versions(&exact), ["@scope/sidecar-worker 0.1.0"]);
    // When no version satisfies the ranges together, selection fails and names each plugin and range.
    rejects(
        install::resolve_install(
            &index,
            "probe",
            "0.0.2",
            "darwin-arm64",
            &other("^0.2.0", "0.2.0"),
            &[],
        ),
        "sidecar @scope/sidecar-worker has no version for darwin-arm64 that satisfies every installed plugin: probe 0.2.0 needs ^0.1.0, other 1.0.0 needs ^0.2.0",
    );
    // The range of a previous version of the same plugin does not block the new version.
    let own = installed("probe", "0.1.0", "0.1.0", "0.1.0");
    let again = install::resolve_install(&index, "probe", "0.0.2", "darwin-arm64", &own, &[])
        .expect("self");
    assert_eq!(versions(&again), ["@scope/sidecar-worker 0.1.0"]);
}

// contract: install.names.releases-and-paths
#[test]
fn releases_and_installation_paths_follow_the_declared_names() {
    assert_eq!(
        install::plugin_install_path("probe", "0.2.0").as_deref(),
        Ok("plugins/probe/0.2.0")
    );
    assert_eq!(
        install::sidecar_install_path("@scope/sidecar-worker", "0.1.1", "darwin-arm64").as_deref(),
        Ok("sidecars/scope-sidecar-worker/0.1.1/darwin-arm64")
    );
    rejects(
        install::sidecar_install_path("@scope/sidecar-worker", "0.1.1", "solaris-sparc"),
        "unknown platform solaris-sparc",
    );
    rejects(
        install::plugin_install_path("../x", "0.2.0"),
        "invalid plugin id ../x",
    );
    assert_eq!(install::PLATFORMS.len(), 6);
}

// contract: install.plugin-id.core-reserved
#[test]
fn plugin_id_core_is_reserved_for_the_core_root() {
    rejects(
        install::plugin_install_path("core", "0.2.0"),
        "plugin id core is reserved for the core root",
    );
}

// contract: install.installed.consistency
#[test]
fn installed_state_names_one_version_of_each_plugin_and_sidecar() {
    let state = json!({"format": 3, "plugins": {
        "probe": {"version": "0.2.0", "path": "plugins/probe/0.2.0", "enabled": true,
            "sidecars": {"@scope/sidecar-worker": "^0.1.0"}},
        "side": {"version": "1.0.0", "path": "plugins/side/1.0.0", "enabled": false, "sidecars": {}}},
        "sidecars": {"@scope/sidecar-worker": {"version": "0.1.1", "path": "sidecars/scope-sidecar-worker/0.1.1/darwin-arm64"}}});
    let read = install::validate_installed(&state).expect("installed");
    assert_eq!(read.sidecars["@scope/sidecar-worker"].version, "0.1.1");
    assert_eq!(read.plugins["probe"].path, "plugins/probe/0.2.0");
    type Change = fn(&mut Value);
    let cases: [(Change, &str); 15] = [
        (
            |v| {
                _ = v["plugins"]["probe"]
                    .as_object_mut()
                    .unwrap()
                    .remove("enabled")
            },
            "plugins/installed.json probe: enabled must be true or false",
        ),
        (
            |v| v["plugins"]["side"]["package"] = json!("plugin-side"),
            "plugins/installed.json side: unknown field package",
        ),
        (
            |v| v["plugins"]["probe"]["previous"] = json!("0.1.0"),
            "plugins/installed.json probe: unknown field previous",
        ),
        (
            |v| _ = v.as_object_mut().unwrap().remove("sidecars"),
            "plugins/installed.json sidecars: expected an object",
        ),
        (
            |v| {
                _ = v["plugins"]["side"]
                    .as_object_mut()
                    .unwrap()
                    .remove("sidecars")
            },
            "plugins/installed.json side sidecars: expected an object",
        ),
        (
            |v| v["sidecars"] = json!({}),
            "plugins/installed.json probe: sidecar @scope/sidecar-worker has no version in use",
        ),
        (
            |v| v["sidecars"]["@scope/sidecar-worker"] = json!({"version": "0.2.0", "path": "sidecars/scope-sidecar-worker/0.2.0/darwin-arm64"}),
            "plugins/installed.json probe: sidecar @scope/sidecar-worker 0.2.0 does not satisfy ^0.1.0",
        ),
        (
            |v| {
                v["sidecars"]["unused"] =
                    json!({"version": "1.0.0", "path": "sidecars/unused/1.0.0/darwin-arm64"})
            },
            "plugins/installed.json: sidecar unused is named by no installed plugin",
        ),
        (
            |v| v["format"] = json!(1),
            "plugins/installed.json: format must be 3",
        ),
        (
            |v| v["plugins"]["probe"]["path"] = json!("/config/plugins/probe/0.2.0"),
            "plugins/installed.json probe: path must be plugins/probe/0.2.0",
        ),
        (
            |v| v["plugins"]["probe"]["path"] = json!("plugins/probe/../side/1.0.0"),
            "plugins/installed.json probe: path must be plugins/probe/0.2.0",
        ),
        (
            |v| {
                v["sidecars"]["@scope/sidecar-worker"]["path"] =
                    json!("sidecars/scope-sidecar-worker/0.1.0/darwin-arm64")
            },
            "plugins/installed.json sidecar @scope/sidecar-worker: path must be sidecars/scope-sidecar-worker/0.1.1/<platform>",
        ),
        (
            |v| {
                v["sidecars"]["@scope/sidecar-worker"]["path"] =
                    json!("sidecars/scope-sidecar-worker/0.1.1/plan9-arm64")
            },
            "plugins/installed.json sidecar @scope/sidecar-worker: path must be sidecars/scope-sidecar-worker/0.1.1/<platform>",
        ),
        (
            |v| {
                _ = v["sidecars"]["@scope/sidecar-worker"]
                    .as_object_mut()
                    .unwrap()
                    .remove("path")
            },
            "plugins/installed.json sidecar @scope/sidecar-worker: path must be sidecars/scope-sidecar-worker/0.1.1/<platform>",
        ),
        (
            |v| v["sidecars"]["@scope/sidecar-worker"] = json!("0.1.1"),
            "plugins/installed.json sidecar @scope/sidecar-worker: expected an object",
        ),
    ];
    for (change, want) in cases {
        let mut value = state.clone();
        change(&mut value);
        rejects(install::validate_installed(&value), want);
    }
}

const GRANTED_STATE: &str = r#"{"format": 3, "plugins": {
    "lib": {"version": "1.2.0", "path": "plugins/lib/1.2.0", "enabled": true, "sidecars": {}},
    "old": {"version": "1.0.0", "path": "plugins/old/1.0.0", "enabled": false, "sidecars": {}},
    "probe": {"version": "0.2.0", "path": "plugins/probe/0.2.0", "enabled": true, "sidecars": {}},
    "view": {"version": "1.0.0", "path": "plugins/view/1.0.0", "enabled": true, "sidecars": {}}},
    "sidecars": {}}"#;

const GRANTED_PROBE: &str = r#"{"id": "probe",
    "extends": {
        "list": {"version": "1.1.0", "schema": {}, "modules": {"format": "shared/format.js", "table": "shared/table.js"}},
        "bare": {"schema": {}, "modules": {"x": "shared/x.js"}}},
    "contributes": {
        "lib.panel": [{"range": "^1.0.0", "module": "ui/probe-panel.js"}],
        "lib.panel2": [{"range": "^2.0.0", "module": "ui/probe-panel2.js"}],
        "lib.gone": [{"range": "*", "module": "ui/probe-gone.js"}]}}"#;

const GRANTED_VIEW: &str = r#"{"id": "view",
    "contributes": {
        "probe.list": [{"range": "^1.0.0", "module": "ui/view-list.js"}, {"range": "^2.0.0", "module": "ui/view-old.js"}],
        "probe.bare": [{"range": "*", "module": "ui/view-bare.js"}],
        "probe.nope": [{"range": "*", "module": "ui/view-nope.js"}],
        "gone.point": [{"range": "*", "module": "ui/view-gone.js"}],
        "old.panel": [{"range": "*", "module": "ui/view-disabled.js"}]}}"#;

const GRANTED_LIB: &str = r#"{"id": "lib",
    "extends": {
        "panel": {"version": "1.4.0", "schema": {}, "modules": {"util": "shared/util.js"}},
        "panel2": {"version": "1.4.0", "schema": {}, "modules": {"m2": "shared/m2.js"}}},
    "contributes": {"probe.list": [{"range": "1.1.0", "module": "ui/lib-list.js"}]}}"#;

const GRANTED_OLD: &str = r#"{"id": "old",
    "extends": {"panel": {"version": "1.0.0", "schema": {}, "modules": {"m": "shared/m.js"}}},
    "contributes": {"probe.list": [{"range": "*", "module": "ui/old-list.js"}]}}"#;

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("fixture")
}

/// The files of the granted item fixtures. The manifest of plugin `id` is replaced by `replacement` when it is not empty.
fn granted_files(id: &str, replacement: &str) -> BTreeMap<String, install::PluginFiles> {
    let mut manifests: Vec<(String, String)> = [
        ("probe", GRANTED_PROBE),
        ("view", GRANTED_VIEW),
        ("lib", GRANTED_LIB),
        ("old", GRANTED_OLD),
    ]
    .map(|(name, text)| (name.to_string(), text.to_string()))
    .to_vec();
    if !replacement.is_empty() {
        for (name, text) in manifests.iter_mut() {
            if name.as_str() == id {
                *text = replacement.to_string();
            }
        }
    }
    manifests
        .into_iter()
        .map(|(name, text)| {
            let files = install::PluginFiles {
                package: format!("plugin-{name}"),
                manifest: parsed(&text),
            };
            (name, files)
        })
        .collect()
}

// contract: install.granted-items
#[test]
fn granted_items_list_the_modules_and_shared_targets_of_each_requester() {
    let state = install::validate_installed(&parsed(GRANTED_STATE)).unwrap();
    let cases: [(&str, Vec<&str>); 3] = [
        // The items of view and lib to the points of probe with a granted range, and the shared targets of probe.list.
        (
            "probe",
            vec![
                "/modules/plugin-lib/ui/lib-list.js",
                "/modules/plugin-view/ui/view-list.js",
                "/shared/lib.panel/util.js",
                "/shared/probe.bare/x.js",
                "/shared/probe.list/format.js",
                "/shared/probe.list/table.js",
            ],
        ),
        // The shared targets of probe.list, to which view contributes a granted item.
        (
            "view",
            vec![
                "/shared/probe.list/format.js",
                "/shared/probe.list/table.js",
            ],
        ),
        // The module of probe to the point panel of lib, the shared targets of panel and of list, to which lib contributes.
        (
            "lib",
            vec![
                "/modules/plugin-probe/ui/probe-panel.js",
                "/shared/lib.panel/util.js",
                "/shared/lib.panel2/m2.js",
                "/shared/probe.list/format.js",
                "/shared/probe.list/table.js",
            ],
        ),
    ];
    for (requester, want) in cases {
        let got = install::granted_files(&state, &granted_files("", ""), requester);
        assert_eq!(
            got,
            Ok(want.iter().map(|path| path.to_string()).collect::<Vec<_>>()),
            "{requester}"
        );
    }
}

// contract: install.granted-items
#[test]
fn granted_provider_reads_its_own_shared_modules_without_contributors() {
    let state = install::validate_installed(&parsed(
        r#"{"format":3,"plugins":{"probe":{"version":"0.2.0","path":"plugins/probe/0.2.0","enabled":true,"sidecars":{}}},"sidecars":{}}"#,
    ))
    .unwrap();
    let files = BTreeMap::from([(
        "probe".to_string(),
        install::PluginFiles {
            package: "plugin-probe".to_string(),
            manifest: parsed(GRANTED_PROBE),
        },
    )]);
    assert_eq!(
        install::granted_files(&state, &files, "probe").unwrap(),
        vec![
            "/shared/probe.bare/x.js",
            "/shared/probe.list/format.js",
            "/shared/probe.list/table.js"
        ]
    );
    let state = install::validate_installed(&parsed(
        r#"{"format":3,"plugins":{"probe":{"version":"0.2.0","path":"plugins/probe/0.2.0","enabled":true,"sidecars":{}},"view":{"version":"1.0.0","path":"plugins/view/1.0.0","enabled":true,"sidecars":{}}},"sidecars":{}}"#,
    ))
    .unwrap();
    let files = granted_files("view", r#"{"id":"view"}"#);
    assert_eq!(
        install::granted_files(&state, &files, "view").unwrap(),
        Vec::<String>::new()
    );
}

// contract: install.granted-items
#[test]
fn granted_items_reject_malformed_declarations_and_unknown_requesters() {
    let state = install::validate_installed(&parsed(GRANTED_STATE)).unwrap();
    rejects(
        install::granted_files(&state, &granted_files("", ""), "missing"),
        "plugin missing is not installed",
    );
    let mut files = granted_files("", "");
    files.remove("lib");
    rejects(
        install::granted_files(&state, &files, "probe"),
        "installed plugin lib has no package.json and plugin.json",
    );
    let cases: [(&str, String, &str); 5] = [
        (
            "probe",
            GRANTED_PROBE.replacen(r#""version": "1.1.0""#, r#""version": "1.x""#, 1),
            r#"invalid version "1.x""#,
        ),
        (
            "view",
            GRANTED_VIEW.replacen(r#""range": "^1.0.0""#, r#""range": "^x""#, 1),
            r#"invalid version range "^x""#,
        ),
        (
            "view",
            GRANTED_VIEW.replacen(
                r#""module": "ui/view-list.js""#,
                r#""module": "../view-list.js""#,
                1,
            ),
            "module must be a relative path",
        ),
        (
            "probe",
            GRANTED_PROBE.replacen(r#""lib.gone""#, r#""lib""#, 1),
            "contributes lib: the key must be <plugin id>.<point>",
        ),
        (
            "probe",
            GRANTED_PROBE.replacen(r#""shared/x.js""#, "3", 1),
            "module must be a relative path",
        ),
    ];
    for (id, manifest, want) in cases {
        let files = granted_files(id, &manifest);
        rejects(install::granted_files(&state, &files, "probe"), want);
    }
}

// contract: install.registry.index-cross-checks
#[test]
fn registry_index_is_format_4_and_each_plugin_carries_maker_categories_and_updated() {
    let mut valid = index();
    valid["format"] = json!(4);
    valid["plugins"][0]["maker"] = json!("soksak");
    valid["plugins"][0]["categories"] = json!([]);
    valid["plugins"][0]["updated"] = json!("2026-11-28");
    valid["plugins"][0]["installs"] = json!(7);
    install::validate_registry_index(&valid).expect("a format 4 index with its fields");
    let mut format_2 = valid.clone();
    format_2["format"] = json!(2);
    rejects(
        install::validate_registry_index(&format_2).map(|_| ()),
        "registry index: format must be 4, found 2",
    );
    let mut missing = valid.clone();
    missing["plugins"][0]
        .as_object_mut()
        .unwrap()
        .remove("maker");
    rejects(
        install::validate_registry_index(&missing).map(|_| ()),
        "registry index: plugin probe: maker is required",
    );
    let mut long = valid.clone();
    long["plugins"][0]["maker"] = json!("m".repeat(101));
    rejects(
        install::validate_registry_index(&long).map(|_| ()),
        "registry index: plugin probe: maker must be 1 to 100 characters",
    );
    let mut category = valid.clone();
    category["plugins"][0]["categories"] = json!(["no-such-category"]);
    rejects(
        install::validate_registry_index(&category).map(|_| ()),
        "registry index: plugin probe: categories category no-such-category is not a plugin category of core",
    );
    let mut date = valid.clone();
    date["plugins"][0]["updated"] = json!("2026-02-30");
    date["plugins"][0]["installs"] = json!(7);
    rejects(
        install::validate_registry_index(&date).map(|_| ()),
        "registry index: plugin probe: updated must be a UTC date of the form YYYY-MM-DD",
    );
}
