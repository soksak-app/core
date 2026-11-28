//! The keychain store of the secret settings (docs/spec/settings.md#secret-settings). The item of a plugin and a key is the
//! generic password of SECRET_SERVICE with the account `<plugin>/<key>`. A plugin id or a key that does not match its form is
//! refused before the keychain is called, and the refusal names the argument and never the value.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::platform;

/// The keychain service of the secret settings (docs/spec/settings.md#secret-settings).
pub const SECRET_SERVICE: &str = "app.soksak.plugin-secret";

/// The form of a plugin id, which the Go host also checks (`accountPluginIdentifier`).
static PLUGIN_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]*$").expect("plugin id pattern"));

/// The form of a secret setting key, the key of a settings item of the manifest (`secretKeyIdentifier`).
static SECRET_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z][A-Za-z0-9-]*(\.[a-z][A-Za-z0-9-]*)*$").expect("secret key pattern")
});

/// The value of a secret setting, with found false when no item exists.
#[derive(Serialize)]
pub struct SecretValue {
    pub found: bool,
    pub value: String,
}

/// Returns the account of the keychain item of plugin and key. A plugin id or a key that does not match its form is refused
/// before the keychain is called.
pub fn account(plugin: &str, key: &str) -> Result<String, String> {
    if !PLUGIN_ID.is_match(plugin) {
        return Err(format!(
            "secret plugin id {plugin:?} does not match the identifier form"
        ));
    }
    if !SECRET_KEY.is_match(key) {
        return Err(format!(
            "secret key {key:?} does not match the identifier form"
        ));
    }
    Ok(format!("{plugin}/{key}"))
}

/// Writes the value of the secret setting of plugin and key, replacing an earlier value.
pub fn set(plugin: &str, key: &str, value: &str) -> Result<(), String> {
    let account = account(plugin, key)?;
    platform::current()?
        .secret_set(SECRET_SERVICE, &account, value.as_bytes())
        .map_err(|error| format!("secret {account}: {error}"))
}

/// Returns the value of the secret setting of plugin and key, with found false when no item exists.
pub fn get(plugin: &str, key: &str) -> Result<SecretValue, String> {
    let account = account(plugin, key)?;
    let stored = platform::current()?
        .secret_get(SECRET_SERVICE, &account)
        .map_err(|error| format!("secret {account}: {error}"))?;
    match stored {
        None => Ok(SecretValue {
            found: false,
            value: String::new(),
        }),
        Some(bytes) => {
            let value = String::from_utf8(bytes)
                .map_err(|_| format!("secret {account}: the stored value is not UTF-8"))?;
            Ok(SecretValue { found: true, value })
        }
    }
}

/// Removes the secret setting of plugin and key. Removing a missing item succeeds.
pub fn delete(plugin: &str, key: &str) -> Result<(), String> {
    let account = account(plugin, key)?;
    platform::current()?
        .secret_delete(SECRET_SERVICE, &account)
        .map_err(|error| format!("secret {account}: {error}"))
}

#[cfg(test)]
#[path = "secret_test.rs"]
mod secret_test;
