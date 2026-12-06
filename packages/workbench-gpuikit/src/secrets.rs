//! The secret settings of the loaded plugins ([secret settings](../../../docs/spec/settings.md#secret-settings)): the declared
//! secret keys, the checks of `core.settings.secret.set` and `core.settings.secret.clear`, and the stored state of each key that the
//! window found through the keychain host calls, which `core.settings.secret` reports. The value of a key is never kept.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::settings_plugins::{Form, PluginSetting};

/// SecretKey is a declared secret setting: its plugin and its key.
#[derive(Clone, Debug, PartialEq)]
pub struct SecretKey {
    pub plugin: String,
    pub key: String,
}

impl SecretKey {
    /// name returns the setting name `<plugin>.<key>`.
    pub fn name(&self) -> String {
        format!("{}.{}", self.plugin, self.key)
    }

    /// place returns the place of an error of the key, `secret <plugin>.<key>`, which the error display path shows before its text.
    pub fn place(&self) -> String {
        format!("secret {}", self.name())
    }
}

/// declared_keys returns the secret keys that settings declare, in their order.
pub fn declared_keys(settings: &[PluginSetting]) -> Vec<SecretKey> {
    settings
        .iter()
        .filter(|setting| setting.form == Form::Secret)
        .filter_map(|setting| {
            let (plugin, key) = setting.key.split_once('.')?;
            Some(SecretKey {
                plugin: plugin.to_string(),
                key: key.to_string(),
            })
        })
        .collect()
}

/// secret_key returns the key that `{plugin, key}` of params names, and refuses a key that is not a declared secret setting with
/// `secret <plugin>.<key> is not a declared secret setting`, before the keychain is called.
pub fn secret_key(settings: &[PluginSetting], params: &Value) -> Result<SecretKey, String> {
    let text = |name: &str| {
        params[name]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("secret: {name} is {}, not a text", params[name]))
    };
    let key = SecretKey {
        plugin: text("plugin")?,
        key: text("key")?,
    };
    if !declared_keys(settings).contains(&key) {
        return Err(format!("{} is not a declared secret setting", key.place()));
    }
    Ok(key)
}

/// secret_value returns the text `value` of params for key, and refuses another value with `secret <plugin>.<key>: the value is not
/// a text`.
pub fn secret_value(key: &SecretKey, params: &Value) -> Result<String, String> {
    params["value"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{}: the value is not a text", key.place()))
}

/// Secrets holds the stored state of each secret key by its name, true while the keychain holds a value, for each key that a read
/// or a command of the window found; a key whose read failed has no state. unsupported is the refusal `not implemented on <os>` of a
/// platform without a keychain, once a keychain call answered it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Secrets {
    pub states: BTreeMap<String, bool>,
    pub unsupported: Option<String>,
}

impl Secrets {
    /// failed records error, the failure of a keychain call: the refusal of a platform without a keychain makes the secrets
    /// unsupported.
    pub fn failed(&mut self, error: &str) {
        if error.starts_with("not implemented on ") {
            self.unsupported = Some(error.to_string());
        }
    }

    /// status returns the status `core.settings.secret`: `set` or `unset` by the name of each key with a state.
    pub fn status(&self) -> Value {
        Value::Object(Map::from_iter(self.states.iter().map(|(name, set)| {
            (
                name.clone(),
                Value::from(if *set { "set" } else { "unset" }),
            )
        })))
    }
}
