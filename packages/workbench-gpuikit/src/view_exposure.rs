//! The exposure of the views of a window: the status `core.surfaces`, which lists the surfaces of the placement with the entries
//! that each registered, and the requests of the exposure for those entries ([relay](../../../docs/spec/exposure.md#relay)): the
//! window chooses the view that answers a request, forwards the request to it through the host call `exposureForward`, which the
//! host delivers back to the window as an event `exposure-request` with the surface, and answers the request with the reply of the
//! view.

use serde_json::{Value, json};

use crate::{
    layout::{card_data::active_tab, state::read_state},
    modals::MODAL_NAME,
    placement::{Held, SurfaceKind, declarations_of, service_id},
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

/// member_of returns the member of the declarations of a view that holds the entries of kind, the kind itself for a kind that
/// [KINDS] does not name.
fn member_of(kind: &str) -> &str {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or(kind, |(_, member)| member)
}

/// forward returns the argument of the host call `exposureForward` that forwards the request id with method and params to the view
/// of surface: the request is the origin of the forward, so the forward ends when the request ends.
pub fn forward(surface: &str, id: u64, method: &str, params: &Value) -> Value {
    json!({"surface": surface, "method": method, "params": params, "origin": id})
}

/// forward_served returns the argument of the host call `exposureForward` that forwards the request id of a status of the spec
/// surface served to the view of service, the service that registered the status there, which reads the spec surface from `served`
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn forward_served(service: &str, served: &str, id: u64, method: &str, params: &Value) -> Value {
    json!({"surface": service, "served": served, "method": method, "params": params, "origin": id})
}

/// start returns the argument of the host call `exposureForward` that sends a request of the window itself with method and params to
/// the view of surface: no request of the exposure is its origin, so the forward ends with the reply of the view.
pub fn start(surface: &str, method: &str, params: &Value) -> Value {
    json!({"surface": surface, "method": method, "params": params})
}

/// start_served returns the argument of the host call `exposureForward` that sends a request of the window itself for a status of
/// the spec surface served to the view of service, the service that registered the status there, as [start] does for a view
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn start_served(service: &str, served: &str, method: &str, params: &Value) -> Value {
    json!({"surface": service, "served": served, "method": method, "params": params})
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
                // silent: a code outside i32 is no exit code and reports none.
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

/// surfaces_status returns the status `core.surfaces` of the window whose placement held holds and whose views registered the
/// entries of model ([plugin processes](../../../docs/spec/exposure.md#plugin-processes)): each surface of the placement in its
/// order as a surface of a view composition, with its kind, `tab`, `section` with its sidebar, `dialog` or `modal` with its dialog,
/// `service` or `overlay`, its plugin, whether it is visible and dimmed, its declared frame, the bounds
/// of its slot, and its applied frame, the frame of the request, both in window points, the entries that it registered as
/// `<kind> <name>` in sorted order, and the phase `ready`, because the host holds the composition of each surface of the
/// placement, or `error` with the reason for a surface whose view stopped. A surface of another space keeps the frames of its last slot while it stays in the placement as invisible.
pub fn surfaces_status(model: &Model, held: &Held) -> Value {
    let entries: Vec<Value> = held
        .surfaces
        .iter()
        .map(|placed| {
            // default: the placement writes each held surface with its text id; the empty id is not reached.
            let id = placed["id"].as_str().unwrap_or_default();
            let mut exposes: Vec<String> = model
                .registrations
                .iter()
                .filter(|entry| entry.surface == id)
                .map(|entry| format!("{} {}", entry.kind, entry.name))
                .collect();
            exposes.sort();
            // A section surface takes its kind and its sidebar from the section that its start values name, and a dialog surface its
            // kind and its dialog `{name, opener}` from the dialog that they name, `modal` for the dialog `@modal` of a modal, not from
            // the form of its id ([surface ids](../../../docs/spec/exposure.md#surface-ids),
            // [presentations](../../../docs/spec/plugins.md#presentations)).
            let start = held.starts.get(id);
            let section = start
                .map(|start| &start["section"])
                .filter(|section| !section.is_null());
            let dialog = start
                .map(|start| &start["dialog"])
                .filter(|dialog| !dialog.is_null());
            let (kind, sidebar) = match (section, dialog) {
                (Some(section), _) => ("section", section["sidebar"].clone()),
                (None, Some(dialog)) if dialog["name"] == MODAL_NAME => ("modal", Value::Null),
                (None, Some(_)) => ("dialog", Value::Null),
                (None, None) => (model.surface_kind(id).name(), Value::Null),
            };
            // default: a surface whose start values name no dialog reports the dialog null.
            let dialog = dialog.cloned().unwrap_or(Value::Null);
            let status = match model.stopped_view(id) {
                None => json!({"phase": "ready", "error": null}),
                Some(reason) => json!({"phase": "error", "error": reason}),
            };
            json!({
                "surface": id,
                "plugin": placed["plugin"],
                "kind": kind,
                "sidebar": sidebar,
                "dialog": dialog,
                "composition": placed["composition"]["kind"],
                "state": "loaded",
                "visible": placed["visible"],
                "dim": placed["dim"],
                // default: a surface that declared no frame reports the declared frame null.
                "declared": held.frames.get(id).cloned().unwrap_or(Value::Null),
                "applied": {"x": placed["x"], "y": placed["y"], "w": placed["w"], "h": placed["h"]},
                "placeholder": null,
                "exposes": exposes,
                "status": status,
            })
        })
        .collect();
    // A spec surface has no view, so no placement holds it: it is listed from its mount, ready once its spec mounted and failed with
    // the error of its spec otherwise ([plugin UI](../../../docs/spec/plugin-ui.md#messages)).
    let mut entries = entries;
    for (id, (plugin, error)) in &model.spec_surfaces {
        let mut exposes: Vec<String> = model
            .registrations
            .iter()
            .filter(|entry| &entry.surface == id)
            .map(|entry| format!("{} {}", entry.kind, entry.name))
            .collect();
        exposes.sort();
        entries.push(json!({
            "surface": id,
            "plugin": plugin,
            "kind": model.surface_kind(id).name(),
            "sidebar": null,
            "dialog": null,
            "composition": "spec",
            "state": "loaded",
            "visible": null,
            "dim": null,
            "declared": null,
            "applied": null,
            "placeholder": null,
            "exposes": exposes,
            "status": match error {
                None => json!({"phase": "ready", "error": null}),
                Some(error) => json!({"phase": "error", "error": error}),
            },
        }));
    }
    Value::Array(entries)
}

/// applied_origin returns the origin `{x, y}` of the applied frame of surface in the placement held, and refuses a surface that the
/// placement does not hold with its identifier, because a rectangle of its view has no origin in the window then.
pub fn applied_origin(held: &Held, surface: &str) -> Result<(f64, f64), String> {
    held.surfaces
        .iter()
        .find(|placed| placed["id"].as_str() == Some(surface))
        .and_then(|placed| Some((placed["x"].as_f64()?, placed["y"].as_f64()?)))
        .ok_or_else(|| format!("surface {surface} has no applied frame"))
}

/// in_window returns rect, the answer of the view of a surface to `element.rect` in the coordinates of its document, in window
/// points: origin, the applied origin of the view, is added once to `x` and `y`, and the `document` origin is `{x: 0, y: 0}`, as a
/// main page answers the rectangle of a view in the coordinates of its own page ([methods](../../../docs/spec/exposure.md#methods)).
/// A rect without a finite `x` and `y` is refused with what it holds.
pub fn in_window(rect: Value, origin: (f64, f64)) -> Result<Value, String> {
    let (Some(x), Some(y)) = (rect["x"].as_f64(), rect["y"].as_f64()) else {
        return Err(format!(
            "element.rect of a view answered {rect}, not a rectangle with x and y"
        ));
    };
    let mut rect = rect;
    rect["x"] = json!(x + origin.0);
    rect["y"] = json!(y + origin.1);
    rect["document"] = json!({"x": 0, "y": 0});
    Ok(rect)
}

/// refusal returns the argument of the host call `exposureReply` that answers the request id, which the host forwarded to the view
/// of surface, with the failure message.
pub fn refusal(id: u64, surface: &str, message: &str) -> Value {
    reply(
        id,
        surface,
        &Err(Refusal {
            code: FAILED,
            message: message.to_string(),
        }),
    )
}

/// reply returns the argument of the host call `exposureReply` that answers the request id, which the host forwarded to the view
/// of surface, with answer: the text of `{id, surface, result}` or of `{id, surface, error: {code, message}}`.
pub fn reply(id: u64, surface: &str, answer: &Result<Value, Refusal>) -> Value {
    let reply = match answer {
        Ok(result) => json!({"id": id, "surface": surface, "result": result}),
        Err(refusal) => {
            json!({"id": id, "surface": surface, "error": {"code": refusal.code, "message": refusal.message}})
        }
    };
    Value::String(reply.to_string())
}

impl Model {
    /// forward_target returns the surface of the view that answers the request method with params, None for a request that the
    /// window answers itself, and the refusal of a request for an entry of the views that no view can answer
    /// ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)). A request names an entry of the views when a view
    /// registered its name of its kind or the declarations of the start values of a view of a loaded plugin hold it. An element that
    /// a mounted spec surface draws is answered by the window for a request that names that surface or none. A request with
    /// the text `surface` goes to that surface, is refused with `tab <id> is unloaded` when that surface is an unloaded tab and with
    /// 1002 when that surface did not register the name; a request
    /// without `surface` goes to the service of the plugin that declares the name, then to the overlay that the active tab of the
    /// focused card shows, then to that tab, then
    /// to the first surface of visible that registered the name, then to the latest registration of a surface that is no service,
    /// and is refused with 1002 when none of them registered it. A `surface` of another type is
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
        // Core registers the elements of a mounted spec surface from its drawn tree, so the window answers a request for one that
        // names that surface or none, and no view holds it, as the registry of mygo answers them.
        if kind == "element" {
            let drawing = |surface: &str| {
                self.spec_elements
                    .get(surface)
                    .is_some_and(|names| names.iter().any(|each| each == name))
            };
            match params.get("surface") {
                Some(Value::String(surface)) if drawing(surface) => return Ok(None),
                None if self.spec_elements.keys().any(|surface| drawing(surface)) => {
                    return Ok(None);
                }
                _ => {}
            }
        }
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
            // The view of an unloaded tab is released, so a request to it fails with the tab
            // ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
            Some(Value::String(surface)) if self.tab_unloaded(surface) => {
                return Err(Refusal {
                    code: FAILED,
                    message: format!("tab {surface} is unloaded"),
                });
            }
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
                .serving(kind, name)
                .filter(|service| owners.contains(&service.as_str()))
                .or(self
                    .focused_seat()?
                    .into_iter()
                    .find(|focused| owners.contains(&focused.as_str())))
                .or_else(|| {
                    visible
                        .iter()
                        .find(|surface| owners.contains(&surface.as_str()))
                        .cloned()
                })
                .or_else(|| {
                    owners
                        .iter()
                        .rfind(|owner| self.surface_kind(owner) != SurfaceKind::Service)
                        .map(|surface| surface.to_string())
                })
                .ok_or_else(|| unregistered(format!("{kind} {name} is not registered")))?,
        };
        Ok(Some(chosen))
    }

    /// serving returns the id of the service of the loaded plugin whose `exposes` declare name of kind, None when no plugin with a
    /// service declares it: that service answers a request without `surface` for the name first
    /// ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)).
    fn serving(&self, kind: &str, name: &str) -> Option<String> {
        let member = member_of(kind);
        self.plugins
            .iter()
            .filter(|plugin| plugin.service.is_some())
            .find(|plugin| {
                plugin
                    .exposes
                    .get(member)
                    .and_then(Value::as_array)
                    .is_some_and(|entries| entries.iter().any(|entry| entry["name"] == name))
            })
            .map(|plugin| service_id(&self.window, &plugin.id))
    }

    /// views_declare returns whether the declarations of the start values of a view of a loaded plugin hold name of kind.
    fn views_declare(&self, kind: &str, name: &str) -> Result<bool, Refusal> {
        let member = member_of(kind);
        for plugin in self.plugins.iter().filter(|plugin| {
            plugin.surface || plugin.service.is_some() || !plugin.overlays.is_empty()
        }) {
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

    /// focused_seat returns the surfaces of the seat of the active tab of the focused card of the active space of the shown project,
    /// the overlay that the tab shows before the tab, or only the tab, and none while the window shows no project or the space has
    /// no focused card ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub(crate) fn focused_seat(&self) -> Result<Vec<String>, Refusal> {
        let Some(project) = self.opened() else {
            return Ok(Vec::new());
        };
        let Some(space) = project.active_space() else {
            return Ok(Vec::new());
        };
        let Some(focused) = space["layout"]["focusedId"].as_str() else {
            return Ok(Vec::new());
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
            .and_then(|tab| {
                let id = tab["id"].as_str()?.to_string();
                let seat = self.seat_of(&tab);
                Some(match seat == id {
                    true => vec![id],
                    false => vec![seat, id],
                })
            })
            // default: a focused card without an active tab has no seat.
            .unwrap_or_default())
    }
}
