//! The requests of the exposure for the entries that the views of a window registered ([relay](../../../docs/spec/exposure.md#relay)):
//! the window chooses the view that answers a request, forwards the request to it through the host call `exposureForward`, which the
//! host delivers back to the window as an event `exposure-request` with the surface, and answers the request with the reply of the
//! view.

use serde_json::{Value, json};

use crate::{
    layout::{card_data::active_tab, state::read_state},
    placement::declarations_of,
    registry::{FAILED, Refusal, UNREGISTERED},
    shell::Model,
    view_calls::{KINDS, declares},
};

/// kind_of returns the kind of the entry that the request method names, None for a method that names no entry of a view.
pub fn kind_of(method: &str) -> Option<&'static str> {
    match method {
        "status.get" | "status.watch" | "status.unwatch" => Some("status"),
        "command.run" => Some("command"),
        "element.rect" | "element.act" => Some("element"),
        _ => None,
    }
}

/// forward returns the argument of the host call `exposureForward` that forwards the request id with method and params to the view
/// of surface: the request is the origin of the forward, so the forward ends when the request ends.
pub fn forward(surface: &str, id: u64, method: &str, params: &Value) -> Value {
    json!({"surface": surface, "method": method, "params": params, "origin": id})
}

/// forwarded returns the answer of a request from answer, the answer of the host call `exposureForward`: the member result of
/// `{result}`, the refusal of `{error: {code, message}}` with its code and message, and the failure of a call that failed or of an
/// answer of another form.
pub fn forwarded(answer: Result<Value, String>) -> Result<Value, Refusal> {
    let failed = |message: String| Refusal {
        code: FAILED,
        message,
    };
    let answer = answer.map_err(failed)?;
    let members = answer.as_object().filter(|members| members.len() == 1);
    match (
        members.and_then(|members| members.get("result")),
        members.and_then(|members| members.get("error")),
    ) {
        (Some(result), None) => Ok(result.clone()),
        (None, Some(error)) => {
            let code = error["code"]
                .as_i64()
                .and_then(|code| i32::try_from(code).ok());
            match (code, error["message"].as_str()) {
                (Some(code), Some(message)) => Err(Refusal {
                    code,
                    message: message.to_string(),
                }),
                _ => Err(failed(format!(
                    "exposureForward answered the error {error}, not {{code, message}}"
                ))),
            }
        }
        _ => Err(failed(format!(
            "exposureForward answered {answer}, not {{result}} or {{error}}"
        ))),
    }
}

/// refusal returns the argument of the host call `exposureReply` that answers the request id, which the host forwarded to the view
/// of surface, with the failure message.
pub fn refusal(id: u64, surface: &str, message: &str) -> Value {
    let reply =
        json!({"id": id, "surface": surface, "error": {"code": FAILED, "message": message}});
    Value::String(reply.to_string())
}

impl Model {
    /// forward_target returns the surface of the view that answers the request method with params, None for a request that the
    /// window answers itself, and the refusal of a request for an entry of the views that no view can answer
    /// ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)). A request names an entry of the views when a view
    /// registered its name of its kind or the declarations of the start values of a view of a loaded plugin hold it. A request with
    /// the text `surface` goes to that surface and is refused with 1002 when that surface did not register the name; a request
    /// without `surface` goes to the active tab of the focused card, then to the first surface of visible that registered the
    /// name, then to the latest registration, and is refused with 1002 when no view registered it. A `surface` of another type is
    /// left to the window, which refuses it. visible holds the surfaces that the window shows, in the order of the placement.
    pub fn forward_target(
        &self,
        method: &str,
        params: &Value,
        visible: &[String],
    ) -> Result<Option<String>, Refusal> {
        let Some(kind) = kind_of(method) else {
            return Ok(None);
        };
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Ok(None);
        };
        let owners: Vec<&str> = self
            .registrations
            .iter()
            .filter(|entry| entry.kind == kind && entry.name == name)
            .map(|entry| entry.surface.as_str())
            .collect();
        if owners.is_empty() && !self.views_declare(kind, name)? {
            return Ok(None);
        }
        let unregistered = |message: String| Refusal {
            code: UNREGISTERED,
            message,
        };
        let chosen = match params.get("surface") {
            Some(Value::String(surface)) => match owners.contains(&surface.as_str()) {
                true => surface.clone(),
                false => {
                    return Err(unregistered(format!(
                        "surface {surface} has not registered {kind} {name}"
                    )));
                }
            },
            Some(_) => return Ok(None),
            None => self
                .focused_tab()?
                .filter(|focused| owners.contains(&focused.as_str()))
                .or_else(|| {
                    visible
                        .iter()
                        .find(|surface| owners.contains(&surface.as_str()))
                        .cloned()
                })
                .or_else(|| owners.last().map(|surface| surface.to_string()))
                .ok_or_else(|| unregistered(format!("{kind} {name} is not registered")))?,
        };
        if kind == "element" {
            return Err(Refusal {
                code: FAILED,
                message: format!(
                    "{method} of the element {name} of the view {chosen} is not implemented in the gpuikit workbench"
                ),
            });
        }
        Ok(Some(chosen))
    }

    /// views_declare returns whether the declarations of the start values of a view of a loaded plugin hold name of kind.
    fn views_declare(&self, kind: &str, name: &str) -> Result<bool, Refusal> {
        let member = KINDS
            .iter()
            .find(|(known, _)| *known == kind)
            .map_or(kind, |(_, member)| member);
        for plugin in self.plugins.iter().filter(|plugin| plugin.surface) {
            let declarations = declarations_of(plugin).map_err(|message| Refusal {
                code: FAILED,
                message,
            })?;
            if declares(&declarations, member, name) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// focused_tab returns the id of the active tab of the focused card of the active space of the shown project, None while the
    /// window shows no project or the space has no focused card.
    fn focused_tab(&self) -> Result<Option<String>, Refusal> {
        let Some(project) = self.opened() else {
            return Ok(None);
        };
        let Some(space) = project.active_space() else {
            return Ok(None);
        };
        let Some(focused) = space["layout"]["focusedId"].as_str() else {
            return Ok(None);
        };
        let root = read_state(&space["layout"]["state"]).map_err(|error| Refusal {
            code: FAILED,
            message: format!("project {}: {error}", project.id),
        })?;
        Ok(root
            .cards()
            .into_iter()
            .find(|card| card.id == focused)
            .and_then(|card| active_tab(card.data.as_ref()?))
            .and_then(|tab| tab["id"].as_str().map(str::to_string)))
    }
}
