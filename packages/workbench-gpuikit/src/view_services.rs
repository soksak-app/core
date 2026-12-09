//! The view calls that the window answers with a host call of the surface of the view or with what the window holds, as the main page
//! and the mygo workbench answer them ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). Each function here reads
//! the params of one call and returns the argument of its host call or its answer, and refuses params of another form with the text of
//! the view surfaces; the shell makes the host call and answers the view.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value, json};

use crate::{
    declarations::Shortcut,
    owned_sessions::{SessionSend, Taken},
    placement::{SERVICE, overlay_of},
    settings_plugins::Form,
    shell::Model,
    view_calls::Call,
};

/// text reads params, the params of the view call command, as a text.
fn text<'a>(command: &str, params: &'a Value) -> Result<&'a str, String> {
    params
        .as_str()
        .ok_or_else(|| format!("view call {command} requires a string"))
}

/// error_line reads the params `{where, text}` of the view call `runtime.error` of the view of surface and returns the place
/// `surface <surface> <where>` and the text of the error line that the window records. A where that is empty, holds a control
/// character or `: `, and a text that is empty are refused, and nothing is recorded.
pub fn error_line(surface: &str, params: &Value) -> Result<(String, String), String> {
    let place = params["where"].as_str().filter(|place| {
        !place.is_empty()
            && !place.contains(": ")
            && !place
                .chars()
                .any(|character| matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'))
    });
    let Some(place) = place else {
        return Err(
            r#"view call runtime.error requires a non-empty where without a control character or ": ""#
                .to_string(),
        );
    };
    let text = params["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "view call runtime.error requires a non-empty text".to_string())?;
    Ok((format!("surface {surface} {place}"), text.to_string()))
}

/// link reads the params of the view call `runtime.links.open`, a non-empty URL text, and returns the argument `{url}` of the host
/// call `linkOpen`.
pub fn link(params: &Value) -> Result<Value, String> {
    let url = text("runtime.links.open", params)?;
    if url.is_empty() {
        return Err("view call runtime.links.open requires a non-empty URL".to_string());
    }
    Ok(json!({ "url": url }))
}

/// object reads params, the params of the view call command, as an object.
fn object<'a>(command: &str, params: &'a Value) -> Result<&'a Map<String, Value>, String> {
    params
        .as_object()
        .ok_or_else(|| format!("view call {command} requires an object"))
}

/// binary_id tells whether id is the id of a put to the binary store of a view, 32 lower-case hexadecimal digits.
fn binary_id(id: &str) -> bool {
    id.len() == 32
        && id
            .chars()
            .all(|digit| digit.is_ascii_digit() || ('a'..='f').contains(&digit))
}

/// clipboard_read reads the params of the view call `runtime.clipboard.read` of the view of surface, the type `text`, `fileURLs` or
/// `png`, and returns its user-initiated host call: `clipboardRead {type}` for a text type and `clipboardReadViewPNG` of the surface,
/// which puts the PNG into the binary store of the view, for `png`. Another type is not served.
pub fn clipboard_read(surface: &str, params: &Value) -> Result<(&'static str, Value), String> {
    match text("runtime.clipboard.read", params)? {
        kind @ ("text" | "fileURLs") => Ok((
            "clipboardRead",
            json!({"type": kind, "userInitiated": true}),
        )),
        "png" => Ok((
            "clipboardReadViewPNG",
            json!({"surface": surface, "userInitiated": true}),
        )),
        kind => Err(format!("view call runtime.clipboard.read {kind} is not served")),
    }
}

/// clipboard_read_answer returns the answer of a read of the type kind from reply, the reply of its host call: the text or the URLs
/// of a text type, `{present, type, binary}` of a PNG, and null for a clipboard without a payload of the type. A reply of another
/// type, or a PNG reply without the id of a put, is an error.
pub fn clipboard_read_answer(kind: &str, reply: Value) -> Result<Value, String> {
    let present = reply["present"] == true;
    if kind == "png" {
        return match (reply["type"].as_str(), reply["binary"].as_str()) {
            (Some("png"), _) if !present => Ok(Value::Null),
            (Some("png"), Some(binary)) if binary_id(binary) => Ok(reply),
            _ => Err(
                "view call runtime.clipboard.read png: the clipboard png reply of the host is invalid"
                    .to_string(),
            ),
        };
    }
    if reply["type"].as_str() != Some(kind) {
        return Err(format!("clipboard response type mismatch for {kind}"));
    }
    if !present {
        return Ok(Value::Null);
    }
    Ok(match kind {
        "text" => reply["text"].clone(),
        _ => reply["urls"].clone(),
    })
}

/// clipboard_text reads the params of the view call `runtime.clipboard.writeText`, the text that the host call `clipboardWriteText`
/// writes.
pub fn clipboard_text(params: &Value) -> Result<Value, String> {
    text("runtime.clipboard.writeText", params).map(|text| json!(text))
}

/// clipboard_persist reads the params `{binary}` of the view call `runtime.clipboard.persistPNG` of the view of surface, the id that
/// an upload of the view to its binary path answered, and returns the argument of the host call `clipboardPersistViewPNG`. Params
/// with `data` in place of the id are refused.
pub fn clipboard_persist(surface: &str, params: &Value) -> Result<Value, String> {
    let fields = object("runtime.clipboard.persistPNG", params)?;
    match fields.get("binary").and_then(Value::as_str) {
        Some(binary) if binary_id(binary) => Ok(json!({"surface": surface, "binary": binary})),
        _ => Err(
            "view call runtime.clipboard.persistPNG requires binary, the id of an upload to the binary path of the view"
                .to_string(),
        ),
    }
}

/// clipboard_persisted returns the answer `{path, shellQuotedPath}` of a persist from reply, the reply `{path}` of its host call, with
/// the path quoted for a POSIX shell.
pub fn clipboard_persisted(reply: Value) -> Result<Value, String> {
    match reply["path"].as_str().filter(|path| !path.is_empty()) {
        Some(path) => Ok(
            json!({"path": path, "shellQuotedPath": format!("'{}'", path.replace('\'', r"'\''"))}),
        ),
        None => Err(
            "view call runtime.clipboard.persistPNG: the clipboard PNG persistence reply of the host is invalid"
                .to_string(),
        ),
    }
}

/// sidecar_send reads the params `{sidecar, id, body, cids?, grant?}` of the view call `runtime.sidecar.send` of call, whose plugin
/// declares sidecars, and returns the argument of the host call `viewSidecarSend`: the body for the surface of the view from its
/// source generation, with the correlation identifiers and the folder grant that it reads through
/// ([folder grant](../../../docs/spec/sidecars.md#folder-grant)). A sidecar that the plugin does not declare, an id other than the
/// surface of the view and an empty grant are refused.
pub fn sidecar_send(call: &Call, sidecars: &[String]) -> Result<Value, String> {
    let fields = object(&call.command, &call.params)?;
    let surface = &call.surface;
    // default: a missing member reads as the empty text, which no declared sidecar and no surface is.
    let sidecar = fields.get("sidecar").and_then(Value::as_str).unwrap_or_default();
    if !sidecars.iter().any(|declared| declared == sidecar) {
        return Err(format!("surface {surface} cannot send to sidecar {sidecar}"));
    }
    let id = fields.get("id").and_then(Value::as_str).unwrap_or_default();
    if id != surface {
        return Err(format!("surface {surface} cannot send to sidecar surface {id}"));
    }
    let mut request = json!({
        "source": surface,
        "generation": call.generation,
        "sidecar": sidecar,
        "surface": surface,
        // default: a send without a body sends null.
        "body": fields.get("body").cloned().unwrap_or_default(),
        "cids": fields.get("cids").cloned().unwrap_or_else(|| json!([])),
    });
    if let Some(grant) = fields.get("grant") {
        match grant.as_str() {
            Some(grant) if !grant.is_empty() => request["grant"] = json!(grant),
            _ => {
                return Err(format!(
                    "surface {surface} sends an empty grant to sidecar {sidecar}"
                ));
            }
        }
    }
    Ok(request)
}

/// sidecar_route reads the params `{id, sidecar}` of the view call `runtime.sidecar.on` of call, whose plugin declares sidecars, and
/// returns the argument of the host call `viewSidecarRoute`, which routes the messages of the sidecar for id to the view of its
/// generation.
pub fn sidecar_route(call: &Call, sidecars: &[String]) -> Result<Value, String> {
    let fields = object(&call.command, &call.params)?;
    let id = fields
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| format!("view call {} requires a non-empty id", call.command))?;
    // default: a missing sidecar reads as the empty text, which no plugin declares.
    let sidecar = fields.get("sidecar").and_then(Value::as_str).unwrap_or_default();
    if !sidecars.iter().any(|declared| declared == sidecar) {
        return Err(format!(
            "view call {}: {} declares no sidecar {sidecar}",
            call.command, call.plugin
        ));
    }
    Ok(json!({"surface": call.surface, "generation": call.generation, "sidecar": sidecar, "id": id, "on": true}))
}

/// failure_id reads the params `{id, sidecar}` of the view call `runtime.sidecar.onFailure` and returns the id whose failures of a
/// sidecar session the view follows.
pub fn failure_id(params: &Value) -> Result<String, String> {
    params["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "view call runtime.sidecar.onFailure requires a non-empty id".to_string())
}

impl Model {
    /// plugin_sidecars returns the sidecars of the loaded plugin plugin: the names of its `dependencies` that name no package of a
    /// plugin of the window, because a dependency names a sidecar or a plugin ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn plugin_sidecars(&self, plugin: &str) -> Vec<String> {
        self.plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .map(|loaded| {
                loaded
                    .dependencies
                    .keys()
                    .filter(|name| !self.packages.values().any(|package| package == *name))
                    .cloned()
                    .collect()
            })
            // default: a plugin that the window does not load declares no sidecar.
            .unwrap_or_default()
    }
}

/// Follows holds what the views of the window follow beyond the statuses and the project data, each by the surface and the
/// generation of its view.
/// The failures hold the ids of the failures of a sidecar session that a view follows with `runtime.sidecar.onFailure`. The screens hold the views that watch the screen of each owned session with `runtime.session.watch`, in the order of their
/// watches, and registered the sessions whose screen notifications the sidecar sends
/// ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Follows {
    pub failures: HashSet<(String, u64, String)>,
    pub screens: BTreeMap<String, Vec<(String, u64)>>,
    pub registered: HashSet<String>,
    /// dialog is the call `runtime.dialog.open` of the opener of the open dialog, which the close of the dialog answers.
    pub dialog: Option<Call>,
    /// text_sizes, settings and levels hold the value that each view that follows the text scale, the settings of its plugin or
    /// the log levels received last, null for levels that it has not received.
    pub text_sizes: BTreeMap<(String, u64), f64>,
    pub settings: BTreeMap<(String, u64), Value>,
    pub levels: BTreeMap<(String, u64), Value>,
    /// events holds the host events of the regions that each view subscribed to with `runtime.native.on`.
    pub events: HashSet<(String, u64, String)>,
    /// revision numbers the placements of the compositions of the views of the window, which increase across the views of a
    /// surface ([revisions](../../../docs/spec/surface-composition.md#revisions-and-atomicity)).
    pub revision: u64,
}

impl Follows {
    /// view_ended ends the follows of the view of surface whose generation ended, and of each earlier view of the surface, and
    /// returns the sessions whose last screen watch ended with it, whose registration the window ends.
    pub fn view_ended(&mut self, surface: &str, generation: u64) -> Vec<String> {
        self.failures
            .retain(|(held, at, _)| held != surface || *at > generation);
        let mut left = Vec::new();
        for (session, watchers) in &mut self.screens {
            watchers.retain(|(held, at)| held != surface || *at > generation);
            if watchers.is_empty() && self.registered.contains(session) {
                left.push(session.clone());
            }
        }
        self.screens.retain(|_, watchers| !watchers.is_empty());
        let kept = |(held, at): &(String, u64)| held != surface || *at > generation;
        self.text_sizes.retain(|view, _| kept(view));
        self.settings.retain(|view, _| kept(view));
        self.levels.retain(|view, _| kept(view));
        self.events
            .retain(|(held, at, _)| held != surface || *at > generation);
        left
    }

    /// follow_text_size makes the view of surface and generation follow its text scale, which it read as scale.
    pub fn follow_text_size(&mut self, surface: &str, generation: u64, scale: f64) {
        self.text_sizes
            .insert((surface.to_string(), generation), scale);
    }

    /// text_size_changes returns each view that follows its text scale whose scale, which current reads for its surface, differs
    /// from the scale it received last, with the new scale, which it records as received. A surface off the screen, for which current
    /// reads None, keeps its scale.
    pub fn text_size_changes(
        &mut self,
        current: impl Fn(&str) -> Option<f64>,
    ) -> Vec<(String, u64, Value)> {
        let mut changes = Vec::new();
        for ((surface, generation), sent) in &mut self.text_sizes {
            if let Some(scale) = current(surface)
                && scale != *sent
            {
                *sent = scale;
                changes.push((surface.clone(), *generation, json!(scale)));
            }
        }
        changes
    }

    /// follow_settings makes the view of surface and generation follow the settings of its plugin, whose values it read as values.
    pub fn follow_settings(&mut self, surface: &str, generation: u64, values: Value) {
        self.settings
            .insert((surface.to_string(), generation), values);
    }

    /// settings_changes returns each view that follows the settings of its plugin whose values, which current reads for its surface,
    /// differ from the values it received last, with the new values, which it records as received. A surface whose plugin current
    /// does not know, for which it reads null, keeps its values.
    pub fn settings_changes(
        &mut self,
        current: impl Fn(&str) -> Value,
    ) -> Vec<(String, u64, Value)> {
        let mut changes = Vec::new();
        for ((surface, generation), sent) in &mut self.settings {
            let values = current(surface);
            if !values.is_null() && values != *sent {
                *sent = values.clone();
                changes.push((surface.clone(), *generation, values));
            }
        }
        changes
    }

    /// follow_levels makes the view of surface and generation follow the log levels, which it has not received yet.
    pub fn follow_levels(&mut self, surface: &str, generation: u64) {
        self.levels
            .entry((surface.to_string(), generation))
            .or_insert(Value::Null);
    }

    /// levels_changes returns each view that follows the log levels whose levels differ from classes, the stored level of each class
    /// of the policy in force, with classes, which it records as received.
    pub fn levels_changes(&mut self, classes: &Value) -> Vec<(String, u64, Value)> {
        let mut changes = Vec::new();
        for ((surface, generation), sent) in &mut self.levels {
            if sent != classes {
                *sent = classes.clone();
                changes.push((surface.clone(), *generation, classes.clone()));
            }
        }
        changes
    }

    /// watch_screen adds the screen watch of the view of surface and generation on session, and returns whether the window
    /// registers the screen notifications of the session at its sidecar, which it does while they are not registered.
    pub fn watch_screen(&mut self, session: &str, surface: &str, generation: u64) -> bool {
        let watchers = self.screens.entry(session.to_string()).or_default();
        let watcher = (surface.to_string(), generation);
        if !watchers.contains(&watcher) {
            watchers.push(watcher);
        }
        !self.registered.contains(session)
    }

    /// unwatch_screen ends the screen watch of the view of surface and generation on session, and returns whether the window ends
    /// the registration of the session, which it does after the last watch of a registered session. An unwatch of no watch changes
    /// nothing.
    pub fn unwatch_screen(&mut self, session: &str, surface: &str, generation: u64) -> bool {
        let Some(watchers) = self.screens.get_mut(session) else {
            return false;
        };
        let before = watchers.len();
        watchers.retain(|(held, at)| held != surface || *at != generation);
        if watchers.len() == before || !watchers.is_empty() {
            return false;
        }
        self.screens.remove(session);
        self.registered.contains(session)
    }

    /// screen_registered records whether the sidecar sends the screen notifications of session.
    pub fn screen_registered(&mut self, session: &str, registered: bool) {
        match registered {
            true => self.registered.insert(session.to_string()),
            false => self.registered.remove(session),
        };
    }

    /// screen_watchers returns the surface and the generation of each view that watches the screen of session, in the order of their
    /// watches.
    pub fn screen_watchers(&self, session: &str) -> Vec<(String, u64)> {
        // default: a session that no view watches has no watchers.
        self.screens.get(session).cloned().unwrap_or_default()
    }

    /// failure_follower returns the generation of the view of surface that follows the failures of the sidecar session id, the last
    /// one when several generations follow it.
    pub fn failure_follower(&self, surface: &str, id: &str) -> Option<u64> {
        self.failures
            .iter()
            .filter(|(held, _, followed)| held == surface && followed == id)
            .map(|(_, generation, _)| *generation)
            .max()
    }
}

/// SIDECAR_ORDER is the order of the sends of the views to their sidecars, which keeps the bodies of the window in the order of the
/// calls and lets the other host calls of the views pass them.
pub const SIDECAR_ORDER: &str = "view sidecars";

/// files_watch reads the params of the view call `runtime.files.watch` `{paths, recursive?}` or `runtime.files.unwatch` `{watch}` of
/// call and returns its host call with its argument for the view document of the call: `filesWatch {surface, generation, paths,
/// recursive}`, whose absent recursive is false, or `filesUnwatch {surface, generation, watch}`. The host checks the paths, watches
/// them and posts each change itself ([file watches](../../../docs/spec/native-surfaces.md#file-watches)).
pub fn files_watch(call: &Call) -> Result<(&'static str, Value), String> {
    let command = &call.command;
    let fields = object(command, &call.params)?;
    let mut request = json!({"surface": call.surface, "generation": call.generation});
    if command == "runtime.files.unwatch" {
        let watch = fields
            .get("watch")
            .and_then(Value::as_u64)
            .filter(|watch| (1..1 << 53).contains(watch))
            .ok_or_else(|| format!("view call {command} requires watch as a positive integer"))?;
        request["watch"] = json!(watch);
        return Ok(("filesUnwatch", request));
    }
    let paths = fields
        .get("paths")
        .and_then(Value::as_array)
        .filter(|paths| !paths.is_empty() && paths.iter().all(Value::is_string))
        .ok_or_else(|| {
            format!("view call {command} requires paths as a non-empty array of texts")
        })?;
    let recursive = match fields.get("recursive") {
        // default: a watch without recursive watches the paths themselves.
        None => false,
        Some(Value::Bool(recursive)) => *recursive,
        Some(_) => return Err(format!("view call {command} requires recursive as a boolean")),
    };
    request["paths"] = json!(paths);
    request["recursive"] = json!(recursive);
    Ok(("filesWatch", request))
}

/// session_of reads the params `{session}` of the view call command, `runtime.session.watch` or `runtime.session.unwatch`, and
/// returns the session.
pub fn session_of(command: &str, params: &Value) -> Result<String, String> {
    params["session"]
        .as_str()
        .filter(|session| !session.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("view call {command} requires a non-empty session"))
}

/// screen_watched checks reply, the reply of the sidecar to the watch message of session, which names the session and whether the
/// sidecar now sends its screen notifications, enabled.
pub fn screen_watched(reply: &Value, session: &str, enabled: bool) -> Result<(), String> {
    if reply["session"].as_str() != Some(session) {
        return Err(format!(
            "runtime.session.watch: the sidecar reply names no session {session}"
        ));
    }
    if reply["watching"].as_bool() != Some(enabled) {
        return Err(format!(
            "runtime.session.watch: the sidecar reply names another watching for session {session}"
        ));
    }
    Ok(())
}

impl Model {
    /// screen_request returns the watch message `{operation: "watch", session, enabled}` of the screen notifications of session,
    /// which the window sends to the sidecar of the session for its owner caller
    /// ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)). A session that is not open and a
    /// caller that does not own it are refused.
    pub fn screen_request(
        &self,
        session: &str,
        caller: &str,
        enabled: bool,
    ) -> Result<SessionSend, String> {
        let current = self
            .sessions
            .open
            .iter()
            .find(|open| open.session == session)
            .ok_or_else(|| format!("session {session} is not open"))?;
        if current.owner != caller {
            return Err(format!("session {session} is owned by {}", current.owner));
        }
        let body = json!({"operation": "watch", "session": session, "enabled": enabled});
        Ok(SessionSend {
            sidecar: current.sidecar.clone(),
            owner: current.owner.clone(),
            bodies: vec![(body, self.session_cid()?)],
            listen: !self
                .sessions
                .listened
                .contains(&(current.sidecar.clone(), current.owner.clone())),
            taken: Taken::Written,
        })
    }
}

/// command_run reads the params `{name, surface, params?}` of the view call `runtime.command.run` of call in the window of model and
/// returns the owner of the command, its name, the surface that runs it and its params, null when absent: a command of the plugin of
/// the view, or a command that a plugin that the view treats as a dependency declares in `exposes.commands`
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). The shell checks that the surface is a surface of the owner.
pub fn command_run(model: &Model, call: &Call) -> Result<(String, String, String, Value), String> {
    let command = &call.command;
    let fields = object(command, &call.params)?;
    // default: a missing name reads as the empty text, which names no command of the plugin.
    let name = fields.get("name").and_then(Value::as_str).unwrap_or_default();
    let owner = name.split('.').next().unwrap_or_default();
    let other = owner != call.plugin
        && !owner.is_empty()
        && model.dependency_plugins(&call.plugin).contains(owner);
    if owner != call.plugin && !other {
        return Err(format!(
            "view call {command} {name} is not a command of {}",
            call.plugin
        ));
    }
    if other {
        let declared = model
            .plugins
            .iter()
            .find(|plugin| plugin.id == owner)
            .and_then(|plugin| plugin.exposes.get("commands"))
            .and_then(Value::as_array)
            .is_some_and(|commands| commands.iter().any(|entry| entry["name"] == name));
        if !declared {
            return Err(format!("view call {command} {name} is not a declared command"));
        }
    }
    // default: a missing surface reads as the empty text, which no surface of the owner is, and absent params run the command with
    // null.
    let surface = fields.get("surface").and_then(Value::as_str).unwrap_or_default();
    let params = fields.get("params").cloned().unwrap_or_default();
    Ok((owner.to_string(), name.to_string(), surface.to_string(), params))
}

/// program_run reads the params `{name, args?}` of the view call `runtime.program.run` of call and returns the argument of the host
/// call `programRun`, which runs the declared program `name` of the plugin with the argument texts for the surface of the view and
/// answers when it exits; an absent args is an empty list ([program runs](../../../docs/spec/native-surfaces.md#program-runs)).
pub fn program_run(call: &Call) -> Result<Value, String> {
    let command = &call.command;
    let fields = object(command, &call.params)?;
    let name = fields
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty name"))?;
    let args = match fields.get("args") {
        // default: a run without args passes no argument.
        None => json!([]),
        Some(Value::Array(args)) if args.iter().all(Value::is_string) => json!(args),
        Some(_) => return Err(format!("view call {command} args must be an array of texts")),
    };
    Ok(json!({"surface": call.surface, "id": call.id, "name": name, "args": args}))
}

/// Dialog is the dialog of a window ([dialogs](../../../docs/spec/plugins.md#dialogs)): the declared page of a plugin that a view
/// opened over the content of the window below the title bar, as the surface `dialog/<window>/<plugin>/<name>` with the composition
/// of its declaration, the params of its open and the surface of the view that opened it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub id: String,
    pub plugin: String,
    pub name: String,
    pub composition: Value,
    pub params: Value,
    pub opener: String,
}

impl Dialog {
    /// start returns the start value `dialog` of the view of the dialog: its name and its opener.
    pub fn start(&self) -> Value {
        json!({"name": self.name, "opener": self.opener})
    }
}

impl Model {
    /// open_dialog opens the dialog of the view call `runtime.dialog.open {name, params}` of call: the dialog name that the plugin of
    /// the view declares, with params, null when absent. A window that shows a dialog or a modal opens no other, and a name that the
    /// plugin does not declare is refused.
    pub fn open_dialog(&mut self, call: &Call) -> Result<Dialog, String> {
        let command = &call.command;
        let fields = object(command, &call.params)?;
        // default: a missing name reads as the empty text, which no plugin declares as a dialog.
        let name = fields.get("name").and_then(Value::as_str).unwrap_or_default();
        let declaration = self
            .plugins
            .iter()
            .find(|plugin| plugin.id == call.plugin)
            .and_then(|plugin| plugin.dialogs.get(name))
            .ok_or_else(|| format!("view call {command} {name} is not a dialog of {}", call.plugin))?;
        if let Some(open) = &self.dialog {
            return Err(format!(
                "view call {command}: the window shows the dialog {} of {}",
                open.name, open.plugin
            ));
        }
        if let Some(modal) = self.modals.first() {
            return Err(format!(
                "view call {command}: the window shows the modal {}",
                modal.tab
            ));
        }
        let mut composition = json!({"kind": "view", "page": declaration["page"]});
        if let Some(regions) = declaration.get("regions") {
            composition["regions"] = regions.clone();
        }
        let dialog = Dialog {
            id: format!("dialog/{}/{}/{name}", self.window, call.plugin),
            plugin: call.plugin.clone(),
            name: name.to_string(),
            composition,
            // default: a dialog opened without params starts with null.
            params: fields.get("params").cloned().unwrap_or_default(),
            opener: call.surface.clone(),
        };
        self.dialog = Some(dialog.clone());
        Ok(dialog)
    }
}

/// dialog_close reads the params `{result}` of the view call `runtime.dialog.close` of call, which only the view of the open dialog
/// makes, and returns the result with which the open call of its opener replies, null when absent.
pub fn dialog_close(dialog: Option<&Dialog>, call: &Call) -> Result<Value, String> {
    if dialog.is_none_or(|dialog| dialog.id != call.surface) {
        return Err("view call runtime.dialog.close is served only to a dialog".to_string());
    }
    let fields = object(&call.command, &call.params)?;
    // default: a close without a result answers null.
    Ok(fields.get("result").cloned().unwrap_or_default())
}

/// shortcut_rows returns the rows of the shortcut table that the view call `runtime.shortcuts.read` reads: each row that the workbench
/// or the views own, as `{key, owner, command}` ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)).
pub fn shortcut_rows(table: &[Shortcut]) -> Value {
    table
        .iter()
        .filter(|row| row.owner == "workbench" || row.owner == "view")
        .map(|row| json!({"key": row.key, "owner": row.owner, "command": row.command}))
        .collect()
}

/// point_of reads the member point of the params of the view call command, as the extension point of plugin, which points holds
/// among the points that the plugin declares in `extends`, and refuses a point that the plugin does not declare.
fn point_of<'a>(
    command: &str,
    params: &'a Value,
    points: &[String],
    plugin: &str,
) -> Result<&'a str, String> {
    let fields = object(command, params)?;
    // default: a missing point reads as the empty text, which no plugin declares.
    let point = fields.get("point").and_then(Value::as_str).unwrap_or_default();
    if !points.iter().any(|declared| declared == point) {
        return Err(format!("extension point {point} is not declared by {plugin}"));
    }
    Ok(point)
}

/// contributions_of answers the view call `runtime.contributions {point}` of the view of plugin, whose declared extension points
/// points holds, from resolved, the resolved contributions of the window: the connected items of the point, each as `{plugin, index,
/// item, module, folder}` with its module on the core root ([extension points](../../../docs/spec/plugins.md#extension-points)).
pub fn contributions_of(
    resolved: &[Value],
    points: &[String],
    plugin: &str,
    params: &Value,
) -> Result<Value, String> {
    let point = point_of("runtime.contributions", params, points, plugin)?;
    let name = format!("{plugin}.{point}");
    Ok(resolved
        .iter()
        .filter(|item| item["point"] == name.as_str() && item["state"] == "connected")
        .map(|item| {
            json!({
                "plugin": item["plugin"],
                "index": item["index"],
                "item": item["item"],
                // default: resolve gives a connected item its module as text.
                "module": format!("soksak://core{}", item["module"].as_str().unwrap_or_default()),
                "folder": item["folder"],
            })
        })
        .collect())
}

/// fail_contribution answers the view call `runtime.contributions.fail {point, plugin, index, reason}` of the view of plugin: the
/// connected item index of plugin at the point becomes invalid with the reason `extend failed: <reason>`, as `fail(reason)` of the
/// surface context makes it. An empty reason and an item that is not connected are refused.
pub fn fail_contribution(
    resolved: &mut [Value],
    points: &[String],
    plugin: &str,
    params: &Value,
) -> Result<(), String> {
    let command = "runtime.contributions.fail";
    let fields = object(command, params)?;
    let reason = fields
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty reason"))?;
    let point = point_of(command, params, points, plugin)?;
    let name = format!("{plugin}.{point}");
    // default: a missing contributor or index reads as the empty text and 0, which the error names.
    let contributor = fields.get("plugin").and_then(Value::as_str).unwrap_or_default();
    let index = fields.get("index").and_then(Value::as_u64).unwrap_or_default();
    let item = resolved
        .iter_mut()
        .find(|item| {
            item["point"] == name.as_str()
                && item["state"] == "connected"
                && item["plugin"] == contributor
                && item["index"] == index
        })
        .ok_or_else(|| {
            format!("view call {command}: {point} has no connected item {index} of {contributor}")
        })?;
    item["state"] = json!("invalid");
    item["reason"] = json!(format!("extend failed: {reason}"));
    Ok(())
}

impl Model {
    /// surface_text_size returns the text scale of the view surface surface: the frame factor for a service and a dialog, which are in
    /// no card, and the frame factor times the factor of the card for a tab of the shown space and for the tab overlay of such a tab
    /// ([text size](../../../docs/spec/text-size.md)). A surface of no shown card is refused.
    pub fn surface_text_size(&self, surface: &str) -> Result<f64, String> {
        let frame = self.frame_factor()?;
        if surface.starts_with(SERVICE)
            || self.dialog.as_ref().is_some_and(|dialog| dialog.id == surface)
        {
            return Ok(frame);
        }
        let tab = overlay_of(surface).map_or(surface, |(tab, _)| tab);
        let card = self
            .card_of_tab(tab)
            .ok_or_else(|| format!("surface {surface} is not in the layout"))?;
        self.content_factors()?
            .into_iter()
            .find(|(id, _)| *id == card)
            .map(|(_, factor)| frame * factor)
            .ok_or_else(|| format!("surface {surface} is not in the layout"))
    }

    /// view_settings returns the values of the settings of plugin, one member for each local key, without a secret setting, whose
    /// value only `core.settings.secret.read` of its consumer reads ([secret settings](../../../docs/spec/settings.md#secret-settings)).
    pub fn view_settings(&self, plugin: &str) -> Value {
        let prefix = format!("{plugin}.");
        self.plugin_settings
            .iter()
            .filter(|setting| !matches!(setting.form, Form::Secret(_)))
            .filter_map(|setting| {
                let local = setting.key.strip_prefix(&prefix)?;
                Some((local.to_string(), self.applied(&setting.key).0))
            })
            .collect::<Map<String, Value>>()
            .into()
    }
}

/// composition_declaration answers the view call `composition.declaration` of call in the window of model: the composition `{kind,
/// regions, overlays}` of the surface of the view, which is that of its plugin for a tab, that of its declaration without overlays
/// for the open dialog ([dialogs](../../../docs/spec/plugins.md#dialogs)), and a view without regions and overlays for a service
/// ([services](../../../docs/spec/plugins.md#services)).
pub fn composition_declaration(model: &Model, call: &Call) -> Result<Value, String> {
    let listed = |value: &Value| match value {
        Value::Array(_) => value.clone(),
        // default: a composition without regions or overlays declares none.
        _ => json!([]),
    };
    if call.surface.starts_with(SERVICE) {
        return Ok(json!({"kind": "view", "regions": [], "overlays": []}));
    }
    if let Some(dialog) = model
        .dialog
        .as_ref()
        .filter(|dialog| dialog.id == call.surface)
    {
        let composition = &dialog.composition;
        return Ok(
            json!({"kind": composition["kind"], "regions": listed(&composition["regions"]), "overlays": []}),
        );
    }
    let composition = model
        .plugins
        .iter()
        .find(|plugin| plugin.id == call.plugin)
        .and_then(|plugin| plugin.composition.as_ref())
        .ok_or_else(|| format!("plugin {} declares no surface composition", call.plugin))?;
    Ok(json!({
        "kind": composition["kind"],
        "regions": listed(&composition["regions"]),
        "overlays": listed(&composition["overlays"]),
    }))
}

/// composition_place reads the params `{regions, overlays}` of the view call `composition.place` of call and returns the argument of
/// the host call `compositionPlace` of the surface of the view with the revision revision.
pub fn composition_place(call: &Call, revision: u64) -> Result<Value, String> {
    let fields = object(&call.command, &call.params)?;
    match (fields.get("regions"), fields.get("overlays")) {
        (Some(regions @ Value::Array(_)), Some(overlays @ Value::Array(_))) => Ok(json!({
            "surface": call.surface, "revision": revision, "regions": regions, "overlays": overlays,
        })),
        _ => Err(format!(
            "view call {} requires the arrays regions and overlays",
            call.command
        )),
    }
}

/// region_call reads the params of the region call call, a `document.*` or `image.*` call with the name of its region, and returns
/// the host call of that region of the surface of the view with its argument, as the mygo workbench makes it: a document region
/// is named by `document` and an image region by `name`. A region of a view is reached only through its composition, with the named
/// fields of the call.
pub fn region_call(call: &Call) -> Result<(&'static str, Value), String> {
    let command = call.command.as_str();
    let fields = object(command, &call.params)?;
    let name = fields
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty region name"))?;
    // default: a field that the call does not give is null, as the mygo workbench passes an absent field.
    let field = |member: &str| fields.get(member).cloned().unwrap_or_default();
    let number = |member: &str| fields.get(member).and_then(Value::as_f64).unwrap_or_default();
    let text = |member: &str| {
        fields
            .get(member)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let (host, mut argument) = match command {
        "document.attach" => ("documentAttach", json!({})),
        "document.load" => ("documentLoad", json!({"url": text("url")})),
        "document.zoom" => ("documentZoom", json!({"zoom": field("zoom")})),
        "document.go" => {
            let mut go = json!({"action": text("action")});
            if let Some(offset) = fields.get("offset") {
                go["offset"] = offset.clone();
            }
            ("documentGo", go)
        }
        "document.boxes" => (
            "documentBoxes",
            json!({"selector": field("selector"), "properties": field("properties")}),
        ),
        "document.capture" => ("documentCapture", json!({"options": field("options")})),
        "document.post" => ("documentPost", json!({"message": field("message")})),
        "document.subscribe" => ("documentSubscribe", json!({"stream": field("stream")})),
        "document.unsubscribe" => ("documentUnsubscribe", json!({"handle": field("handle")})),
        "document.detach" => ("documentDetach", json!({})),
        "image.attach" => ("imageAttach", json!({"sidecar": text("sidecar")})),
        "image.focus" => ("imageFocus", json!({})),
        "image.caret" => (
            "imageCaret",
            json!({"x": number("x"), "y": number("y"), "width": number("width"), "height": number("height")}),
        ),
        "image.text" => ("imageText", json!({"text": field("text")})),
        "image.detach" => ("imageDetach", json!({})),
        _ => return Err(format!("view call {command} is not a region call")),
    };
    argument["surface"] = json!(call.surface);
    match command.starts_with("document.") {
        true => argument["document"] = json!(name),
        false => argument["name"] = json!(name),
    }
    Ok((host, argument))
}

/// region_answer returns the answer of the region call command on the region name from reply, the reply of its host call: an attach
/// answers that it restored no interaction state, a subscribe answers the handle of the reply, and every other call answers the
/// reply.
pub fn region_answer(command: &str, name: &str, reply: Value) -> Result<Value, String> {
    match command {
        "document.attach" => Ok(json!({"history": false})),
        "document.subscribe" => reply["handle"]
            .as_u64()
            .map(|handle| json!(handle))
            .ok_or_else(|| format!("document.subscribe {name}: the host reply has no handle")),
        _ => Ok(reply),
    }
}
