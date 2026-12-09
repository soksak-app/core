//! The view calls that the window answers with a host call of the surface of the view or with what the window holds, as the main page
//! and the mygo workbench answer them ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). Each function here reads
//! the params of one call and returns the argument of its host call or its answer, and refuses params of another form with the text of
//! the view surfaces; the shell makes the host call and answers the view.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::{shell::Model, view_calls::Call};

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
/// generation of its view: the ids of the failures of a sidecar session that a view follows with `runtime.sidecar.onFailure`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Follows {
    pub failures: HashSet<(String, u64, String)>,
}

impl Follows {
    /// view_ended ends the follows of the view of surface whose generation ended, and of each earlier view of the surface.
    pub fn view_ended(&mut self, surface: &str, generation: u64) {
        self.failures
            .retain(|(held, at, _)| held != surface || *at > generation);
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
