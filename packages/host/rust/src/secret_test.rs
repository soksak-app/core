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

// The key of an account of a custom provider is the item `<plugin>/account/<id>` of the service of the secret settings, which no
// secret setting names because a setting key holds no `/` (docs/spec/plugins.md#custom-providers).
// contract: account.key.host-calls
#[test]
fn the_key_of_an_account_is_the_item_of_its_plugin_and_identifier() {
    assert_eq!(
        super::account_key_account("agents", "mesh"),
        Ok("agents/account/mesh".to_string())
    );
    assert!(super::account("agents", "account/mesh").is_err());
}

// The host checks plugin and id as accountHomeCreate does, with its texts, before the keychain (docs/spec/native-surfaces.md#account-runs).
// contract: account.key.host-calls
#[test]
fn an_account_key_refuses_a_plugin_and_an_id_with_the_texts_of_account_home_create() {
    let config = std::path::Path::new("/srv/soksak/config");
    for (plugin, id) in [("Bad_Plugin", "mesh"), ("agents", "Bad Id"), ("agents", ""), ("agents", "../x")] {
        let home = crate::account_run::create(config, plugin, id, "claude").unwrap_err();
        assert_eq!(super::account_key_account(plugin, id).unwrap_err(), home, "{plugin} {id}");
    }
    assert_eq!(
        super::account_key_account("Bad_Plugin", "mesh").unwrap_err(),
        "account home: plugin Bad_Plugin is not a plugin identifier"
    );
    assert_eq!(
        super::account_key_account("agents", "Bad Id").unwrap_err(),
        "account home Bad Id is not an account identifier"
    );
}

// A value that is not a non-empty text is refused before the keychain, and the refusal holds no value.
// contract: account.key.host-calls
#[test]
fn an_account_key_set_refuses_a_value_that_is_not_a_non_empty_text() {
    use serde_json::json;
    for value in [json!(""), json!(null), json!(5), json!(["fake-key-0000"])] {
        assert_eq!(
            super::account_key_set("service", "agents", "mesh", &value),
            Err("account key mesh: the value is not a non-empty text".to_string()),
            "{value}"
        );
    }
    assert_eq!(
        super::account_key_set("service", "Bad_Plugin", "mesh", &json!("fake-key-0000")),
        Err("account home: plugin Bad_Plugin is not a plugin identifier".to_string())
    );
}

// contract: account.key.host-calls
#[test]
fn the_account_key_calls_are_served_only_to_the_main_webview() {
    for call in ["accountKeySet", "accountKeyGet", "accountKeyDelete"] {
        assert!(authorize_main_caller("main", "main", call).is_ok());
        assert!(authorize_main_caller("surface-main-probe", "main", call).is_err());
    }
}
