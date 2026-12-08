//! Tests of the newest version of a registry plugin, which the registry build reads for its index entry, and of the check of
//! a sidecar release against its sidecar.json.

use super::{PACKAGE_ROOT, check_sidecar_release, newest_version};
use crate::install::RegistryPlugin;
use serde_json::json;

/// A registry plugin whose versions are the given version texts.
fn plugin(versions: &[&str]) -> RegistryPlugin {
    let versions: Vec<_> = versions
        .iter()
        .map(|version| {
            json!({
                "version": version,
                "release": {"url": "https://github.com/a/b/releases/download/v/p.tgz", "sha256": "0"},
                "engines": {"soksak": ">=0.0.0"},
                "sidecars": {},
                "plugins": {},
            })
        })
        .collect();
    serde_json::from_value(json!({
        "id": "p",
        "package": "p",
        "name": "p",
        "description": "d",
        "license": "MIT",
        "repository": "https://github.com/a/b",
        "maker": "m",
        "categories": [],
        "updated": "2026-01-01",
        "installs": 0,
        "versions": versions,
    }))
    .unwrap()
}

// contract: cli.registry.newest-version-is-semver
#[test]
fn the_newest_version_is_the_highest_semver_version() {
    let plugin = plugin(&["1.0.0", "1.2.0", "1.1.9"]);
    assert_eq!(newest_version(&plugin).unwrap().version, "1.2.0");
}

// contract: cli.registry.newest-version-is-semver
#[test]
fn a_version_that_is_not_semver_is_refused_with_its_text() {
    let plugin = plugin(&["1.0.0", "v2"]);
    let error = newest_version(&plugin).unwrap_err();
    assert!(error.starts_with("plugin p version v2 "), "{error}");
}

/// A sidecar release whose package folder holds the files of contents.
fn sidecar_release(contents: &[(&str, &str)]) -> Vec<u8> {
    let mut release = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::default(),
    ));
    for (name, content) in contents {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o755);
        header.set_entry_type(tar::EntryType::Regular);
        release
            .append_data(
                &mut header,
                format!("{PACKAGE_ROOT}{name}"),
                content.as_bytes(),
            )
            .expect("a release entry");
    }
    release
        .into_inner()
        .expect("the tar stream of the release")
        .finish()
        .expect("the compressed release")
}

/// The file of the declared executable path in a release of Windows is the path with `.exe`, and in a release of another
/// platform the path itself (the Go registry test of the same name).
// contract: cli.plugin.sidecar-release-holds-the-file-of-its-platform
#[test]
fn a_sidecar_release_holds_the_file_of_its_platform() {
    let declaration = r#"{"executable": "build/worker", "replay": {"executable": "build/replay"}}"#;
    let windows = sidecar_release(&[
        ("sidecar.json", declaration),
        ("build/worker.exe", "w"),
        ("build/replay.exe", "r"),
    ]);
    let unix = sidecar_release(&[
        ("sidecar.json", declaration),
        ("build/worker", "w"),
        ("build/replay", "r"),
    ]);
    for platform in ["windows-x64", "windows-arm64"] {
        check_sidecar_release(&windows, platform)
            .unwrap_or_else(|error| panic!("the release of {platform} was refused: {error}"));
        assert_eq!(
            check_sidecar_release(&unix, platform).unwrap_err(),
            "sidecar.json: executable build/worker.exe is not in the release"
        );
    }
    for platform in ["darwin-arm64", "linux-x64"] {
        check_sidecar_release(&unix, platform)
            .unwrap_or_else(|error| panic!("the release of {platform} was refused: {error}"));
        assert_eq!(
            check_sidecar_release(&windows, platform).unwrap_err(),
            "sidecar.json: executable build/worker is not in the release"
        );
    }
}

/// A declared executable path that ends with `.exe` is refused for every member that holds one (the Go registry test of the
/// same name).
// contract: cli.plugin.declared-executable-names-no-exe
#[test]
fn a_declared_executable_path_with_exe_is_refused() {
    let cases = [
        (
            r#"{"executable": "build/worker.exe"}"#,
            "sidecar.json: executable build/worker.exe names the extension .exe, which Windows adds",
        ),
        (
            r#"{"executable": "build/worker", "replay": {"executable": "build/replay.EXE"}}"#,
            "sidecar.json: replay.executable build/replay.EXE names the extension .exe, which Windows adds",
        ),
        (
            r#"{"executable": "build/worker", "helpers": [{"name": "h", "executable": "build/helper.Exe"}]}"#,
            "sidecar.json: helpers[0].executable build/helper.Exe names the extension .exe, which Windows adds",
        ),
    ];
    for (declaration, want) in cases {
        let release = sidecar_release(&[
            ("sidecar.json", declaration),
            ("build/worker.exe", "w"),
            ("build/worker.exe.exe", "w"),
        ]);
        assert_eq!(
            check_sidecar_release(&release, "windows-x64").unwrap_err(),
            want,
            "{declaration}"
        );
    }
}
