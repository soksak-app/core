//! The sidecar, session screen and file watch calls of the views of a window
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): `runtime.sidecar.send` sends a body to a sidecar that the
//! plugin of the view declares through `viewSidecarSend`, `runtime.sidecar.on` routes the messages of a session to the view through
//! `viewSidecarRoute`, `runtime.sidecar.onFailure` passes each `sidecar-failure` of the session to the view, `runtime.session.watch`
//! and `runtime.session.unwatch` register the screen notifications of an owned session of the view at its sidecar
//! ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)), and `runtime.files.watch` and `runtime.files.unwatch` pass the
//! file watches of the view document to the host ([file watches](../../../docs/spec/native-surfaces.md#file-watches)).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::{
    owned_sessions::{SessionSend, Taken},
    shell::Model,
    view_calls::Call,
};

/// SIDECAR_ORDER is the order of the sends to the sidecars, which the owned sessions and the views share, so a sidecar receives the
/// bodies of the window in the order of their sends.
pub const SIDECAR_ORDER: &str = "sessions";

/// FILES_ORDER is the order of the file watch calls of the views.
pub const FILES_ORDER: &str = "file-watches";

/// View is a view document: its surface and the generation of its view source.
pub type View = (String, u64);

/// ViewSidecars holds what the views of a window follow of the sidecars: the routes `(surface, generation, sidecar, id)` that the
/// window registered with `viewSidecarRoute`, the views that follow the failures of a session id, the views that watch the screen of
/// each owned session, and for each delivery of `session.screen` that the window sends whether a change arrived during it.
#[derive(Debug, Default)]
pub struct ViewSidecars {
    routes: BTreeSet<(String, u64, String, String)>,
    failures: BTreeMap<String, BTreeSet<View>>,
    screens: BTreeMap<String, BTreeSet<View>>,
    delivering: BTreeMap<(String, u64, String), bool>,
}

/// Screen is what a screen watch call sends: nothing, or the watch request of the session to its sidecar with the value of enabled.
#[derive(Debug)]
pub struct Screen {
    pub session: String,
    pub enabled: bool,
    pub send: SessionSend,
}

/// fields returns the params of a call that takes named fields, and refuses any other value.
fn fields<'a>(call: &'a Call) -> Result<&'a Map<String, Value>, String> {
    call.params
        .as_object()
        .ok_or_else(|| format!("view call {} requires an object", call.command))
}

/// text returns the member name of members when it is a non-empty text, and refuses it with `view call <command> requires a
/// non-empty <name>` otherwise.
fn text<'a>(command: &str, members: &'a Map<String, Value>, name: &str) -> Result<&'a str, String> {
    members
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty {name}"))
}

/// positive returns value when it is a positive integer below the safe integer limit of JavaScript, the form of a watch.
fn positive(value: Option<&Value>) -> Option<u64> {
    value
        .and_then(Value::as_u64)
        .filter(|watch| (1..=(1 << 53) - 1).contains(watch))
}

impl Model {
    /// view_sidecars returns the sidecars that plugin declares: the packages of its `dependencies` that name no loaded plugin
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn view_sidecars(&self, plugin: &str) -> Vec<String> {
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
            // default: a plugin that the window did not load declares no sidecar.
            .unwrap_or_default()
    }
}

/// send_request returns the argument of `viewSidecarSend` for the call `runtime.sidecar.send {sidecar, id, body, cids?, grant?}` of
/// model: the view sends only to a sidecar that its plugin declares and only for its own surface, and a grant is the non-empty setting
/// key of a folder grant ([folder grant](../../../docs/spec/sidecars.md#folder-grant)). Absent cids are an empty list.
pub fn send_request(model: &Model, call: &Call) -> Result<Value, String> {
    let members = fields(call)?;
    let sidecar = text(&call.command, members, "sidecar")?;
    let grant = match members.get("grant") {
        None => None,
        Some(Value::String(grant)) if !grant.is_empty() => Some(grant),
        Some(_) => {
            return Err(format!(
                "view call {} grant must be a non-empty setting key",
                call.command
            ));
        }
    };
    let surface = &call.surface;
    if !model
        .view_sidecars(&call.plugin)
        .iter()
        .any(|declared| declared == sidecar)
    {
        return Err(format!(
            "surface {surface} cannot send to sidecar {sidecar}"
        ));
    }
    // default: an id that is no text names no surface of the view.
    let id = members
        .get("id")
        .and_then(Value::as_str)
        // silent: an id that is no text names no surface, and the call is refused below.
        .unwrap_or_default();
    if id != surface {
        return Err(format!(
            "surface {surface} cannot send to sidecar surface {id}"
        ));
    }
    let mut request = json!({
        "source": surface, "generation": call.generation, "sidecar": sidecar, "surface": surface,
        // default: a send without body sends null, and one without cids continues no input.
        "body": members.get("body").cloned().unwrap_or(Value::Null),
        // default: a send without body sends null, and one without cids continues no input.
        "cids": members.get("cids").cloned().unwrap_or_else(|| json!([])),
    });
    if let Some(grant) = grant {
        request["grant"] = json!(grant);
    }
    Ok(request)
}

/// files_request returns the host call and its argument for the call `runtime.files.watch {paths, recursive?}` or
/// `runtime.files.unwatch {watch}` of the view: `filesWatch {surface, generation, paths, recursive}`, whose absent recursive is
/// false, or `filesUnwatch {surface, generation, watch}`.
pub fn files_request(call: &Call) -> Result<(&'static str, Value), String> {
    let members = fields(call)?;
    let command = &call.command;
    let mut request = json!({"surface": call.surface, "generation": call.generation});
    if command == "runtime.files.unwatch" {
        let watch = positive(members.get("watch"))
            .ok_or_else(|| format!("view call {command} requires watch as a positive integer"))?;
        request["watch"] = json!(watch);
        return Ok(("filesUnwatch", request));
    }
    let paths = members
        .get("paths")
        .and_then(Value::as_array)
        .filter(|paths| !paths.is_empty() && paths.iter().all(Value::is_string))
        .ok_or_else(|| {
            format!("view call {command} requires paths as a non-empty array of texts")
        })?;
    let recursive = match members.get("recursive") {
        None => false,
        Some(Value::Bool(recursive)) => *recursive,
        Some(_) => {
            return Err(format!(
                "view call {command} requires recursive as a boolean"
            ));
        }
    };
    request["paths"] = json!(paths);
    request["recursive"] = json!(recursive);
    Ok(("filesWatch", request))
}

/// watched returns the answer of the call `runtime.files.watch` for reply, the reply of `filesWatch`: `{watch}` with a positive integer
/// watch, and refuses another reply.
pub fn watched(reply: &Value) -> Result<Value, String> {
    positive(reply.get("watch"))
        .map(|watch| json!({"watch": watch}))
        .ok_or_else(|| {
            format!("view call runtime.files.watch: the reply of the host is invalid: {reply}")
        })
}

impl ViewSidecars {
    /// route returns the argument of `viewSidecarRoute` that routes the messages of the session id of the call `runtime.sidecar.on
    /// {id, sidecar}` of model to its view, or None when the view already receives them. A sidecar that the plugin of the view does not
    /// declare is refused.
    pub fn route(&mut self, model: &Model, call: &Call) -> Result<Option<Value>, String> {
        let members = fields(call)?;
        let id = text(&call.command, members, "id")?;
        // default: a sidecar that is no text is refused below as a sidecar that the plugin does not declare.
        let sidecar = members
            .get("sidecar")
            .and_then(Value::as_str)
            // silent: a sidecar that is no text is refused below as undeclared.
            .unwrap_or_default();
        if !model
            .view_sidecars(&call.plugin)
            .iter()
            .any(|declared| declared == sidecar)
        {
            return Err(format!(
                "view call {}: {} declares no sidecar {sidecar}",
                call.command, call.plugin
            ));
        }
        let route = (
            call.surface.clone(),
            call.generation,
            sidecar.to_string(),
            id.to_string(),
        );
        if !self.routes.insert(route) {
            return Ok(None);
        }
        Ok(Some(json!({
            "surface": call.surface, "generation": call.generation, "sidecar": sidecar, "id": id, "on": true,
        })))
    }

    /// unroute forgets the route of the call `runtime.sidecar.on` of call, whose host call failed, so a later subscription sends it
    /// again.
    pub fn unroute(&mut self, call: &Call) {
        // default: an id that is no text names no route, so nothing is forgotten.
        let id = call.params["id"].as_str().unwrap_or_default();
        // default: a sidecar that is no text names no route, so nothing is forgotten.
        let sidecar = call.params["sidecar"].as_str().unwrap_or_default();
        self.routes
            .retain(|(surface, generation, routed, routed_id)| {
                (surface, *generation, routed.as_str(), routed_id.as_str())
                    != (&call.surface, call.generation, sidecar, id)
            });
    }

    /// follow_failures makes the view of the call `runtime.sidecar.onFailure {id}` follow the failures of the session id.
    pub fn follow_failures(&mut self, call: &Call) -> Result<(), String> {
        let id = text(&call.command, fields(call)?, "id")?;
        self.failures
            .entry(id.to_string())
            .or_default()
            .insert((call.surface.clone(), call.generation));
        Ok(())
    }

    /// failed returns the views that follow the failures of the session id, the surface of a `sidecar-failure`.
    pub fn failed(&self, id: &str) -> Vec<View> {
        self.failures
            .get(id)
            .map(|views| views.iter().cloned().collect())
            // default: a session with no failures has no views.
            .unwrap_or_default()
    }

    /// watch starts the screen watch of the view of the call `runtime.session.watch {session}` on an open session of model that its
    /// surface owns, and returns the watch request that enables the notifications at the sidecar, or None when the view already
    /// watches the session. The refusals are those of `core.session.read` ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
    pub fn watch(&mut self, model: &Model, call: &Call) -> Result<Option<Screen>, String> {
        let session = text(&call.command, fields(call)?, "session")?;
        let open = model
            .sessions
            .open
            .iter()
            .find(|open| open.session == session)
            .ok_or_else(|| format!("session {session} is not open"))?;
        if open.owner != call.surface {
            return Err(format!("session {session} is owned by {}", open.owner));
        }
        let view = (call.surface.clone(), call.generation);
        if !self
            .screens
            .entry(session.to_string())
            .or_default()
            .insert(view)
        {
            return Ok(None);
        }
        screen(model, session, true).map(Some)
    }

    /// unwatched forgets the screen watch of the view of call on session, whose watch request failed.
    pub fn unwatched(&mut self, call: &Call, session: &str) {
        if let Some(views) = self.screens.get_mut(session) {
            views.remove(&(call.surface.clone(), call.generation));
        }
    }

    /// unwatch ends the screen watch of the view of the call `runtime.session.unwatch {session}` and returns the watch request that
    /// disables the notifications at the sidecar when no view watches the open session any more; an unwatch of a session that the view
    /// does not watch changes nothing.
    pub fn unwatch(&mut self, model: &Model, call: &Call) -> Result<Option<Screen>, String> {
        let session = text(&call.command, fields(call)?, "session")?;
        let view = (call.surface.clone(), call.generation);
        let removed = self
            .screens
            .get_mut(session)
            .is_some_and(|views| views.remove(&view));
        if !removed {
            return Ok(None);
        }
        self.released(model, session)
            .map(|released| released.into_iter().next())
    }

    /// released returns the watch request that disables the notifications of session at its sidecar when no view watches it and the
    /// window holds it open, and forgets the session then.
    fn released(&mut self, model: &Model, session: &str) -> Result<Vec<Screen>, String> {
        if self
            .screens
            .get(session)
            .is_some_and(|views| !views.is_empty())
        {
            return Ok(Vec::new());
        }
        self.screens.remove(session);
        match model
            .sessions
            .open
            .iter()
            .any(|open| open.session == session)
        {
            true => screen(model, session, false).map(|screen| vec![screen]),
            false => Ok(Vec::new()),
        }
    }

    /// rewatch returns, for body, the connection notice `{event: "connection", connected: true}` of the sidecar to the surface owner,
    /// the watch request with enabled true of each session that owner owns and a view watches, in the order of the open sessions,
    /// because the new connection holds no registration
    /// ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)). Another body returns None, and a
    /// notice of a failed connection, `connected` false, returns no request.
    pub fn rewatch(
        &self,
        model: &Model,
        owner: &str,
        body: &Value,
    ) -> Option<Result<Vec<Screen>, String>> {
        if body["event"] != "connection" {
            return None;
        }
        if body["connected"] != true {
            return Some(Ok(Vec::new()));
        }
        Some(
            model
                .sessions
                .open
                .iter()
                .filter(|open| open.owner == owner)
                .filter(|open| {
                    self.screens
                        .get(&open.session)
                        .is_some_and(|views| !views.is_empty())
                })
                .map(|open| screen(model, &open.session, true))
                .collect(),
        )
    }

    /// screened returns the views that watch the screen of session.
    pub fn screened(&self, session: &str) -> Vec<View> {
        self.screens
            .get(session)
            .map(|views| views.iter().cloned().collect())
            // default: a session with no screen watchers has no views.
            .unwrap_or_default()
    }

    /// deliver returns whether the window sends `session.screen` of session to view now: false while a delivery of it runs, after which
    /// the change is delivered once more ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)).
    pub fn deliver(&mut self, view: &View, session: &str) -> bool {
        let key = (view.0.clone(), view.1, session.to_string());
        match self.delivering.get_mut(&key) {
            Some(dirty) => {
                *dirty = true;
                false
            }
            None => {
                self.delivering.insert(key, false);
                true
            }
        }
    }

    /// delivered ends the delivery of session to view and returns whether a change arrived during it, which the window delivers again
    /// while the view watches the session.
    pub fn delivered(&mut self, view: &View, session: &str) -> bool {
        let dirty = self
            .delivering
            .remove(&(view.0.clone(), view.1, session.to_string()))
            // default: a view that is not delivering is not dirty.
            .unwrap_or(false);
        dirty
            && self
                .screens
                .get(session)
                .is_some_and(|views| views.contains(view))
    }

    /// forget ends what the views that gone names follow, as the end of a view document or the close of its surface ends every
    /// subscription of the view, and returns the watch requests that disable the notifications of the sessions that no view watches
    /// any more. The host removes the route of a view generation that is no longer current itself
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    pub fn forget(
        &mut self,
        model: &Model,
        gone: impl Fn(&str, u64) -> bool,
    ) -> Result<Vec<Screen>, String> {
        self.routes
            .retain(|(surface, generation, _, _)| !gone(surface.as_str(), *generation));
        for views in self.failures.values_mut() {
            views.retain(|(surface, generation)| !gone(surface.as_str(), *generation));
        }
        self.failures.retain(|_, views| !views.is_empty());
        self.delivering
            .retain(|(surface, generation, _), _| !gone(surface.as_str(), *generation));
        let mut ended = Vec::new();
        for (session, views) in &mut self.screens {
            let before = views.len();
            views.retain(|(surface, generation)| !gone(surface.as_str(), *generation));
            if views.len() != before && views.is_empty() {
                ended.push(session.clone());
            }
        }
        let mut released = Vec::new();
        for session in ended {
            released.extend(self.released(model, &session)?);
        }
        Ok(released)
    }
}

/// screen returns the watch request `{operation: "watch", session, enabled}` of session, an open session of model, to its sidecar for
/// its owner ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)). The window starts to receive
/// the messages of the owner first when it does not receive them yet, because `session.screen` is a surface event of the owner.
fn screen(model: &Model, session: &str, enabled: bool) -> Result<Screen, String> {
    let open = model
        .sessions
        .open
        .iter()
        .find(|open| open.session == session)
        .ok_or_else(|| format!("session {session} is not open"))?;
    let body = json!({"operation": "watch", "session": session, "enabled": enabled});
    Ok(Screen {
        session: session.to_string(),
        enabled,
        send: SessionSend {
            sidecar: open.sidecar.clone(),
            owner: open.owner.clone(),
            bodies: vec![(body, model.session_cid()?)],
            listen: !model
                .sessions
                .listened
                .contains(&(open.sidecar.clone(), open.owner.clone())),
            taken: Taken::Written,
        },
    })
}

/// watching checks reply, the reply of the sidecar to the watch request of session with enabled: `{session, watching}` with the same
/// session and watching enabled.
pub fn watching(reply: &Value, session: &str, enabled: bool) -> Result<(), String> {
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

/// screen_event reads body, a surface event `session.screen` of owner, and returns its session when the window holds it open and owner
/// owns it, and the error of the event otherwise, with its place; None for a body of another event.
pub fn screen_event(
    model: &Model,
    owner: &str,
    body: &Value,
) -> Option<Result<String, (String, String)>> {
    if body["event"] != "session.screen" {
        return None;
    }
    // The place of an error is the event under the name of core, with its session when the body names one.
    let place_of = |session: &str| {
        format!("core.session.screen {session}")
            .trim_end()
            .to_string()
    };
    let Some(session) = body["session"]
        .as_str()
        .filter(|session| !session.is_empty())
    else {
        return Some(Err((
            place_of(""),
            "invalid session.screen body: session".to_string(),
        )));
    };
    let place = place_of(session);
    Some(
        match model
            .sessions
            .open
            .iter()
            .find(|open| open.session == session)
        {
            None => Err((place, format!("session {session} is not open"))),
            Some(open) if open.owner != owner => Err((
                place,
                format!("surface {owner} does not own session {session}"),
            )),
            Some(_) => Ok(session.to_string()),
        },
    )
}
