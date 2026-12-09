use super::account;
use crate::exposure::authorize_main_caller;

// contract: settings.secret.host-calls
#[test]
fn a_valid_plugin_and_key_name_the_item_of_their_account() {
    assert_eq!(
        account("tty", "assets.path"),
        Ok("tty/assets.path".to_string())
    );
}

// contract: settings.secret.host-calls
#[test]
fn an_invalid_plugin_id_is_refused_before_the_keychain_is_called() {
    assert_eq!(
        account("Bad_ID", "assets.path"),
        Err("secret plugin id \"Bad_ID\" does not match the identifier form".to_string()),
    );
}

// contract: settings.secret.host-calls
#[test]
fn an_invalid_key_is_refused_before_the_keychain_is_called() {
    assert_eq!(
        account("tty", "Bad Key"),
        Err("secret key \"Bad Key\" does not match the identifier form".to_string()),
    );
}

// contract: settings.secret.host-calls
#[test]
fn secret_get_is_served_only_to_the_main_webview() {
    assert!(authorize_main_caller("main", "main", "secretGet").is_ok());
    assert!(authorize_main_caller("surface-main-probe", "main", "secretGet").is_err());
}

// The service of a configuration directory is the plain service for the default directory and the plain service with the
// first 12 hexadecimal digits of the SHA-256 of the canonical path for any other one (docs/spec/settings.md#secret-settings).
// contract: settings.secret.host-calls
#[test]
fn the_secret_service_is_hashed_for_a_directory_other_than_the_default() {
    use std::path::Path;
    let cases: [(&str, &str, Option<&str>, &str); 4] = [
        (
            "the example of the spec",
            "/srv/soksak/test-a",
            Some("/srv/soksak/default"),
            "app.soksak.plugin-secret.d95be5b1a12b",
        ),
        (
            "a trailing slash",
            "/srv/soksak/test-a/",
            Some("/srv/soksak/default"),
            "app.soksak.plugin-secret.d95be5b1a12b",
        ),
        (
            "no default directory",
            "/srv/soksak/test-a",
            None,
            "app.soksak.plugin-secret.d95be5b1a12b",
        ),
        (
            "the default directory",
            "/srv/soksak/default",
            Some("/srv/soksak/default/"),
            "app.soksak.plugin-secret",
        ),
    ];
    for (name, config, default, want) in cases {
        assert_eq!(
            super::service_of(Path::new(config), default.map(Path::new)),
            want,
            "{name}"
        );
    }
}

// The hashed string is the canonical path, with symbolic links resolved, and a default directory reached through a
// symbolic link is the default directory (docs/spec/settings.md#secret-settings).
// contract: settings.secret.host-calls
#[cfg(unix)]
#[test]
fn the_secret_service_compares_and_hashes_the_canonical_path() {
    use sha2::{Digest, Sha256};
    use std::path::Path;
    let real = tempfile::tempdir().expect("temporary directory");
    let links = tempfile::tempdir().expect("temporary directory");
    let link = links.path().join("link");
    std::os::unix::fs::symlink(real.path(), &link).expect("symbolic link");
    let canonical = dunce::canonicalize(real.path()).expect("canonical path");
    assert_eq!(
        super::service_of(&canonical, Some(&link)),
        super::PLAIN_SECRET_SERVICE
    );
    let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        super::service_of(&link, Some(Path::new("/srv/soksak/default"))),
        format!("{}.{}", super::PLAIN_SECRET_SERVICE, &hex[..12])
    );
}

// The default directory is the user configuration directory joined with the identifier of the build, the directory that
// the host opens without --config-dir (docs/spec/projects.md#persistence).
// contract: settings.secret.host-calls
#[test]
fn the_default_configuration_directory_is_the_identifier_under_the_user_configuration_directory() {
    let base = std::path::Path::new("/srv/soksak/user-config");
    assert_eq!(
        crate::workspace::default_config_directory_in(base),
        base.join(soksak_sok::identity::identity())
    );
}
