//! The owned sessions of a window ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)): a surface of any plugin opens a
//! session of a plugin that declares `sessions`, which the persistent sidecar of that plugin runs, and the surface is its owner. The
//! commands `core.session.open`, `start`, `resize`, `end`, `input`, `send`, `sendnow` and `read` check their caller and their parameters in the
//! model and send the owned session messages of [persistent services](../../../docs/spec/persistent-services.md#owned-session-messages)
//! to the sidecar through the host calls `sidecarSend` or `viewSidecarSend`; the status `core.sessions` lists the open sessions, and
//! the surface events `session.program` and `session.ended` of an owner change them.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value, json};

use crate::{
    events::Event,
    host_calls::Calls,
    projects::issue_id,
    secrets::{self, SecretKey},
    shell::Model,
};

/// OwnedSession is an open session of the window: its identifier, the plugin that opened it and the sidecar of that plugin, its owner
/// surface, its program state (None for the state null), the params and the input of its open, and whether its open deferred it and
/// whether its process started.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedSession {
    pub session: String,
    pub plugin: String,
    pub sidecar: String,
    pub owner: String,
    pub program: Option<String>,
    pub params: Value,
    pub input: SessionInput,
    pub deferred: bool,
    pub started: bool,
}

/// SessionInput is the input of a session ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)): `steer` is what
/// `core.session.send` types after the paste, and `send_now` what `core.session.sendnow` types, None for a session whose open declared
/// none. The default is the input of an open that declares none: Enter, and no sendNow.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionInput {
    pub steer: String,
    pub send_now: Option<String>,
}

impl Default for SessionInput {
    fn default() -> Self {
        SessionInput {
            steer: "\r".to_string(),
            send_now: None,
        }
    }
}

/// INPUT_REFUSAL is the refusal of an input of `core.session.open` that is not `{steer, sendNow?}` with non-empty texts.
const INPUT_REFUSAL: &str =
    "core.session.open input must be {steer, sendNow?} with non-empty texts";

impl SessionInput {
    /// of reads an input `{steer, sendNow?}`, each a non-empty text and no other member, or None.
    pub fn of(value: &Value) -> Option<SessionInput> {
        let members = value.as_object()?;
        let text = |name: &str| {
            members
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
        };
        if members.keys().any(|key| key != "steer" && key != "sendNow") {
            return None;
        }
        let send_now = match members.get("sendNow") {
            None => None,
            Some(_) => Some(text("sendNow")?),
        };
        Some(SessionInput {
            steer: text("steer")?,
            send_now,
        })
    }

    /// body returns the input as the open message and the status `core.sessions` state it.
    pub fn body(&self) -> Value {
        let mut body = json!({"steer": self.steer});
        if let Some(send_now) = &self.send_now {
            body["sendNow"] = json!(send_now);
        }
        body
    }
}

/// Sessions holds the owned sessions of a window: the sidecars of each plugin that declares `sessions`, by plugin id, the open
/// sessions in the order of their open, and the pairs of a sidecar and an owner surface whose messages the window receives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sessions {
    pub plugins: BTreeMap<String, Vec<String>>,
    pub open: Vec<OwnedSession>,
    pub listened: HashSet<(String, String)>,
    /// recovery is what the recovery of the sessions at the start of the window sends next
    /// ([session recovery](crate::session_recovery)).
    pub recovery: crate::session_recovery::Recovery,
    /// retain is whether a tab, a space or a project left the layouts, after which the window sends the retain snapshot
    /// ([session recovery](crate::session_recovery)).
    pub retain: bool,
}

/// session_plugins returns the sidecars of each plugin of the installed plugins entries, the entries of `/installed-plugins.json`
/// `{id, package, manifest}`, whose plugin.json declares `sessions`: the dependencies of the plugin that name no package of an installed
/// plugin, because a dependency names a sidecar or a plugin ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
pub fn session_plugins(entries: &[Value]) -> BTreeMap<String, Vec<String>> {
    let packages: HashSet<&str> = entries
        .iter()
        .filter_map(|entry| entry["package"].as_str())
        .collect();
    entries
        .iter()
        .filter(|entry| entry["manifest"]["sessions"] == true)
        .filter_map(|entry| {
            let id = entry["manifest"]["id"].as_str()?;
            let sidecars = entry["manifest"]["dependencies"]
                .as_object()
                .map(|dependencies| {
                    dependencies
                        .keys()
                        .filter(|name| !packages.contains(name.as_str()))
                        .cloned()
                        .collect()
                })
                // default: a manifest without dependencies names no sidecar.
                .unwrap_or_default();
            Some((id.to_string(), sidecars))
        })
        .collect()
}

/// Taken is what the answer of the sidecar to a session request changes in the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// Open adds the session that the reply names for the creation of the request.
    Open {
        creation: String,
        session: Box<OwnedSession>,
        size: Value,
    },
    /// Start marks the session started.
    Start { session: String },
    /// Env answers `{}` for the variables that `core.session.secrets` added to the session.
    Env { session: String },
    /// Resize answers the size of the session.
    Resize { session: String, size: Value },
    /// End removes the session with the reason `ended`.
    End { session: String },
    /// Written answers `{}` for the text of an input, a send or a sendnow.
    Written,
    /// Read answers the screen of the session that the reply carries.
    Read,
}

/// SessionSend is a checked session request: the sidecar and the owner surface of its messages, the bodies that it sends in order
/// with their correlation identifiers, each after the reply of the one before, whether the window starts to receive the messages of
/// the owner first, and what the answer of the last body changes.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionSend {
    pub sidecar: String,
    pub owner: String,
    pub bodies: Vec<(Value, String)>,
    pub listen: bool,
    pub taken: Taken,
}

impl SessionSend {
    /// send sends the bodies through calls, the body of a mounted view of the owner with `viewSidecarSend` and its source generation,
    /// which the host call `viewSourceOrigins` answers, and the body of another owner with `sidecarSend`
    /// ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)), and returns the reply of the
    /// last body. Before the first body the window starts to receive the messages of the owner with `sidecarListen` when it does not
    /// receive them yet. A reply with the member `error` fails the host call with that error.
    pub fn send(&self, calls: &Calls) -> Sent {
        if self.listen
            && let Err(error) = calls(
                "sidecarListen",
                json!({"sidecar": self.sidecar, "id": self.owner, "on": true}),
            )
        {
            return Sent {
                listened: false,
                reply: Err(error),
            };
        }
        Sent {
            listened: self.listen,
            reply: self.send_bodies(calls),
        }
    }

    /// send_bodies sends the bodies in order and returns the reply of the last one.
    fn send_bodies(&self, calls: &Calls) -> Result<Value, String> {
        let mut reply = Value::Null;
        for (body, cid) in &self.bodies {
            let origins = calls("viewSourceOrigins", Value::Null)?;
            reply = match origins["views"].get(&self.owner) {
                Some(generation) => calls(
                    "viewSidecarSend",
                    json!({"source": self.owner, "generation": generation, "sidecar": self.sidecar,
                        "surface": self.owner, "body": body, "cids": [cid], "answer": true}),
                )?,
                None => calls(
                    "sidecarSend",
                    json!({"sidecar": self.sidecar, "surface": self.owner, "body": body,
                        "cids": [cid], "answer": true}),
                )?,
            };
        }
        Ok(reply)
    }
}

/// Sent is what a session request did: whether the window started to receive the messages of the owner, and the reply of the sidecar
/// to its last body or the failure of a host call.
#[derive(Debug)]
pub struct Sent {
    pub listened: bool,
    pub reply: Result<Value, String>,
}

/// Secret is what a variable of `core.session.secrets` reads: a declared secret setting, or the key of an account of a custom provider
/// of a plugin ([custom providers](../../../docs/spec/plugins.md#custom-providers)).
#[derive(Clone, Debug, PartialEq)]
pub enum Secret {
    Setting(SecretKey),
    Account { plugin: String, account: String },
}

/// SecretsSend is a checked `core.session.secrets`: each variable with the secret whose value the window reads for it, in their order,
/// and the session request whose env message carries the variables. The values are read in the work of the request and go only into
/// that message; the window keeps none ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
#[derive(Clone, Debug, PartialEq)]
pub struct SecretsSend {
    pub secrets: Vec<(String, Secret)>,
    pub send: SessionSend,
}

impl SecretsSend {
    /// send reads each value in order, a setting with the host call `secretGet` and the key of an account with `accountKeyGet`, and
    /// sends the variables in the env message of the request. A failed read fails with `secret <plugin>.<key>: <text>` or `account key
    /// <id>: <text>`, a setting without a stored value with `secret <plugin>.<key> has no stored value for variable <name>` and an account
    /// without a stored key with `account <plugin>/<id> has no stored key for variable <name>`, and each sends nothing.
    pub fn send(&self, calls: &Calls) -> Sent {
        let refused = |error: String| Sent {
            listened: false,
            reply: Err(error),
        };
        let mut env = Vec::with_capacity(self.secrets.len());
        for (name, secret) in &self.secrets {
            let value = match secret {
                Secret::Setting(key) => {
                    let read = calls("secretGet", json!({"plugin": key.plugin, "key": key.key}))
                        .and_then(|answer| secrets::stored_value(&answer));
                    match read {
                        Ok(Some(value)) => value,
                        Ok(None) => {
                            return refused(format!(
                                "{} has no stored value for variable {name}",
                                key.place()
                            ));
                        }
                        Err(error) => return refused(format!("{}: {error}", key.place())),
                    }
                }
                Secret::Account { plugin, account } => {
                    // The host answers its own failure as `account key <id>: <reason>`, which names no value.
                    let read = calls("accountKeyGet", json!({"plugin": plugin, "id": account}))
                        .and_then(|answer| secrets::stored_value(&answer));
                    match read {
                        Ok(Some(value)) => value,
                        Ok(None) => {
                            return refused(format!(
                                "account {plugin}/{account} has no stored key for variable {name}"
                            ));
                        }
                        Err(error) => return refused(error),
                    }
                }
            };
            env.push(json!({"name": name, "value": value}));
        }
        let mut send = self.send.clone();
        for (body, _) in &mut send.bodies {
            body["env"] = Value::Array(env.clone());
        }
        send.send(calls)
    }
}

/// Item is a checked item of `core.session.secrets`: a declared secret setting `{name, plugin, key}` or the key of an account `{name,
/// plugin, account}`.
enum Item {
    Setting(String, String, String),
    Account(String, String, String),
}

/// checked_secrets returns the items of the secrets of `core.session.secrets`, a non-empty array of `{name, plugin, key}` or `{name,
/// plugin, account}`, or refuses its first failing item with the text of [owned sessions](../../../docs/spec/plugins.md#owned-sessions),
/// in the order and with the texts of checkSecrets of packages/workbench/owned-sessions.js. A refusal names a variable by its name and
/// never states a value.
fn checked_secrets(secrets: &Value) -> Result<Vec<Item>, String> {
    let items = secrets
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or("core.session.secrets secrets must be a non-empty array of {name, plugin, key}")?;
    let mut names = HashSet::new();
    let mut checked = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let name = item
            .as_object()
            .and_then(|item| item.get("name")?.as_str())
            .filter(|name| !name.is_empty() && !name.contains(['=', '\0']))
            .ok_or_else(|| {
                format!(
                    "core.session.secrets secrets[{index}] name must be a non-empty text without = or NUL"
                )
            })?;
        if let Some(unknown) = item.as_object().and_then(|item| {
            item.keys()
                .filter(|key| !["name", "plugin", "key", "account"].contains(&key.as_str()))
                .min()
        }) {
            return Err(format!(
                "core.session.secrets secrets[{index}] has unknown member {unknown}"
            ));
        }
        let text = |member: &str| item[member].as_str().filter(|text| !text.is_empty());
        // An item names a secret setting by key or the key of an account of a custom provider by account.
        let has = |member: &str| item.get(member).is_some();
        if has("key") == has("account") {
            return Err(format!(
                "core.session.secrets secrets[{index}] must name a key or an account"
            ));
        }
        let checked_item = match has("account") {
            true => {
                let (Some(plugin), Some(account)) = (text("plugin"), text("account")) else {
                    return Err(format!(
                        "core.session.secrets secrets[{index}] plugin and account must be non-empty texts"
                    ));
                };
                Item::Account(name.to_string(), plugin.to_string(), account.to_string())
            }
            false => {
                let (Some(plugin), Some(key)) = (text("plugin"), text("key")) else {
                    return Err(format!(
                        "core.session.secrets secrets[{index}] plugin and key must be non-empty texts"
                    ));
                };
                Item::Setting(name.to_string(), plugin.to_string(), key.to_string())
            }
        };
        if !names.insert(name) {
            return Err(format!("core.session.secrets secret {name} is given twice"));
        }
        checked.push(checked_item);
    }
    Ok(checked)
}

/// positive_size returns the size `{width, height, scale}` of params when its three members are positive numbers.
fn positive_size(size: &Value) -> Result<Value, String> {
    let member = |name: &str| size[name].as_f64().filter(|value| *value > 0.);
    match (member("width"), member("height"), member("scale")) {
        (Some(width), Some(height), Some(scale)) => {
            Ok(json!({"width": width, "height": height, "scale": scale}))
        }
        _ => Err("size width, height and scale must be positive numbers".to_string()),
    }
}

/// checked_env returns the secret environment `env` of `core.session.open`, an array of `{name, value}` objects, or refuses its first
/// failing item with the text of [owned sessions](../../../docs/spec/plugins.md#owned-sessions), which names a variable by its name
/// and never states its value.
fn checked_env(env: &Value) -> Result<Value, String> {
    let items = env
        .as_array()
        .ok_or("core.session.open env must be an array")?;
    let mut names = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let name = item
            .as_object()
            .and_then(|item| item.get("name")?.as_str())
            .filter(|name| !name.is_empty() && !name.contains(['=', '\0']))
            .ok_or_else(|| {
                format!(
                    "core.session.open env[{index}] name must be a non-empty text without = or NUL"
                )
            })?;
        if let Some(unknown) = item
            .as_object()
            .and_then(|item| item.keys().find(|key| *key != "name" && *key != "value"))
        {
            return Err(format!(
                "core.session.open env[{index}] has unknown member {unknown}"
            ));
        }
        let value = item["value"]
            .as_str()
            .ok_or_else(|| format!("core.session.open env {name} value must be a string"))?;
        if value.contains('\0') {
            return Err(format!(
                "core.session.open env {name} value must not contain NUL"
            ));
        }
        if !names.insert(name) {
            return Err(format!("core.session.open env {name} is given twice"));
        }
    }
    Ok(env.clone())
}

impl Model {
    /// session_request checks the session command command with params for the calling surface caller, None for a caller that is no
    /// surface, and returns the messages that it sends to the sidecar, or its refusal before any request, with the texts of
    /// [owned sessions](../../../docs/spec/plugins.md#owned-sessions).
    pub fn session_request(
        &mut self,
        command: &str,
        params: &Value,
        caller: Option<&str>,
    ) -> Result<SessionSend, String> {
        let caller =
            caller.ok_or_else(|| format!("{command} requires the surface of its caller"))?;
        if command == "core.session.open" {
            return self.session_open(params, caller);
        }
        let id = params["session"]
            .as_str()
            .ok_or_else(|| format!("{command}: the parameter session is no text"))?;
        let current = self
            .sessions
            .open
            .iter()
            .find(|open| open.session == id)
            .ok_or_else(|| format!("session {id} is not open"))?
            .clone();
        let owned = || match current.owner == caller {
            true => Ok(()),
            false => Err(format!("surface {caller} does not own session {id}")),
        };
        let owner_only = || match current.owner == caller {
            true => Ok(()),
            false => Err(format!("session {id} is owned by {}", current.owner)),
        };
        let text = |name: &str| {
            params["text"]
                .as_str()
                .ok_or_else(|| format!("{name} text must be a string"))
        };
        let (bodies, taken) = match command {
            "core.session.start" => {
                owned()?;
                if !current.deferred {
                    return Err("session is not deferred".to_string());
                }
                if current.started {
                    return Err("session already started".to_string());
                }
                (
                    vec![json!({"operation": "start", "session": id})],
                    Taken::Start {
                        session: id.to_string(),
                    },
                )
            }
            "core.session.resize" => {
                // A tab that shows the session gives it the size of its card, so another surface may resize it only while no tab
                // shows it.
                if self.session_shown_by(id).is_none() {
                    owned()?;
                }
                let size = positive_size(&params["size"])?;
                (
                    vec![json!({"operation": "resize", "session": id, "size": size})],
                    Taken::Resize {
                        session: id.to_string(),
                        size,
                    },
                )
            }
            "core.session.end" => {
                owned()?;
                (
                    vec![json!({"operation": "end", "session": id})],
                    Taken::End {
                        session: id.to_string(),
                    },
                )
            }
            "core.session.input" => {
                owner_only()?;
                let text = text(command)?;
                (
                    vec![json!({"operation": "input", "session": id, "text": text})],
                    Taken::Written,
                )
            }
            "core.session.send" | "core.session.sendnow" => {
                owner_only()?;
                let text = text(command)?;
                let typed = match command {
                    "core.session.send" => current.input.steer.clone(),
                    _ => current
                        .input
                        .send_now
                        .clone()
                        .ok_or_else(|| format!("session {id} declares no sendNow input"))?,
                };
                if text.contains(['\r', '\n']) {
                    return Err(format!("{command} text must not contain CR or LF"));
                }
                (
                    vec![
                        json!({"operation": "paste", "session": id, "text": text}),
                        json!({"operation": "input", "session": id, "text": typed}),
                    ],
                    Taken::Written,
                )
            }
            "core.session.read" => {
                owner_only()?;
                let body = match (params.get("from"), params.get("count")) {
                    (None, None) => json!({"operation": "read", "session": id}),
                    (Some(from), Some(count)) => {
                        let from = from
                            .as_u64()
                            .ok_or("core.session.read from must be an integer of 0 or more")?;
                        let count = count
                            .as_u64()
                            .filter(|count| (1..=200).contains(count))
                            .ok_or("core.session.read count must be an integer from 1 to 200")?;
                        json!({"operation": "read", "session": id, "from": from, "count": count})
                    }
                    _ => {
                        return Err(
                            "core.session.read from and count are required together".to_string()
                        );
                    }
                };
                (vec![body], Taken::Read)
            }
            _ => return Err(format!("{command} is no command of an owned session")),
        };
        let bodies = bodies
            .into_iter()
            .map(|body| Ok((body, self.session_cid()?)))
            .collect::<Result<_, String>>()?;
        Ok(SessionSend {
            sidecar: current.sidecar.clone(),
            owner: current.owner.clone(),
            listen: false,
            bodies,
            taken,
        })
    }

    /// session_secrets checks `core.session.secrets {session, secrets}` of plugin, the plugin of the caller or none for a caller that is
    /// no plugin, and returns its reads and its env message under the owner of the session, or its refusal before any keychain read and
    /// any sidecar request, in the order of the form, the session and each setting
    /// ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)). The caller need not own the session.
    pub fn session_secrets(
        &self,
        params: &Value,
        plugin: Option<&str>,
    ) -> Result<SecretsSend, String> {
        let items = checked_secrets(&params["secrets"])?;
        let id = params["session"]
            .as_str()
            .ok_or("core.session.secrets: the parameter session is no text")?;
        let current = self
            .sessions
            .open
            .iter()
            .find(|open| open.session == id)
            .ok_or_else(|| format!("session {id} is not open"))?;
        if !current.deferred {
            return Err(format!("session {id} is not deferred"));
        }
        if current.started {
            return Err(format!("session {id} has started"));
        }
        let secrets = items
            .into_iter()
            .map(|item| match item {
                Item::Setting(name, setting, key) => {
                    let key = secrets::secret_key(
                        &self.plugin_settings,
                        &json!({"plugin": setting, "key": key}),
                    )?;
                    secrets::check_reader(&key, plugin)?;
                    Ok((name, Secret::Setting(key)))
                }
                // The key of an account is read by its own plugin only, as a secret setting is read by its consumer; an account
                // that no record holds and an account of a kind are refused before any read.
                Item::Account(name, owner, account) => {
                    if plugin != Some(owner.as_str()) {
                        return Err(format!("account {owner}/{account} is read by {owner} only"));
                    }
                    let records = self.account_records(&owner)?;
                    let record = records
                        .iter()
                        .find(|record| record["id"] == account.as_str())
                        .ok_or_else(|| format!("account {account} is not defined"))?;
                    // default: account records passed the record check, which requires a text kind.
                    let kind = record["kind"].as_str().unwrap_or_default();
                    if self.account_plugin(&owner)?.provider(kind).is_none() {
                        return Err(format!("account {account} has no key, it logs in"));
                    }
                    Ok((name, Secret::Account { plugin: owner, account }))
                }
            })
            .collect::<Result<_, String>>()?;
        // The env message goes in the order of the session requests, so a start that the owner asks while the values are read reaches
        // the sidecar after it.
        Ok(SecretsSend {
            secrets,
            send: SessionSend {
                sidecar: current.sidecar.clone(),
                owner: current.owner.clone(),
                listen: false,
                bodies: vec![(
                    json!({"operation": "env", "session": id}),
                    self.session_cid()?,
                )],
                taken: Taken::Env {
                    session: id.to_string(),
                },
            },
        })
    }

    /// session_open checks `core.session.open {plugin, params, size, env?, deferred?, input?}` of the surface owner and returns its open
    /// message, whose creation the window draws for the request.
    fn session_open(&mut self, params: &Value, owner: &str) -> Result<SessionSend, String> {
        let env = params.get("env").map(checked_env).transpose()?;
        let input = params
            .get("input")
            .map(|input| SessionInput::of(input).ok_or(INPUT_REFUSAL))
            .transpose()?;
        let plugin = params["plugin"]
            .as_str()
            .ok_or("core.session.open: the parameter plugin is no text")?;
        let sidecars = self
            .sessions
            .plugins
            .get(plugin)
            .ok_or_else(|| format!("plugin {plugin} declares no sessions"))?;
        let [sidecar] = sidecars.as_slice() else {
            return Err(format!(
                "plugin {plugin} must declare one sidecar for its sessions"
            ));
        };
        let sidecar = sidecar.clone();
        let size = positive_size(&params["size"])?;
        let deferred = params["deferred"] == true;
        // default: an open without params sends null, the value of an absent parameter set, which the sidecar receives unchanged.
        let opened = params.get("params").cloned().unwrap_or(Value::Null);
        let creation = issue_id("cre-", &|_| false, self.random)?;
        let mut body = json!({"operation": "open", "session": {"creation": creation}, "plugin": plugin,
            "size": size, "params": opened});
        // env, deferred and input are sent only when the request gives them.
        if let Some(env) = env {
            body["env"] = env;
        }
        if deferred {
            body["deferred"] = json!(true);
        }
        if let Some(input) = &input {
            body["input"] = input.body();
        }
        let listen = !self
            .sessions
            .listened
            .contains(&(sidecar.clone(), owner.to_string()));
        Ok(SessionSend {
            bodies: vec![(body, self.session_cid()?)],
            listen,
            taken: Taken::Open {
                creation,
                session: Box::new(OwnedSession {
                    session: String::new(),
                    plugin: plugin.to_string(),
                    sidecar: sidecar.clone(),
                    owner: owner.to_string(),
                    program: None,
                    params: opened,
                    // default: an open without input has the input Enter and no sendNow.
                    input: input.unwrap_or_default(),
                    deferred,
                    started: !deferred,
                }),
                size,
            },
            sidecar,
            owner: owner.to_string(),
        })
    }

    /// session_cid returns a correlation identifier for a session request of the window.
    pub(crate) fn session_cid(&self) -> Result<String, String> {
        issue_id("req-", &|_| false, self.random)
    }

    /// take_session_reply takes what the request command that send sent did, and keeps the answer of the command: `{session}` of an
    /// open or a start, `{session, size}` of a resize, null of an end, `{}` of an input, a send or a sendnow, and the screen of a read.
    pub fn take_session_reply(
        &mut self,
        command: &str,
        send: SessionSend,
        sent: Sent,
    ) -> Result<(), String> {
        if sent.listened {
            self.sessions.listened.insert((send.sidecar, send.owner));
        }
        let reply = sent.reply?;
        let answer = match send.taken {
            Taken::Open {
                creation,
                mut session,
                size,
            } => {
                let id = reply["session"]
                    .as_str()
                    .filter(|id| !id.is_empty() && reply["creation"] == creation.as_str())
                    .ok_or_else(|| {
                        format!(
                            "the open reply of plugin {} names no session of creation {creation}",
                            session.plugin
                        )
                    })?;
                session.session = id.to_string();
                self.events.push(Event::now(
                    "info",
                    "workbench.session.open",
                    json!({"session": id, "plugin": session.plugin, "owner": session.owner, "size": size}),
                ));
                let answer = json!({"session": id});
                self.sessions.open.push(*session);
                answer
            }
            Taken::Start { session } => {
                self.replied_session(&reply, &session)?;
                if let Some(open) = self.open_session_mut(&session) {
                    open.started = true;
                }
                json!({"session": session})
            }
            Taken::Env { session } => {
                self.replied_session(&reply, &session)?;
                json!({})
            }
            Taken::Resize { session, size } => {
                self.replied_session(&reply, &session)?;
                json!({"session": session, "size": size})
            }
            Taken::End { session } => {
                self.replied_session(&reply, &session)?;
                self.end_session(&session, "ended");
                Value::Null
            }
            Taken::Written => json!({}),
            Taken::Read => {
                if !reply["from"].is_u64() {
                    return Err(
                        "core.session.read: the sidecar reply from must be an integer of 0 or more"
                            .to_string(),
                    );
                }
                reply
            }
        };
        self.answers.insert(command.to_string(), answer);
        Ok(())
    }

    /// replied_session refuses a reply of the sidecar that names another session than session.
    fn replied_session(&self, reply: &Value, session: &str) -> Result<(), String> {
        match reply["session"].as_str() == Some(session) {
            true => Ok(()),
            false => Err(format!("the sidecar reply names no session {session}")),
        }
    }

    /// open_session_mut returns the open session session.
    fn open_session_mut(&mut self, session: &str) -> Option<&mut OwnedSession> {
        self.sessions
            .open
            .iter_mut()
            .find(|open| open.session == session)
    }

    /// end_session removes the open session session and publishes `workbench.session.end` with reason.
    fn end_session(&mut self, session: &str, reason: &str) {
        let before = self.sessions.open.len();
        self.sessions.open.retain(|open| open.session != session);
        if self.sessions.open.len() != before {
            self.events.push(Event::now(
                "info",
                "workbench.session.end",
                json!({"session": session, "reason": reason}),
            ));
        }
    }

    /// session_message takes body, the body of a surface event of the owner surface owner, and handles `session.program` and
    /// `session.ended` of an owned session ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)).
    /// A body of another event, such as a reply or an event of the plugin, changes no session. It returns whether it changed a session
    /// or showed an error.
    pub fn session_message(&mut self, owner: &str, body: &Value) -> bool {
        let Some(members) = body.as_object() else {
            return false;
        };
        let event = match members.get("event").and_then(Value::as_str) {
            Some(event @ ("session.program" | "session.ended")) => event,
            _ => return false,
        };
        let place = format!("core.{event}");
        let invalid = |member: &str| format!("invalid {event} body: {member}");
        let Some(session) = members
            .get("session")
            .and_then(Value::as_str)
            .filter(|session| !session.is_empty())
        else {
            self.fail(&place, invalid("session"));
            return true;
        };
        let state = match event {
            "session.program" => match members.get("state") {
                Some(Value::Null) => None,
                Some(Value::String(state))
                    if matches!(state.as_str(), "idle" | "working" | "blocked") =>
                {
                    Some(state.clone())
                }
                _ => {
                    self.fail(&place, invalid("state"));
                    return true;
                }
            },
            _ => {
                if members.get("reason").and_then(Value::as_str) != Some("ended") {
                    self.fail(&place, invalid("reason"));
                    return true;
                }
                None
            }
        };
        let at = format!("{place} {session}");
        let Some(open) = self.open_session_mut(session) else {
            self.fail(&at, format!("session {session} is not open"));
            return true;
        };
        if open.owner != owner {
            self.fail(
                &at,
                format!("surface {owner} does not own session {session}"),
            );
            return true;
        }
        if event == "session.ended" {
            self.end_session(session, "ended");
            return true;
        }
        if open.program == state {
            return false;
        }
        open.program = state.clone();
        self.events.push(Event::now(
            "info",
            "workbench.session.program",
            json!({"session": session, "state": state}),
        ));
        true
    }

    /// session_shown_by returns the tab of the window that shows session, the first tab whose params name it.
    pub fn session_shown_by(&self, session: &str) -> Option<String> {
        self.held_tabs()
            .into_iter()
            .find(|tab| tab["params"]["session"] == session)
            .and_then(|tab| tab["id"].as_str().map(str::to_string))
    }

    /// sessions_status answers the status `core.sessions`: each open session in the order of its open as
    /// `{input, owner, params, plugin, program, session, shownBy}`, with `program` `{state}` or null and `shownBy` the tab that shows it or
    /// null.
    pub fn sessions_status(&self) -> Value {
        Value::Array(
            self.sessions
                .open
                .iter()
                .map(|open| {
                    let mut entry = Map::new();
                    entry.insert("input".into(), open.input.body());
                    entry.insert("owner".into(), json!(open.owner));
                    entry.insert("params".into(), open.params.clone());
                    entry.insert("plugin".into(), json!(open.plugin));
                    entry.insert(
                        "program".into(),
                        open.program
                            .as_ref()
                            .map_or(Value::Null, |state| json!({"state": state})),
                    );
                    entry.insert("session".into(), json!(open.session));
                    entry.insert(
                        "shownBy".into(),
                        json!(self.session_shown_by(&open.session)),
                    );
                    Value::Object(entry)
                })
                .collect(),
        )
    }
}
