//! The view calls that a window answers with a host call ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)):
//! `runtime.links.open` through `linkOpen`, `runtime.clipboard.read` through `clipboardRead` and `clipboardReadViewPNG`,
//! `runtime.clipboard.writeText` through `clipboardWriteText`, `runtime.clipboard.persistPNG` through `clipboardPersistViewPNG`
//! ([binary path](../../../docs/spec/plugin-processes.md#binary-path)) and `runtime.program.run` through `programRun`
//! ([program runs](../../../docs/spec/native-surfaces.md#program-runs)). Each call is checked with the texts of the page before
//! its host call, and the reply of the host is checked before it answers the view.

use serde_json::{Value, json};

use crate::view_calls::Call;

/// COMMANDS are the view calls that a host call answers.
pub const COMMANDS: [&str; 5] = [
    "runtime.links.open",
    "runtime.clipboard.read",
    "runtime.clipboard.writeText",
    "runtime.clipboard.persistPNG",
    "runtime.program.run",
];

/// is_binary returns whether value is the id of a binary of the binary store of a view: 32 lowercase hexadecimal characters.
fn is_binary(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|id| id.len() == 32 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
}

/// host_call returns the host call that answers call, its name and its argument, and refuses params of another form with the text
/// of the page; a call that no host call answers is refused as not served.
pub fn host_call(call: &Call) -> Result<(&'static str, Value), String> {
    let command = call.command.as_str();
    let params = &call.params;
    let object = || {
        params
            .as_object()
            .ok_or_else(|| format!("view call {command} requires an object"))
    };
    match command {
        "runtime.links.open" => match params.as_str().filter(|url| !url.is_empty()) {
            Some(url) => Ok(("linkOpen", json!({"url": url}))),
            None => Err(format!("view call {command} requires a non-empty URL")),
        },
        "runtime.clipboard.read" => match params.as_str() {
            Some("png") => Ok((
                "clipboardReadViewPNG",
                json!({"surface": call.surface, "userInitiated": true}),
            )),
            Some(kind @ ("text" | "fileURLs")) => Ok((
                "clipboardRead",
                json!({"type": kind, "userInitiated": true}),
            )),
            Some(kind) => Err(format!("view call {command} {kind} is not served")),
            None => Err(format!("view call {command} {params} is not served")),
        },
        "runtime.clipboard.writeText" => match params {
            Value::String(_) => Ok(("clipboardWriteText", params.clone())),
            _ => Err(format!("view call {command} requires a string")),
        },
        "runtime.clipboard.persistPNG" => {
            let fields = object()?;
            if fields.contains_key("data") {
                return Err(format!(
                    "view call {command} takes the binary id of an upload, not base64 data"
                ));
            }
            match fields.get("binary").filter(|binary| is_binary(binary)) {
                Some(binary) => Ok((
                    "clipboardPersistViewPNG",
                    json!({"surface": call.surface, "binary": binary}),
                )),
                None => Err(format!(
                    "view call {command} requires binary, the id of an upload to the binary path of the view"
                )),
            }
        }
        "runtime.program.run" => {
            let fields = object()?;
            let name = fields
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .ok_or_else(|| format!("view call {command} requires a non-empty name"))?;
            // default: a run without args runs the program with no argument.
            let args = fields.get("args").cloned().unwrap_or_else(|| json!([]));
            if !args
                .as_array()
                .is_some_and(|args| args.iter().all(Value::is_string))
            {
                return Err(format!(
                    "view call {command} args must be an array of texts"
                ));
            }
            Ok((
                "programRun",
                json!({"surface": call.surface, "id": call.id, "name": name, "args": args}),
            ))
        }
        _ => Err(format!("view call {command} is not served by a host call")),
    }
}

/// answered returns the answer of call from reply, the reply of its host call: null for a link and a written text, the text, the
/// URLs or null of a clipboard read, `{present: true, type: "png", binary}` or null of a PNG read, `{path, shellQuotedPath}` of a
/// persisted PNG, and the reply of a program run. A failed host call answers its error, and a reply of another form is refused.
pub fn answered(call: &Call, reply: Result<Value, String>) -> Result<Value, String> {
    let reply = reply?;
    let command = call.command.as_str();
    match (command, call.params.as_str()) {
        ("runtime.links.open" | "runtime.clipboard.writeText", _) => Ok(Value::Null),
        ("runtime.clipboard.read", Some("png")) => match (&reply["type"], &reply["present"]) {
            (kind, Value::Bool(false)) if *kind == "png" => Ok(Value::Null),
            (kind, Value::Bool(true)) if *kind == "png" && is_binary(&reply["binary"]) => {
                Ok(json!({"present": true, "type": "png", "binary": reply["binary"]}))
            }
            _ => Err(format!(
                "view call {command} png: the clipboard png reply of the host is invalid: {reply}"
            )),
        },
        ("runtime.clipboard.read", Some(kind)) => {
            if reply["type"] != kind {
                return Err(format!("clipboard response type mismatch for {kind}"));
            }
            match (reply["present"].as_bool(), kind) {
                (Some(true), "text") => Ok(reply["text"].clone()),
                (Some(true), _) => Ok(reply["urls"].clone()),
                _ => Ok(Value::Null),
            }
        }
        ("runtime.clipboard.persistPNG", _) => match reply["path"].as_str() {
            Some(path) if !path.is_empty() => Ok(json!({
                "path": path,
                "shellQuotedPath": format!("'{}'", path.replace('\'', "'\\''")),
            })),
            _ => Err(format!(
                "view call {command}: the clipboard PNG persistence reply of the host is invalid: {reply}"
            )),
        },
        _ => Ok(reply),
    }
}
