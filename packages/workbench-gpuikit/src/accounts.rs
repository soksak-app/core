//! The accounts of the plugins that declare `accounts` ([accounts](../../../docs/spec/plugins.md#accounts)): the records of the plugin
//! key `accounts`, which the window reads from the plugin keys of the workspace snapshot and stores through the workspace operation
//! `pluginData` against the value that it read, the homes `<shared root>/<plugin>/<id>` that every application uses, and the runs of the
//! declared programs `status`, `login` and `logout` through `accountRun`. An account of a custom provider holds its model mapping in its
//! record and its key in the keychain through `accountKeySet`, `accountKeyGet` and `accountKeyDelete`, and runs no account program
//! ([custom providers](../../../docs/spec/plugins.md#custom-providers)). The status `core.accounts` reports the accounts while the
//! settings tab shows the agents page.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::{
    host_calls::Calls,
    shell::{Model, Screen},
};

/// ACCOUNT_COMMANDS are the commands of the buttons of an account list, with the commands of the key and of the model mapping of an
/// account of a custom provider.
pub const ACCOUNT_COMMANDS: [&str; 10] = [
    "core.accounts.add",
    "core.accounts.remove",
    "core.accounts.login",
    "core.accounts.login-cancel",
    "core.accounts.logout",
    "core.accounts.key-set",
    "core.accounts.key-clear",
    "core.accounts.model-add",
    "core.accounts.model-set",
    "core.accounts.model-remove",
];

/// CLAUDE_ALIASES are the aliases of a model mapping of the interface claude ([model mapping](../../../docs/spec/plugins.md#model-mapping)).
pub const CLAUDE_ALIASES: [&str; 4] = ["opus", "sonnet", "haiku", "fast"];

/// The error lines of a row of a model mapping: an empty alias, an alias that an earlier row holds, a claude alias outside
/// CLAUDE_ALIASES, an alias with white space, and an empty model or a model with white space.
pub const MODEL_ALIAS_EMPTY: &str = "별칭을 입력한다.";
pub const MODEL_ALIAS_HELD: &str = "이미 있는 별칭이다.";
pub const MODEL_ALIAS_CLAUDE: &str = "opus, sonnet, haiku, fast 중 하나다.";
pub const MODEL_ALIAS_SPACE: &str = "별칭에 공백을 쓸 수 없다.";
pub const MODEL_NAME_EMPTY: &str = "모델을 입력한다.";

/// ID_MAX is the most characters of an account identifier, ASCII characters of the form `^[a-z0-9_-]{1,40}$`.
pub const ID_MAX: usize = 40;

/// SOURCE_MAX is the most characters of the source of a login and LABEL_MAX of the label of a usage line that a status program
/// prints, Unicode scalar values ([accounts](../../../docs/spec/plugins.md#accounts)).
pub const SOURCE_MAX: usize = 80;
pub const LABEL_MAX: usize = 40;

/// ID_FORM is the line that an identifier outside the form `^[a-z0-9_-]{1,40}$` shows.
pub const ID_FORM: &str = "소문자, 숫자, _ - 만 쓸 수 있다.";

/// ID_HELD is the line that an identifier that a record holds shows.
pub const ID_HELD: &str = "이미 있는 식별자다.";

/// CHANGE_READS is the number of reads after which a change of the records fails, the limit of `runtime.data.change`.
const CHANGE_READS: usize = 64;

/// Provider is a custom provider of the accounts of a plugin: its identifier, its label, the kind whose CLI it runs and the first model
/// mapping of its accounts, `[]` when it declares none ([custom providers](../../../docs/spec/plugins.md#custom-providers)).
#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub id: String,
    pub label: String,
    pub interface: String,
    pub models: Vec<Value>,
}

/// Declared is the declaration `accounts` of a plugin: its kinds as value and label, its custom providers, its `programs`, the names of
/// its programs `status`, `login` and `logout`, and the format of its data key `accounts`.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub kinds: Vec<(String, String)>,
    pub providers: Vec<Provider>,
    pub programs: Value,
    pub status: String,
    pub login: String,
    pub logout: String,
    pub format: u64,
}

/// declared reads the declaration `accounts` of manifest, None for a plugin without one. The validator of `@soksak/plugin-api`
/// refuses a manifest of another form before the window loads it, so a form that differs here fails the plugin with its member.
pub fn declared(manifest: &Value) -> Result<Option<Declared>, String> {
    let Some(accounts) = manifest.get("accounts") else {
        return Ok(None);
    };
    // default: a reply without standard error text has no last line.
    // default: standard error without lines has no last line, and the reason names the exit status alone.
    // default: the error names a manifest without an id by the empty id; the plugin reader refuses such a manifest.
    let id = manifest["id"].as_str().unwrap_or_default();
    let refuse = |what: &str| format!("plugin {id}: accounts {what}");
    let kinds = accounts["kinds"]
        .as_array()
        .filter(|kinds| !kinds.is_empty())
        .ok_or_else(|| refuse("kinds must be a non-empty list of {value, label}"))?
        .iter()
        .map(
            |kind| match (kind["value"].as_str(), kind["label"].as_str()) {
                (Some(value), Some(label)) => Ok((value.to_string(), label.to_string())),
                _ => Err(refuse("kinds must be a non-empty list of {value, label}")),
            },
        )
        .collect::<Result<Vec<_>, _>>()?;
    let program = |role: &str| {
        accounts["programs"][role]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| refuse("programs must be {status, login, logout}"))
    };
    let format = match &manifest["data"]["accounts"]["format"] {
        Value::Null => 1,
        format => format
            .as_u64()
            .filter(|format| *format > 0)
            .ok_or_else(|| {
                refuse("requires the data key accounts with the scope plugin and the default []")
            })?,
    };
    let shape = || refuse("providers must be a list of {id, label, interface, base, models?}");
    let providers = match &accounts["providers"] {
        Value::Null => Vec::new(),
        Value::Array(providers) => providers
            .iter()
            .map(|provider| {
                let text = |member: &str| provider[member].as_str().map(str::to_string);
                let models = match &provider["models"] {
                    Value::Null => Vec::new(),
                    Value::Array(models) if models.iter().all(is_model_row) => models.clone(),
                    _ => return Err(shape()),
                };
                match (text("id"), text("label"), text("interface")) {
                    (Some(id), Some(label), Some(interface)) => Ok(Provider {
                        id,
                        label,
                        interface,
                        models,
                    }),
                    _ => Err(shape()),
                }
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err(shape()),
    };
    Ok(Some(Declared {
        kinds,
        providers,
        programs: manifest["programs"].clone(),
        status: program("status")?,
        login: program("login")?,
        logout: program("logout")?,
        format,
    }))
}

impl Declared {
    /// provider returns the custom provider whose identifier is kind, None for a kind.
    pub fn provider(&self, kind: &str) -> Option<&Provider> {
        self.providers.iter().find(|provider| provider.id == kind)
    }

    /// label returns the label of kind, the label of a declared kind or provider, and kind itself for a value that neither names.
    pub fn label<'a>(&'a self, kind: &'a str) -> &'a str {
        match self.provider(kind) {
            Some(provider) => &provider.label,
            None => self
                .kinds
                .iter()
                .find(|(value, _)| value == kind)
                .map_or(kind, |(_, label)| label.as_str()),
        }
    }

    /// declares returns whether kind is a declared kind or the identifier of a declared provider.
    fn declares(&self, kind: &str) -> bool {
        self.provider(kind).is_some() || self.kinds.iter().any(|(value, _)| value == kind)
    }
}

/// is_model_row returns whether row is a row of a model mapping, `{alias, model}` of two texts.
fn is_model_row(row: &Value) -> bool {
    row.as_object().is_some_and(|members| {
        members.len() == 2 && members["alias"].is_string() && members.get("model").is_some_and(Value::is_string)
    })
}

/// model_errors returns the error line of each row of models of the interface interface, None for a row without one
/// ([model mapping](../../../docs/spec/plugins.md#model-mapping)): an empty alias, an alias that an earlier row holds, a claude alias
/// outside the four, an alias with white space, and an empty model or a model with white space.
pub fn model_errors(models: &[Value], interface: &str) -> Vec<Option<&'static str>> {
    let word = |text: &str| !text.is_empty() && !text.chars().any(char::is_whitespace);
    let mut seen: Vec<&str> = Vec::new();
    models
        .iter()
        .map(|row| {
            // default: rows passed the record check, which requires two texts.
            let alias = row["alias"].as_str().unwrap_or_default();
            // default: as the alias, the record check requires the model as a text.
            let model = row["model"].as_str().unwrap_or_default();
            let error = if alias.is_empty() {
                Some(MODEL_ALIAS_EMPTY)
            } else if seen.contains(&alias) {
                Some(MODEL_ALIAS_HELD)
            } else if interface == "claude" && !CLAUDE_ALIASES.contains(&alias) {
                Some(MODEL_ALIAS_CLAUDE)
            } else if !word(alias) {
                Some(MODEL_ALIAS_SPACE)
            } else if !word(model) {
                Some(MODEL_NAME_EMPTY)
            } else {
                None
            };
            seen.push(alias);
            error
        })
        .collect()
}

/// Read is what the window read of an account: the state that its `status` run printed, or whether the keychain holds the key of an
/// account of a custom provider, each or its failure.
#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    State(Result<Value, String>),
    Key(Result<bool, String>),
}

/// Shown is the state of an account that its last `status` run read, or the failure of that run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub state: Option<Value>,
    pub error: Option<String>,
}

/// Accounts holds what the window knows of the accounts beyond their records: the shown state of each account by plugin and id, whether
/// the keychain holds the key of each account of a custom provider that a read or a key command found, the run of each login that runs,
/// the last run number that the window chose, and the fields of the row New account of each plugin. No key is held.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accounts {
    pub shown: BTreeMap<(String, String), Shown>,
    pub keys: BTreeMap<(String, String), bool>,
    pub logins: BTreeMap<(String, String), u64>,
    pub last_run: u64,
    pub new: BTreeMap<String, NewFields>,
}

/// NewFields is what the fields of the row New account of a plugin hold in the settings tab: the typed identifier, and the chosen kind, None
/// until the person chooses one, while the select shows the first declared kind ([accounts](../../../docs/spec/plugins.md#accounts)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewFields {
    pub id: String,
    pub kind: Option<String>,
}

/// FIELD_COMMANDS are the commands of the fields of the row New account.
pub const FIELD_COMMANDS: [&str; 2] = [
    "core.settings-tab.account-id",
    "core.settings-tab.account-kind",
];

/// ModelChange is a change of the model mapping of an account: a new empty row, the row at an index replaced, or the row at an index
/// removed.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelChange {
    Add,
    Set {
        index: usize,
        alias: String,
        model: String,
    },
    Remove {
        index: usize,
    },
}

impl ModelChange {
    /// row returns the row number of the change, counted from 1, and the number of the new row for an add, 0.
    pub fn row(&self) -> usize {
        match self {
            ModelChange::Add => 0,
            ModelChange::Set { index, .. } | ModelChange::Remove { index } => index + 1,
        }
    }

    /// apply returns models after the change, or None when the row at its index no longer stands, which a change of another window
    /// may have removed.
    pub fn apply(&self, models: &[Value]) -> Option<Vec<Value>> {
        let mut next = models.to_vec();
        match self {
            ModelChange::Add => next.push(json!({"alias": "", "model": ""})),
            ModelChange::Set {
                index,
                alias,
                model,
            } => *next.get_mut(*index)? = json!({"alias": alias, "model": model}),
            ModelChange::Remove { index } => {
                next.get(*index)?;
                next.remove(*index);
            }
        }
        Some(next)
    }
}

/// AccountOperation is a checked command of an account list with what its host calls need. A removal names whether the account is
/// an account of a custom provider, which runs no logout and deletes its key.
#[derive(Clone, Debug, PartialEq)]
pub enum AccountOperation {
    Add {
        plugin: String,
        id: String,
        kind: String,
        provider: Option<Provider>,
        key: Option<String>,
    },
    Remove {
        plugin: String,
        id: String,
        kind: String,
        provided: bool,
    },
    KeySet {
        plugin: String,
        id: String,
        value: String,
    },
    KeyClear {
        plugin: String,
        id: String,
    },
    Models {
        plugin: String,
        id: String,
        change: ModelChange,
    },
    Login {
        plugin: String,
        id: String,
        kind: String,
        run: u64,
    },
    Cancel {
        plugin: String,
        id: String,
        run: u64,
    },
    Logout {
        plugin: String,
        id: String,
        kind: String,
    },
}

/// Store is what a change of the records needs: the plugin, its declaration and the records that the window read.
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub plugin: String,
    pub declared: Declared,
    pub records: Vec<Value>,
}

impl Model {
    /// account_plugin returns the declaration of the accounts of the loaded plugin plugin, and refuses a plugin without one.
    pub fn account_plugin(&self, plugin: &str) -> Result<Declared, String> {
        self.plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.accounts.clone())
            .ok_or_else(|| format!("plugin {plugin} declares no accounts"))
    }

    /// account_records returns the stored records of plugin, `[]` while the plugin key stores no entry, and refuses an entry or a
    /// record of another form with the plugin and the reason.
    pub fn account_records(&self, plugin: &str) -> Result<Vec<Value>, String> {
        let declared = self.account_plugin(plugin)?;
        let data = self.plugin_data.as_ref().map_err(Clone::clone)?;
        records_of(
            plugin,
            &declared,
            data.get(plugin).and_then(|keys| keys.get("accounts")),
        )
    }

    /// accounts_status returns the status `core.accounts`: an entry for each loaded plugin that declares accounts, in the order of the
    /// plugin ids, while the settings tab shows the agents page or the page of a plugin that declares accounts, and null otherwise.
    pub fn accounts_status(&self) -> Result<Value, String> {
        if self.shown_account_plugins().is_empty() {
            return Ok(Value::Null);
        }
        let entries = self
            .account_plugins()
            .into_iter()
            .map(|plugin| {
                let accounts = self.account_rows(&plugin)?;
                Ok(json!({"plugin": plugin, "accounts": accounts}))
            })
            .collect::<Result<Vec<Value>, String>>()?;
        Ok(json!({"plugins": entries}))
    }

    /// account_plugins returns the ids of the loaded plugins that declare accounts, in their order.
    pub fn account_plugins(&self) -> Vec<String> {
        let mut plugins: Vec<String> = self
            .plugins
            .iter()
            .filter(|loaded| loaded.accounts.is_some())
            .map(|loaded| loaded.id.clone())
            .collect();
        plugins.sort_unstable();
        plugins
    }

    /// shown_account_plugins returns the plugins whose accounts the settings tab shows: every plugin that declares accounts on the
    /// agents page, the plugin of a plugin page when it declares accounts, and none on another page or screen.
    pub fn shown_account_plugins(&self) -> Vec<String> {
        if self.screen() != Screen::Settings {
            return Vec::new();
        }
        let plugins = self.account_plugins();
        match &self.settings.plugin {
            Some(plugin) => plugins.into_iter().filter(|id| id == plugin).collect(),
            None if self.settings.page == "agents" => plugins,
            None => Vec::new(),
        }
    }

    /// account_rows returns the entry of each account of plugin in the order of its records, as the status reports it.
    pub fn account_rows(&self, plugin: &str) -> Result<Vec<Value>, String> {
        self.account_records(plugin)?
            .iter()
            .map(|record| self.account_entry(plugin, record))
            .collect()
    }

    /// account_field runs `core.settings-tab.account-id {plugin, id}`, which keeps the typed identifier of the row New account of plugin, and
    /// `core.settings-tab.account-kind {plugin, kind}`, which keeps its chosen kind and refuses a kind that the plugin does not declare.
    pub fn account_field(&mut self, command: &str, params: &Value) -> Result<Value, String> {
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{command}: the parameter {key} is no text"))
        };
        let plugin = text("plugin")?;
        let declared = self.account_plugin(&plugin)?;
        match command {
            "core.settings-tab.account-id" => {
                let id = text("id")?;
                self.accounts.new.entry(plugin).or_default().id = id;
            }
            "core.settings-tab.account-kind" => {
                let kind = text("kind")?;
                if !declared.declares(&kind) {
                    return Err(format!("account kind {kind} is not declared by {plugin}"));
                }
                self.accounts.new.entry(plugin).or_default().kind = Some(kind);
            }
            _ => return Err(format!("{command} is no field of the row 새 계정")),
        }
        Ok(Value::Null)
    }

    /// new_account returns the typed identifier of the row New account of plugin and its kind, the chosen one or the first declared kind,
    /// which [declared] requires.
    pub fn new_account(&self, plugin: &str) -> Result<(String, String), String> {
        let declared = self.account_plugin(plugin)?;
        // default: a plugin whose row New account was never typed in holds no identifier and no chosen kind.
        let fields = self.accounts.new.get(plugin).cloned().unwrap_or_default();
        let kind = match fields.kind {
            Some(kind) => kind,
            None => declared.kinds[0].0.clone(),
        };
        Ok((fields.id, kind))
    }

    /// new_account_error returns the line under the identifier field of the row New account of plugin: the form of an identifier for a
    /// typed text outside it, the held identifier for one that a record holds, and None otherwise.
    pub fn new_account_error(&self, plugin: &str) -> Result<Option<&'static str>, String> {
        let (id, _) = self.new_account(plugin)?;
        if id.is_empty() {
            return Ok(None);
        }
        if !is_account_id(&id) {
            return Ok(Some(ID_FORM));
        }
        let held = self
            .account_records(plugin)?
            .iter()
            .any(|record| record["id"] == id.as_str());
        Ok(held.then_some(ID_HELD))
    }

    /// clear_new_ids clears the identifier of the row New account of each plugin, which a finished add and another page clear.
    pub fn clear_new_ids(&mut self) {
        for fields in self.accounts.new.values_mut() {
            fields.id.clear();
        }
    }

    /// account_entry returns the entry of the account record of plugin in the status: an account of a custom provider names its
    /// provider, its key state, null before its first read, and its mapping with the error of each row; an account of a kind holds null
    /// for each. A plugin that declares no accounts is refused with account_plugin's text.
    fn account_entry(&self, plugin: &str, record: &Value) -> Result<Value, String> {
        // default: account records passed the record check, which requires a text id; the empty id is not reached.
        let id = record["id"].as_str().unwrap_or_default().to_string();
        let key = (plugin.to_string(), id.clone());
        // default: an account that no login reported has no shown state.
        let shown = self.accounts.shown.get(&key).cloned().unwrap_or_default();
        let state = shown
            .state
            // default: an account without a reported state reports no login, source, until or usage.
            .unwrap_or_else(|| json!({"login": null, "source": null, "until": null, "usage": []}));
        // A record of a kind has no provider.
        let declared = self.account_plugin(plugin)?;
        // default: account records passed the record check, which requires a text kind.
        let provider = declared.provider(record["kind"].as_str().unwrap_or_default()).cloned();
        let (key_state, models) = match &provider {
            None => (Value::Null, Value::Null),
            Some(provider) => {
                // default: a provider record passed the record check, which requires its models.
                let rows = record["models"].as_array().cloned().unwrap_or_default();
                let errors = model_errors(&rows, &provider.interface);
                let models: Vec<Value> = rows
                    .iter()
                    .zip(errors)
                    .map(|(row, error)| json!({"alias": row["alias"], "model": row["model"], "error": error}))
                    .collect();
                let key = match self.accounts.keys.get(&key) {
                    Some(true) => json!("set"),
                    Some(false) => json!("unset"),
                    None => Value::Null,
                };
                (key, json!(models))
            }
        };
        Ok(json!({
            "id": id,
            "kind": record["kind"],
            "provider": provider.map(|provider| provider.id),
            "key": key_state,
            "models": models,
            "login": state["login"],
            "source": state["source"],
            "until": state["until"],
            "usage": state["usage"],
            "running": self.accounts.logins.contains_key(&key),
            "error": shown.error,
        }))
    }

    /// account_operation checks the command of an account list with params and returns the operation that it runs: the plugin
    /// declares accounts, an added identifier has the form of an identifier and no record holds it, an added kind is declared, the
    /// other commands name a record, and a login, a logout or a removal waits for no running login of the account.
    pub fn account_operation(
        &mut self,
        command: &str,
        params: &Value,
    ) -> Result<AccountOperation, String> {
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{command}: the parameter {key} is no text"))
        };
        let (plugin, id) = (text("plugin")?, text("id")?);
        let declared = self.account_plugin(&plugin)?;
        let records = self.account_records(&plugin)?;
        let record = records.iter().find(|record| record["id"] == id.as_str());
        let key = (plugin.clone(), id.clone());
        let running = self.accounts.logins.get(&key).copied();
        let stored = || {
            record
                .and_then(|record| record["kind"].as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("account {id} is not defined"))
        };
        // An account of a custom provider holds a key and a model mapping and has no login; an account of a kind is refused with
        // refusal by the commands of the key and of the mapping, and an account of a provider by a login and a logout.
        let provided = |refusal: String| {
            let kind = stored()?;
            match declared.provider(&kind) {
                Some(_) => Ok(kind),
                None => Err(refusal),
            }
        };
        let logs_in = || {
            let kind = stored()?;
            match declared.provider(&kind) {
                Some(_) => Err(format!("account {id} has no login, it holds a key")),
                None => Ok(kind),
            }
        };
        let row = || -> Result<usize, String> {
            // default: the row is shown in the refusal as the parameter that was given.
            let given = &params["row"];
            let models = record
                .and_then(|record| record["models"].as_array())
                .map_or(0, Vec::len);
            given
                .as_u64()
                .filter(|row| (1..=models as u64).contains(row))
                .map(|row| row as usize - 1)
                .ok_or_else(|| format!("account {id} has no models row {given}"))
        };
        let idle = || match running {
            Some(_) => Err(format!("the login of account {id} is running")),
            None => Ok(()),
        };
        match command {
            "core.accounts.add" => {
                let kind = text("kind")?;
                if !is_account_id(&id) {
                    return Err(ID_FORM.to_string());
                }
                if record.is_some() {
                    return Err(ID_HELD.to_string());
                }
                if !declared.declares(&kind) {
                    return Err(format!("account kind {kind} is not declared by {plugin}"));
                }
                let provider = declared.provider(&kind).cloned();
                let key = match (&params["key"], &provider) {
                    (Value::Null, _) => None,
                    (_, None) => return Err(format!("account kind {kind} takes no key")),
                    (Value::String(key), Some(_)) if !key.is_empty() => Some(key.clone()),
                    (_, Some(_)) => return Err(format!("the key of account {id} is empty")),
                };
                Ok(AccountOperation::Add {
                    plugin,
                    id,
                    kind,
                    provider,
                    key,
                })
            }
            "core.accounts.key-set" => {
                provided(format!("account {id} has no key, it logs in"))?;
                let value = params["value"]
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| format!("the key of account {id} is empty"))?
                    .to_string();
                Ok(AccountOperation::KeySet { plugin, id, value })
            }
            "core.accounts.key-clear" => {
                provided(format!("account {id} has no key, it logs in"))?;
                Ok(AccountOperation::KeyClear { plugin, id })
            }
            "core.accounts.model-add" | "core.accounts.model-set" | "core.accounts.model-remove" => {
                provided(format!("account {id} has no model mapping"))?;
                let change = match command {
                    "core.accounts.model-add" => ModelChange::Add,
                    "core.accounts.model-set" => {
                        let index = row()?;
                        ModelChange::Set {
                            index,
                            alias: text("alias")?,
                            model: text("model")?,
                        }
                    }
                    _ => ModelChange::Remove { index: row()? },
                };
                Ok(AccountOperation::Models { plugin, id, change })
            }
            "core.accounts.login-cancel" => {
                stored()?;
                let run = running.ok_or_else(|| format!("no login of account {id} is running"))?;
                Ok(AccountOperation::Cancel { plugin, id, run })
            }
            "core.accounts.remove" => {
                let kind = stored()?;
                idle()?;
                let provided = declared.provider(&kind).is_some();
                Ok(AccountOperation::Remove {
                    plugin,
                    id,
                    kind,
                    provided,
                })
            }
            "core.accounts.logout" => {
                let kind = logs_in()?;
                idle()?;
                Ok(AccountOperation::Logout { plugin, id, kind })
            }
            "core.accounts.login" => {
                let kind = logs_in()?;
                idle()?;
                self.accounts.last_run += 1;
                let run = self.accounts.last_run;
                self.accounts.logins.insert(key, run);
                Ok(AccountOperation::Login {
                    plugin,
                    id,
                    kind,
                    run,
                })
            }
            _ => Err(format!("{command} is no command of an account list")),
        }
    }

    /// account_store returns what a change of the records of plugin needs.
    pub fn account_store(&self, plugin: &str) -> Result<Store, String> {
        Ok(Store {
            plugin: plugin.to_string(),
            declared: self.account_plugin(plugin)?,
            records: self.account_records(plugin)?,
        })
    }

    /// next_account_run returns a run number that no open run of the window holds.
    pub fn next_account_run(&mut self) -> u64 {
        self.accounts.last_run += 1;
        self.accounts.last_run
    }

    /// take_account_state keeps the result of a `status` run of the account id of plugin: the state that it read, or its failure,
    /// which the row shows until a run reads the state in the inline form of the error display path. A failure that the row did not
    /// show records `error: account:<plugin>:<id>: <text>` once, with no toast ([accounts](../../../docs/spec/plugins.md#accounts)).
    /// It returns whether the result changed what the row shows.
    pub fn take_account_state(
        &mut self,
        plugin: &str,
        id: &str,
        read: Result<Value, String>,
    ) -> bool {
        let shown = self
            .accounts
            .shown
            .entry((plugin.to_string(), id.to_string()))
            .or_default();
        let held = (shown.state.clone(), shown.error.clone());
        let appeared = match read {
            Ok(state) => {
                shown.state = Some(state);
                shown.error = None;
                None
            }
            Err(error) => {
                let appeared = (shown.error.as_ref() != Some(&error)).then(|| error.clone());
                shown.error = Some(error);
                appeared
            }
        };
        let changed = (shown.state.clone(), shown.error.clone()) != held;
        if let Some(error) = appeared {
            self.record_error(&format!("account:{plugin}:{id}"), &error);
        }
        changed
    }

    /// take_read keeps read, what the window read of the account id of plugin, and returns whether the row changed.
    pub fn take_read(&mut self, plugin: &str, id: &str, read: Read) -> bool {
        match read {
            Read::State(read) => self.take_account_state(plugin, id, read),
            Read::Key(read) => self.take_key_state(plugin, id, read),
        }
    }

    /// end_login ends the running login of the account id of plugin.
    pub fn end_login(&mut self, plugin: &str, id: &str) {
        self.accounts
            .logins
            .remove(&(plugin.to_string(), id.to_string()));
    }

    /// take_key_state keeps whether the keychain holds the key of the account id of plugin of a custom provider, or the failure of its
    /// read, which the row shows as the failure of a status run; it returns whether the row changed.
    pub fn take_key_state(&mut self, plugin: &str, id: &str, read: Result<bool, String>) -> bool {
        let key = (plugin.to_string(), id.to_string());
        let held = (
            self.accounts.keys.get(&key).copied(),
            self.accounts.shown.get(&key).cloned(),
        );
        match read {
            Ok(found) => {
                self.accounts.keys.insert(key.clone(), found);
                if let Some(shown) = self.accounts.shown.get_mut(&key) {
                    shown.error = None;
                }
            }
            Err(error) => {
                return self.take_account_state(plugin, id, Err(error));
            }
        }
        (
            self.accounts.keys.get(&key).copied(),
            self.accounts.shown.get(&key).cloned(),
        ) != held
    }

    /// forget_account removes what the window knows of the removed account id of plugin.
    pub fn forget_account(&mut self, plugin: &str, id: &str) {
        let key = (plugin.to_string(), id.to_string());
        self.accounts.shown.remove(&key);
        self.accounts.keys.remove(&key);
    }
}

/// is_account_id returns whether id has the form `^[a-z0-9_-]{1,40}$` of an account identifier.
pub fn is_account_id(id: &str) -> bool {
    (1..=ID_MAX).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// records_of checks the stored entry of the key `accounts` of plugin, None while the key stores none, and returns its records.
fn records_of(
    plugin: &str,
    declared: &Declared,
    entry: Option<&Value>,
) -> Result<Vec<Value>, String> {
    let refuse = |reason: String| format!("plugin {plugin} data accounts: {reason}");
    let Some(entry) = entry else {
        return Ok(Vec::new());
    };
    let form = entry
        .as_object()
        .filter(|members| members.len() == 2 && members.contains_key("value"));
    let Some(members) = form else {
        return Err(refuse(format!(
            "the entry {entry} is not {{format, value}}"
        )));
    };
    if members["format"].as_u64() != Some(declared.format) {
        return Err(refuse(format!(
            "the entry has the format {}, not {}",
            members["format"], declared.format
        )));
    }
    let records = members["value"]
        .as_array()
        .ok_or_else(|| refuse("must be an array of {id, kind}".to_string()))?;
    let mut ids: Vec<&str> = Vec::new();
    for (index, record) in records.iter().enumerate() {
        // An account of a custom provider holds its model mapping too ([custom providers](../../../docs/spec/plugins.md#custom-providers)).
        let provided = record["kind"]
            .as_str()
            .is_some_and(|kind| declared.provider(kind).is_some());
        let size = if provided { 3 } else { 2 };
        let fields = record.as_object().filter(|fields| {
            fields.len() == size
                && fields.contains_key("id")
                && fields.contains_key("kind")
                && (!provided || fields.contains_key("models"))
        });
        if fields.is_none() {
            return Err(refuse(match provided {
                true => format!("record {index} must be {{id, kind, models}}"),
                false => format!("record {index} must be {{id, kind}}"),
            }));
        }
        if provided
            && !record["models"]
                .as_array()
                .is_some_and(|models| models.iter().all(is_model_row))
        {
            return Err(refuse(format!(
                "record {index} models must be a list of {{alias, model}}"
            )));
        }
        let id = record["id"]
            .as_str()
            .filter(|id| is_account_id(id))
            .ok_or_else(|| {
                refuse(format!(
                    "record {index} id {} is not an account identifier",
                    record["id"]
                ))
            })?;
        if !provided
            && !declared
                .kinds
                .iter()
                .any(|(value, _)| record["kind"] == value.as_str())
        {
            return Err(refuse(format!(
                "record {index} kind {} is not declared",
                record["kind"]
            )));
        }
        if ids.contains(&id) {
            return Err(refuse(format!("id {id} repeats")));
        }
        ids.push(id);
    }
    Ok(records.clone())
}

/// homes returns the folder of the homes of the plugin of store in the shared root, which `accountHomes` answers after it moved the
/// homes of an earlier version that the records of store name into the shared root
/// ([account homes](../../../docs/spec/plugins.md#account-homes)).
pub fn homes(calls: &Calls, store: &Store) -> Result<String, String> {
    let answer = calls(
        "accountHomes",
        json!({"plugin": store.plugin, "accounts": store.records}),
    )?;
    let folder = answer["folder"]
        .as_str()
        .ok_or_else(|| format!("accountHomes answered {answer}, which has no folder"))?;
    Ok(folder.to_string())
}

/// key_found returns whether the keychain holds the key of the account id of plugin, from the answer `{found, value}` of
/// `accountKeyGet`; the value of the answer is never kept.
pub fn key_found(calls: &Calls, plugin: &str, id: &str) -> Result<bool, String> {
    let answer = calls("accountKeyGet", json!({"plugin": plugin, "id": id}))?;
    match (answer["found"].as_bool(), answer["value"].is_string()) {
        (Some(found), true) => Ok(found),
        // The answer is not shown, because it may hold a key.
        _ => Err("accountKeyGet answered no {found, value}".to_string()),
    }
}

/// change stores the records that next makes from the stored records of store through `workspace pluginData` with the records that
/// it read as the base, and reads the snapshot again when another window stored first, at most CHANGE_READS times. next returning
/// None stores nothing.
pub fn change(
    calls: &Calls,
    store: &Store,
    next: impl Fn(&[Value]) -> Result<Option<Vec<Value>>, String>,
) -> Result<(), String> {
    let mut base = store.records.clone();
    for _ in 0..CHANGE_READS {
        let Some(value) = next(&base)? else {
            return Ok(());
        };
        let request = json!({
            "kind": "pluginData",
            "plugin": store.plugin,
            "key": "accounts",
            "entry": {"format": store.declared.format, "value": value},
            "base": base,
            "default": [],
        });
        if calls("workspace", request)? == json!(true) {
            return Ok(());
        }
        let snapshot = calls("workspace", json!({"kind": "snapshot"}))?;
        let data = match (snapshot.get("pluginData"), snapshot.get("pluginDataError")) {
            (Some(Value::Object(data)), _) => data.clone(),
            (_, Some(Value::String(error))) => return Err(error.clone()),
            (_, Some(error)) => return Err(format!("pluginDataError is {error}, not a text")),
            _ => Map::new(),
        };
        let read = records_of(
            &store.plugin,
            &store.declared,
            data.get(&store.plugin)
                .and_then(|keys| keys.get("accounts")),
        )?;
        if read == base {
            return Err(
                "runtime.data.change accounts: the store refused the value that it answered"
                    .to_string(),
            );
        }
        base = read;
    }
    Err(format!(
        "runtime.data.change accounts: other writers changed the value {CHANGE_READS} times"
    ))
}

/// run runs the program name of the accounts of plugin for the account id of the kind kind with the home folder/id as the run run,
/// and returns its reply `{code, stdout, stderr, truncated}`, or None for a run that a cancel ended.
pub fn run(
    calls: &Calls,
    store: &Store,
    (name, run, kind, home): (&str, u64, &str, &str),
) -> Result<Option<Value>, String> {
    let reply = calls(
        "accountRun",
        json!({"plugin": store.plugin, "programs": store.declared.programs, "run": run, "name": name, "args": [kind, home]}),
    )?;
    Ok((!reply.is_null()).then_some(reply))
}

/// status_of runs the `status` program of the account id of the kind kind with the home in folder as the run run, and returns the
/// state that it printed, or its failure as the row shows it.
pub fn status_of(
    calls: &Calls,
    store: &Store,
    folder: &str,
    (id, kind, run_id): (&str, &str, u64),
) -> Result<Value, String> {
    let program = &store.declared.status;
    let home = format!("{folder}/{id}");
    run(calls, store, (program, run_id, kind, &home))
        .and_then(|reply| reply.ok_or_else(|| "ended without an exit status".to_string()))
        .and_then(|reply| read_status(&reply))
        .map_err(|reason| format!("account {id}: {program} {reason}"))
}

/// exit_reason returns why a run did not exit 0 with a whole output, or None: the last line of its error output names the failure.
pub fn exit_reason(reply: &Value) -> Option<String> {
    let truncated = reply["truncated"]["stdout"] == true;
    if reply["code"] == 0 && !truncated {
        return None;
    }
    let last = reply["stderr"]
        .as_str()
        // default: a reply without standard error text has no last line.
        .unwrap_or_default()
        .trim()
        .lines()
        .last()
        // default: standard error without lines has no last line, and the reason names the exit status alone.
        .unwrap_or_default();
    let tail = if last.is_empty() {
        String::new()
    } else {
        format!(": {last}")
    };
    Some(match &reply["code"] {
        Value::Null => format!("ended without an exit status{tail}"),
        code if *code != 0 => format!("exited with {code}{tail}"),
        _ => "printed a truncated output".to_string(),
    })
}

/// read_status returns the state that a `status` run printed, `{login, source, until, usage}`, or why it is not that state.
pub fn read_status(reply: &Value) -> Result<Value, String> {
    if let Some(reason) = exit_reason(reply) {
        return Err(reason);
    }
    // default: a reply without standard output parses the empty text, which serde refuses with its error.
    let state: Value = serde_json::from_str(reply["stdout"].as_str().unwrap_or_default())
        .map_err(|_| "printed no object {login, source, until, usage}".to_string())?;
    let members = state
        .as_object()
        .filter(|members| {
            members.len() == 4
                && ["login", "source", "until", "usage"]
                    .iter()
                    .all(|key| members.contains_key(*key))
        })
        .ok_or_else(|| "printed no object {login, source, until, usage}".to_string())?;
    if !matches!(members["login"], Value::Bool(_) | Value::Null) {
        return Err("printed a login that is not true, false or null".to_string());
    }
    let text = |value: &Value, max: usize| {
        value
            .as_str()
            .is_some_and(|text| (1..=max).contains(&text.chars().count()))
    };
    if !members["source"].is_null() && !text(&members["source"], SOURCE_MAX) {
        return Err(format!(
            "printed a source that is not a text of 1 to {SOURCE_MAX} characters or null"
        ));
    }
    if !members["until"].is_null() && !is_instant(&members["until"]) {
        return Err("printed an until that is not an ISO 8601 text or null".to_string());
    }
    let usage = members["usage"]
        .as_array()
        .ok_or_else(|| "printed a usage that is not a list".to_string())?;
    for (index, line) in usage.iter().enumerate() {
        let fields = line.as_object().filter(|fields| {
            fields.len() == 3
                && ["label", "used", "resets"]
                    .iter()
                    .all(|key| fields.contains_key(*key))
        });
        if fields.is_none() {
            return Err(format!(
                "printed usage {index} that is not {{label, used, resets}}"
            ));
        }
        if !text(&line["label"], LABEL_MAX) {
            return Err(format!(
                "printed usage {index} with a label that is not 1 to {LABEL_MAX} characters"
            ));
        }
        if !line["used"]
            .as_f64()
            .is_some_and(|used| (0.0..=100.0).contains(&used))
        {
            return Err(format!(
                "printed usage {index} with a used that is not a number from 0 to 100"
            ));
        }
        if !line["resets"].is_null() && !is_instant(&line["resets"]) {
            return Err(format!(
                "printed usage {index} with a resets that is not an ISO 8601 text or null"
            ));
        }
    }
    Ok(state)
}

/// usage_line writes a usage entry `{label, used, resets}` of the state of an account as its line of the account row, `<label> <used>%`
/// with `· <resets>` and the word of a reset when resets is not null, in zone ([accounts](../../../docs/spec/plugins.md#accounts)).
pub fn usage_line(usage: &Value, zone: &jiff::tz::TimeZone) -> String {
    let mut line = format!(
        "{} {}%",
        // default: a usage entry passed read_status, whose label is a text.
        usage["label"].as_str().unwrap_or_default(),
        usage["used"]
    );
    if let Some(resets) = usage["resets"].as_str() {
        line.push_str(&format!(" · {} 초기화", instant_text(resets, zone)));
    }
    line
}

/// instant_text writes text, an ISO 8601 instant of an account row (the until of a login or the resets of a usage line), in zone (shared
/// cases `docs/spec/cases/account-times.json`, [accounts](../../../docs/spec/plugins.md#accounts)): `YYYY. MM. DD. HH:mm` with a 24-hour
/// clock, every field of two digits but the year, and no seconds, as the design writes `2026. 12. 26. 04:24`. The status program
/// printed an instant that is_instant took, so jiff reads it as is_instant does.
pub fn instant_text(text: &str, zone: &jiff::tz::TimeZone) -> String {
    match instant(text) {
        Some(moment) => moment
            .to_zoned_datetime(zone.clone())
            .strftime("%Y. %m. %d. %H:%M")
            .to_string(),
        // default: is_instant refused every other text before the state was kept, so no row reaches here; the text stays as it was
        // printed.
        None => text.to_string(),
    }
}

/// is_instant returns whether value is an ISO 8601 text of an instant: a date, a time of minutes with optional seconds and a fraction of
/// any number of digits, and `Z` or an offset of less than 24 hours, which names a time of the calendar. jiff reads the date, the time
/// and the offset as a timestamp and refuses a date or a time that the calendar does not hold; it reads at most nine digits of a
/// fraction, which ISO 8601 and RFC 3339 do not bound, so the digits after the ninth, which name no nanosecond, are not given to it.
fn is_instant(value: &Value) -> bool {
    value.as_str().and_then(instant).is_some()
}

/// instant reads text as is_instant tells it: the ISO 8601 form, with the digits of a fraction after the ninth left out.
fn instant(text: &str) -> Option<jiff::Timestamp> {
    let form = regex::Regex::new(
        r"^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?)(Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$",
    )
    // invariant: a constant pattern, which the tests of this module compile.
    .expect("the instant pattern");
    let found = form.captures(text)?;
    let time = match found[1].split_once('.') {
        Some((whole, fraction)) => format!("{whole}.{}", &fraction[..fraction.len().min(9)]),
        None => found[1].to_string(),
    };
    // silent: a text of the form that jiff does not take, such as a day out of its month, is no instant, as is_instant tells.
    format!("{time}{}", &found[2]).parse::<jiff::Timestamp>().ok()
}
