//! The accounts of the plugins that declare `accounts` ([accounts](../../../docs/spec/plugins.md#accounts)): the records of the plugin
//! key `accounts`, which the window reads from the plugin keys of the workspace snapshot and stores through the workspace operation
//! `pluginData` against the value that it read, the homes `<shared root>/<plugin>/<id>` that every application uses, and the runs of the
//! declared programs `status`, `login` and `logout` through `accountRun`. The status `core.accounts` reports the accounts while the
//! settings tab shows the agents page.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::{
    host_calls::Calls,
    shell::{Model, Screen},
};

/// ACCOUNT_COMMANDS are the commands of the buttons of an account list.
pub const ACCOUNT_COMMANDS: [&str; 5] = [
    "core.accounts.add",
    "core.accounts.remove",
    "core.accounts.login",
    "core.accounts.login-cancel",
    "core.accounts.logout",
];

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

/// Declared is the declaration `accounts` of a plugin: its kinds as value and label, its `programs`, the names of its programs
/// `status`, `login` and `logout`, and the format of its data key `accounts`.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub kinds: Vec<(String, String)>,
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
    Ok(Some(Declared {
        kinds,
        programs: manifest["programs"].clone(),
        status: program("status")?,
        login: program("login")?,
        logout: program("logout")?,
        format,
    }))
}

/// Shown is the state of an account that its last `status` run read, or the failure of that run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub state: Option<Value>,
    pub error: Option<String>,
}

/// Accounts holds what the window knows of the accounts beyond their records: the shown state of each account by plugin and id, the
/// run of each login that runs, the last run number that the window chose, and the fields of the row New account of each plugin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accounts {
    pub shown: BTreeMap<(String, String), Shown>,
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

/// AccountOperation is a checked command of an account list with what its host calls need.
#[derive(Clone, Debug, PartialEq)]
pub enum AccountOperation {
    Add {
        plugin: String,
        id: String,
        kind: String,
    },
    Remove {
        plugin: String,
        id: String,
        kind: String,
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
        Ok(self
            .account_records(plugin)?
            .iter()
            .map(|record| self.account_entry(plugin, record))
            .collect())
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
                if !declared.kinds.iter().any(|(value, _)| *value == kind) {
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

    /// account_entry returns the entry of the account record of plugin in the status.
    fn account_entry(&self, plugin: &str, record: &Value) -> Value {
        // default: account records passed the record check, which requires a text id; the empty id is not reached.
        let id = record["id"].as_str().unwrap_or_default().to_string();
        let key = (plugin.to_string(), id.clone());
        // default: an account that no login reported has no shown state.
        let shown = self.accounts.shown.get(&key).cloned().unwrap_or_default();
        let state = shown
            .state
            // default: | json!({"login": null|an account without a reported state reports no login, source, until or usage.
            .unwrap_or_else(|| json!({"login": null, "source": null, "until": null, "usage": []}));
        json!({
            "id": id,
            "kind": record["kind"],
            "login": state["login"],
            "source": state["source"],
            "until": state["until"],
            "usage": state["usage"],
            "running": self.accounts.logins.contains_key(&key),
            "error": shown.error,
        })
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
                if !declared.kinds.iter().any(|(value, _)| *value == kind) {
                    return Err(format!("account kind {kind} is not declared by {plugin}"));
                }
                Ok(AccountOperation::Add { plugin, id, kind })
            }
            "core.accounts.login-cancel" => {
                stored()?;
                let run = running.ok_or_else(|| format!("no login of account {id} is running"))?;
                Ok(AccountOperation::Cancel { plugin, id, run })
            }
            "core.accounts.remove" => {
                let kind = stored()?;
                idle()?;
                Ok(AccountOperation::Remove { plugin, id, kind })
            }
            "core.accounts.logout" => {
                let kind = stored()?;
                idle()?;
                Ok(AccountOperation::Logout { plugin, id, kind })
            }
            "core.accounts.login" => {
                let kind = stored()?;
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

    /// end_login ends the running login of the account id of plugin.
    pub fn end_login(&mut self, plugin: &str, id: &str) {
        self.accounts
            .logins
            .remove(&(plugin.to_string(), id.to_string()));
    }

    /// forget_account removes what the window knows of the removed account id of plugin.
    pub fn forget_account(&mut self, plugin: &str, id: &str) {
        self.accounts
            .shown
            .remove(&(plugin.to_string(), id.to_string()));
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
        let fields = record.as_object().filter(|fields| {
            fields.len() == 2 && fields.contains_key("id") && fields.contains_key("kind")
        });
        if fields.is_none() {
            return Err(refuse(format!("record {index} must be {{id, kind}}")));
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
        if !declared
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
    // default: a usage entry passed read_status, whose label is a text.
    let mut line = format!(
        "{} {}%",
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
    format!("{time}{}", &found[2]).parse::<jiff::Timestamp>().ok()
}
