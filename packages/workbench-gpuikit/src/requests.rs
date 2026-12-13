//! The requests that the host sends to a window as the event `exposure-request` `{id, method, params}`, which a main page answers on
//! the other hosts ([relay](../../../docs/spec/exposure.md#relay)). The shell answers each request through the registry and returns
//! the answer as the argument of the host call `exposureReply`; the value of a watched status goes to the host as the argument of the
//! host call `exposureChanged`. Both arguments have the form that a main page sends, so the host takes them through the same handlers.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{program_state::page_text, registry::Refusal};

/// ORDER is the order of the host calls that answer the host: a watch sends its current value before its reply, and the values of a
/// status arrive in the order of their changes.
pub const ORDER: &str = "exposure";

/// Request is the value of the event `exposure-request`. surface names the view of the window that the window forwarded the request
/// to through `exposureForward`, and is None for a request to the window ([relay](../../../docs/spec/exposure.md#relay)). served names
/// the spec surface of a status that the service surface answers, and is None for every other request
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    pub method: String,
    pub params: Value,
    #[serde(default)]
    pub surface: Option<String>,
    #[serde(default)]
    pub served: Option<String>,
}

/// read reads value, the value of the event `exposure-request`, and refuses a value of another form with what it found.
pub fn read(value: &Value) -> Result<Request, String> {
    Request::deserialize(value).map_err(|error| format!("{value}: {error}"))
}

/// reply returns the argument of the host call `exposureReply` for answer, the answer of the request id: the text of `{id, result}`
/// or of `{id, error: {code, message}}`.
pub fn reply(id: u64, answer: &Result<Value, Refusal>) -> Value {
    let reply = match answer {
        Ok(result) => json!({"id": id, "result": result}),
        Err(refusal) => {
            json!({"id": id, "error": {"code": refusal.code, "message": refusal.message}})
        }
    };
    Value::String(page_text(&reply))
}

/// change returns the argument of the host call `exposureChanged` for value, the value of the watched status name: `{name, value}`
/// with the text of the value, and `{name, surface, value}` for a watch that names the surface surface
/// ([relay](../../../docs/spec/exposure.md#relay)).
pub fn change(name: &str, surface: Option<&str>, value: &Value) -> Value {
    match surface {
        Some(surface) => json!({"name": name, "surface": surface, "value": page_text(value)}),
        None => json!({"name": name, "value": page_text(value)}),
    }
}
