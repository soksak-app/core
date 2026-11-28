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
