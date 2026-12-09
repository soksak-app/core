//! The commands of the views of a window ([view commands](../../../docs/spec/native-surfaces.md#view-surfaces)): a view registers
//! each command that its plugin declares with the view call `runtime.command.register`, the window delivers a request of such a
//! command to the view with the host call `viewRequest {surface, generation, id, command, params, caller, cids?}`, and the host sends
//! the reply of the view to the window as the event `view-reply {surface, plugin, id, generation, result}` or
//! `{surface, plugin, id, generation, error: {code, message}}`.

use serde_json::{Map, Value, json};

use crate::{
    registry::{ENDED, Refusal},
    view_calls::{Call, DOCUMENT_COMMANDS, Registration},
};

/// registration reads the params `{name}` of the view call `runtime.command.register` of call, a view of the plugin whose
/// `exposes` are exposes, and returns the registration of the command: a name that is no non-empty text, a name that `exposes` of
/// the plugin does not declare, a core document command among them, and a second registration in the generation of the document
/// that registered the name are refused.
pub fn registration(
    call: &Call,
    exposes: &Map<String, Value>,
    registrations: &[Registration],
) -> Result<Registration, String> {
    let name = call
        .params
        .as_object()
        .filter(|members| members.len() == 1)
        .and_then(|members| members.get("name"))
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            format!(
                "view call runtime.command.register requires {{name}} with a non-empty name, not {}",
                call.params
            )
        })?;
    let declared = exposes
        .get("commands")
        .and_then(Value::as_array)
        .is_some_and(|commands| commands.iter().any(|command| command["name"] == name));
    if !declared || DOCUMENT_COMMANDS.contains(&name) {
        return Err(format!(
            "view call runtime.command.register: command {name} is not declared for {}",
            call.plugin
        ));
    }
    let registration = Registration {
        surface: call.surface.clone(),
        generation: call.generation,
        kind: "command".to_string(),
        name: name.to_string(),
    };
    if registrations.contains(&registration) {
        return Err(format!(
            "view call runtime.command.register: command {name} is registered twice in generation {}",
            call.generation
        ));
    }
    Ok(registration)
}

/// delivered returns whether the view answers a request of command through `viewRequest`: every command that a view registers
/// except the core document commands, which the view answers as a request of the exposure.
pub fn delivered(command: &str) -> bool {
    !DOCUMENT_COMMANDS.contains(&command)
}

/// Request is a request of a command of a view: the command, its params, the caller of the request and its cause list, which
/// is None when the cause has none.
pub struct Request {
    pub command: String,
    pub params: Value,
    pub caller: Value,
    pub cids: Option<Value>,
    /// ui is `{surface, revision}` of a run of an event of a spec surface, the drawn revision, and None for any other run
    /// ([events of the tree](../../../docs/spec/plugin-ui.md#events-of-the-tree)).
    pub ui: Option<Value>,
}

/// argument returns the argument of the host call `viewRequest` that delivers request with the id id to the view of generation
/// generation of surface.
pub fn argument(surface: &str, generation: u64, id: u64, request: Request) -> Value {
    let mut argument = json!({"surface": surface, "generation": generation, "id": id, "command": request.command,
        "params": request.params, "caller": request.caller});
    if let Some(cids) = request.cids {
        argument["cids"] = cids;
    }
    if let Some(ui) = request.ui {
        argument["ui"] = ui;
    }
    argument
}

/// taken returns the refusal of a request that the host did not post, from answer, the answer of `viewRequest`: null for a posted
/// request, and `{cancelled: true, sourceGeneration}` for a view without a ready document, which refuses it with `<surface> has no
/// ready document`.
pub fn taken(surface: &str, answer: &Value) -> Option<Refusal> {
    (!answer.is_null()).then(|| Refusal {
        code: ENDED,
        message: format!("{surface} has no ready document"),
    })
}

/// ended returns the refusal of the request id of the view of surface, which ended before it replied.
pub fn ended(surface: &str, id: u64) -> Refusal {
    Refusal {
        code: ENDED,
        message: format!("view request {id} of {surface} ended with its view"),
    }
}

/// Reply is the event `view-reply` of a view: its surface, the id of the request and the answer of the view.
pub struct Reply {
    pub surface: String,
    pub id: u64,
    pub answer: Result<Value, Refusal>,
}

/// reply reads payload, the event `view-reply`, and refuses another form with what it found.
pub fn reply(payload: &Value) -> Result<Reply, String> {
    let refused = || {
        format!(
            "view-reply {payload} is not {{surface, plugin, id, generation, result}} or {{surface, plugin, id, generation, error: {{code, message}}}}"
        )
    };
    let members = payload.as_object().ok_or_else(refused)?;
    let surface = members
        .get("surface")
        .and_then(Value::as_str)
        .ok_or_else(refused)?;
    let id = members
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(refused)?;
    if members.len() != 5
        || !members.get("plugin").is_some_and(Value::is_string)
        || !members.get("generation").is_some_and(Value::is_u64)
    {
        return Err(refused());
    }
    let answer = match (members.get("result"), members.get("error")) {
        (Some(result), None) => Ok(result.clone()),
        (None, Some(error)) => {
            let code = error["code"]
                .as_i64()
                // default: a code outside the range of i32 is no code, which the match below refuses as an invalid answer.
                .and_then(|code| i32::try_from(code).ok());
            match (code, error["message"].as_str()) {
                (Some(code), Some(message)) => Err(Refusal {
                    code,
                    message: message.to_string(),
                }),
                _ => return Err(refused()),
            }
        }
        _ => return Err(refused()),
    };
    Ok(Reply {
        surface: surface.to_string(),
        id,
        answer,
    })
}

impl crate::shell::Model {
    /// command_schema returns the params schema of the command name that a loaded plugin declares in `exposes.commands`, an empty
    /// schema for a command without `params`, or None when no plugin declares it.
    pub fn command_schema(&self, name: &str) -> Option<Map<String, Value>> {
        self.plugins.iter().find_map(|plugin| {
            plugin
                .exposes
                .get("commands")?
                .as_array()?
                .iter()
                .find(|command| command["name"] == name)
                // default: a command that declares no params schema declares no parameter.
                .map(|command| command["params"].as_object().cloned().unwrap_or_default())
        })
    }
}
