//! The keychain store of the secret settings (docs/spec/settings.md#secret-settings). The item of a plugin and a key is the
//! generic password of the service of the configuration directory (`service_of`) with the account `<plugin>/<key>`. A plugin id or a key that does not match its form is
//! refused before the keychain is called, and the refusal names the argument and never the value. The key of an account of a custom
//! provider is the item of the same service with the account `<plugin>/account/<id>` (docs/spec/plugins.md#custom-providers), which no
//! secret setting names because a setting key holds no `/`.

use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::platform;

/// The keychain service of the secret settings of the default configuration directory
/// (docs/spec/settings.md#secret-settings).
pub const PLAIN_SECRET_SERVICE: &str = "app.soksak.plugin-secret";

/// The absolute path of directory without a trailing slash, with symbolic links resolved when it exists.
fn normalized_directory(directory: &Path) -> PathBuf {
    let absolute = if directory.is_absolute() {
        directory.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(current) => current.join(directory),
            Err(_) => directory.to_path_buf(),
        }
    };
    let cleaned: PathBuf = absolute
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    // default: a directory that does not exist yet has no links to resolve, so its cleaned absolute path names it.
    dunce::canonicalize(&cleaned).unwrap_or(cleaned)
}

/// The keychain service of the configuration directory config_dir: the plain service when it is the default directory
/// default_dir, compared after the same normalization, and otherwise the plain service with the first 12 hexadecimal
/// digits of the SHA-256 of the normalized path. No default_dir names no default directory
/// (docs/spec/settings.md#secret-settings).
pub fn service_of(config_dir: &Path, default_dir: Option<&Path>) -> String {
    let config = normalized_directory(config_dir);
    if default_dir.is_some_and(|default| normalized_directory(default) == config) {
        return PLAIN_SECRET_SERVICE.to_string();
    }
    let digest = Sha256::digest(config.as_os_str().as_encoded_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{PLAIN_SECRET_SERVICE}.{}", &hex[..12])
}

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
pub fn set(service: &str, plugin: &str, key: &str, value: &str) -> Result<(), String> {
    let account = account(plugin, key)?;
    platform::current()?
        .secret_set(service, &account, value.as_bytes())
        .map_err(|error| format!("secret {account}: {error}"))
}

/// Returns the value of the secret setting of plugin and key, with found false when no item exists.
pub fn get(service: &str, plugin: &str, key: &str) -> Result<SecretValue, String> {
    let account = account(plugin, key)?;
    let stored = platform::current()?
        .secret_get(service, &account)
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
pub fn delete(service: &str, plugin: &str, key: &str) -> Result<(), String> {
    let account = account(plugin, key)?;
    platform::current()?
        .secret_delete(service, &account)
        .map_err(|error| format!("secret {account}: {error}"))
}

/// The form of an account identifier, which accountHomeCreate checks (`account_run`): 1 to 40 of `[a-z0-9_-]`
/// (docs/spec/plugins.md#accounts).
static ACCOUNT_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9_-]{1,40}$").expect("account id pattern"));

/// Returns the account of the keychain item of the key of the account id of plugin, `<plugin>/account/<id>`. A plugin or an id
/// outside its form is refused with the text of accountHomeCreate before the keychain is called
/// (docs/spec/native-surfaces.md#account-runs).
pub fn account_key_account(plugin: &str, id: &str) -> Result<String, String> {
    if !PLUGIN_ID.is_match(plugin) {
        return Err(format!(
            "account home: plugin {plugin} is not a plugin identifier"
        ));
    }
    if !ACCOUNT_ID.is_match(id) {
        return Err(format!("account home {id} is not an account identifier"));
    }
    Ok(format!("{plugin}/account/{id}"))
}

/// Writes value, the key of the account id of plugin, replacing an earlier key. A value that is not a non-empty text is refused,
/// and a keychain failure is answered with `account key <id>: <reason>`; neither holds the value.
pub fn account_key_set(
    service: &str,
    plugin: &str,
    id: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    let account = account_key_account(plugin, id)?;
    let value = value
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("account key {id}: the value is not a non-empty text"))?;
    platform::current()?
        .secret_set(service, &account, value.as_bytes())
        .map_err(|error| format!("account key {id}: {error}"))
}

/// Returns the key of the account id of plugin, with found false and the empty text when no item exists.
pub fn account_key_get(service: &str, plugin: &str, id: &str) -> Result<SecretValue, String> {
    let account = account_key_account(plugin, id)?;
    let stored = platform::current()?
        .secret_get(service, &account)
        .map_err(|error| format!("account key {id}: {error}"))?;
    match stored {
        None => Ok(SecretValue {
            found: false,
            value: String::new(),
        }),
        Some(bytes) => {
            let value = String::from_utf8(bytes)
                .map_err(|_| format!("account key {id}: the stored value is not UTF-8"))?;
            Ok(SecretValue { found: true, value })
        }
    }
}

/// Removes the key of the account id of plugin. Removing a missing item succeeds.
pub fn account_key_delete(service: &str, plugin: &str, id: &str) -> Result<(), String> {
    let account = account_key_account(plugin, id)?;
    platform::current()?
        .secret_delete(service, &account)
        .map_err(|error| format!("account key {id}: {error}"))
}

#[cfg(test)]
#[path = "secret_test.rs"]
mod secret_test;
