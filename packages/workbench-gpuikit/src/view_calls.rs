//! The calls of the views of a window, which the host sends to the window as the event `view-call` and which a main page answers on
//! the other hosts ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), item 2 of the view call). The shell answers
//! each call and returns its answer as the argument of the host call `viewReply`.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    registry::{FAILED, Refusal},
    shell::Model,
    tab_overlays::{active_tabs, active_tabs_mut},
};

/// ORDER is the order of the host calls that answer the views: the replies of the calls of a view arrive in the order of the answers.
pub const ORDER: &str = "views";

/// Call is a call of a view: the surface and the plugin of the view that sent it, the generation of the view document, the id of
/// the call and its command and params.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub surface: String,
    pub plugin: String,
    pub generation: u64,
    pub id: u64,
    pub command: String,
    pub params: Value,
    /// cids is the cause list that the view passed with its call. A core command of the gpuikit workbench does not pass it on to its
    /// host calls.
    pub cids: Option<Vec<String>>,
}

/// Incoming is the value of the event `view-call`: a call, or the cancel of the call id of a view.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    Call(Call),
    Cancel { surface: String, id: u64 },
}

/// Event is the form of the event `view-call` that the host forwards ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
/// item 1 of the view call): `cids` is the cause list that the view passed with its call.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    surface: String,
    plugin: String,
    generation: u64,
    id: u64,
    command: Option<String>,
    params: Option<Value>,
    cancel: Option<bool>,
    cids: Option<Vec<String>>,
}

/// read reads value, the value of the event `view-call`, and refuses a value of another form with what it found: a call names a
/// non-empty command and no cancel, and a cancel is `cancel: true` without a command.
pub fn read(value: &Value) -> Result<Incoming, String> {
    let event = Event::deserialize(value).map_err(|error| format!("view call {value}: {error}"))?;
    match (event.command, event.cancel) {
        (Some(command), None) if !command.is_empty() => Ok(Incoming::Call(Call {
            surface: event.surface,
            plugin: event.plugin,
            generation: event.generation,
            id: event.id,
            command,
            // default: a call without params passes none, which the handlers read as null.
            params: event.params.unwrap_or(Value::Null),
            cids: event.cids,
        })),
        (None, Some(true)) => Ok(Incoming::Cancel {
            surface: event.surface,
            id: event.id,
        }),
        _ => Err(format!(
            "view call {value}: a call names a non-empty command and no cancel, and a cancel is cancel true without a command"
        )),
    }
}

/// Route is what the window does with a call: run the core command that it names, or answer it in the window.
#[derive(Debug, PartialEq)]
pub enum Route {
    Command,
    TabParams,
    Data,
    DataOn,
    Native,
    Refused(String),
}

/// route returns the route of command, the command of a call of a view: a `core.*` command runs as `runtime.command` runs it,
/// `tab.params` changes the params of the tab of the view, `runtime.data.get`, `set` and `replace` read and write the project data
/// of the plugin of the view, and `runtime.data.on` follows its changes. `runtime.theme` and `runtime.log.levels` are refused as not served, as
/// every host refuses them; every other call is refused as not implemented in the gpuikit workbench, which serves no other call yet.
pub fn route(command: &str) -> Route {
    match command {
        _ if command.starts_with("core.") => Route::Command,
        "tab.params" => Route::TabParams,
        "runtime.data.get" | "runtime.data.set" | "runtime.data.replace" => Route::Data,
        "runtime.data.on" => Route::DataOn,
        "runtime.native.call" => Route::Native,
        "runtime.theme" | "runtime.log.levels" => {
            Route::Refused(format!("view call {command} is not served"))
        }
        _ => Route::Refused(format!(
            "view call {command} is not implemented in the gpuikit workbench"
        )),
    }
}

/// KINDS are the kinds of a registration, and the kind of the declarations of the start values that holds each
/// ([relay](../../../docs/spec/exposure.md#relay)).
const KINDS: [(&str, &str); 3] = [
    ("status", "status"),
    ("command", "commands"),
    ("element", "element"),
];

/// DOCUMENT_COMMANDS are the core document commands that a view registers through `registered`
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
const DOCUMENT_COMMANDS: [&str; 2] = ["core.surface.hit", "core.surface.clock"];

/// COMPOSITION_CALLS are the host calls of the composition and the regions of a view, which a view operates through its composition
/// and not through `runtime.native.call`.
const COMPOSITION_CALLS: [&str; 2] = ["compositionDeclare", "compositionPlace"];

/// Registration is an entry that the view of a surface registered: the generation of its document, the kind and the name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Registration {
    pub surface: String,
    pub generation: u64,
    pub kind: String,
    pub name: String,
}

/// registration reads params, the params of `runtime.native.call` of a view whose start values declare declarations, and returns
/// the registration of `{name: "registered", payload: {kind, name}}` ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
/// view exposure). A name that is no text, a kind other than status, command and element, a command other than a core document
/// command and an entry that the declarations do not hold are refused. Another host call of the composition is refused as not
/// served, and every other host call as not implemented in the gpuikit workbench.
pub fn registration(call: &Call, declarations: &Value) -> Result<Registration, String> {
    let name = params_name(&call.params)?;
    if name != "registered" {
        return Err(
            match COMPOSITION_CALLS.contains(&name)
                || name.starts_with("document")
                || name.starts_with("image")
            {
                true => format!(
                    "view call runtime.native.call {name} is not served: a view operates its regions through its composition"
                ),
                false => format!(
                    "view call runtime.native.call {name} is not implemented in the gpuikit workbench"
                ),
            },
        );
    }
    let payload = &call.params["payload"];
    let (Some(kind), Some(entry)) = (payload["kind"].as_str(), payload["name"].as_str()) else {
        return Err(format!(
            "view call registered requires {{kind, name}} as texts, not {payload}"
        ));
    };
    let Some((_, declared)) = KINDS.iter().find(|(known, _)| *known == kind) else {
        return Err(format!("unknown exposure kind {kind}"));
    };
    if kind == "command" && !DOCUMENT_COMMANDS.contains(&entry) {
        return Err(format!(
            "view call registered: command {entry} is registered through runtime.command.register"
        ));
    }
    let held = declarations[*declared]
        .as_array()
        .is_some_and(|entries| entries.iter().any(|known| known["name"] == entry));
    if !held {
        return Err(format!(
            "view call registered: {kind} {entry} is not declared for {}",
            call.plugin
        ));
    }
    Ok(Registration {
        surface: call.surface.clone(),
        generation: call.generation,
        kind: kind.to_string(),
        name: entry.to_string(),
    })
}

/// params_name returns the member name of the params of `runtime.native.call`, a non-empty text.
fn params_name(params: &Value) -> Result<&str, String> {
    params["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "view call runtime.native.call requires a non-empty name".to_string())
}

/// tab_params returns the params of the call `tab.params`, the member params of an object that holds only that member, and refuses
/// another value.
pub fn tab_params(params: &Value) -> Result<&Value, String> {
    match params.as_object() {
        Some(members) if members.len() == 1 && members.contains_key("params") => {
            Ok(&members["params"])
        }
        _ => Err("view call tab.params takes only params".to_string()),
    }
}

impl Model {
    /// replace_tab_params runs the call `tab.params` of the view of the tab surface: it checks params as the open of a tab checks
    /// them and stores them with the tab in the shown layout, removes them for null, and changes nothing for params equal to the
    /// stored ones ([tab parameters](../../../docs/spec/plugins.md#pluginjson)). A tab that the shown layout of the window does not
    /// hold is refused.
    pub fn replace_tab_params(&mut self, surface: &str, params: &Value) -> Result<(), String> {
        let params = tab_params(params)?;
        let window = self.window.clone();
        let missing = || format!("tab {surface} is not in the layout of window {window}");
        let shown = self.shown.clone().ok_or_else(missing)?;
        let record = &self
            .projects
            .iter()
            .find(|project| project.id == shown)
            .ok_or_else(missing)?
            .record;
        let plugin = active_tabs(record)
            .into_iter()
            .find(|tab| tab["id"].as_str() == Some(surface))
            .ok_or_else(missing)?["plugin"]
            .as_str()
            .ok_or_else(|| format!("tab {surface} names no plugin"))?
            .to_string();
        let checked = self.surface_plugin(&plugin)?.tab_params(Some(params))?;
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id == shown)
            .ok_or_else(missing)?;
        let tab = active_tabs_mut(&mut project.record)
            .into_iter()
            .find(|tab| tab["id"].as_str() == Some(surface))
            .ok_or_else(missing)?;
        let stored = tab.as_object_mut().ok_or_else(missing)?;
        match checked {
            Some(checked) => stored.insert("params".to_string(), checked),
            None => stored.remove("params"),
        };
        Ok(())
    }
}

/// reply returns the argument of the host call `viewReply` for answer, the answer of call, from the workbench whose start is page:
/// `{page, surface, generation, id, result}` or `{page, surface, generation, id, error: {code, message}}`.
pub fn reply(page: &str, call: &Call, answer: &Result<Value, Refusal>) -> Value {
    let mut reply = Map::new();
    reply.insert("page".into(), json!(page));
    reply.insert("surface".into(), json!(call.surface));
    reply.insert("generation".into(), json!(call.generation));
    reply.insert("id".into(), json!(call.id));
    match answer {
        Ok(result) => reply.insert("result".into(), result.clone()),
        Err(refusal) => reply.insert(
            "error".into(),
            json!({"code": refusal.code, "message": refusal.message}),
        ),
    };
    Value::Object(reply)
}

/// failed returns the refusal of a call that failed with message.
pub fn failed(message: String) -> Refusal {
    Refusal {
        code: FAILED,
        message,
    }
}
