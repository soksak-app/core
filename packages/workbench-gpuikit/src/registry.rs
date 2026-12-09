//! The registry answers the element requests of the exposure from the element tree of the last frame that the window drew, answers
//! the status requests from the statuses that the workbench registers and sends each watched status when its value changes, and
//! refuses each request that the page refuses with the code and the message of the page ([errors](../../../docs/spec/exposure.md#errors),
//! [methods](../../../docs/spec/exposure.md#methods), [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), K1).

use std::{collections::BTreeMap, rc::Rc};

use gpui_kit::{App, Window};
use serde_json::{Map, Value, json};
use soksak_host::command_params::command_params_refusal;

use crate::{
    binder::{Binder, Element},
    declarations::declarations,
};

/// FAILED is the code of a request whose handler failed.
pub const FAILED: i32 = -32000;

/// UNKNOWN_METHOD is the code of a request of a method that the registry does not answer.
pub const UNKNOWN_METHOD: i32 = -32601;

/// INVALID_PARAMS is the code of a request whose params are invalid, including a value of the wrong type.
pub const INVALID_PARAMS: i32 = -32602;

/// UNKNOWN_NAME is the code of a request for a name that the declaration does not hold.
pub const UNKNOWN_NAME: i32 = 1001;

/// UNREGISTERED is the code of a request for a name that is declared and has no registration, such as an element name without an
/// element in the last frame.
pub const UNREGISTERED: i32 = 1002;

/// ENDED is the code of a request whose owner document ended before it answered ([errors](../../../docs/spec/exposure.md#errors)).
pub const ENDED: i32 = 1003;

/// INERT is the code of an action on an element that an open dialog makes inert, so the action was not delivered.
pub const INERT: i32 = 1010;

/// Refusal is the failure of a request with its code and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: i32,
    pub message: String,
}

/// refuse returns the refusal with code and message.
fn refuse(code: i32, message: String) -> Refusal {
    Refusal { code, message }
}

/// answer answers the element request method with params from the element tree of binder: `element.rect` answers the rectangle
/// of the element, and `element.act` performs the action of the request on it, as pointer or key input performs it, and answers
/// null. The checks run in the order of the page.
pub fn answer(
    binder: &Binder,
    method: &str,
    params: &Value,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, Refusal> {
    answer_of(binder, method, params, false, window, cx)
}

/// answer_of answers as [answer] does, and with spec true for an element that a mounted spec surface registered from its drawn
/// tree, which no declaration names and which a list may draw many times
/// ([elements of a spec surface](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn answer_of(
    binder: &Binder,
    method: &str,
    params: &Value,
    spec: bool,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, Refusal> {
    if method != "element.rect" && method != "element.act" {
        return Err(refuse(UNKNOWN_METHOD, format!("unknown method {method}")));
    }
    let Some((fields, name)) = params
        .as_object()
        .and_then(|fields| Some((fields, fields.get("name")?.as_str()?)))
    else {
        return Err(refuse(INVALID_PARAMS, format!("{method} requires name")));
    };
    if !spec && !declarations().is_element(name) {
        return Err(refuse(UNKNOWN_NAME, format!("unknown element {name}")));
    }
    if fields.contains_key("address") {
        if fields.contains_key("index") {
            return Err(refuse(
                INVALID_PARAMS,
                "a request gives index or address, not both".into(),
            ));
        }
        return Err(refuse(
            INVALID_PARAMS,
            format!("element {name} takes no address"),
        ));
    }
    let element = element(binder, name, fields.get("index"), spec)?;
    if method == "element.rect" {
        // default: an element that was not laid out has an empty rectangle.
        let bounds = element.bounds.unwrap_or_default();
        return Ok(json!({
            "x": f32::from(bounds.origin.x),
            "y": f32::from(bounds.origin.y),
            "width": f32::from(bounds.size.width),
            "height": f32::from(bounds.size.height),
            "zoom": 1,
            "role": element.role,
            "document": {"x": 0, "y": 0},
        }));
    }
    act(name, element, fields, window, cx)?;
    Ok(Value::Null)
}

/// element returns the element of name that a request names by its index, from the tree of the last frame: the only element of a
/// name that the declaration does not mark many, or the element at the index, the first without one.
fn element(
    binder: &Binder,
    name: &str,
    index: Option<&Value>,
    spec: bool,
) -> Result<Element, Refusal> {
    let mut list: Vec<Element> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect();
    if list.is_empty() {
        return Err(refuse(
            UNREGISTERED,
            format!("element {name} has no element"),
        ));
    }
    if !spec && !declarations().is_many(name) && list.len() > 1 {
        return Err(refuse(
            UNREGISTERED,
            format!("element {name} has {} elements", list.len()),
        ));
    }
    let position = match index {
        None => 0,
        Some(index) => {
            let value = index
                .as_f64()
                .filter(|value| *value >= 0. && value.fract() == 0.)
                .ok_or_else(|| {
                    refuse(
                        INVALID_PARAMS,
                        "index must be a non-negative integer".into(),
                    )
                })?;
            if value >= list.len() as f64 {
                return Err(refuse(
                    UNREGISTERED,
                    format!("element {name} has no element at index {value}"),
                ));
            }
            value as usize
        }
    };
    Ok(list.swap_remove(position))
}

/// act performs the action of a request on element: `click` runs its press handler and `input` its value handler with the value of
/// the request. An element behind an open dialog takes no action.
fn act(
    name: &str,
    element: Element,
    fields: &Map<String, Value>,
    window: &mut Window,
    cx: &mut App,
) -> Result<(), Refusal> {
    if element.inert {
        return Err(refuse(
            INERT,
            format!("element {name} is behind the open dialog and takes no action"),
        ));
    }
    let action = match fields.get("action") {
        None => "undefined",
        Some(Value::String(action)) => action.as_str(),
        Some(other) => {
            return Err(refuse(INVALID_PARAMS, format!("unknown action {other}")));
        }
    };
    match action {
        "click" => {
            let press = element
                .press
                .ok_or_else(|| refuse(FAILED, format!("element {name} takes no click")))?;
            press(window, cx);
        }
        "input" => {
            let Some(Value::String(value)) = fields.get("value") else {
                return Err(refuse(
                    INVALID_PARAMS,
                    "input requires a string value".into(),
                ));
            };
            let handler = element
                .value
                .ok_or_else(|| refuse(FAILED, format!("element {name} takes no input")))?;
            handler(value, window, cx);
        }
        "dispatch" => {
            return Err(refuse(
                FAILED,
                "the gpuikit workbench has no DOM events".into(),
            ));
        }
        action => {
            return Err(refuse(INVALID_PARAMS, format!("unknown action {action}")));
        }
    }
    Ok(())
}

/// command_run reads the request `command.run` with params, `{name, params, caller, surface?, cids?}`, and returns the name and the
/// parameters of the command to run, or the refusal of the page, with its checks in the order of the page: a caller that is no caller
/// of a command ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)), a missing name, a name that the
/// declaration of core does not hold and for which plugin returns no params schema, the schema that a loaded plugin declares for
/// its command, a surface that is no text, params that the declared schema of the command refuses
/// ([command parameters](../../../docs/spec/exposure.md#command-parameters)) and a cause list that is no list of identifiers
/// ([correlation identifier](../../../docs/spec/logging.md#correlation-identifier)).
pub fn command_run(
    params: &Value,
    plugin: impl Fn(&str) -> Option<Map<String, Value>>,
) -> Result<(String, Value), Refusal> {
    let fields = params.as_object();
    let name = fields.and_then(|fields| fields.get("name")?.as_str());
    if let (Some(fields), Some(name)) = (fields, name)
        && !fields
            .get("caller")
            .is_some_and(soksak_host::documents::valid_command_caller)
    {
        return Err(refuse(
            INVALID_PARAMS,
            format!("command.run for {name} requires a caller"),
        ));
    }
    let (Some(fields), Some(name)) = (fields, name) else {
        return Err(refuse(INVALID_PARAMS, "command.run requires name".into()));
    };
    let core = declarations().is_command(name);
    let schema = match core {
        true => None,
        false => Some(
            plugin(name).ok_or_else(|| refuse(UNKNOWN_NAME, format!("unknown command {name}")))?,
        ),
    };
    if let Some(surface) = fields.get("surface")
        && !surface.is_string()
    {
        return Err(refuse(
            INVALID_PARAMS,
            format!("surface must be a string: got {surface}"),
        ));
    }
    // default: a call without params passes the params null.
    let input = fields.get("params").cloned().unwrap_or(Value::Null);
    let refusal = match (&schema, &input) {
        (None, _) => declarations().params_refusal(name, &input),
        (Some(schema), Value::Object(members)) => command_params_refusal(name, schema, members),
        (Some(_), _) => Some(format!("command.run for {name} requires params")),
    };
    if let Some(refusal) = refusal {
        return Err(refuse(INVALID_PARAMS, refusal));
    }
    if let Some(cids) = fields.get("cids")
        && !valid_causes(cids)
    {
        return Err(refuse(
            INVALID_PARAMS,
            format!(
                "command.run for {name}: command cids must be an array of non-empty strings without a quote, a backslash or a control character"
            ),
        ));
    }
    Ok((name.to_string(), input))
}

/// valid_causes returns whether cids is a list of correlation identifiers: non-empty texts without a quote, a backslash or a control
/// character ([correlation identifier](../../../docs/spec/logging.md#correlation-identifier)).
fn valid_causes(cids: &Value) -> bool {
    cids.as_array().is_some_and(|cids| {
        cids.iter().all(|cid| {
            cid.as_str().is_some_and(|cid| {
                !cid.is_empty()
                    && !cid
                        .chars()
                        .any(|c| matches!(c, '"' | '\\' | '\u{0}'..='\u{1f}' | '\u{7f}'))
            })
        })
    })
}

/// Changed receives the value of a watched status: its name and its value. The registry calls it while the shell runs, so it does
/// not update the shell.
pub type Changed = Rc<dyn Fn(&str, &Value)>;

/// Read reads the status name that the workbench registers: its value, or the error of its read, and None for a name that the
/// workbench does not register.
pub type Read<'a> = &'a dyn Fn(&str) -> Option<Result<Value, String>>;

/// ReadOn reads the status name of the surface surface that the workbench serves for that surface: its value, or the error of its
/// read, and None for a name that the workbench does not serve on a surface.
pub type ReadOn<'a> = &'a dyn Fn(&str, &str) -> Option<Result<Value, String>>;

/// ON_SURFACE are the core statuses that the workbench serves for a surface that the request names, such as the role of the tab of
/// the surface ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)); a read or a watch of one without a surface is
/// refused before any read.
pub const ON_SURFACE: [&str; 1] = [crate::roles::TAB_ROLE];

/// Watch is one watched status: its receiver and the last read, whose value the receiver received or whose error the window
/// showed.
struct Watch {
    changed: Changed,
    last: Result<Value, String>,
}

/// Statuses holds the watched statuses of a window. A status request reads a status at once; a watched status is read again after
/// each frame that the window drew, the event of every change of what the window shows, and its receiver receives each value that
/// differs from the last one ([methods](../../../docs/spec/exposure.md#methods)).
#[derive(Default)]
pub struct Statuses {
    watches: BTreeMap<String, Watch>,
    /// surface_watches are the watches of the statuses of [ON_SURFACE], by name and surface.
    surface_watches: BTreeMap<(String, String), Watch>,
}

impl Statuses {
    /// answer answers the status request method with params through read: `status.get` answers the value, `status.watch` gives
    /// changed the current value, keeps changed as the receiver of the status and answers null, and `status.unwatch` ends the
    /// watch of the status and answers null. The checks run in the order of the page; a status that the workbench does not
    /// register, a request that names a surface for a status that the workbench does not serve on a surface, a request without a
    /// surface for a status of [ON_SURFACE], and a read that fails are refused, and a refused watch keeps no receiver. A status of
    /// [ON_SURFACE] is read through read_on for the surface that the request names, and watched by its name and that surface.
    pub fn answer(
        &mut self,
        method: &str,
        params: &Value,
        changed: &Changed,
        read: Read,
        read_on: ReadOn,
    ) -> Result<Value, Refusal> {
        if !matches!(method, "status.get" | "status.watch" | "status.unwatch") {
            return Err(refuse(UNKNOWN_METHOD, format!("unknown method {method}")));
        }
        let Some((fields, name)) = params
            .as_object()
            .and_then(|fields| Some((fields, fields.get("name")?.as_str()?)))
        else {
            return Err(refuse(INVALID_PARAMS, format!("{method} requires name")));
        };
        if !declarations().is_status(name) {
            return Err(refuse(UNKNOWN_NAME, format!("unknown status {name}")));
        }
        if ON_SURFACE.contains(&name) {
            return self.answer_on(method, name, fields.get("surface"), changed, read_on);
        }
        match fields.get("surface") {
            None => {}
            Some(Value::String(surface)) => {
                return Err(refuse(
                    UNREGISTERED,
                    format!("surface {surface} has not registered status {name}"),
                ));
            }
            Some(_) => {
                return Err(refuse(INVALID_PARAMS, "surface must be a string".into()));
            }
        }
        if method == "status.unwatch" {
            self.watches.remove(name);
            return Ok(Value::Null);
        }
        let value = read(name)
            .ok_or_else(|| refuse(UNREGISTERED, format!("status {name} is not registered")))?
            .map_err(|error| refuse(FAILED, format!("status {name}: {error}")))?;
        if method == "status.get" {
            return Ok(value);
        }
        changed(name, &value);
        self.watches.insert(
            name.to_string(),
            Watch {
                changed: changed.clone(),
                last: Ok(value),
            },
        );
        Ok(Value::Null)
    }

    /// answer_on answers the status request method of the status name of [ON_SURFACE] for surface, the member surface of its params.
    fn answer_on(
        &mut self,
        method: &str,
        name: &str,
        surface: Option<&Value>,
        changed: &Changed,
        read_on: ReadOn,
    ) -> Result<Value, Refusal> {
        let surface = match surface {
            Some(Value::String(surface)) => surface,
            Some(_) => return Err(refuse(INVALID_PARAMS, "surface must be a string".into())),
            None if method == "status.unwatch" => return Ok(Value::Null),
            None => {
                return Err(refuse(
                    INVALID_PARAMS,
                    format!("{method} for {name} requires a surface"),
                ));
            }
        };
        let key = (name.to_string(), surface.clone());
        if method == "status.unwatch" {
            self.surface_watches.remove(&key);
            return Ok(Value::Null);
        }
        let value = read_on(name, surface)
            .ok_or_else(|| refuse(UNREGISTERED, format!("status {name} is not registered")))?
            .map_err(|error| refuse(FAILED, format!("status {name}: {error}")))?;
        if method == "status.get" {
            return Ok(value);
        }
        changed(name, &value);
        self.surface_watches.insert(
            key,
            Watch {
                changed: changed.clone(),
                last: Ok(value),
            },
        );
        Ok(Value::Null)
    }

    /// publish reads each watched status through read, and each watched status of a surface through read_on, and gives its
    /// receiver each value that differs from the last read. It returns each failed read that differs from the last read with the
    /// name of its status, which the window shows, so a failure that stays shows once.
    pub fn publish(&mut self, read: Read, read_on: ReadOn) -> Vec<(String, String)> {
        let mut failures = Vec::new();
        for (name, watch) in &mut self.watches {
            // default: a watch of a status that is not registered fails with that error.
            let now = read(name).unwrap_or_else(|| Err(format!("status {name} is not registered")));
            watch.take(name, now, &mut failures);
        }
        for ((name, surface), watch) in &mut self.surface_watches {
            // default: a watch of a status that is not registered fails with that error.
            let now = read_on(name, surface)
                // silent: an unregistered status is not substituted; it reports its error.
                .unwrap_or_else(|| Err(format!("status {name} is not registered")));
            watch.take(name, now, &mut failures);
        }
        failures
    }

    /// watched_surfaces returns the surfaces whose status name a client watches.
    pub fn watched_surfaces(&self, name: &str) -> Vec<String> {
        self.surface_watches
            .keys()
            .filter(|(watched, _)| watched == name)
            .map(|(_, surface)| surface.clone())
            .collect()
    }
}

impl Watch {
    /// take takes now, the read of the watched status name: a value that differs from the last read goes to the receiver, and a
    /// failed read that differs from it goes to failures with the name.
    fn take(
        &mut self,
        name: &str,
        now: Result<Value, String>,
        failures: &mut Vec<(String, String)>,
    ) {
        if now == self.last {
            return;
        }
        match &now {
            Ok(value) => (self.changed)(name, value),
            Err(error) => failures.push((name.to_string(), error.clone())),
        }
        self.last = now;
    }
}
