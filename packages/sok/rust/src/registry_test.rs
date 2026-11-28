//! Tests of the newest version of a registry plugin, which the registry build reads for its index entry.

use super::newest_version;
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
