//! The secret settings of the loaded plugins ([secret settings](../../../docs/spec/settings.md#secret-settings)): the declared
//! secret keys, the checks of `core.settings.secret.set` and `core.settings.secret.clear`, and the stored state of each key that the
//! window found through the keychain host calls, which `core.settings.secret` reports. The value of a key is never kept.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::settings_plugins::{Form, PluginSetting};

/// SecretKey is a declared secret setting: its plugin, its key and its consumer, the one plugin that may read its value.
#[derive(Clone, Debug, PartialEq)]
pub struct SecretKey {
    pub plugin: String,
    pub key: String,
    pub consumer: String,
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
        .filter_map(|setting| {
            let Form::Secret(consumer) = &setting.form else {
                return None;
            };
            let (plugin, key) = setting.key.split_once('.')?;
            Some(SecretKey {
                plugin: plugin.to_string(),
                key: key.to_string(),
                consumer: consumer.clone(),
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
    let (plugin, key) = (text("plugin")?, text("key")?);
    declared_keys(settings)
        .into_iter()
        .find(|declared| declared.plugin == plugin && declared.key == key)
        .ok_or_else(|| format!("secret {plugin}.{key} is not a declared secret setting"))
}

/// check_reader refuses caller, the plugin that asks for the value of key, or none for a caller that is no plugin, unless it is the
/// consumer of key: `secret <plugin>.<key> is read by <consumer> only`.
pub fn check_reader(key: &SecretKey, caller: Option<&str>) -> Result<(), String> {
    match caller == Some(key.consumer.as_str()) {
        true => Ok(()),
        false => Err(format!("{} is read by {} only", key.place(), key.consumer)),
    }
}

/// secret_value returns the text `value` of params for key, and refuses another value with `secret <plugin>.<key>: the value is not
/// a text`.
pub fn secret_value(key: &SecretKey, params: &Value) -> Result<String, String> {
    params["value"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{}: the value is not a text", key.place()))
}

/// stored_value returns the stored value of the answer of the host call `secretGet`, `{found, value}` (`settings.secret.host-calls`),
/// or none when found is false, and refuses another answer with `secretGet answered <answer>, not {found, value}`.
pub fn stored_value(answer: &Value) -> Result<Option<String>, String> {
    match (answer["found"].as_bool(), answer["value"].as_str()) {
        (Some(true), Some(value)) => Ok(Some(value.to_string())),
        (Some(false), Some(_)) => Ok(None),
        _ => Err(format!("secretGet answered {answer}, not {{found, value}}")),
    }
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
