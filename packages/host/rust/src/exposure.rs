//! Window selection of endpoint requests, host entries and relay of page requests.
//!
//! The host handles `windows.list`, `input.pointer`, `input.key` and the names whose owner is `host` itself. The other
//! requests are sent to the main page of the window with the `exposure-request` event, and the response is received
//! with the `exposure_reply` command. When the main page requests a name of a surface page, the request is forwarded to
//! the surface page with the `exposure_forward` command. The calling document is distinguished by the webview of the
//! command. The format is defined in docs/spec/exposure.md.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};

use crate::framework::{AppHandle, Frontend, LogicalSize, Manager, Webview, Window};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use crate::application_log::log_error;
use crate::buffer_bounds::record_buffer_drop;
use crate::endpoint::{
    BUTTON_HELD, Endpoint, Failure, HANDLER_FAILED, INTERRUPTED, INVALID_PARAMS, MISSING_DOCUMENT,
    NO_INPUT, NOT_ACTIVE, POINTER_HELD, PRESS_OPEN, Service, TIMED_OUT, UNKNOWN_NAME,
    missing_window,
};
use crate::event_log::Level;
use crate::event_record::emit_host;
use crate::platform;
use crate::surfaces::label_for;
use crate::windows::{
    self, NativeFailure, WindowData, window_data, with_native_owner, with_native_owner_facts,
};

pub use crate::platform::{
    ButtonHeld, Delivery, FrontmostApplication, Key, Pointer, PointerHeld, TextInput, TextPhase,
};

/// The entries that the host declares. The format is the same as exposes of plugin.json, and each kind is in name
/// order.
fn host_declarations() -> Value {
    let rect = json!({"type": "object", "properties": {
        "x": {"type": "number"}, "y": {"type": "number"},
        "width": {"type": "number"}, "height": {"type": "number"}}});
    let empty = json!({"type": "object", "properties": {}});
    let nothing = json!({"type": "null"});
    json!({
        "status": [{
            "name": "host.buttons",
            "description": "The mouse buttons that AppKit reports as pressed: {mask}, the NSEvent.pressedMouseButtons mask (bit 0 left, bit 1 right). It changes with a press or release of a person's button in any application; input.pointer refuses a press or release with 1007 while it is not 0.",
            "schema": {"type": "object", "properties": {"mask": {"type": "integer"}}},
        }, {
            "name": "host.dialog",
            "description": "The dialogs that the window asks for while a client watches this status: {pending: [{id, kind, suggestedName, directory, multiple, directories, url}]}. kind is save, folder, open or download. While a client watches it, the save panel and the folder panel of the host, the open panel of a file input of a page and the place of a download of a page show no panel: each waits here until input.dialog.answer answers it, the call that asked ends or the last watch ends, which answers it as cancelled.",
            "schema": {"type": "object", "properties": {"pending": {"type": "array", "items": {
                "type": "object", "properties": {
                    "id": {"type": "string"}, "kind": {"type": "string", "enum": ["save", "folder", "open", "download"]},
                    "suggestedName": {"type": ["string", "null"]}, "directory": {"type": ["string", "null"]},
                    "multiple": {"type": "boolean"}, "directories": {"type": "boolean"},
                    "url": {"type": ["string", "null"]}}}}}},
        }, {
            "name": "host.dock",
            "description": "The titles of the application's Dock menu items in order.",
            "schema": {"type": "array", "items": {"type": "string"}},
        }, {
            "name": "host.log",
            "description": "The latest notice of a change of the event log: {path, size, notices, coalesced}. path is the event file under the configuration folder (logs/<name>) and size its size in bytes; notices counts the notices published since the start, at most one per 250 ms, and coalesced counts the announcements that were folded into a later notice. A line announces a change except the record of a call that only reads the log. The page follows the same notice with the host event debug-log-changed; a client queries log.query with since after a notice.",
            "schema": {"type": "object", "properties": {
                "path": {"type": "string"}, "size": {"type": "integer"},
                "notices": {"type": "integer"}, "coalesced": {"type": "integer"}}},
        }, {
            "name": "host.menu",
            "description": "The active menu language and the application menu: each submenu's title and its items' titles and key equivalents, without separators.",
            "schema": {"type": "object", "properties": {
                "language": {"type": "string"},
                "menus": {"type": "array", "items": {"type": "object", "properties": {
                    "title": {"type": "string"},
                    "items": {"type": "array", "items": {"type": "object", "properties": {
                        "title": {"type": "string"},
                        "key": {"type": "string"},
                    }}},
                }}},
            }},
        }, {
            "name": "host.screens",
            "description": "The displays in screen coordinates with their backing scale and the area not covered by the menu bar and Dock.",
            "schema": {"type": "array", "items": {"type": "object", "properties": {
                "visible": rect,
                "x": {"type": "number"}, "y": {"type": "number"},
                "width": {"type": "number"}, "height": {"type": "number"},
                "scale": {"type": "number"}}}},
        }, {
            "name": "host.sidecars",
            "description": "The surfaces whose closed the host has sent and the sidecar has not answered, sorted by sidecar and surface, and the persistent sidecars whose service runs another version than the installed one, sorted by sidecar, with the running version (null when the service sent none), the installed version (null when the sidecar is no longer declared) and the number of open surfaces of the service: {closing: [{sidecar, surface}], outdated: [{sidecar, running, installed, sessions, surfaces}]}, where surfaces lists the surfaces that sessions counts, sorted.",
            "schema": {"type": "object", "properties": {
                "closing": {"type": "array", "items": {"type": "object", "properties": {
                    "sidecar": {"type": "string"}, "surface": {"type": "string"}}}},
                "outdated": {"type": "array", "items": {"type": "object", "properties": {
                    "sidecar": {"type": "string"}, "running": {"type": ["string", "null"]},
                    "installed": {"type": ["string", "null"]}, "sessions": {"type": "integer"}}}}}},
        }, {
            "name": "host.window",
            "description": "Window frame and system pointer location in screen coordinates, or why the system gives none, content size, backing scale, the maximum refresh rate of its screen (null when the window is on no screen), maximized, key and application active state, whether other windows cover the whole window, child window count, the sheet attached to the window with its kind and frame (null without one), the WebContent process of the app page (0 before it starts), the WebContent processes that held a page of the application and hold none while they live, with whether WebKit ends each (null on a platform that does not report them), whether the application is quitting, window buttons, webview frames, native surfaces, document regions, image regions with the number of frames that the host marked presented for each, the open native modal, and the frames and command buffers of the workbench and whether it settled after its last frame, null on a host whose workbench WebKit draws.",
            "schema": {"type": "object", "properties": {
                "frame": rect,
                "pointer": {"type": "object", "properties": {"x": {"type": "number"}, "y": {"type": "number"}, "unknown": {"type": "string"}}},
                "content": rect,
                "scale": {"type": "number"},
                "refreshRate": {"type": ["integer", "null"]},
                "pageProcess": {"type": ["integer", "null"]},
                "quitting": {"type": "boolean"},
                "maximized": {"type": "boolean"},
                "key": {"type": "boolean"},
                "virtualKey": {"type": "boolean"},
                "cursor": {"type": ["string", "null"]},
                "active": {"type": "boolean"},
                "activationObservation": {"type":"object", "required":["registered","count"], "properties":{
                    "registered":{"type":"boolean"}, "count":{"type":"string","pattern":"^(0|[1-9][0-9]*)$"}
                }},
                "occluded": {"type": "boolean"},
                "display": {"type": ["integer", "null"]},
                "order": {"type": ["object", "null"], "required": ["index", "count", "otherInFront"], "properties": {
                    "index": {"type": "integer"}, "count": {"type": "integer"}, "otherInFront": {"type": "boolean"}}},
                "children": {"type": "integer"},
                "sheet": {"type": ["object", "null"], "required": ["kind", "frame"], "properties": {
                    "kind": {"type": "string", "enum": WINDOW_SHEET_KINDS}, "frame": rect}},
                "pagelessProcesses": {"type": ["array", "null"], "items": {"type": "object",
                    "required": ["pid", "ending"],
                    "properties": {"pid": {"type": "integer"}, "ending": {"type": "boolean"}}}},
                "controls": {"type": "array", "items": rect},
                "webviews": {"type": "array", "items": {"type": "object", "properties": {
                    "frame": rect, "main": {"type": "boolean"}, "document": {"type": "boolean"},
                    "visible": {"type": "boolean"}, "focused": {"type": "boolean"}, "order": {"type": "integer"}}}},
                "surfaces": {"type": "array", "items": {"type": "object", "properties": {
                    "id": {"type": "string"}, "frame": rect,
                    "visible": {"type": "boolean"}, "order": {"type": "integer"}}}},
                "documents": {"type": "array", "items": {"type": "object", "properties": {
                    "surface": {"type": "string"}, "document": {"type": "string"}, "frame": rect,
                    "visible": {"type": "boolean"}, "focused": {"type": "boolean"}, "order": {"type": "integer"},
                    "process": {"type": "integer"}, "blurred": {"type": "boolean"}}}},
                "regions": {"type": "array", "items": {"type": "object", "properties": {
                    "blurred": {"type": "boolean"},
                    "surface": {"type": "string"}, "name": {"type": "string"}, "frame": rect,
                    "visible": {"type": "boolean"}, "drawing": {"type": "boolean"}, "focused": {"type": "boolean"},
                    "presented": {"type": ["object", "null"], "properties": {
                        "sequence": {"type": "integer"}, "generation": {"type": "integer"}, "raster": {"type": "integer"},
                        "width": {"type": "integer"}, "height": {"type": "integer"}, "scale": {"type": "number"}}},
                    "presentedFrames": {"type": "integer"},
                    "error": {"type": ["string", "null"]}}}},
                "frames": {"type": ["integer", "null"]},
                "commandBuffers": {"type": ["integer", "null"]},
                "settled": {"type": ["boolean", "null"]},
                "modal": {"type": "object", "properties": {
                    "id": {"type": "string"}, "mode": {"type": "string"},
                    "shown": {"type": "boolean"}, "frame": rect, "order": {"type": "integer"},
                    "background": {"type": "object", "properties": {
                        "draws": {"type": "boolean"}, "alpha": {"type": "number"}}}}},
                "topLayer": {"type": ["object", "null"], "properties": {
                    "items": {"type": "array", "items": {"type": "object", "properties": {
                        "id": {"type": "string"},
                        "rect": {"type": "object", "properties": {
                            "x": {"type": "number"}, "y": {"type": "number"},
                            "w": {"type": "number"}, "h": {"type": "number"}}},
                        "radius": {"type": "number"}}}},
                    "blended": {"type": "boolean"}}},
            }},
        }, {
            "name": "host.windows",
            "description": "The windows of the application in the windows.list format.",
            "schema": {"type": "array", "items": {"type": "object", "properties": {
                "window": {"type": "string"}, "title": {"type": "string"},
                "project": {"type": "string"}, "key": {"type": "boolean"}, "ready": {"type": "boolean"}}}},
        }],
        "commands": [
            {"name": "host.dock.select", "description": "Performs the Dock menu item with the title.",
             "params": {"type": "object", "properties": {"title": {"type": "string"}}, "required": ["title"]}, "result": nothing},
            {"name": "host.hit", "description": "Returns the owner and native hit-view class and frame of a point in window coordinates.",
             "params": {"type": "object", "properties": {"x": {"type": "number"}, "y": {"type": "number"}}, "required": ["x", "y"]},
             "result": {"type": "object", "properties": {
                 "kind": {"type": "string", "enum": ["workbench", "document", "native"]},
                 "topLayer": {"type": "boolean"},
                 "surface": {"type": "string"}, "document": {"type": "string"},
                 "identifier": {"type": "string"},
                 "view": {"type": ["object", "null"], "properties": {
                     "class": {"type": "string"}, "frame": rect}}}}},
            {"name": "host.menu.select", "description": "Performs the application menu item with the title in the submenu with the menu title.",
             "params": {"type": "object", "properties": {"menu": {"type": "string"}, "title": {"type": "string"}}, "required": ["menu", "title"]}, "result": nothing},
            {"name": "host.quit", "description": "Requests normal application termination, including pending saves.",
             "params": empty, "result": nothing},
            {"name": "host.window.close", "description": "Closes the window through its normal close action.",
             "params": empty, "result": nothing},
            {"name": "host.window.fullscreen", "description": "Enters full screen, or leaves it with on false.",
             "params": {"type": "object", "properties": {"on": {"type": "boolean"}}}, "result": nothing},
            {"name": "host.window.lower", "description": "Orders the window behind every window of its level, also of other applications, without changing the active application.",
             "params": empty, "result": nothing},
            {"name": "host.window.maximize", "description": "Maximizes the window, or restores it with on false.",
             "params": {"type": "object", "properties": {"on": {"type": "boolean"}}}, "result": nothing},
            {"name": "host.window.move", "description": "Moves the window frame origin to a point in screen coordinates.",
             "params": {"type": "object", "properties": {"x": {"type": "number"}, "y": {"type": "number"}}, "required": ["x", "y"]},
             "result": nothing},
            {"name": "host.window.presented", "description": "Resolves after the main page and the shown modal have presented their current geometry and every visible image region has presented its exact current raster, with the display time of that frame.",
             "params": empty, "result": {"type": "object", "properties": {"displayed": {"type": "number"}}}},
            {"name": "host.window.raise", "description": "Orders the window in front of every window of its level, also of other applications, without activating the application.",
             "params": empty, "result": nothing},
            {"name": "host.window.reload", "description": "Starts the workbench of the window again.",
             "params": empty, "result": nothing},
            {"name": "host.window.resize", "description": "Resizes the content area.",
             "params": {"type": "object", "properties": {"width": {"type": "number"}, "height": {"type": "number"}}, "required": ["width", "height"]},
             "result": nothing},
        ],
        "element": [],
    })
}

/// The text of the 1001 error for a host name that the host does not declare for this request method. A command or a status
/// names its kind, as the Go host does; the other names keep the name alone.
fn undeclared_text(method: &str, name: &str) -> String {
    match method {
        "status.get" | "status.watch" | "status.unwatch" => {
            format!("status {name} is not declared")
        }
        "command.run" => format!("command {name} is not declared"),
        _ => format!("{name} is not declared"),
    }
}

/// Checks that the name whose owner is host is declared for this request method. An undeclared name is 1001.
pub fn check_host_name(method: &str, name: &str) -> Result<(), Failure> {
    let kind = match method {
        "status.get" | "status.watch" | "status.unwatch" => "status",
        "command.run" => "commands",
        "element.rect" | "element.act" => "element",
        _ => "",
    };
    let declared = host_declarations();
    let listed = declared[kind]
        .as_array()
        .is_some_and(|entries| entries.iter().any(|entry| entry["name"] == name));
    if listed {
        Ok(())
    } else {
        Err(Failure::new(UNKNOWN_NAME, undeclared_text(method, name)))
    }
}

/// Checks the params of the declared host command name against its params schema before the command runs
/// (docs/spec/exposure.md#command-parameters); absent or null params are an empty object.
pub fn check_host_params(name: &str, params: Option<&Value>) -> Result<(), Failure> {
    let declared = host_declarations();
    let schema = declared["commands"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["name"] == name))
        .and_then(|entry| entry["params"].as_object())
        .ok_or_else(|| {
            Failure::new(
                -32603,
                format!("the host command {name} declares no params schema"),
            )
        })?;
    let given = match params {
        Some(Value::Object(given)) => given.clone(),
        _ => Map::new(),
    };
    match crate::command_params::command_params_refusal(name, schema, &given) {
        Some(refusal) => Err(Failure::params(refusal)),
        None => Ok(()),
    }
}

/// Adds the host entries to the exposure.list that the page sent. The page entries stay as the received text, and each
/// kind is written in name order (the same as the Wails host).
/// The exposure list of a request (docs/spec/exposure.md). With owner host it holds only the host entries, which need no main
/// page, so they are listed while the page has not started; otherwise it is the page list with the host entries added.
pub fn exposure_list(
    params: &Map<String, Value>,
    page: impl FnOnce() -> Result<Box<RawValue>, Failure>,
) -> Result<Box<RawValue>, Failure> {
    match params.get("owner") {
        None => with_host_entries(&page()?),
        Some(Value::String(owner)) if owner == "host" => with_host_entries(&raw(&json!({}))?),
        Some(_) => Err(Failure::params("exposure.list owner must be host")),
    }
}

/// The window snapshot of a request (docs/spec/exposure.md#window-snapshot): the window as windows.list gives it, then the layout,
/// the plugins, the groups and the unregistered entries of the main page, with the group of the host before the groups of the page,
/// the same as the Go host. A snapshot of one surface holds only the group of that surface, so it has no host group. windows is the
/// windows.list of the host, status reads a host status and page asks the main page.
pub fn exposure_snapshot(
    window: &str,
    params: &Map<String, Value>,
    windows: Value,
    mut status: impl FnMut(&str) -> Result<Box<RawValue>, Failure>,
    page: impl FnOnce() -> Result<Box<RawValue>, Failure>,
) -> Result<Box<RawValue>, Failure> {
    let entry = windows
        .as_array()
        .and_then(|list| list.iter().find(|entry| entry["window"] == window))
        .ok_or_else(|| missing_window(window))?;
    let own = if params.contains_key("surface") {
        None
    } else {
        Some(host_group(&mut status)?)
    };
    let reply = page()?;
    let part = match serde_json::from_str::<Map<String, Value>>(reply.get()) {
        Ok(part) => part,
        Err(error) if reply.get().trim_start().starts_with('{') => {
            return Err(Failure::new(
                -32603,
                format!("page exposure.snapshot: {error}"),
            ));
        }
        Err(_) => {
            return Err(Failure::new(
                -32603,
                format!("page exposure.snapshot is {}, not an object", reply.get()),
            ));
        }
    };
    for member in ["layout", "plugins", "groups", "unregistered"] {
        if !part.contains_key(member) {
            return Err(Failure::new(
                -32603,
                format!("page exposure.snapshot has no {member}"),
            ));
        }
    }
    let Some(page_groups) = part["groups"].as_array() else {
        return Err(Failure::new(
            -32603,
            format!(
                "page exposure.snapshot groups is {}, not an array",
                part["groups"]
            ),
        ));
    };
    let mut groups: Vec<Value> = own.into_iter().collect();
    groups.extend(page_groups.iter().cloned());
    raw(&json!({
        "window": {"window": entry["window"], "title": entry["title"], "project": entry["project"]},
        "layout": part["layout"], "plugins": part["plugins"], "groups": groups,
        "unregistered": part["unregistered"],
    }))
}

/// The group of the host in a window snapshot: each host status in name order with its value, or with the text of the failure of its
/// read, and each host command in name order, each in the declaration format. The host declares no element entry.
fn host_group(
    status: &mut impl FnMut(&str) -> Result<Box<RawValue>, Failure>,
) -> Result<Value, Failure> {
    let declared = host_declarations();
    let mut entries = Vec::new();
    for declaration in declared["status"].as_array().into_iter().flatten() {
        let mut entry = declaration.clone();
        let Some(name) = entry["name"].as_str().map(String::from) else {
            return Err(Failure::new(
                -32603,
                format!("host status declaration has no name: {declaration}"),
            ));
        };
        match status(&name) {
            Ok(value) => {
                entry["value"] = serde_json::from_str(value.get()).map_err(|error| {
                    Failure::new(-32603, format!("status {name} value: {error}"))
                })?;
            }
            Err(failure) => entry["error"] = Value::String(failure.message),
        }
        entries.push(entry);
    }
    Ok(json!({
        "owner": "host", "status": entries, "commands": declared["commands"].clone(), "element": [],
    }))
}

pub fn with_host_entries(listed: &RawValue) -> Result<Box<RawValue>, Failure> {
    let mut lists = match serde_json::from_str::<BTreeMap<String, Vec<Box<RawValue>>>>(listed.get())
    {
        Ok(lists) => lists,
        Err(error) if listed.get().trim_start().starts_with('{') => {
            return Err(Failure::new(-32603, format!("page exposure.list: {error}")));
        }
        Err(_) => {
            return Err(Failure::new(
                -32603,
                format!("page exposure.list is {}, not an object", listed.get()),
            ));
        }
    };
    let Value::Object(declared) = host_declarations() else {
        unreachable!("host declarations are an object")
    };
    for (kind, entries) in declared {
        let Some(entries) = entries.as_array().cloned() else {
            return Err(Failure::new(
                -32603,
                format!("the host declarations of {kind} are not an array"),
            ));
        };
        let target = lists.entry(kind).or_default();
        for mut entry in entries {
            entry["registered"] = Value::Bool(true);
            target.push(raw(&entry)?);
        }
    }
    serde_json::value::to_raw_value(&lists).map_err(|error| Failure::new(-32603, error.to_string()))
}

/// Reads the {width, height} of host.window.resize, which the endpoint checked against its params schema. A width or a height
/// below 1 point is refused (docs/spec/exposure.md#host-entries).
pub fn content_size(arguments: &Map<String, Value>) -> Result<(f64, f64), Failure> {
    let width = number(arguments, "width")?;
    let height = number(arguments, "height")?;
    if width < 1.0 || height < 1.0 {
        return Err(Failure::params("width and height must be at least 1"));
    }
    Ok((width, height))
}

fn number(params: &Map<String, Value>, name: &str) -> Result<f64, Failure> {
    params
        .get(name)
        .and_then(Value::as_f64)
        .ok_or_else(|| Failure::params(format!("{name} must be a number")))
}

fn optional_number(params: &Map<String, Value>, name: &str) -> Result<f64, Failure> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(0.0),
        Some(_) => number(params, name),
    }
}

/// Builds the message of error 1007. It states the mask of the rejected press and the frontmost application
/// (docs/spec/exposure.md).
pub fn button_held_message(held: &ButtonHeld) -> String {
    let frontmost = match &held.frontmost {
        None => "no application".to_string(),
        Some(FrontmostApplication {
            bundle_identifier: None,
            pid,
        }) => format!("an application without a bundle identifier (pid {pid})"),
        Some(FrontmostApplication {
            bundle_identifier: Some(bundle),
            pid,
        }) => format!("{bundle} (pid {pid})"),
    };
    format!(
        "AppKit reports NSEvent.pressedMouseButtons mask {:#x} while {frontmost} is frontmost; the synthetic press or release was not delivered",
        held.mask
    )
}

/// Builds the message of the -32602 refusal of a pointer input from the reason of the platform, which the native library of
/// macOS names (docs/spec/exposure.md#methods). A platform that names no reason gives the empty reason.
pub fn rejected_message(reason: &str) -> String {
    if reason.is_empty() {
        "the window did not accept the input".to_string()
    } else {
        format!("the window did not accept the input: {reason}")
    }
}

/// Builds the message of error 1011: the pointer whose open press rejected the input and the state that the press
/// holds (docs/spec/exposure.md#named-pointers).
pub fn pointer_held_message(held: &PointerHeld) -> String {
    format!(
        "pointer {} holds a press that this input would share: {}",
        held.pointer, held.reason
    )
}

/// The largest click count of `input.pointer`: a person's triple click.
const POINTER_CLICKS_MAX: i64 = 3;

/// The pointer of an `input.pointer` request that names none.
pub const MAIN_POINTER: &str = "main";

/// The longest pointer name: a name has 1 to POINTER_NAME_MAX characters of a-z, 0-9 and -.
const POINTER_NAME_MAX: usize = 32;

/// Reports whether name has the form of a pointer name.
fn pointer_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= POINTER_NAME_MAX
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Every field of `input.pointer`. A field outside it is rejected, so a misspelled or an unsupported field does not
/// deliver a different gesture than the caller asked for.
const POINTER_FIELDS: [&str; 10] = [
    "window", "pointer", "x", "y", "phase", "button", "deltaX", "deltaY", "activate", "clicks",
];

/// Reads the parameters of `input.pointer`.
pub fn pointer(params: &Map<String, Value>) -> Result<Pointer, Failure> {
    if let Some(field) = params
        .keys()
        .find(|field| !POINTER_FIELDS.contains(&field.as_str()))
    {
        return Err(Failure::params(format!(
            "input.pointer has no field {field}"
        )));
    }
    let name = match params.get("pointer") {
        None | Some(Value::Null) => MAIN_POINTER.to_string(),
        Some(Value::String(name)) if pointer_name(name) => name.clone(),
        Some(_) => {
            return Err(Failure::params(format!(
                "pointer must be 1 to {POINTER_NAME_MAX} characters of a-z, 0-9 and -"
            )));
        }
    };
    let phase = match params.get("phase").and_then(Value::as_str) {
        Some("move") => 0,
        Some("down") => 1,
        Some("drag") => 2,
        Some("up") => 3,
        Some("scroll") => 4,
        _ => {
            return Err(Failure::params(
                "phase must be move, down, drag, up, or scroll",
            ));
        }
    };
    let button = match params.get("button") {
        None | Some(Value::Null) => 0,
        Some(Value::String(button)) if button == "left" => 0,
        Some(Value::String(button)) if button == "right" => 1,
        Some(_) => return Err(Failure::params("button must be left or right")),
    };
    let activate = match params.get("activate") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(activate)) => *activate,
        Some(_) => return Err(Failure::params("activate must be a boolean")),
    };
    if activate && phase != 0 {
        return Err(Failure::params("activate applies only to phase move"));
    }
    let clicks = match params.get("clicks") {
        None | Some(Value::Null) => 1,
        Some(_) if phase != 1 && phase != 3 => {
            return Err(Failure::params("clicks applies only to phase down or up"));
        }
        Some(clicks) => match clicks.as_i64() {
            Some(clicks) if (1..=POINTER_CLICKS_MAX).contains(&clicks) => clicks as i32,
            _ => {
                return Err(Failure::params(format!(
                    "clicks must be from 1 to {POINTER_CLICKS_MAX}"
                )));
            }
        },
    };
    Ok(Pointer {
        pointer: name,
        x: number(params, "x")?,
        y: number(params, "y")?,
        phase,
        button,
        delta_x: optional_number(params, "deltaX")?,
        delta_y: optional_number(params, "deltaY")?,
        clicks,
        activate,
    })
}

/// Reads the parameters of `input.key`.
/// Reads the reason of input.virtual.end and ends the virtual key window of the window of the request with it.
pub fn virtual_end(params: &Map<String, Value>) -> Result<(), Failure> {
    let reason = params
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
        .ok_or_else(|| Failure::new(INVALID_PARAMS, "input.virtual.end requires a reason"))?;
    let platform = platform::current().map_err(|e| Failure::new(NO_INPUT, e))?;
    platform
        .virtual_key_end(reason)
        .map_err(|e| Failure::new(NO_INPUT, e))
}

pub fn key(params: &Map<String, Value>) -> Result<Key, Failure> {
    let key = match params.get("key") {
        Some(Value::String(key)) if !key.is_empty() => key.clone(),
        _ => return Err(Failure::params("key must be a non-empty string")),
    };
    let text = match params.get("text") {
        None | Some(Value::Null) => None,
        // An empty text is no text: the key name gives the characters of the event (docs/spec/exposure.md).
        Some(Value::String(text)) if text.is_empty() => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err(Failure::params("text must be a string")),
    };
    let mut modifiers = 0;
    match params.get("modifiers") {
        None | Some(Value::Null) => {}
        Some(Value::Array(names)) => {
            for name in names {
                modifiers |= match name.as_str() {
                    Some("shift") => 1,
                    Some("control") => 2,
                    Some("option") => 4,
                    Some("command") => 8,
                    _ => return Err(Failure::params(format!("unknown modifier {name}"))),
                };
            }
        }
        Some(_) => {
            return Err(Failure::params(
                "modifiers must be an array of shift, control, option, command",
            ));
        }
    }
    let down = match params.get("phase").and_then(Value::as_str) {
        Some("down") => true,
        Some("up") => false,
        _ => return Err(Failure::params("phase must be down or up")),
    };
    Ok(Key {
        key,
        text,
        modifiers,
        down,
    })
}

/// Reads a range of `input.text`, `{start, length}` in UTF-16 code units, inside `limit` code units, or anywhere for None.
fn text_range(value: &Value, name: &str, limit: Option<i64>) -> Result<(i64, i64), Failure> {
    let field = |field: &str| value.get(field).and_then(Value::as_i64);
    let (Some(start), Some(length)) = (field("start"), field("length")) else {
        return Err(Failure::params(format!("{name} must be {{start, length}}")));
    };
    if start < 0 || length < 0 || limit.is_some_and(|limit| start + length > limit) {
        return Err(Failure::params(format!("{name} is outside the text")));
    }
    Ok((start, length))
}

/// Reads the parameters of `input.text`.
pub fn text_input(params: &Map<String, Value>) -> Result<TextInput, Failure> {
    let phase = match params.get("phase").and_then(Value::as_str) {
        Some("mark") => TextPhase::Mark,
        Some("insert") => TextPhase::Insert,
        Some("unmark") => TextPhase::Unmark,
        _ => return Err(Failure::params("phase must be mark, insert or unmark")),
    };
    let given = |name: &str| params.get(name).is_some_and(|value| !value.is_null());
    let mut input = TextInput {
        phase,
        text: None,
        selection_start: 0,
        selection_length: 0,
        replacement_start: -1,
        replacement_length: 0,
    };
    if phase == TextPhase::Unmark {
        if given("text") || given("selection") || given("replacement") {
            return Err(Failure::params(
                "unmark takes no text, selection or replacement",
            ));
        }
        return Ok(input);
    }
    let text = match params.get("text") {
        Some(Value::String(text)) => text.clone(),
        None | Some(Value::Null) => return Err(Failure::params("text is required")),
        Some(_) => return Err(Failure::params("text must be a string")),
    };
    let units = text.encode_utf16().count() as i64;
    if phase == TextPhase::Mark {
        input.selection_start = units;
    }
    if given("selection") {
        if phase != TextPhase::Mark {
            return Err(Failure::params("selection applies to mark"));
        }
        (input.selection_start, input.selection_length) =
            text_range(&params["selection"], "selection", Some(units))?;
    }
    if given("replacement") {
        (input.replacement_start, input.replacement_length) =
            text_range(&params["replacement"], "replacement", None)?;
    }
    input.text = Some(text);
    Ok(input)
}

/// Reads the parameters of `input.dialog.answer`.
pub fn dialog_answer(params: &Map<String, Value>) -> Result<crate::dialog::Answer, Failure> {
    let id = match params.get("id") {
        Some(Value::String(id)) if !id.is_empty() => id.clone(),
        _ => return Err(Failure::params("id must be a non-empty string")),
    };
    let flag = |name: &str| match params.get(name) {
        None => Ok(None),
        Some(Value::Bool(on)) => Ok(Some(*on)),
        Some(_) => Err(Failure::params(format!("{name} must be a boolean"))),
    };
    // default: an answer that leaves out cancel does not cancel; a cancel that is not a boolean was refused above.
    let cancel = flag("cancel")?.unwrap_or(false);
    let replace = flag("replace")?;
    let paths = match params.get("paths") {
        None => None,
        Some(Value::Array(paths)) => Some(
            paths
                .iter()
                .map(|path| path.as_str().map(str::to_string))
                .collect::<Option<Vec<String>>>()
                .ok_or_else(|| Failure::params("paths must be an array of strings"))?,
        ),
        Some(_) => return Err(Failure::params("paths must be an array of strings")),
    };
    if cancel && paths.is_some() {
        return Err(Failure::params("an answer gives paths or cancel, not both"));
    }
    if cancel && replace.is_some() {
        return Err(Failure::params("a cancel takes no replace"));
    }
    let Some(paths) = paths.or_else(|| cancel.then(Vec::new)) else {
        return Err(Failure::params("an answer gives paths or cancel: true"));
    };
    Ok(crate::dialog::Answer {
        id,
        paths,
        cancel,
        // default: an answer that leaves out replace keeps a file that its path names; a value that is not a boolean was refused.
        replace: replace.unwrap_or(false),
    })
}

/// The document of a waiting request and the request whose handling forwarded it, if any.
struct Held {
    target: String,
    origin: Option<u64>,
}

type Waiting = (Held, Sender<Result<Box<RawValue>, Failure>>);

pub use crate::endpoint::raw;

/// Converts a response text into a value that the host reads.
pub fn parsed(text: &RawValue) -> Result<Value, Failure> {
    serde_json::from_str(text.get()).map_err(|error| Failure::new(-32603, error.to_string()))
}

/// The response `{id, result}` or `{id, error}` that the page sent. result stays as the received text.
#[derive(Deserialize)]
struct Answer {
    id: Option<u64>,
    #[serde(default)]
    result: Option<Box<RawValue>>,
    #[serde(default)]
    error: Option<Value>,
}

/// The correspondence between the requests sent to documents and their responses. A request has no time limit: it ends by
/// the reply of its document, by the end of that document (1003), by the end of the endpoint connection that sent it, or,
/// for a forward of a request that the main page handles, by the end of that origin request.
#[derive(Default)]
pub struct Relay {
    next: AtomicU64,
    pending: Mutex<HashMap<u64, Waiting>>,
    /// The recent requests that ended without the reply of their document: the id and the document. A reply to one of them
    /// comes after its request ended, so it is an observation; up to ENDED_LIMIT of them are kept (docs/spec/exposure.md#errors).
    ended: Mutex<std::collections::VecDeque<(u64, String)>>,
}

/// The number of ended requests that are kept, so that a reply to one of them is an observation.
const ENDED_LIMIT: usize = 256;

/// The text of the end of a forward whose origin request is not open.
fn origin_ended(origin: u64) -> String {
    format!("the origin request {origin} has ended")
}

#[cfg(any(test, feature = "diagnostics"))]
impl Relay {
    /// Returns the number of requests that wait for a reply from target.
    pub fn pending_count(&self, target: &str) -> usize {
        self.pending
            .lock()
            // default: a lock that a panicking thread poisoned still holds the waiting requests, which are only read;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|(held, _)| held.target == target)
            .count()
    }
}

/// Returns the number of subscriptions to the notifications of window. It is 0 before the endpoint starts.
#[cfg(feature = "diagnostics")]
pub(crate) fn subscribers(window: &Window) -> usize {
    window
        .state::<Exposure>()
        .endpoint
        .get()
        .map_or(0, |endpoint| {
            endpoint.notifier().subscribers(window.label())
        })
}

impl Relay {
    /// Sends the request id to the document target with send, and waits for the response of target, the end of the
    /// document or the end of the request. When send fails, the document is treated as absent.
    pub fn request(
        &self,
        target: &str,
        send: impl FnOnce(u64) -> Result<(), String>,
    ) -> Result<Box<RawValue>, Failure> {
        self.wait(target, None, send)
    }

    /// The same as request for a forward of the request origin that the main page handles: the forward lives only while
    /// its origin waits. Any end of the origin ends the forward with no result, and a forward whose origin is not open is
    /// refused with 1003 without being sent.
    pub fn request_of(
        &self,
        origin: u64,
        target: &str,
        send: impl FnOnce(u64) -> Result<(), String>,
    ) -> Result<Box<RawValue>, Failure> {
        self.wait(target, Some(origin), send)
    }

    fn wait(
        &self,
        target: &str,
        origin: Option<u64>,
        send: impl FnOnce(u64) -> Result<(), String>,
    ) -> Result<Box<RawValue>, Failure> {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = mpsc::channel();
        {
            // default: a lock that a panicking thread poisoned still holds the requests, which this call checks and
            // extends; the panic hook records the panic.
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            // The check and the registration hold one lock, so an end of the origin either refuses the forward here or
            // finds it registered and ends it.
            if let Some(origin) = origin
                && !pending.contains_key(&origin)
            {
                return Err(Failure::new(MISSING_DOCUMENT, origin_ended(origin)));
            }
            pending.insert(
                id,
                (
                    Held {
                        target: target.to_string(),
                        origin,
                    },
                    tx,
                ),
            );
        }
        if let Err(error) = send(id) {
            self.forget(id);
            return Err(Failure::new(MISSING_DOCUMENT, error));
        }
        rx.recv()
            // default: when the side that would send the reply is gone, the document is closed, so the request answers
            // with that error.
            .unwrap_or_else(|_| Err(Failure::new(MISSING_DOCUMENT, format!("{target} closed"))))
    }

    /// Delivers the response `{id, result}` or `{id, error}` of the document from to the request that waits for it. The id
    /// of a request sent to another document is not delivered. result is delivered as the received text, so the key order
    /// of the page value does not change. The reply ends the request, so the forwards of it end too.
    pub fn reply(&self, from: &str, payload: &RawValue) -> Result<(), String> {
        let Answer { id, result, error } =
            serde_json::from_str::<Answer>(payload.get()).map_err(|error| error.to_string())?;
        let id = id.ok_or("exposure reply has no id")?;
        emit_host(
            Level::Debug,
            "host.trace.exposure.reply",
            json!({"id": id, "from": from}),
        );
        // An error member names its code and its message; a reply without either is refused, as the Go host refuses it.
        if let Some(error) = error.as_ref().filter(|error| !error.is_null()) {
            if error.get("code").and_then(Value::as_i64).is_none() {
                return Err("error has no code".into());
            }
            if error.get("message").and_then(Value::as_str).is_none() {
                return Err("error has no message".into());
            }
        }
        let waiting = {
            // default: a lock that a panicking thread poisoned still holds the request, which the reply removes; the
            // panic hook records the panic.
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            if pending
                .get(&id)
                .is_some_and(|(held, _)| held.target == from)
            {
                pending.remove(&id)
            } else {
                None
            }
        };
        let Some((_, tx)) = waiting else {
            if let Some(text) = self.take_ended(id, from) {
                crate::application_log::log_info("exposure", text);
                return Ok(());
            }
            emit_host(
                Level::Debug,
                "host.trace.exposure.unmatched",
                json!({"id": id, "held": self.held_state(id, from)}),
            );
            return Err(format!("exposure reply {id} has no matching request"));
        };
        let outcome = match error {
            Some(error) if !error.is_null() => Err(Failure::new(
                // default: a page error without a code is reported as a JSON-RPC internal error (-32603).
                error.get("code").and_then(Value::as_i64).unwrap_or(-32603),
                error
                    .get("message")
                    .and_then(Value::as_str)
                    // default: a page error without a message is reported as the same error with a generic message.
                    .unwrap_or("the document failed"),
            )),
            // default: the reply of a command that returned no value has no result, and its result is null.
            _ => result.map_or_else(|| raw(&Value::Null), Ok),
        };
        let delivered = tx
            .send(outcome)
            .map_err(|_| format!("exposure reply {id} has no matching request"));
        self.end_forwards_of(&[id]);
        delivered
    }

    /// Says where the relay keeps the id of a reply from document from that matches no waiting request: under another document,
    /// as an ended request, or nowhere (host.trace.exposure.unmatched).
    fn held_state(&self, id: u64, from: &str) -> &'static str {
        let other = self
            .pending
            .lock()
            // default: a lock that a panicking thread poisoned still holds the waiting requests, which this read only
            // inspects; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .is_some_and(|(held, _)| held.target != from);
        if other {
            return "other-target";
        }
        let ended = self
            .ended
            .lock()
            // default: a lock that a panicking thread poisoned still holds the ended requests, which this read only
            // inspects; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(held, target)| *held == id && target == from);
        if ended {
            return "ended";
        }
        "none"
    }

    /// Removes the ended request id of document from and returns the observation of its late reply, or None when the relay did
    /// not end such a request.
    fn take_ended(&self, id: u64, from: &str) -> Option<String> {
        // default: a lock that a panicking thread poisoned still holds the ended requests, which this read removes an
        // entry from; the panic hook records the panic.
        let mut ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        let index = ended
            .iter()
            .position(|(held, target)| *held == id && target == from)?;
        ended.remove(index);
        Some(format!(
            "exposure reply {id} arrived after its request ended"
        ))
    }

    /// Ends every request sent to the document target with error 1003.
    pub fn abandon(&self, target: &str) {
        self.abandon_matching(|held| held == target);
    }

    fn abandon_matching(&self, closed: impl Fn(&str) -> bool) {
        let gone = self.take_pending(|held| closed(&held.target));
        let ids: Vec<u64> = gone.iter().map(|(id, _)| *id).collect();
        self.end_taken(gone, |(held, _)| format!("{} closed", held.target));
        self.end_forwards_of(&ids);
    }

    /// Ends the request id on the host because the endpoint connection that sent it ended; the host answers nothing to
    /// that connection. A later reply of its document is an observation, and the forwards of the request end with it. An
    /// id that no request holds changes nothing.
    pub fn end(&self, id: u64) {
        let gone = {
            // default: a lock that a panicking thread poisoned still holds the waiting requests, and the ended one is
            // taken from them; the panic hook records the panic.
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            pending
                .remove(&id)
                .map(|waiting| vec![(id, waiting)])
                // default: a request that its answer already ended waits no more, so the end of its connection ends
                // nothing.
                .unwrap_or_default()
        };
        self.end_taken(gone, |_| {
            format!("the endpoint connection of request {id} ended")
        });
        self.end_forwards_of(&[id]);
    }

    /// Ends each waiting forward whose origin is one of origins, with no result.
    fn end_forwards_of(&self, origins: &[u64]) {
        if origins.is_empty() {
            return;
        }
        let gone =
            self.take_pending(|held| held.origin.is_some_and(|origin| origins.contains(&origin)));
        self.end_taken(gone, |(held, _)| {
            // default: a forward that end_forwards_of took has an origin.
            origin_ended(held.origin.unwrap_or_default())
        });
    }

    /// Takes the waiting requests for which matches is true.
    fn take_pending(&self, matches: impl Fn(&Held) -> bool) -> Vec<(u64, Waiting)> {
        // default: a lock that a panicking thread poisoned still holds the waiting requests, and each one that ends
        // must be answered so that its caller does not wait; the panic hook records the panic.
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let ids: Vec<u64> = pending
            .iter()
            .filter(|(_, (held, _))| matches(held))
            .map(|(id, _)| *id)
            .collect();
        ids.into_iter()
            .filter_map(|id| pending.remove(&id).map(|waiting| (id, waiting)))
            .collect()
    }

    /// Remembers the taken requests as ended, so that a later reply of their document is an observation, and ends each
    /// with 1003 and the message of reason.
    fn end_taken(&self, gone: Vec<(u64, Waiting)>, reason: impl Fn(&Waiting) -> String) {
        if gone.is_empty() {
            return;
        }
        {
            // default: a lock that a panicking thread poisoned still holds the ended requests, which this record
            // appends to; the panic hook records the panic.
            let mut ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
            for (id, (held, _)) in &gone {
                if ended.len() == ENDED_LIMIT {
                    ended.pop_front();
                    record_buffer_drop(
                        "relay ended requests",
                        0,
                        &format!("{ENDED_LIMIT} requests"),
                    );
                }
                ended.push_back((*id, held.target.clone()));
            }
        }
        for (_, waiting) in gone {
            let message = reason(&waiting);
            let (held, tx) = waiting;
            if tx
                .send(Err(Failure::new(MISSING_DOCUMENT, message)))
                .is_err()
            {
                crate::application_log::log_info(
                    "exposure",
                    format!(
                        "the end of a request to {} arrived after its request ended",
                        held.target
                    ),
                );
            }
        }
    }

    fn forget(&self, id: u64) {
        self.pending
            .lock()
            // default: a lock that a panicking thread poisoned still holds the waiting requests, and the request that
            // ended is removed from them; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
    }
}

/// The endpoint of the application, the relay, the host.window value that was sent last, and the thread that reads it.
#[derive(Default)]
pub(crate) struct Exposure {
    pub relay: Relay,
    endpoint: OnceLock<Endpoint>,
    reported: Mutex<HashMap<String, Value>>,
    window_reads: OnceLock<LatestWork<Window>>,
}

/// Opens the endpoint. publish writes endpoint.json.
pub(crate) fn start(app: &AppHandle, directory: &std::path::Path) -> Result<(), String> {
    let endpoint = Endpoint::start(
        &crate::endpoint::socket_directory(),
        directory,
        crate::framework::application_name(),
        Arc::new(Host(app.clone())),
    )?;
    app.state::<Exposure>()
        .endpoint
        .set(endpoint)
        .map_err(|_| "the endpoint is already started".to_string())
}

/// The owner that an earlier run left in process.lock without removing it, or None when the endpoint is not started.
pub(crate) fn unrecorded_end(app: &AppHandle) -> Option<crate::endpoint::UnrecordedEnd> {
    app.state::<Exposure>()
        .endpoint
        .get()
        .and_then(|endpoint| endpoint.unrecorded_end().cloned())
}

/// Writes endpoint.json after the first window window is registered.
pub(crate) fn publish(app: &AppHandle, window: &str) -> Result<(), String> {
    app.state::<Exposure>()
        .endpoint
        .get()
        .ok_or("the endpoint is not started")?
        .publish(window)
}

/// Closes the endpoint and removes the socket and endpoint.json.
pub(crate) fn stop(app: &AppHandle) {
    if let Some(endpoint) = app.state::<Exposure>().endpoint.get() {
        endpoint.stop();
    }
}

/// Writes one line of the diagnostic record to the application log and also sends it to the connections that requested
/// the record of the window window.
pub(crate) fn note(window: &Window, line: &str) {
    crate::application_log::transcript_entry(window.label(), line).log();
    log(window, line);
}

/// Sends one line to the connections that requested the record of the window window.
/// Without a diagnostic build there is no place to send it to.
#[cfg(feature = "diagnostics")]
pub fn log(window: &Window, line: &str) {
    if let Some(endpoint) = window.state::<Exposure>().endpoint.get() {
        endpoint.notifier().log(window.label(), line);
    }
}
#[cfg(not(feature = "diagnostics"))]
pub fn log(_window: &Window, _line: &str) {}

/// An operation that targets a surface is called only by the main page of the window. caller is the calling webview and
/// window is the label of the window; the webview label of the main page equals the window label. A call from another
/// webview is rejected.
pub fn authorize_main_caller(caller: &str, window: &str, operation: &str) -> Result<(), String> {
    if caller != window {
        return Err(format!(
            "{operation} must come from the main webview of {window}, not {caller}"
        ));
    }
    Ok(())
}

/// Checks that the webview that called the command is the main page of the window.
fn main_page(webview: &Webview) -> Result<Window, String> {
    main_window(webview, "exposure operations")
}

/// Returns the window of webview when webview is its main page, and refuses operation from another webview. The handlers named
/// `workbench_*` take that window, which a workbench without a main page passes as the main caller of its window.
pub fn main_window(webview: &Webview, operation: &str) -> Result<Window, String> {
    let window = webview.window();
    authorize_main_caller(webview.label(), window.label(), operation)?;
    Ok(window)
}

/// The observation line of a late reply that a removed surface sent.
pub fn removed_surface_reply(id: u64, surface: &str) -> String {
    format!("exposure reply {id} of removed surface {surface:?} arrived after its request ended")
}

/// Delivers the response of the calling document to the request that waits for it. A response after the time limit is
/// discarded.
pub fn reply_target(window: &str, request: &Value) -> Result<String, String> {
    match request.get("surface") {
        None => Ok(window.to_string()),
        Some(Value::String(surface)) if !surface.is_empty() => {
            Ok(format!("surface-{window}-{surface}"))
        }
        Some(_) => Err("exposure reply surface must be a nonempty string".into()),
    }
}

/// Delivers the response text of a document to the request that waits for it. The text is relayed as received and is
/// read only to choose the document that sent the response.
pub fn reply(webview: &Webview, request: String) -> Result<(), String> {
    workbench_reply(&main_page(webview)?, request)
}

/// Delivers the response text of a document of window to the request that waits for it: the reply of the main page, or of
/// a workbench without a main page, which answers the `exposure-request` of its window through its host calls.
pub fn workbench_reply(window: &Window, request: String) -> Result<(), String> {
    let text = RawValue::from_string(request)
        .map_err(|error| format!("exposure reply is not JSON: {error}"))?;
    let routing: Value = serde_json::from_str(text.get()).map_err(|error| error.to_string())?;
    let target = reply_target(window.label(), &routing)?;
    if let Some(surface) = routing.get("surface").and_then(Value::as_str)
        && !crate::surfaces::surface_attached(window, surface)?
    {
        // When a surface is removed, the requests of that surface have already ended with 1003. A late reply is
        // discarded because no request is left to answer, and it is left as an observation (docs/spec/exposure.md).
        let id = routing
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("exposure reply has no id")?;
        crate::application_log::log_info("exposure", removed_surface_reply(id, surface));
        return Ok(());
    }
    window.state::<Exposure>().relay.reply(&target, &text)
}

#[derive(Deserialize)]
pub struct Changed {
    name: String,
    #[serde(default)]
    surface: Option<String>,
    /// The JSON text of the value that the page sent. It is sent to the connections without changing the key order. A
    /// change without a value is a change whose value is null.
    #[serde(default)]
    value: Option<String>,
}

/// Checks that the page can send a state change of the name name. Only the host changes host state.
pub fn check_page_status_change(name: &str) -> Result<(), String> {
    if name.starts_with("host.") {
        return Err(format!("the page cannot change host status {name}"));
    }
    Ok(())
}

/// Sends a state change that the main page sent to the connections that watch it.
pub fn changed(webview: &Webview, request: Changed) -> Result<(), String> {
    let window = main_page(webview)?;
    let mut value = request.checked_value()?;
    // The main page states the frames of its surfaces in the coordinates of its own page, as a read of the status answers them.
    if request.name == "core.surfaces" && request.surface.is_none() {
        value = main_page_in_window(&window, "status core.surfaces", &value, surfaces_in_window)
            .map_err(|failure| failure.message)?;
    }
    notify_changed(&window, &request, &value);
    Ok(())
}

/// Sends a state change that the workbench of window, which has no main page, sent to the connections that watch it. The
/// workbench states the frames of its surfaces in window points, so the value is sent as received.
pub fn workbench_changed(window: &Window, request: Changed) -> Result<(), String> {
    let value = request.checked_value()?;
    notify_changed(window, &request, &value);
    Ok(())
}

impl Changed {
    /// The value of a change that the page can send: the JSON text of the value, null for a change without a value.
    fn checked_value(&self) -> Result<Box<RawValue>, String> {
        check_page_status_change(&self.name)?;
        // default: a change without a value is a change whose value is null.
        let text = self.value.clone().unwrap_or_else(|| "null".to_string());
        RawValue::from_string(text)
            .map_err(|error| format!("status {} value is not JSON: {error}", self.name))
    }
}

/// Sends value, the new value of the status of request, to the connections of the endpoint that watch it in window.
fn notify_changed(window: &Window, request: &Changed, value: &RawValue) {
    if let Some(endpoint) = window.state::<Exposure>().endpoint.get() {
        endpoint.notifier().changed(
            window.label(),
            &request.name,
            request.surface.as_deref(),
            value,
        );
    }
}

/// A request that the main page forwards to a surface page. origin is the id of the `exposure-request` that the main page
/// handles when it forwards, and is absent for a forward that the main page starts itself. A forward has no time limit.
#[derive(Deserialize)]
pub struct Forward {
    surface: String,
    /// The spec surface whose status the service `surface` registered, which the service reads to answer for that surface
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)); None for an entry of the surface itself.
    #[serde(default)]
    served: Option<String>,
    method: String,
    #[serde(default)]
    params: Value,
    #[serde(default)]
    origin: Option<u64>,
}

/// The event `exposure-request` of the forward request with the relay id id: `{id, surface, method, params}`, with `served` when the
/// forward names a spec surface of the service.
pub fn forward_event(request: &Forward, id: u64) -> Value {
    let mut event = json!({"id": id, "surface": request.surface, "method": request.method, "params": request.params});
    if let Some(served) = &request.served {
        event["served"] = json!(served);
    }
    event
}

/// Sends a request to the document of a surface and waits for its reply. A request of a page that the host asked to
/// reload is refused, because that page no longer answers the calls that the document needs to reply. The check runs
/// after the relay holds the request, so `ask_page_to_reload` ends the request when it runs before the check.
#[cfg(test)]
fn request_surface(
    relay: &Relay,
    reloading: &AtomicBool,
    label: &str,
    send: impl FnOnce(u64) -> Result<(), String>,
) -> Result<Box<RawValue>, Failure> {
    request_surface_of(relay, reloading, label, None, send)
}

/// request_surface for a forward of the request origin, which lives only while its origin waits.
fn request_surface_of(
    relay: &Relay,
    reloading: &AtomicBool,
    label: &str,
    origin: Option<u64>,
    send: impl FnOnce(u64) -> Result<(), String>,
) -> Result<Box<RawValue>, Failure> {
    relay.wait(label, origin, |id| {
        if reloading.load(Ordering::SeqCst) {
            return Err("the page of the window is reloading".to_string());
        }
        send(id)
    })
}

/// Sends the reload request to a ready page, which ends the page, and ends the requests to the page and to its surface
/// documents (`end_page_requests`). Such a request would keep the page from reloading: the page waits for the replies of its
/// calls, and a call that waits for an answer of the page gets none, because the page sends no call after the reload
/// request (docs/spec/native-host.md#page-reload). The requests end after the event, so a page that receives the failure
/// already sends no report of it.
pub(crate) fn ask_page_to_reload(
    relay: &Relay,
    reloading: &AtomicBool,
    main: &str,
    emit: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    emit()?;
    end_page_requests(relay, reloading, main);
    Ok(())
}

/// Ends every request to the main page of the window main and to its surface documents with 1003, and refuses the later
/// requests to those documents until the next page starts (docs/spec/hosts.md#process-lifecycle).
pub(crate) fn end_page_requests(relay: &Relay, reloading: &AtomicBool, main: &str) {
    reloading.store(true, Ordering::SeqCst);
    let surfaces = format!("surface-{main}-");
    relay.abandon_matching(|target| target == main || target.starts_with(&surfaces));
}

/// Ends the requests to the main page of the window and to its surface documents (`end_page_requests`).
pub(crate) fn page_ended(window: &Window, data: &WindowData) {
    end_page_requests(
        &window.state::<Exposure>().relay,
        &data.page_reloading,
        window.label(),
    );
}

/// Records that a new main page started, which accepts requests to surface documents again.
fn end_page_reload(reloading: &AtomicBool) {
    reloading.store(false, Ordering::SeqCst);
}

/// Sends a request of the main page to a surface page and returns the response as `{result}` or `{error}`. result is
/// the text that the surface page sent, as received.
pub fn forward(webview: &Webview, request: Forward) -> Result<Box<RawValue>, String> {
    workbench_forward(&main_page(webview)?, request)
}

/// Sends a request of the workbench of window to a surface page and returns the response, as [forward] does for a main page.
pub fn workbench_forward(window: &Window, request: Forward) -> Result<Box<RawValue>, String> {
    let window = window.clone();
    let label = label_for(&window, &request.surface);
    let surface_exists = crate::surfaces::surface_handle(&window, &request.surface).is_ok();
    let outcome = if surface_exists {
        request_surface_of(
            &window.state::<Exposure>().relay,
            &window_data(&window)?.page_reloading,
            &label,
            request.origin,
            |id| {
                emit_host(
                    Level::Debug,
                    "host.trace.exposure.request",
                    json!({"id": id, "surface": request.surface, "method": request.method}),
                );
                window
                    .emit("exposure-request", forward_event(&request, id))
                    .map_err(|error| error.to_string())
            },
        )
    } else {
        Err(Failure::new(
            MISSING_DOCUMENT,
            format!("surface {} does not exist", request.surface),
        ))
    };
    let text = match outcome {
        Ok(result) => format!(r#"{{"result":{}}}"#, result.get()),
        Err(error) => json!({"error": error}).to_string(),
    };
    RawValue::from_string(text).map_err(|error| error.to_string())
}

#[derive(Deserialize)]
pub struct Register {
    surface: String,
    kind: String,
    name: String,
    /// The spec surface of the plugin of a service on which the service registers a status; the registration stays with the
    /// service (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
    #[serde(default)]
    served: Option<String>,
}

/// Verifies the served surface of a registration: only a service registers a status on a served surface
/// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
pub fn check_served_registration(
    surface: &str,
    kind: &str,
    served: Option<&str>,
) -> Result<(), String> {
    if served.is_some() && (kind != "status" || !surface.starts_with("service/")) {
        return Err("only a service registers a status on a served surface".to_string());
    }
    Ok(())
}

/// Verifies a registration caller: either the page view of the surface itself (surface_label is the label of that
/// surface view), or the main page of the window registering for a surface with a view. The page of a view has no
/// surface bridge of its own, so the main page relays its registration (docs/spec/exposure.md#relay).
pub fn check_registration_caller(
    caller: &str,
    surface_label: &str,
    requested: &str,
    caller_is_main_page: bool,
    has_view: bool,
) -> Result<(), String> {
    if caller == surface_label {
        return Ok(());
    }
    if caller_is_main_page && has_view {
        return Ok(());
    }
    Err(format!("{caller} cannot register for surface {requested}"))
}

/// Checks the kind of a relayed registration: status, command or element (docs/spec/exposure.md#relay).
pub fn check_registration_kind(kind: &str) -> Result<(), String> {
    if matches!(kind, "status" | "command" | "element") {
        Ok(())
    } else {
        Err(format!("unknown exposure kind {kind}"))
    }
}

/// Passes the registration of a surface page to the main page. A surface page registers only with its own surface id;
/// the main page relays the registration of a view page (docs/spec/exposure.md#relay).
pub fn register(webview: &Webview, request: Register) -> Result<(), String> {
    register_from(&webview.window(), webview.label(), request)
}

/// Passes the registration of a view that the workbench of window relays, as the main page relays it through [register].
pub fn workbench_register(window: &Window, request: Register) -> Result<(), String> {
    register_from(window, window.label(), request)
}

/// Passes the registration request of the webview labelled caller in window.
fn register_from(window: &Window, caller: &str, request: Register) -> Result<(), String> {
    let window = window.clone();
    let caller_is_main_page = caller == window.label();
    // default: a window whose data is not available holds no view and no ended surface, so the check below refuses the
    // relay of the main page with its own error.
    let data = caller_is_main_page
        .then(|| window_data(&window).ok())
        .flatten();
    let has_view = data
        .as_ref()
        .is_some_and(|data| data.documents.views().has(&request.surface));
    let ended = data
        .as_ref()
        .is_some_and(|data| data.documents.surface_ended(&request.surface));
    if caller_is_main_page && !has_view && ended {
        // The workbench relays the registration of a view while the close of its surface runs; the view has ended, so the
        // registration has nothing to describe and is discarded with its record.
        emit_host(
            Level::Debug,
            "host.exposure.discarded",
            json!({"window": window.label(), "surface": request.surface, "kind": request.kind,
                "name": request.name, "reason": "surface-removed"}),
        );
        return Ok(());
    }
    check_registration_caller(
        caller,
        &label_for(&window, &request.surface),
        &request.surface,
        caller_is_main_page,
        has_view,
    )?;
    check_registration_kind(&request.kind)?;
    check_served_registration(&request.surface, &request.kind, request.served.as_deref())?;
    // The only core names that a surface registers are core.surface.* (docs/spec/exposure.md).
    let name = &request.name;
    let core = name.starts_with("core.") && !name.starts_with("core.surface.");
    if !crate::endpoint::valid_name(name) || name.starts_with("host.") || core {
        return Err(format!("a surface cannot register {name:?}"));
    }
    let entry = (
        request.surface.clone(),
        request.kind.clone(),
        request.name.clone(),
        request.served.clone(),
    );
    {
        let data = window_data(&window)?;
        let mut registrations = data
            .registrations
            .lock()
            // default: a lock that a panicking thread poisoned still holds the registrations, which this call amends;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        if !registrations.contains(&entry) {
            registrations.push(entry);
        }
    }
    window
        .emit(
            "exposure-registered",
            registered_event(
                &request.surface,
                &request.kind,
                &request.name,
                request.served.as_deref(),
            ),
        )
        .map_err(|error| error.to_string())
}

/// The event exposure-registered of a registration, with served only when the registration has it.
fn registered_event(surface: &str, kind: &str, name: &str, served: Option<&str>) -> Value {
    let mut event = json!({"surface": surface, "kind": kind, "name": name});
    if let Some(served) = served {
        event["served"] = json!(served);
    }
    event
}

/// Notifies the reloaded main page again of the registrations of the surface pages. A surface remains when the main
/// page is reloaded, so the new page receives the registrations that the previous page received through this call.
pub(crate) fn replay_registrations(window: &Window) {
    let Ok(data) = window_data(window) else {
        return;
    };
    let registrations = data
        .registrations
        .lock()
        // default: a lock that a panicking thread poisoned still holds the registrations, which are only copied; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    for (surface, kind, name, served) in registrations {
        if let Err(error) = window.emit(
            "exposure-registered",
            registered_event(&surface, &kind, &name, served.as_deref()),
        ) {
            log_error("exposure-registered", error);
        }
    }
}

/// Ends with 1003 the requests forwarded to the surface page of window whose WebContent process ended, because no reply
/// comes from an ended process (docs/spec/exposure.md#methods). A webview that is not a surface of window ends nothing.
pub(crate) fn surface_process_ended(window: &Window, webview: &str) {
    end_surface_process_requests(&window.state::<Exposure>().relay, window.label(), webview);
}

fn end_surface_process_requests(relay: &Relay, window: &str, webview: &str) {
    if webview.starts_with(&format!("surface-{window}-")) {
        relay.abandon(webview);
    }
}

/// Removes the registrations and the pending requests of a surface page when it closes or reloads, and ends the watches of
/// the surface, whose producer was that document (docs/spec/exposure.md#methods).
pub(crate) fn surface_closed(window: &Window, surface: &str) {
    window
        .state::<Exposure>()
        .relay
        .abandon(&label_for(window, surface));
    if let Some(endpoint) = window.state::<Exposure>().endpoint.get() {
        endpoint
            .notifier()
            .ended(window.label(), Some(surface), "surface-closed");
    }
    remove_surface_registrations(window_data(window), surface);
    if let Err(error) = window.emit(
        "exposure-registered",
        json!({"surface": surface, "closed": true}),
    ) {
        log_error("exposure-registered", error);
    }
}

/// Removes the registrations of a closed surface from the window that owned them. The registrations of a window that
/// closed ended with its records, so nothing remains to remove.
fn remove_surface_registrations(data: Result<Arc<WindowData>, String>, surface: &str) {
    let Ok(data) = data else {
        return;
    };
    data.registrations
        .lock()
        // default: a lock that a panicking thread poisoned still holds the registrations, and the registrations of the
        // surface are removed from them; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(owner, _, _, _)| owner != surface);
}

#[cfg(test)]
mod surface_closed_tests {
    use super::*;

    // The registrations of a closed window ended with its records, so nothing remains to remove or to report.
    // contract: exposure.surface-closed.closed-window-records-nothing
    #[test]
    fn a_surface_that_closes_after_its_window_closed_records_nothing() {
        remove_surface_registrations(Err("project window is closed".into()), "probe-surface");
        let recorded = crate::event_record::buffered_fields("host.record.error");
        assert!(
            !recorded
                .iter()
                .any(|fields| fields["where"] == "exposure surface closed"),
            "a record of the closed window in {recorded:?}"
        );
    }
}

/// Records that a new main page started: the requests of the page before it end (`page_ended`), and the window accepts
/// requests to its surface documents again.
pub(crate) fn page_reloaded(window: &Window, data: &WindowData) {
    page_ended(window, data);
    end_page_reload(&data.page_reloading);
    windows_changed(window.app_handle());
}

/// Requests the watches and the diagnostic record of this window again from the reloaded main page. The page calls it
/// after it reports that it is ready.
pub(crate) fn rewatch(window: &Window) {
    let Some(notifier) = window
        .state::<Exposure>()
        .endpoint
        .get()
        .map(Endpoint::notifier)
    else {
        return;
    };
    let window = window.clone();
    crate::routine::spawn_named("window-watches", move || {
        let host = Host(window.app_handle().clone());
        for watch in notifier.watches(window.label()) {
            if watch.name.starts_with("host.") {
                continue;
            }
            if let Err(error) = host.page(&window, "status.watch", watch.params(), None) {
                log(
                    &window,
                    &format!("rewatch {}: {}", watch.name, error.message),
                );
            }
        }
        #[cfg(feature = "diagnostics")]
        if notifier.transcribed(window.label()) {
            let mut params = Map::new();
            params.insert("on".into(), Value::Bool(true));
            if let Err(error) = host.page(&window, "diagnostics.transcript", params, None) {
                log(
                    &window,
                    &format!("rewatch diagnostics.log: {}", error.message),
                );
            }
        }
    });
}

/// When the window closes, ends the watches and the requests sent to the documents of the window and removes the state
/// record of the window.
pub(crate) fn window_closed(window: &Window) {
    // A diagnostic hold of the window ends with it (docs/spec/endpoint.md).
    #[cfg(feature = "diagnostics")]
    crate::diagnostics::end_window_holds(window.label());
    let state = window.state::<Exposure>();
    let main = window.label().to_string();
    // Every watch of the window ends with the window, which produced its values (docs/spec/exposure.md#methods).
    if let Some(endpoint) = state.endpoint.get() {
        endpoint.notifier().ended(&main, None, "window-closed");
    }
    // The dialogs that the window and its pages asked for end as cancelled (docs/spec/exposure.md#dialogs).
    hold_page_dialogs(window, false);
    window
        .state::<crate::dialog::Dialogs>()
        .watched(&main, false);
    let surfaces = format!("surface-{main}-");
    state
        .relay
        .abandon_matching(|target| target == main || target.starts_with(&surfaces));
    state
        .reported
        .lock()
        // default: a lock that a panicking thread poisoned still holds the record of the values sent, and the record of
        // the closed window is removed from it; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&main);
}

/// Called when the window list may have changed. Sends the windows.list result to each window that watches
/// host.windows. The window list locks the window registry, so it is read on a separate thread.
pub(crate) fn windows_changed(app: &AppHandle) {
    let app = app.clone();
    crate::routine::spawn_named("windows-changed", move || {
        let Some(notifier) = app
            .state::<Exposure>()
            .endpoint
            .get()
            .map(Endpoint::notifier)
        else {
            return;
        };
        let list = match windows::list(&app) {
            Ok(list) => list,
            Err(error) => {
                log_error("host.windows", error);
                return;
            }
        };
        let Some(entries) = list.as_array().cloned() else {
            log_error(
                "host.windows",
                format!("the window list is not an array: {list}"),
            );
            return;
        };
        for entry in entries {
            let Some(window) = entry["window"].as_str() else {
                continue;
            };
            if notifier.watched(window, "host.windows") {
                match raw(&list) {
                    Ok(text) => notifier.changed(window, "host.windows", None, &text),
                    Err(error) => log_error("host.windows change", error.message),
                }
            }
        }
    });
}

/// Sends the value of host.log to the connections that watch it. A write of the endpoint can wait for a connection, so the publisher of
/// the notices, which runs on its own thread, is the caller.
pub(crate) fn log_notice_changed(app: &AppHandle, notice: &crate::debug_follow::LogNotice) {
    let Some(notifier) = app
        .state::<Exposure>()
        .endpoint
        .get()
        .map(Endpoint::notifier)
    else {
        log_error("host.log change", "the endpoint is not started");
        return;
    };
    match raw(&json!(notice)) {
        Ok(text) => notifier.notify_watchers("host.log", &text),
        Err(error) => log_error("host.log change", error.message),
    }
}

/// Starts the dialog holds of the application as the start of the host does. The host tests call it to manage the states that
/// the closing of a window reads.
#[cfg(feature = "host-test")]
pub fn hold_dialogs_for_test(app: &AppHandle) {
    hold_dialogs(app);
}

/// Holds the dialogs of the windows whose host.dialog a client watches. A changed value is sent to the watching
/// connections by one thread in the order of the changes, because a write of the endpoint can wait for a connection
/// (docs/spec/exposure.md#dialogs). It is called before endpoint.json is written.
pub(crate) fn hold_dialogs(app: &AppHandle) {
    let (send, receive) = mpsc::channel::<(String, Value)>();
    let notifying = app.clone();
    crate::routine::spawn_named("dialog-watch", move || {
        for (window, value) in receive {
            let Some(notifier) = notifying
                .state::<Exposure>()
                .endpoint
                .get()
                .map(Endpoint::notifier)
            else {
                log_error("host.dialog change", "the endpoint is not started");
                continue;
            };
            match raw(&value) {
                Ok(text) => notifier.changed(&window, "host.dialog", None, &text),
                Err(error) => log_error("host.dialog change", error.message),
            }
        }
    });
    let send = Mutex::new(send);
    app.manage(PageHolds::default());
    app.manage(crate::dialog::Dialogs::new(move |window, value| {
        let sender = send.lock();
        // default: a lock that a panicking thread poisoned still holds the sender, which has no state a panic can leave
        // inconsistent; the panic hook records the panic.
        let sender = sender.unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = sender.send((window.to_string(), value)) {
            log_error("host.dialog change", error);
        }
    }));
}

/// The native holds of the dialogs of the pages of the windows whose host.dialog a client watches, by window. They are read
/// and changed only on the main thread.
#[derive(Default)]
struct PageHolds(Mutex<HashMap<String, platform::Handle>>);

/// Holds (on) or releases the dialogs of the pages of window: while held, the open panel of a file input and the place of a
/// download of a page are requests of host.dialog (docs/spec/exposure.md#dialogs). The release does not use the window, so
/// it runs also after the window closed.
fn hold_page_dialogs(window: &Window, on: bool) {
    let app = window.app_handle().clone();
    let label = window.label().to_string();
    let platform = match platform::current() {
        Ok(platform) => platform,
        Err(error) => return log_error("dialog hold", error),
    };
    if !on {
        let result = on_main(window, move || {
            let holds = app.state::<PageHolds>();
            let hold = holds
                .0
                .lock()
                // default: a lock that a panicking thread poisoned still holds the holds, each of which is added or
                // removed whole; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&label);
            if let Some(hold) = hold {
                platform.release_dialogs(hold);
            }
            Ok(())
        });
        if let Err(error) = result {
            log_error("dialog release", error);
        }
        return;
    }
    let asker = window.clone();
    let result = with_native_owner(window, move |owner| {
        let holds = app.state::<PageHolds>();
        // default: a lock that a panicking thread poisoned still holds the holds, each of which is added or removed whole;
        // the panic hook records the panic.
        let mut holds = holds.0.lock().unwrap_or_else(PoisonError::into_inner);
        if holds.contains_key(&label) {
            return Ok(());
        }
        let hold = platform.hold_dialogs(
            owner,
            Box::new(move |number, fields| {
                let asker = asker.clone();
                crate::routine::spawn_named("dialog-request", move || {
                    page_dialog(&asker, number, &fields)
                });
            }),
        )?;
        holds.insert(label, hold);
        Ok(())
    });
    if let Err(error) = result {
        log_error("dialog hold", error);
    }
}

/// Holds the request number of a page of window, whose fields the native layer gives, and applies its answer to the page.
fn page_dialog(window: &Window, number: u64, fields: &str) {
    let applying = window.clone();
    let apply = move |paths: Option<Vec<String>>| -> Result<(), String> {
        let platform = platform::current()?;
        let (send, receive) = mpsc::sync_channel::<Result<(), String>>(1);
        let cancel = paths.is_none();
        on_main(&applying, move || {
            platform.answer_dialog(
                number,
                // default: a cancel has no paths; the native layer reads the cancel from its own argument.
                paths.unwrap_or_default(),
                cancel,
                Box::new(move |result| {
                    // The native layer answers once, so the channel is not full; a send fails only when the request
                    // ended with a panic, which the panic hook records.
                    if let Err(error) = send.try_send(result) {
                        log_error("dialog applied", error);
                    }
                }),
            );
            Ok(())
        })?;
        receive
            .recv()
            .map_err(|_| format!("dialog: request {number} ended without its end"))?
    };
    match serde_json::from_str::<crate::dialog::Request>(fields) {
        Ok(request) => {
            window
                .state::<crate::dialog::Dialogs>()
                .hold(window.label(), request, apply)
        }
        Err(error) => {
            log_error("dialog request", format!("{fields}: {error}"));
            if let Err(error) = apply(None) {
                log_error("dialog cancel", error);
            }
        }
    }
}

/// Installs the watch of host.buttons. A changed value is sent to the watching connections by one thread in the order
/// received. A write of the endpoint can wait for a connection, so it is not sent from the main thread. It is called
/// before endpoint.json is written on the main thread (docs/spec/exposure.md#host-entries).
pub(crate) fn watch_buttons(app: &AppHandle) -> Result<(), String> {
    let (send, receive) = mpsc::channel::<Value>();
    let notifying = app.clone();
    crate::routine::spawn_named("button-watch", move || {
        for value in receive {
            let Some(notifier) = notifying
                .state::<Exposure>()
                .endpoint
                .get()
                .map(Endpoint::notifier)
            else {
                log_error("host.buttons change", "the endpoint is not started");
                continue;
            };
            match raw(&value) {
                Ok(text) => notifier.notify_watchers("host.buttons", &text),
                Err(error) => log_error("host.buttons change", error.message),
            }
        }
    });
    let send = Mutex::new(send);
    app.manage(crate::buttons::Buttons::new(move |value| {
        let sender = send.lock();
        // default: a lock that a panicking thread poisoned still holds the sender, which has no state a panic can leave
        // inconsistent; the panic hook records the panic.
        let sender = sender.unwrap_or_else(PoisonError::into_inner);
        let sent = sender.send(value).map_err(|error| error.to_string());
        if let Err(error) = sent {
            log_error("host.buttons change", error);
        }
    }));
    let reporting = app.clone();
    platform::current()?
        .watch_buttons(Box::new(move |mask| {
            reporting.state::<crate::buttons::Buttons>().report(mask)
        }))
        .map_err(|error| format!("mouse buttons: {error}"))
}

/// The current value of host.sidecars.
/// The value of the host status name of window for the debug view: `host.window`, `host.sidecars` or `host.screens`
/// (docs/spec/debug.md).
pub(crate) fn host_status(window: &Window, name: &str) -> Result<Value, String> {
    match name {
        "host.window" => window_status(window).map_err(|failure| failure.message),
        "host.sidecars" => Ok(sidecars_status(window.app_handle())),
        "host.screens" => {
            let platform = platform::current()?;
            on_main(window, move || platform.screens())
        }
        other => Err(format!(
            "debug: {other} is not a host status of the debug view"
        )),
    }
}

fn sidecars_status(app: &AppHandle) -> Value {
    let sidecars = app.state::<crate::sidecars::WindowSidecars>();
    json!(sidecars.status())
}

/// Enqueues an immutable application-wide sidecar status without reading the window registry.
pub(crate) fn sidecars_status_changed(app: &AppHandle, value: crate::sidecars::SidecarStatus) {
    let Some(notifier) = app
        .state::<Exposure>()
        .endpoint
        .get()
        .map(Endpoint::notifier)
    else {
        return;
    };
    match raw(&json!(value)) {
        Ok(text) => notifier.notify_watchers("host.sidecars", &text),
        Err(error) => log_error("host.sidecars change", error.message),
    }
}

/// Refreshes window UI outside the sidecar state lock.
pub(crate) fn sidecars_changed(app: &AppHandle) {
    let app = app.clone();
    crate::routine::spawn_named("sidecars-changed", move || windows::notify_sidecars(&app));
}

/// Called when the host.window value of a window may have changed. If a connection watches it, the value is calculated
/// and sent when it differs from the value sent last. Native values are read on the main thread, so the calculation
/// runs on a separate thread. That thread is one for the application and starts with the first watched change: a change
/// can arrive on every frame of a region, and each read waits for the main thread, so a thread for each change would
/// pile up while the main thread is busy, and a read that began earlier could send its older value last.
pub(crate) fn window_changed(window: &Window) {
    let state = window.state::<Exposure>();
    let watched = state
        .endpoint
        .get()
        .is_some_and(|endpoint| endpoint.notifier().watched(window.label(), "host.window"));
    if !watched {
        trace_window_notify(window.label(), &WindowNotify::Unwatched);
        return;
    }
    state
        .window_reads
        .get_or_init(|| LatestWork::new("window-status", |window| send_window_status(&window)))
        .ask(window.label(), window.clone());
}

/// Reads host.window of a window and sends the value when it differs from the value sent last.
fn send_window_status(window: &Window) {
    let value = match window_status(window) {
        Ok(value) => value,
        // A failed read is logged, including the read of a window that closed before its state was read.
        Err(error) => {
            log_error("host.window", error.message);
            return;
        }
    };
    let state = window.state::<Exposure>();
    let Some(endpoint) = state.endpoint.get() else {
        return;
    };
    let decision = {
        let mut reported = state
            .reported
            .lock()
            // default: a lock that a panicking thread poisoned still holds the record of the values sent, which decides
            // whether the value is sent; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        // The watch is read under the lock of the record. A watch that ends before this read clears the record after
        // this decision, so the next watch receives the next value.
        let watched = endpoint.notifier().watched(window.label(), "host.window");
        decide_window_notify(&mut reported, window.label(), watched, &value)
    };
    trace_window_notify(window.label(), &decision);
    if let WindowNotify::Sent(value) = decision {
        match raw(&value) {
            Ok(text) => endpoint
                .notifier()
                .changed(window.label(), "host.window", None, &text),
            Err(error) => log_error("host.window change", error.message),
        }
    }
}

/// One thread that runs work for the keys that asked for it, one run at a time. A key that asks again before its run begins
/// replaces its earlier request, so a run starts after the last request of a key and no older request runs after it. Dropping
/// it ends the thread after the run in progress.
pub(crate) struct LatestWork<T> {
    shared: Arc<(Mutex<LatestRequests<T>>, Condvar)>,
}

struct LatestRequests<T> {
    asked: HashMap<String, T>,
    stopped: bool,
}

impl<T: Send + 'static> LatestWork<T> {
    pub(crate) fn new(name: &str, mut run: impl FnMut(T) + Send + 'static) -> Self {
        let shared = Arc::new((
            Mutex::new(LatestRequests {
                asked: HashMap::new(),
                stopped: false,
            }),
            Condvar::new(),
        ));
        let worker = Arc::clone(&shared);
        crate::routine::spawn_named(name, move || {
            loop {
                let asked = {
                    let (lock, wake) = &*worker;
                    // default: a lock that a panicking thread poisoned still holds the requests, which the thread
                    // takes; the panic hook records the panic.
                    let mut requests = lock.lock().unwrap_or_else(PoisonError::into_inner);
                    while requests.asked.is_empty() && !requests.stopped {
                        // default: a wait that a poisoned lock ends still returns the guard of the requests, which the
                        // thread takes; the panic hook records the panic.
                        requests = wake.wait(requests).unwrap_or_else(PoisonError::into_inner);
                    }
                    if requests.stopped {
                        return;
                    }
                    std::mem::take(&mut requests.asked)
                };
                for value in asked.into_values() {
                    run(value);
                }
            }
        });
        Self { shared }
    }

    pub(crate) fn ask(&self, key: &str, value: T) {
        let (lock, wake) = &*self.shared;
        // default: a lock that a panicking thread poisoned still holds the requests, and this one is added to them; the
        // panic hook records the panic.
        let mut requests = lock.lock().unwrap_or_else(PoisonError::into_inner);
        requests.asked.insert(key.to_string(), value);
        wake.notify_one();
    }
}

impl<T> Drop for LatestWork<T> {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        // default: a lock that a panicking thread poisoned still holds the requests, and only the stop is set; the
        // panic hook records the panic.
        lock.lock().unwrap_or_else(PoisonError::into_inner).stopped = true;
        wake.notify_one();
    }
}

/// The decision of one host.window notification for a window.
#[derive(Debug, PartialEq)]
pub(crate) enum WindowNotify {
    /// The value differs from the value sent last, and it is sent to the watching connections.
    Sent(Value),
    /// The value equals the value sent last, so nothing is sent.
    Unchanged,
    /// No connection watches host.window of the window, so nothing is sent and the record of the window is kept.
    Unwatched,
}

/// Decides whether the value of host.window of a window is sent. reported holds the value sent last for each window.
/// A value is sent when a connection watches the window and the value differs from the value sent last, and the sent
/// value is recorded.
pub(crate) fn decide_window_notify(
    reported: &mut HashMap<String, Value>,
    window: &str,
    watched: bool,
    value: &Value,
) -> WindowNotify {
    if !watched {
        return WindowNotify::Unwatched;
    }
    if reported.get(window) == Some(value) {
        return WindowNotify::Unchanged;
    }
    reported.insert(window.to_string(), value.clone());
    WindowNotify::Sent(value.clone())
}

/// Removes the value sent last for a window. It is called when the last connection that watches host.window of the window
/// stops watching, so that the next watch receives the value of the next change.
pub(crate) fn forget_window_notify(reported: &mut HashMap<String, Value>, window: &str) {
    reported.remove(window);
}

/// Stores the decision of a host.window notification as the trace event `host.trace.status.notify`.
fn trace_window_notify(window: &str, decision: &WindowNotify) {
    let decision = match decision {
        WindowNotify::Sent(_) => "sent",
        WindowNotify::Unchanged => "unchanged",
        WindowNotify::Unwatched => "unwatched",
    };
    emit_host(
        Level::Debug,
        "host.trace.status.notify",
        json!({"status": "host.window", "window": window, "decision": decision}),
    );
}

/// Called when the last connection stops watching host.window of a window: the record of the value sent last for the
/// window is removed.
pub(crate) fn window_unwatched(app: &AppHandle, window: &str) {
    let exposure = app.state::<Exposure>();
    let mut reported = exposure
        .reported
        .lock()
        // default: a lock that a panicking thread poisoned still holds the record of the value sent last for the
        // window, which this call removes; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    forget_window_notify(&mut reported, window);
}

#[cfg(test)]
#[path = "exposure_webviews_test.rs"]
mod webviews_test;

#[cfg(test)]
#[path = "window_page_process_test.rs"]
mod window_page_process_test;

#[cfg(test)]
#[path = "exposure_status_test.rs"]
mod status_test;

#[cfg(test)]
#[path = "exposure_settled_test.rs"]
mod settled_test;

fn internal(error: impl ToString) -> Failure {
    Failure::new(-32603, error.to_string())
}

/// Returns the surface id that the registry names for a native surface view. A view without a registered surface fails
/// with an error that names the view address, which is the `view` of the window facts that locates the view.
pub fn registered_surface(
    named: &HashMap<platform::Handle, String>,
    view: platform::Handle,
) -> Result<&String, String> {
    named
        .get(&view)
        .ok_or_else(|| format!("unregistered native surface {view}"))
}

/// Converts the failure of an operation that wrote the native address of a window into an error with code. A window
/// that closed before the main-thread step of the operation is the same as a window that does not exist.
pub fn native_failure(window: &str, code: i64) -> impl Fn(NativeFailure) -> Failure + '_ {
    move |failure| match failure {
        NativeFailure::Closed => missing_window(window),
        NativeFailure::Failed(error) => Failure::new(code, error),
    }
}

// Called only by the endpoint worker's native menu exposure, never on the UI
// thread. The ports are the platform's existing UI queue and menu operation.
// Native actions can synchronously reenter application lifecycle callbacks.
// The platform queue runs after the framework callback has released its locks;
// posting a framework task here would hold those locks through sendAction.
fn menu_select_from_worker(
    menu: String,
    title: String,
    enqueue_ui: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), String>,
    select: impl FnOnce(String, String) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    enqueue_ui(Box::new(move || {
        if let Err(mpsc::SendError(Err(error))) = tx.send(select(menu, title)) {
            log_error("native menu action", error);
        }
    }))?;
    rx.recv().map_err(|error| error.to_string())?
}

#[cfg(test)]
#[path = "exposure_menu_executor_test.rs"]
mod menu_executor_tests;

/// Runs work on the main thread and waits for the result.
pub fn on_main<T: Send + 'static>(
    window: &Window,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    app_on_main(window.app_handle(), work)
}

/// Runs work on the main thread and waits for the result. When it is called on the main thread, it runs at once.
pub(crate) fn app_on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    app.post(move || {
        match tx.send(work()) {
            Ok(()) => {}
            // A failure after the request ended was not reported by that request, so it is left as an error line.
            Err(mpsc::SendError(Err(error))) => log_error("main-thread work", error),
            Err(mpsc::SendError(Ok(_))) => crate::application_log::log_info(
                "exposure",
                "main-thread result arrived after its request ended",
            ),
        }
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// Returns the main WebView through the AppKit main-thread executor.
///
/// The Tauri endpoint worker and the asynchronous commands cannot look up the WebView registry of a window directly. On
/// macOS the registry holds native WebKit objects, so even a read-only lookup runs on the main thread.
pub(crate) fn root_view_on_main(window: &Window) -> Result<Webview, String> {
    let target = window.clone();
    on_main(window, move || {
        crate::windows::root_view(&target).ok_or_else(|| "the main webview is gone".into())
    })
}

/// Receives the result of a webview task. When the webview is destroyed and discards the task without running it, the
/// sender disappears without a result, so the value is None. An error that the task sent is returned as it is.
pub fn received<T>(rx: &mpsc::Receiver<Result<T, String>>) -> Result<Option<T>, String> {
    match rx.recv() {
        Ok(result) => result.map(Some),
        Err(_) => Ok(None),
    }
}

/// Runs work with the native view of a webview. It is None when a closing webview does not run the task.
fn with_view_if_present<T: Send + 'static>(
    webview: &Webview,
    work: impl FnOnce(&crate::framework::PlatformWebview) -> Result<T, String> + Send + 'static,
) -> Result<Option<T>, String> {
    let (tx, rx) = mpsc::channel();
    webview
        .with_webview(move |view| {
            match tx.send(work(&view)) {
                Ok(()) => {}
                // A failure after the request ended was not reported by that request, so it is left as an error line.
                Err(mpsc::SendError(Err(error))) => log_error("webview work", error),
                Err(mpsc::SendError(Ok(_))) => crate::application_log::log_info(
                    "exposure",
                    "webview result arrived after its request ended",
                ),
            }
        })
        .map_err(|e| e.to_string())?;
    received(&rx)
}

/// Runs work with the native view of a webview and waits for the result.
pub(crate) fn with_view<T: Send + 'static>(
    webview: &Webview,
    work: impl FnOnce(&crate::framework::PlatformWebview) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    webview
        .with_webview(move |view| {
            match tx.send(work(&view)) {
                Ok(()) => {}
                // A failure after the request ended was not reported by that request, so it is left as an error line.
                Err(mpsc::SendError(Err(error))) => log_error("webview work", error),
                Err(mpsc::SendError(Ok(_))) => crate::application_log::log_info(
                    "exposure",
                    "webview result arrived after its request ended",
                ),
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// Reads the WebContent processes of the page and of the document web views of a window for the sampler of the performance
/// trace. It reads the window status, which runs on the main thread, so it is called from a thread that is not the main thread.
pub(crate) fn window_processes(
    window: &Window,
) -> Result<crate::performance::WindowProcesses, String> {
    let data = window_data(window)?;
    let documents = data.documents.names();
    let platform = platform::current()?;
    let (facts, ()) = with_native_owner_facts(window, move |handle| {
        Ok((platform.window_facts_begin(handle)?, ()))
    })
    .map_err(|failure| match failure {
        NativeFailure::Closed => "project window is closed".to_string(),
        NativeFailure::Failed(error) => error,
    })?;
    let page = window_page_process(&facts, window.app_handle().framework().main_page())?;
    let webviews = facts["webviews"]
        .as_array()
        .ok_or("window facts have no webviews")?;
    let mut document_processes = Vec::new();
    for view in webviews {
        let handle = view["view"].as_u64().ok_or("a webview fact has no view")? as platform::Handle;
        if let Some((surface, document)) = documents.get(&handle) {
            let process = view["process"]
                .as_u64()
                .ok_or("a document webview fact has no process")?;
            document_processes.push(crate::performance::DocumentProcess {
                surface: surface.clone(),
                document: document.clone(),
                process: process as u32,
            });
        }
    }
    Ok(crate::performance::WindowProcesses {
        page,
        documents: document_processes,
    })
}

/// Reads the refresh rate of the display that shows the window now, the refreshRate of the window status; it is None when
/// the window is on no screen. A drag step is paced by it, so it is read at each step; only the diagnostic drag reads it.
#[cfg(feature = "diagnostics")]
pub(crate) fn window_refresh_rate(window: &Window) -> Result<Option<u64>, String> {
    // The step of a drag reads the rate at every step on the main thread, so it reads the rate alone: the facts of the window also
    // ask the window server for the order of the window, which holds the main thread for milliseconds.
    let platform = platform::current()?;
    with_native_owner(window, move |handle| platform.window_refresh_rate(handle)).map_err(
        |failure| match failure {
            NativeFailure::Closed => "project window is closed".to_string(),
            NativeFailure::Failed(error) => error,
        },
    )
}

/// Returns at the next refresh of the display of the window with that refresh, `(target, callback)`: the time of the refresh
/// after it that the native library reports with the refresh, and the capture clock time read in the callback of the refresh on
/// the main thread, so a late step of a drag tells a late refresh from a late callback and a late send after the callback. A
/// window on no screen returns its error. It is called from a thread that is not the main thread.
#[cfg(feature = "diagnostics")]
pub(crate) fn window_after_refresh(window: &Window) -> Result<(f64, f64), String> {
    let platform = platform::current()?;
    let (refreshed, wait) = mpsc::channel();
    with_native_owner(window, move |handle| {
        platform.after_refresh(
            handle,
            Box::new(move |result| {
                let paced = result
                    .and_then(|target| platform.capture_clock().map(|callback| (target, callback)));
                match refreshed.send(paced) {
                    Ok(()) => {}
                    Err(error) => log_error("drag refresh wait", error),
                }
            }),
        )
    })
    .map_err(|failure| match failure {
        NativeFailure::Closed => "project window is closed".to_string(),
        NativeFailure::Failed(error) => error,
    })?;
    wait.recv()
        .map_err(|error| format!("drag refresh wait: {error}"))?
}

/// Calculates the host.window value of a window. It is called from a thread that is not the main thread.
/// The first responder of the window as host.window reports it, without its class: `{owner, surface, document}`.
pub(crate) fn window_responder(window: &Window) -> Result<Value, String> {
    let status = window_status(window).map_err(|error| error.message)?;
    let responder = &status["responder"];
    Ok(
        json!({"owner": responder["owner"], "surface": responder["surface"], "document": responder["document"]}),
    )
}

/// The first responder of host.window: the class of the responder view, the web view that holds it (0 for a view outside the
/// web views), the surface host that contains it (0 for none) and whether it is the main web view, read against the surface
/// hosts, the documents and the modal web view of the window.
fn responder_of(
    class: &str,
    owner: platform::Handle,
    container: platform::Handle,
    main: bool,
    named: &HashMap<platform::Handle, String>,
    documents: &HashMap<platform::Handle, crate::documents::Key>,
    modal_view: Option<platform::Handle>,
) -> Value {
    let surface = if container == 0 {
        None
    } else {
        named.get(&container).cloned()
    };
    if owner == 0 {
        json!({"class": class, "owner": "native", "surface": surface, "document": null})
    } else if let Some((surface, document)) = documents.get(&owner) {
        if document == crate::documents::VIEW_NAME {
            // The view of a view surface is the document "" of its surface, and its responder is the owner surface
            // (docs/spec/exposure.md#keyboard-focus).
            json!({"class": class, "owner": "surface", "surface": surface, "document": null})
        } else {
            json!({"class": class, "owner": "document", "surface": surface, "document": document})
        }
    } else if surface.is_some() {
        json!({"class": class, "owner": "surface", "surface": surface, "document": null})
    } else if modal_view == Some(owner) {
        json!({"class": class, "owner": "modal", "surface": null, "document": null})
    } else if main {
        json!({"class": class, "owner": "workbench", "surface": null, "document": null})
    } else {
        json!({"class": class, "owner": "webview", "surface": null, "document": null})
    }
}

/// Returns the web view counts of host.window from the native window facts.
fn window_webview_counts(facts: &Value) -> Result<(u64, u64), Failure> {
    let count = |name: &str| {
        facts[name]
            .as_u64()
            .ok_or_else(|| internal(format!("window facts missing {name}")))
    };
    Ok((count("appDomWebviews")?, count("documentWebviews")?))
}

/// Returns the order of an open modal in host.window from the number of native surfaces and the number of web views.
fn modal_order(native_surfaces: usize, webviews: usize) -> usize {
    // The orders of native surfaces and of web views are indexes of two lists, and the modal is attached above both, so
    // its order is above every index of either list.
    native_surfaces + webviews
}

/// Returns the host.window row of the web view at drawing order `order` from its native facts.
/// The host.window entry of the document web view `document` of `surface` at `order`.
fn window_document(
    surface: &str,
    document: &str,
    order: usize,
    view: &Value,
) -> Result<Value, Failure> {
    let hidden = view["hidden"]
        .as_bool()
        .ok_or_else(|| internal("webview facts missing hidden"))?;
    let focused = view["focused"]
        .as_bool()
        .ok_or_else(|| internal("webview facts missing focused"))?;
    let process = view["process"]
        .as_i64()
        .ok_or_else(|| internal("webview facts missing process"))?;
    // A document web view that the host blurs while a dialog is open carries the native blur filter.
    let blurred = view["blurred"]
        .as_bool()
        .ok_or_else(|| internal("webview facts missing blurred"))?;
    let frame =
        json!({"x": view["x"], "y": view["y"], "width": view["width"], "height": view["height"]});
    Ok(
        json!({"surface": surface, "document": document, "frame": frame,
        "visible": !hidden, "focused": focused, "order": order, "process": process, "blurred": blurred}),
    )
}

fn window_webview_row(order: usize, view: &Value) -> Result<Value, Failure> {
    let flag = |name: &str| {
        view[name].as_bool().ok_or_else(|| {
            internal(format!(
                "webview facts missing {name} at index {order}: {view}"
            ))
        })
    };
    let rect =
        json!({"x": view["x"], "y": view["y"], "width": view["width"], "height": view["height"]});
    Ok(
        json!({"frame": rect, "main": flag("main")?, "document": flag("document")?,
        "visible": !flag("hidden")?, "focused": flag("focused")?, "order": order}),
    )
}

/// Returns the host.window entry of the image region key from the native facts text of the region and the state that
/// the host holds for it.
pub(crate) fn window_region(
    images: &crate::images::Images,
    key: (String, String),
    text: &str,
) -> Result<Value, String> {
    let presented = images.presented_frame(&key);
    let mut region: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    // presented is the size of the presented image with the identity of the frame that the host marked presented;
    // null while no frame of the current raster is presented.
    region["presented"] = match (region["presented"].take(), presented) {
        (Value::Object(mut size), Some(frame)) => {
            size.insert("generation".into(), json!(frame.generation));
            size.insert("raster".into(), json!(frame.raster));
            size.insert("sequence".into(), json!(frame.sequence));
            Value::Object(size)
        }
        _ => Value::Null,
    };
    // drawing is the drawing state that the host last sent the supplier
    // (docs/spec/native-surfaces.md#image-regions).
    region["drawing"] = Value::Bool(images.sent_drawing(&key));
    region["presentedFrames"] = json!(
        images
            .presented_frames(&key)
            .map_err(|error| format!("image {}/{}: {error}", key.0, key.1))?
    );
    let (surface, name) = key;
    region["surface"] = Value::String(surface);
    region["name"] = Value::String(name);
    Ok(region)
}

/// The frame counters of host.window. A host that draws the workbench of the window counts them through the frame reports of
/// that workbench (U7). When WebKit draws the workbench in a main page, the host counts neither its frames nor the command
/// buffers that WebKit commits for it, so frames, commandBuffers and settled are null.
fn window_frame_counters(window: &Window) -> serde_json::Map<String, Value> {
    let counters = window.frames().map(|frames| frames.counters());
    serde_json::Map::from_iter([
        ("frames".to_string(), json!(counters.map(|c| c.frames))),
        (
            "commandBuffers".to_string(),
            json!(counters.map(|c| c.command_buffers)),
        ),
        ("settled".to_string(), json!(counters.map(|c| c.settled))),
    ])
}

// Native evidence is mandatory; retain the object and decimal string exactly.
/// The WebContent processes without a page of the window facts, `[{pid, ending}]`, or null when the facts of the platform do not
/// report them; a member of another shape is refused.
fn window_pageless_processes(facts: &Value) -> Result<Value, String> {
    let rows = match facts.get("pagelessProcesses") {
        None | Some(Value::Null) => return Ok(Value::Null),
        Some(rows) => rows,
    };
    let list = rows
        .as_array()
        .ok_or("window facts have a pagelessProcesses that is not an array")?;
    for row in list {
        let pid = row["pid"].as_i64().filter(|pid| *pid > 0);
        if pid.is_none() || !row["ending"].is_boolean() {
            return Err(format!(
                "window facts have an invalid pageless process {row}"
            ));
        }
    }
    Ok(rows.clone())
}

/// The cursor that the application set for the virtual key window: its name, or null when the window is not the virtual key
/// window, no cursor was set or the platform does not report it.
/// Returns the pageProcess of host.window and of the sampler from the native window facts: the WebContent process of the main
/// web view, 0 before it has one, and None for a window without a main page, whose page the sampler does not read. Facts without
/// it are refused.
fn window_page_process(facts: &Value, main_page: bool) -> Result<Option<u32>, String> {
    let process = match facts.get("pageProcess") {
        Some(Value::Number(process)) => process.as_u64(),
        _ => None,
    }
    .ok_or("window facts missing pageProcess")?;
    let process = u32::try_from(process).map_err(|_| {
        format!("window facts have the page process {process}, which is no process id")
    })?;
    Ok(main_page.then_some(process))
}

/// Gives the reply of the main page of the window in window coordinates with place, which adds the place of the main web view
/// that the native window facts read now (docs/spec/exposure.md#methods).
fn main_page_in_window(
    window: &Window,
    method: &str,
    reply: &RawValue,
    place: impl FnOnce(Value, &Value) -> Result<Value, String>,
) -> Result<Box<RawValue>, Failure> {
    let answer: Value = serde_json::from_str(reply.get())
        .map_err(|error| internal(format!("page {method}: {error}")))?;
    let platform = platform::current().map_err(internal)?;
    let (facts, ()) = with_native_owner_facts(window, move |handle| {
        Ok((platform.window_facts_begin(handle)?, ()))
    })
    .map_err(native_failure(window.label(), -32603))?;
    raw(&place(answer, &facts).map_err(internal)?)
}

/// The place of the main web view in the window facts. The main page answers in the coordinates of its own page, and it cannot
/// read where its web view lies in the window: on Linux the main web view lies below the menu bar of the window.
fn main_webview_origin(facts: &Value) -> Result<(f64, f64), String> {
    let main = facts["webviews"]
        .as_array()
        .ok_or("window facts missing webviews")?
        .iter()
        .find(|view| view["main"] == Value::Bool(true))
        .ok_or("window facts list no main web view")?;
    let (Some(x), Some(y)) = (main["x"].as_f64(), main["y"].as_f64()) else {
        return Err(format!(
            "the main web view of the window facts has no place: {main}"
        ));
    };
    Ok((x, y))
}

/// Adds the place of the main web view in the window facts to the document origin of the element.rect reply of the main
/// page.
fn element_rect_in_window(mut rect: Value, facts: &Value) -> Result<Value, String> {
    let document = rect
        .get("document")
        .and_then(|document| Some((document.get("x")?.as_f64()?, document.get("y")?.as_f64()?)))
        .ok_or("page element.rect has no document origin")?;
    let (x, y) = main_webview_origin(facts)?;
    rect["document"] = json!({"x": document.0 + x, "y": document.1 + y});
    Ok(rect)
}

/// Adds the place of the main web view in the window facts to the x and y of the rect of each item and of the frame of each
/// node and group card of the layout of the exposure.snapshot reply of the main page (docs/spec/exposure.md#window-snapshot).
fn snapshot_in_window(mut snapshot: Value, facts: &Value) -> Result<Value, String> {
    let (x, y) = main_webview_origin(facts)?;
    let groups = match snapshot.get_mut("groups") {
        Some(Value::Array(groups)) => groups,
        groups => {
            return Err(format!(
                "page exposure.snapshot groups is {}, not an array of objects",
                groups.map_or(Value::Null, |groups| groups.clone())
            ));
        }
    };
    for group in groups {
        // default: a group without the owner core is no group of the main document, and its statuses stay as the page answered.
        if group.get("owner").and_then(Value::as_str) == Some("core") {
            let statuses = match group.get_mut("status") {
                Some(Value::Array(statuses)) => statuses,
                statuses => {
                    return Err(format!(
                        "page exposure.snapshot group status is {}, not an array of objects",
                        statuses.map_or(Value::Null, |statuses| statuses.clone())
                    ));
                }
            };
            for status in statuses {
                if status.get("name").and_then(Value::as_str) != Some("core.surfaces") {
                    continue;
                }
                // default: a status entry whose read failed has an error and no value, which the host passes on.
                if let Some(value) = status.get_mut("value") {
                    surface_frames_in_window(value, (x, y))?;
                }
            }
        }
        let entries = match group.get_mut("element") {
            Some(Value::Array(entries)) => entries,
            entries => {
                return Err(format!(
                    "page exposure.snapshot group element is {}, not an array of objects",
                    entries.map_or(Value::Null, |entries| entries.clone())
                ));
            }
        };
        for entry in entries {
            let Some(name) = entry.get("name").and_then(Value::as_str).map(String::from) else {
                return Err(format!(
                    "page exposure.snapshot element entry has no name: {}",
                    // default: the error message shows a missing name as null, the value that a present null name shows.
                    entry.get("name").unwrap_or(&Value::Null)
                ));
            };
            let Some(Value::Array(items)) = entry.get_mut("items") else {
                return Err(format!(
                    "page exposure.snapshot element {name} has no items"
                ));
            };
            for item in items {
                let Some(rect) = item.get_mut("rect").and_then(Value::as_object_mut) else {
                    return Err(format!(
                        "page exposure.snapshot element {name} has an item without a rect origin"
                    ));
                };
                let (Some(left), Some(top)) = (
                    rect.get("x").and_then(Value::as_f64),
                    rect.get("y").and_then(Value::as_f64),
                ) else {
                    return Err(format!(
                        "page exposure.snapshot element {name} has an item without a rect origin"
                    ));
                };
                rect.insert("x".into(), json!(left + x));
                rect.insert("y".into(), json!(top + y));
            }
        }
    }
    let Some(layout) = snapshot.get_mut("layout") else {
        return Err("page exposure.snapshot has no layout".to_string());
    };
    layout_in_window(layout, (x, y))?;
    Ok(snapshot)
}

/// Adds origin to the x and y of the frame of each split, content card and group card of the layout of an exposure.snapshot reply
/// of the main page, and of each group card of its groups. A window that shows no space has the layout null.
fn layout_in_window(layout: &mut Value, origin: (f64, f64)) -> Result<(), String> {
    if layout.is_null() {
        return Ok(());
    }
    if !layout.is_object() {
        return Err(format!(
            "page exposure.snapshot layout is {layout}, not an object"
        ));
    }
    let Some(root) = layout.get_mut("root") else {
        return Err("page exposure.snapshot layout has no root".to_string());
    };
    // default: a space without a content card has the root null.
    if !root.is_null() {
        layout_node_in_window(root, origin)?;
    }
    let groups = match layout.get_mut("groups") {
        Some(Value::Array(groups)) => groups,
        groups => {
            return Err(format!(
                "page exposure.snapshot layout groups is {}, not an array",
                groups.map_or(Value::Null, |groups| groups.clone())
            ));
        }
    };
    for group in groups {
        if !frame_in_window(group, origin) {
            return Err(
                "page exposure.snapshot layout has a group card without a frame origin".to_string(),
            );
        }
    }
    Ok(())
}

/// Adds origin to the frame of the layout node node and of each node inside it: the children of a split and the root of the
/// members of a group card.
fn layout_node_in_window(node: &mut Value, origin: (f64, f64)) -> Result<(), String> {
    if !frame_in_window(node, origin) {
        return Err("page exposure.snapshot layout has a node without a frame origin".to_string());
    }
    if node.get("direction").is_some() {
        let Some(Value::Array(children)) = node.get_mut("children") else {
            return Err("page exposure.snapshot layout has a split without children".to_string());
        };
        for child in children {
            layout_node_in_window(child, origin)?;
        }
    }
    if let Some(group) = node.get_mut("group") {
        match group.get_mut("root") {
            Some(root) if !root.is_null() => return layout_node_in_window(root, origin),
            _ => {
                return Err(
                    "page exposure.snapshot layout has a group card without a root".to_string(),
                );
            }
        }
    }
    Ok(())
}

/// Adds the place of the main web view in the window facts to the x and y of the frame of each card of the reply of the main page
/// to the command name, core.layout.plan or core.layout.apply, and of each card of its proposal
/// (docs/spec/cli.md#planning-an-arrangement).
fn layout_plan_in_window(name: &str, mut plan: Value, facts: &Value) -> Result<Value, String> {
    let origin = main_webview_origin(facts)?;
    if !plan.is_object() {
        return Err(format!("page {name} is {plan}, not an object"));
    }
    card_frames_in_window(&format!("page {name}"), &mut plan, origin)?;
    // default: a plan that is feasible and the result of an apply have no proposal.
    if let Some(proposal) = plan
        .get_mut("proposal")
        .filter(|proposal| !proposal.is_null())
    {
        if !proposal.is_object() {
            return Err(format!("page {name} proposal is {proposal}, not an object"));
        }
        card_frames_in_window(&format!("page {name} proposal"), proposal, origin)?;
    }
    Ok(plan)
}

/// Adds origin to the frame of each card of the cards of plan, which owner names in its errors.
fn card_frames_in_window(owner: &str, plan: &mut Value, origin: (f64, f64)) -> Result<(), String> {
    let Some(Value::Array(cards)) = plan.get_mut("cards") else {
        return Err(format!("{owner} has no cards"));
    };
    for card in cards {
        if !frame_in_window(card, origin) {
            return Err(format!("{owner} has a card without a frame origin"));
        }
    }
    Ok(())
}

/// Adds origin to the x and y of the frame of value and reports whether value is an object whose frame has a numeric x and y.
fn frame_in_window(value: &mut Value, (x, y): (f64, f64)) -> bool {
    let Some(frame) = value.get_mut("frame").and_then(Value::as_object_mut) else {
        return false;
    };
    let (Some(left), Some(top)) = (
        frame.get("x").and_then(Value::as_f64),
        frame.get("y").and_then(Value::as_f64),
    ) else {
        return false;
    };
    frame.insert("x".into(), json!(left + x));
    frame.insert("y".into(), json!(top + y));
    true
}

/// Adds the place of the main web view in the window facts to the declared and applied frames of the value of the status
/// core.surfaces of the main page (docs/spec/exposure.md#plugin-processes).
fn surfaces_in_window(mut value: Value, facts: &Value) -> Result<Value, String> {
    let origin = main_webview_origin(facts)?;
    surface_frames_in_window(&mut value, origin)?;
    Ok(value)
}

/// Adds origin to the x and y of the declared and applied frame of each entry of the value of the status core.surfaces of the
/// main page. A placeholder has no frames and a retained view has them null, so its entry stays as it is.
fn surface_frames_in_window(value: &mut Value, (x, y): (f64, f64)) -> Result<(), String> {
    let Value::Array(entries) = value else {
        return Err(format!(
            "page status core.surfaces is {value}, not an array"
        ));
    };
    for entry in entries {
        let Value::Object(object) = entry else {
            return Err(format!(
                "page status core.surfaces has the entry {entry}, not an object"
            ));
        };
        let surface = match object.get("surface") {
            Some(Value::String(surface)) => surface.clone(),
            // default: the error message names an entry without a surface as null, as one whose surface is null.
            surface => surface.unwrap_or(&Value::Null).to_string(),
        };
        for member in ["declared", "applied"] {
            // default: a placeholder has no frame and a retained view has the frame null.
            let Some(frame) = object.get_mut(member).filter(|frame| !frame.is_null()) else {
                continue;
            };
            let origin = frame.as_object_mut().and_then(|frame| {
                let left = frame.get("x").and_then(Value::as_f64)?;
                let top = frame.get("y").and_then(Value::as_f64)?;
                Some((frame, left, top))
            });
            let Some((frame, left, top)) = origin else {
                return Err(format!(
                    "page status core.surfaces entry {surface} has no {member} origin"
                ));
            };
            frame.insert("x".into(), json!(left + x));
            frame.insert("y".into(), json!(top + y));
        }
    }
    Ok(())
}

fn window_cursor(facts: &Value) -> Result<Value, String> {
    match facts.get("cursor") {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::String(name)) => Ok(Value::String(name.clone())),
        Some(other) => Err(format!(
            "window facts have a cursor that is not a name: {other}"
        )),
    }
}

/// The kinds of the sheet of host.window: an open panel, a save panel, the window of an alert, or another sheet.
const WINDOW_SHEET_KINDS: [&str; 4] = ["save", "open", "alert", "other"];

/// The sheet attached to the window in the native facts: {kind, frame} with a kind of WINDOW_SHEET_KINDS and a frame of four
/// numbers in screen coordinates, or null without a sheet and when the facts of the platform do not report sheets. A field
/// beyond them is not reported: a panel is the person's, and a check answers the dialogs of a window through host.dialog. A
/// sheet of another shape is an error.
fn window_sheet(facts: &Value) -> Result<Value, String> {
    let sheet = match facts.get("sheet") {
        None | Some(Value::Null) => return Ok(Value::Null),
        Some(sheet) => sheet,
    };
    let kind = sheet["kind"]
        .as_str()
        .filter(|kind| WINDOW_SHEET_KINDS.contains(kind));
    let framed = ["x", "y", "width", "height"]
        .iter()
        .all(|field| sheet["frame"][field].is_number());
    match kind {
        Some(kind) if framed => Ok(json!({"kind": kind, "frame": sheet["frame"]})),
        _ => Err(format!(
            "window facts have a sheet of another shape: {sheet}"
        )),
    }
}

/// The display of the window and its place among the windows on the screen in the native facts: display is the index of its
/// display in the display list or null, and order is {index, count, otherInFront} with index below count, or null. Facts of
/// another shape are an error.
pub fn window_place(facts: &Value) -> Result<(Value, Value), String> {
    let display = facts
        .get("display")
        .filter(|display| display.is_null() || display.as_u64().is_some())
        .ok_or("window facts missing or invalid display")?;
    let order = facts
        .get("order")
        .filter(|order| {
            order.is_null()
                || order["count"].as_u64().is_some_and(|count| {
                    order["index"].as_u64().is_some_and(|index| index < count)
                        && order["otherInFront"].is_boolean()
                })
        })
        .ok_or("window facts missing or invalid order")?;
    Ok((display.clone(), order.clone()))
}

fn window_activation_observation(facts: &Value) -> Result<Value, String> {
    let observation = facts
        .get("activationObservation")
        .and_then(Value::as_object)
        .ok_or("window facts missing or invalid activationObservation")?;
    observation
        .get("registered")
        .and_then(Value::as_bool)
        .ok_or("window facts activationObservation.registered must be a boolean")?;
    let count = observation.get("count").and_then(Value::as_str).ok_or(
        "window facts activationObservation.count must be a canonical uint64 decimal string",
    )?;
    let number = count.parse::<u64>().map_err(
        |_| "window facts activationObservation.count must be a canonical uint64 decimal string",
    )?;
    if number.to_string() != count {
        return Err(
            "window facts activationObservation.count must be a canonical uint64 decimal string"
                .into(),
        );
    }
    Ok(Value::Object(observation.clone()))
}

fn window_status(window: &Window) -> Result<Value, Failure> {
    let platform = platform::current().map_err(internal)?;
    let target = window.clone();
    let (facts, (context, named, documents, regions)) =
        with_native_owner_facts(window, move |handle| {
            // Destroyed deletes the registration, so it is read in this step, while the window is open.
            let context = window_data(&target)?;
            let named: HashMap<_, _> = context
                .surface_hosts
                .lock()
                // default: a lock that a panicking thread poisoned still holds the surface registrations, which are only
                // read; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .map(|(id, handle)| (*handle, id.clone()))
                .collect();
            let documents = context.documents.names();
            let mut regions = Vec::new();
            for (handle, key) in context.images.names() {
                let text = platform.image_facts(handle)?;
                regions.push(window_region(&context.images, key, &text)?);
            }
            // The facts begin last, so a failure before them leaves no read to release.
            let facts = platform.window_facts_begin(handle)?;
            Ok((facts, (context, named, documents, regions)))
        })
        .map_err(native_failure(window.label(), -32603))?;
    let webviews = facts["webviews"]
        .as_array()
        .ok_or_else(|| internal("window facts missing webviews"))?;
    let (app_dom_webviews, document_webviews) = window_webview_counts(&facts)?;
    let overlay = &context.overlay;
    let mut surfaces = Vec::new();
    let mut attached = Vec::new();
    let mut webview_frames = Vec::new();
    // The lock of the modal webviews is released before waiting for main-thread work. The modal placement on the main
    // thread waits for the same lock, so waiting for with_view while holding the lock would make the two threads wait
    // for each other.
    let modal_webview = overlay
        .view
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal webview, which is only read; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    // A closing modal webview discards the task without running it. That modal has no view to draw, so it is reported
    // without a frame.
    let modal_view = modal_webview
        .map(|view| {
            with_view_if_present(&view, move |view| platform.view_id(view)).map_err(internal)
        })
        .transpose()?
        .flatten();
    let mut modal = match overlay.open_state() {
        Some((id, mode, shown)) => json!({"id": id, "mode": mode, "shown": shown,
            "frame": null, "order": null, "background": null}),
        None => Value::Null,
    };
    let rect = |view: &Value| json!({"x": view["x"], "y": view["y"], "width": view["width"], "height": view["height"]});
    let native_surfaces = facts["nativeSurfaces"]
        .as_array()
        .ok_or_else(|| internal("window facts missing nativeSurfaces"))?;
    for (order, view) in native_surfaces.iter().enumerate() {
        let address = view["view"]
            .as_u64()
            .ok_or_else(|| internal("surface facts missing view"))?
            as platform::Handle;
        let surface = registered_surface(&named, address).map_err(internal)?;
        let hidden = view["hidden"]
            .as_bool()
            .ok_or_else(|| internal("surface facts missing hidden"))?;
        surfaces
            .push(json!({"id": surface, "frame": rect(view), "visible": !hidden, "order": order}));
    }
    for (order, view) in webviews.iter().enumerate() {
        let address = view["view"]
            .as_u64()
            .ok_or_else(|| internal("webview facts missing view"))?;
        let address = address as platform::Handle;
        webview_frames.push(window_webview_row(order, view)?);
        if let Some((surface, document)) = documents.get(&address) {
            attached.push(window_document(surface, document, order, view)?);
        } else if modal.is_object() && modal_view == Some(address) {
            modal["frame"] = rect(view);
            modal["order"] = json!(modal_order(native_surfaces.len(), webviews.len()));
            modal["background"] = json!({"draws": view["draws"], "alpha": view["alpha"]});
        }
    }
    // The first responder and the kind of webview that holds it. A webview that is not registered is webview, and a
    // view outside the webviews (for example an image region) is native. surface is the surface that holds the first
    // responder.
    let responder_facts = &facts["responder"];
    let class = responder_facts["class"]
        .as_str()
        .ok_or_else(|| internal("window facts missing responder class"))?;
    let owner = responder_facts["webview"]
        .as_u64()
        .ok_or_else(|| internal("window facts missing responder webview"))?
        as platform::Handle;
    let container = responder_facts["surface"]
        .as_u64()
        .ok_or_else(|| internal("window facts missing responder surface"))?
        as platform::Handle;
    let main = responder_facts["main"]
        .as_bool()
        .ok_or_else(|| internal("window facts missing responder main"))?;
    let responder = responder_of(
        class, owner, container, main, &named, &documents, modal_view,
    );
    let activation_observation = window_activation_observation(&facts).map_err(internal)?;
    let pageless_processes = window_pageless_processes(&facts).map_err(internal)?;
    let page_process = window_page_process(&facts, window.app_handle().framework().main_page())
        .map_err(internal)?;
    let cursor = window_cursor(&facts).map_err(internal)?;
    let sheet = window_sheet(&facts).map_err(internal)?;
    let (display, order) = window_place(&facts).map_err(internal)?;
    let mut status = json!({
        "activationObservation": activation_observation,
        "responder": responder,
        "frame": facts["frame"],
        "pointer": facts["pointer"],
        "content": {"x": 0.0, "y": 0.0, "width": facts["content"]["width"], "height": facts["content"]["height"]},
        "scale": facts["scale"],
        "refreshRate": facts["refreshRate"],
        "maximized": facts["zoomed"],
        "key": facts["key"],
        "virtualKey": facts["virtualKey"],
        "cursor": cursor,
        "active": facts["active"],
        "occluded": facts["occluded"],
        "display": display,
        "order": order,
        "children": facts["children"],
        "sheet": sheet,
        "pageProcess": page_process,
        "pagelessProcesses": pageless_processes,
        "quitting": window.state::<crate::windows::Windows>().quit.active(),
        "appDomWebviews": app_dom_webviews,
        "documentWebviews": document_webviews,
        "controls": facts["controls"],
        "webviews": webview_frames,
        "surfaces": surfaces,
        "documents": attached,
        "regions": regions,
        "modal": modal,
        "topLayer": crate::top_layer::window_status(
            window.frontend().top_layer(),
            &context.top_layer,
            crate::top_layer::platform_of(crate::top_layer::provided(), platform),
        ),
    });
    for (name, value) in window_frame_counters(window) {
        status[name] = value;
    }
    Ok(status)
}

/// Reloads the main page in the same WebContent process and waits until the new page reports that it is ready. The
/// ready page first finishes the pending save (docs/spec/projects.md#persistence). WebKit keeps the previous page on
/// the screen until the new page first draws visible content, and the cleanup of the previous page is done by the start
/// document request of the new page (docs/spec/native-host.md#page-start).
fn reload(
    host: &Host,
    window: &Window,
    reply: Option<&crate::endpoint::ReplyScope>,
) -> Result<Value, Failure> {
    let data = window_data(window).map_err(internal)?;
    // The ends of the window that come after this mark end the reload (WindowData::end_waits).
    let mark = data.ends.mark();
    let ready = data.ready.load(Ordering::Relaxed);
    if ready {
        let mut flush = Map::new();
        flush.insert("name".into(), Value::from("core.projects.flush"));
        flush.insert("params".into(), Value::Object(Map::new()));
        // The flush is a step of the host itself (docs/spec/exposure.md#the-caller-of-a-command).
        flush.insert("caller".into(), json!({"kind": "core"}));
        host.page(window, "command.run", flush, reply)?;
    }
    restart_page(window, &data, mark, ready, "host.window.reload")
}

/// The argument of the `pageReload` call: the operation of the page that applies a plugin change.
#[derive(Debug, serde::Deserialize)]
pub struct PageReloadRequest {
    pub cause: String,
}

/// The operations of a page that apply a plugin change and ask the host to reload that page.
pub const PAGE_RELOAD_CAUSES: [&str; 3] =
    ["core.plugins.apply", "plugins-changed", "starter-installed"];

/// Answers the `pageReload` call of a page that applies a plugin change: it refuses another cause, and it starts the reload of
/// `host.window.reload` with the cause and returns at once, because the page reloads only after the reply of each call that it
/// sent. The page saved its projects before the call. A failure of the reload has no caller, so it is an error record of the place
/// `page reload` (docs/spec/native-host.md#page-reload).
pub fn request_page_reload(window: &Window, cause: &str) -> Result<(), String> {
    let data = window_data(window)?;
    let target = window.clone();
    page_reload_request(cause, move |cause| {
        let mark = data.ends.mark();
        let ready = data.ready.load(Ordering::Relaxed);
        std::thread::Builder::new()
            .name("page-reload".into())
            .spawn(move || report_page_reload(restart_page(&target, &data, mark, ready, cause)))
            .map(|_| ())
            .map_err(|error| format!("page reload: {error}"))
    })
}

/// Refuses a cause that is not one of `PAGE_RELOAD_CAUSES` before anything changes, and otherwise gives the cause to start.
pub(crate) fn page_reload_request(
    cause: &str,
    start: impl FnOnce(&'static str) -> Result<(), String>,
) -> Result<(), String> {
    let cause = PAGE_RELOAD_CAUSES
        .into_iter()
        .find(|known| *known == cause)
        .ok_or_else(|| {
            format!(
                "request.cause must be one of {}, not {cause}",
                PAGE_RELOAD_CAUSES.join(", ")
            )
        })?;
    start(cause)
}

/// Writes the failure of a reload that a page requested as an error record of the place `page reload`: the reload has no caller,
/// and the record states the text of the failure, whose code belongs to an endpoint reply.
pub(crate) fn report_page_reload(ended: Result<Value, Failure>) {
    if let Err(failure) = ended {
        crate::application_log::log_error("page reload", failure.message);
    }
}

/// The payload of the event `page-reload`, which names the cause of the reload.
pub(crate) fn page_reload_event(cause: &str) -> Value {
    json!({"cause": cause})
}

/// Asks a ready page to reload with the event `page-reload {cause}`, or starts the workbench of a page that is not ready, and waits
/// until the new page reports ready.
fn restart_page(
    window: &Window,
    data: &Arc<WindowData>,
    mark: u64,
    ready: bool,
    cause: &'static str,
) -> Result<Value, Failure> {
    // The reload has no time limit: the ready page ends it, and so do the close of the window and the end of its page process
    // (WindowData::end_waits), each with 1003 that names the end and the host calls that still run, and a start of the new
    // page that fails, with 1003 and its error.
    await_reload(
        data,
        mark,
        || {
            if ready {
                // A ready page reloads itself after all the calls it sent have received their answers. If the host reloaded
                // it, the response being written at that moment would be lost (docs/spec/native-host.md#page-reload).
                crate::windows::reload_ready_page(
                    &window.state::<Exposure>().relay,
                    data,
                    window.label(),
                    || {
                        crate::windows::emit_window(window, "page-reload", page_reload_event(cause))
                            .map_err(|error| error.to_string())
                    },
                    || {
                        crate::windows::removal_page_ended(window);
                        crate::windows::activities_page_ended(window);
                    },
                    || crate::surfaces::keys_page_ended(window),
                    || crate::windows::close_window(window),
                )
                .map_err(internal)
            } else {
                let target = window.clone();
                *data
                    .start_cause
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the cause; the panic hook records the panic.
                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some("host.window.reload");
                on_main(window, move || {
                    target.start_workbench().map_err(|error| error.to_string())
                })
                .map_err(internal)
            }
        },
        |end| {
            Failure::new(
                MISSING_DOCUMENT,
                crate::running_calls::reload_end_text(
                    end,
                    &crate::running_calls::RUNNING_CALLS
                        .of(window.label(), std::time::Instant::now()),
                ),
            )
        },
    )
}

/// Holds a reload of the window data until its new page reports ready: the reload takes its place among the reloads of the
/// window before begin asks for the new page, so an end that comes in the turn of begin reaches it. The reload has no time
/// limit: the ready of the page answers it, an end of the window after mark (`WindowData::end_waits`), the close of the window
/// or the end of its page process, ends it with the failure that ended gives for the end, and a start of the new page that
/// fails ends it with 1003 and its error (`end_reloads`).
pub(crate) fn await_reload(
    data: &WindowData,
    mark: u64,
    begin: impl FnOnce() -> Result<(), Failure>,
    ended: impl Fn(&str) -> Failure,
) -> Result<Value, Failure> {
    let (tx, rx) = mpsc::channel();
    let wait = RELOAD_WAITS.fetch_add(1, Ordering::Relaxed);
    {
        // default: a lock that a panicking thread poisoned still holds the readiness senders, which this call fills;
        // the panic hook records the panic.
        let mut readied = data.readied.lock().unwrap_or_else(PoisonError::into_inner);
        // An end records itself before it drains the senders under this lock, so an end that came after the mark and
        // before this wait is read here, and the reload that it ended adds no wait that a later ready would answer.
        if let Some(end) = data.ends.since(mark) {
            return Err(ended(&end));
        }
        readied.push((wait, tx));
    }
    if let Err(failure) = begin() {
        // The reload ended, so a later ready of the window answers no ended reload.
        data.readied
            .lock()
            // default: a lock that a panicking thread poisoned still holds the reloads, from which this one is removed;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(held, _)| *held != wait);
        return Err(failure);
    }
    match rx.recv() {
        Ok(Ok(())) => Ok(Value::Null),
        Ok(Err(crate::windows::ReloadEnd::Ended(end))) => Err(ended(&end)),
        Ok(Err(crate::windows::ReloadEnd::NotStarted(error))) => {
            Err(Failure::new(MISSING_DOCUMENT, error))
        }
        // default: the senders of the readiness go with the records of a closed window.
        Err(_) => Err(ended("the window closed")),
    }
}

/// The number of the next reload, which names it among the reloads of its window.
static RELOAD_WAITS: AtomicU64 = AtomicU64::new(0);

/// Changes the window to full screen or back, and returns once with the native result: the end of the transition, a
/// refusal with 1006, the close of the window with 1003 and the failure of a started transition with 1005, each with the
/// native message. It has no time limit, because the native change answers every request by one of these events. macOS
/// ignores a request during a transition, so the native code continues to handle it after that transition ends.
fn fullscreen(window: &Window, on: bool) -> Result<Value, Failure> {
    let platform = platform::current().map_err(internal)?;
    let (tx, rx) = mpsc::channel();
    with_native_owner(window, move |handle| {
        platform.fullscreen(
            handle,
            on,
            Box::new(move |result, message| {
                if tx.send((result, message)).is_err() {
                    crate::application_log::log_info(
                        "exposure",
                        "fullscreen completion arrived after its request ended",
                    );
                }
            }),
        )
    })
    .map_err(native_failure(window.label(), -32603))?;
    match rx.recv() {
        Ok((result, message)) => fullscreen_answer(result, message),
        // default: the native side releases the answer of a window that it no longer owns.
        Err(_) => Err(Failure::new(MISSING_DOCUMENT, "the window closed")),
    }
}

/// The answer of host.window.fullscreen for the native result of the change: a refusal is 1006, the close of the window
/// is 1003 and the failure of a started transition is 1005, each with the native message.
fn fullscreen_answer(
    result: platform::FullscreenResult,
    message: String,
) -> Result<Value, Failure> {
    match result {
        platform::FullscreenResult::Done => Ok(Value::Null),
        platform::FullscreenResult::Refused => Err(Failure::new(NOT_ACTIVE, message)),
        platform::FullscreenResult::Closed => Err(Failure::new(MISSING_DOCUMENT, message)),
        platform::FullscreenResult::Failed => Err(Failure::new(TIMED_OUT, message)),
    }
}

#[cfg(test)]
#[path = "exposure_fullscreen_test.rs"]
mod fullscreen_tests;

/// Asks the settled wait wait of the platform for the window of frontend, with the block of the settled presentation of
/// frontend. Call it on the main thread.
fn settled_frame(
    frontend: &dyn Frontend,
    wait: impl FnOnce(
        platform::Handle,
        platform::Handle,
        Box<dyn Fn(Result<f64, String>)>,
    ) -> Result<(), String>,
    done: Box<dyn Fn(Result<f64, String>)>,
) -> Result<(), String> {
    let window = frontend
        .native_window()
        .map_err(|error| error.to_string())?;
    let present = frontend
        .settled_presentation()
        .map_err(|error| error.to_string())?;
    wait(
        window as platform::Handle,
        present as platform::Handle,
        done,
    )
}

/// Waits until the surface placement transaction and the current image raster of the window are settled and the main
/// document and the visible app document present that placement, and returns the presentation time of that screen (ms,
/// mach absolute time). The wait has no time limit: the close of the window, the end of its page process and the end of
/// the endpoint connection of reply end it with 1003, and a presentation failure ends it with its reason. It is the wait of an
/// endpoint request, which waits through a reload for the screen of the new page.
pub fn presented(
    window: &Window,
    reply: Option<&crate::endpoint::ReplyScope>,
) -> Result<f64, Failure> {
    presented_until(window, reply, false)
}

/// `presented` for a host call of the main page (waitPresented): the end of the generation of that page ends it too, with 1003
/// and that end, because the page reads again only after the call has its reply and the screen of the page that ended never
/// presents for it (docs/spec/native-host.md#page-reload). A call that begins after that end, before the next page starts, ends
/// at once.
pub fn page_presented(window: &Window) -> Result<f64, Failure> {
    presented_until(window, None, true)
}

/// `presented` whose waits also end, for a host call of the page (page_call), with the end of the generation of the page.
fn presented_until(
    window: &Window,
    reply: Option<&crate::endpoint::ReplyScope>,
    page_call: bool,
) -> Result<f64, Failure> {
    let data = window_data(window).map_err(internal)?;
    if page_call && let Some(end) = data.page_calls.holding() {
        return Err(Failure::new(MISSING_DOCUMENT, end));
    }
    // The ends of the window that come after this mark end the wait (WindowData::end_waits), and for a call of the page the
    // ends of its generation after the page mark (WindowData::end_page_calls).
    let mark = data.ends.mark();
    let page_mark = data.page_calls.mark();
    let connection_ended = Arc::new(AtomicBool::new(false));
    if let Some(reply) = reply {
        let ended = Arc::clone(&connection_ended);
        let woken = Arc::clone(&data);
        reply.after_connection_end(move || {
            ended.store(true, Ordering::SeqCst);
            woken.overlay.wake_paint_waits();
            woken.images.wake_waits();
        });
    }
    let ended = || {
        data.ends
            .since(mark)
            .or_else(|| {
                page_call
                    .then(|| data.page_calls.since(page_mark))
                    .flatten()
            })
            .or_else(|| {
                connection_ended
                    .load(Ordering::SeqCst)
                    .then(|| "the endpoint connection of the request ended".to_string())
            })
    };
    let wait_frame = || -> Result<f64, Failure> {
        let platform = platform::current().map_err(internal)?;
        let frontend = Arc::clone(window.frontend());
        data.wait_settled_frame(page_call, |tx| {
            on_main(window, move || {
                settled_frame(
                    frontend.as_ref(),
                    |window, present, done| platform.after_settled(window, present, done),
                    Box::new(move |displayed| {
                        match tx.send(crate::windows::FrameOutcome::Displayed(displayed)) {
                            Ok(()) => {}
                            // A failure after the request ended was not reported by that request, so it is left as an error
                            // line.
                            Err(mpsc::SendError(crate::windows::FrameOutcome::Displayed(Err(
                                error,
                            )))) => log_error("presentation", error),
                            Err(mpsc::SendError(_)) => crate::application_log::log_info(
                                "exposure",
                                "presentation completion arrived after its request ended",
                            ),
                        }
                    }),
                )
            })
        })
    };

    // An open modal is on the screen at the time this reports only after its revealed webview presented its first
    // frame, so the wait ends at the paint of the modal, at a change of the modal state, at the end of the WebContent
    // process of the modal or at the end of the request (modals.rs). It runs before the settled wait, so the display
    // time that the settled wait reports is at or after the paint of the modal.
    if let Err(reason) = data.overlay.wait_for_paint(&ended) {
        let code = if ended().is_some() {
            MISSING_DOCUMENT
        } else {
            HANDLER_FAILED
        };
        return Err(Failure::new(
            code,
            format!("the open modal did not present: {reason}"),
        ));
    }
    wait_frame()?;
    loop {
        // The trigger of the wait for the presentation barrier (V5-104).
        let barrier_started = std::time::Instant::now();
        let barrier = data.images.wait_current(&ended);
        crate::performance::observe("host", || {
            serde_json::json!({"event": "barrier", "wait_us": barrier_started.elapsed().as_micros() as u64,
                    "ok": barrier.is_ok()})
        });
        if let Err(reason) = barrier {
            // The end of the window or of the request ends the raster wait with 1003, and a failure of a raster with its
            // reason.
            if let Some(end) = ended() {
                return Err(Failure::new(MISSING_DOCUMENT, end));
            }
            return Err(Failure::new(
                HANDLER_FAILED,
                format!("the current image raster failed to present: {reason}"),
            ));
        }
        let displayed = wait_frame()?;
        if data.images.current_presented() {
            return Ok(displayed);
        }
    }
}

/// The method of the workbench of a window that answers once the last placement that the workbench made or holds ended,
/// with the failure of that placement (docs/spec/host-contract.md,
/// exposure.window-presented.waits-for-the-last-placement).
pub(crate) const PLACEMENT_LAST: &str = "workbench.placement.last";

/// Waits until the window presented its current layout and returns the presentation time of that screen. A placement
/// that waits behind a running one is known only to the workbench of the window, so the wait asks the workbench for its
/// last placement first; a workbench that has not started holds none. host.window.presented and diagnostics.drag wait
/// with it; reply is the endpoint request that asks it, whose connection end ends the wait.
pub(crate) fn window_presented(
    host: &Host,
    window: &Window,
    reply: Option<&crate::endpoint::ReplyScope>,
) -> Result<f64, Failure> {
    let data = window_data(window).map_err(internal)?;
    last_placement_presented(
        || {
            if !data.ready.load(Ordering::Relaxed) {
                return Ok(());
            }
            host.page(window, PLACEMENT_LAST, Map::new(), reply)
                .map(|_| ())
        },
        || crate::surfaces::when_settled(&data.running).map_err(internal),
        || presented(window, reply),
    )
}

/// Waits for placed, then for settled, the end of a continuous update, and then for presented. No wait has a time limit:
/// each ends by its own event, and the close of the window ends the wait for settled with 1003.
pub(crate) fn last_placement_presented(
    placed: impl FnOnce() -> Result<(), Failure>,
    settled: impl FnOnce() -> Result<mpsc::Receiver<()>, Failure>,
    presented: impl FnOnce() -> Result<f64, Failure>,
) -> Result<f64, Failure> {
    placed().map_err(|failure| {
        Failure::new(
            failure.code,
            format!("the last placement of the window: {}", failure.message),
        )
    })?;
    if settled()?.recv().is_err() {
        return Err(Failure::new(
            MISSING_DOCUMENT,
            "the window closed before its continuous update ended",
        ));
    }
    presented()
}

#[cfg(feature = "diagnostics")]
pub(crate) fn inject_presentation_failure(window: &Window) -> Result<(), Failure> {
    let platform = platform::current().map_err(internal)?;
    on_main(window, move || platform.inject_settled_failure()).map_err(internal)
}

/// Returns the document or view that owns the point in window coordinates.
fn hit(window: &Window, x: f64, y: f64) -> Result<Value, Failure> {
    let platform = platform::current().map_err(internal)?;
    let target = window.clone();
    let (found, context) = with_native_owner(window, move |handle| {
        // Destroyed deletes the registration, so it is read in this step, while the window is open.
        Ok((platform.hit(handle, x, y)?, window_data(&target)?))
    })
    .map_err(native_failure(window.label(), -32603))?;
    // The top layer lies above every view of the window, and the system hit test of a window does not know it on every host
    // (docs/spec/native-surfaces.md#top-layer).
    if let Some(owner) = crate::top_layer::owner(
        &context.top_layer,
        crate::top_layer::platform_of(crate::top_layer::provided(), platform),
        x,
        y,
    ) {
        return Ok(owner);
    }
    let documents = context.documents.names();
    let owner = found.chain.iter().find_map(|view| {
        documents
            .get(view)
            .map(|(surface, document)| json!({"kind": "document", "surface": surface, "document": document}))
    });
    if let Some(owner) = owner {
        return Ok(owner);
    }
    let hit_view = match (found.view_class, found.view_frame) {
        (Some(class), Some((x, y, width, height))) => json!({
            "class": class, "frame": {"x": x, "y": y, "width": width, "height": height}
        }),
        (None, None) => Value::Null,
        _ => return Err(internal("window hit view class and frame are inconsistent")),
    };
    let modal = context
        .overlay
        .view
        .lock()
        // default: a lock that a panicking thread poisoned still holds the modal webview, which is only read; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let (Some(view), Some((id, _, _))) = (modal, context.overlay.open_state()) {
        let handle = with_view(&view, move |view| platform.view_id(view)).map_err(internal)?;
        if found.chain.contains(&handle) {
            return Ok(
                json!({"kind": "native", "identifier": format!("modal:{id}"), "view": hit_view}),
            );
        }
    }
    let main = root_view_on_main(window).map_err(internal)?;
    let page = with_view(&main, move |view| platform.view_id(view)).map_err(internal)?;
    if found.chain.contains(&page) {
        return Ok(json!({"kind": "workbench"}));
    }
    Ok(json!({"kind": "native", "identifier": found.identifier, "view": hit_view}))
}

/// Waits until the workbench of window handled the pointer input that the platform delivered (docs/spec/exposure.md#methods): a
/// main page handled it when the receipt answered, and a workbench in native UI handles it in the next frame that it builds. A
/// workbench that cannot handle it ends the wait with 1005 and the failure of the Frontend.
pub(crate) fn handled_input(window: &Window) -> Result<(), Failure> {
    let failed = |error: String| {
        Failure::new(
            TIMED_OUT,
            format!("the workbench did not handle the input: {error}"),
        )
    };
    let (tx, rx) = mpsc::channel();
    let target = window.clone();
    on_main(window, move || {
        target
            .after_input(move |handled| {
                if tx.send(handled).is_err() {
                    crate::application_log::log_info(
                        "exposure",
                        "input notice arrived after its request ended",
                    );
                }
            })
            .map_err(|error| error.to_string())
    })
    .map_err(failed)?;
    // A Frontend that drops the notice without calling it ends the sender, so the wait always ends.
    rx.recv()
        .map_err(|_| "the input notice ended without an answer".to_string())
        .and_then(|handled| handled)
        .map_err(failed)
}

/// Runs endpoint requests in the windows of this application.
pub(crate) struct Host(pub AppHandle);

impl Host {
    /// Sends a request to the main page of the window and waits for the response. reply is the context of the endpoint
    /// request that asks it, whose connection end ends the page request; a request of the host itself has none.
    pub(crate) fn page(
        &self,
        window: &Window,
        method: &str,
        params: Map<String, Value>,
        reply: Option<&crate::endpoint::ReplyScope>,
    ) -> Result<Box<RawValue>, Failure> {
        self.page_then(window, method, params, reply, || {})
    }

    /// The same as page, and calls sent after the request is sent and before it waits for the response. The request has no
    /// time limit: it waits for the answer, the end of the page or the end of the endpoint connection of reply. A page that
    /// is not ready cannot receive the request, so 1003 is returned. The readiness is checked after the request is
    /// registered, so a request of a page that was reloaded in between is rejected here or ends with abandon. A window
    /// without a main page receives the request in its workbench through the event of the Frontend, without a main web view.
    pub(crate) fn page_then(
        &self,
        window: &Window,
        method: &str,
        params: Map<String, Value>,
        reply: Option<&crate::endpoint::ReplyScope>,
        sent: impl FnOnce(),
    ) -> Result<Box<RawValue>, Failure> {
        let label = window.label().to_string();
        if self.0.framework().main_page() {
            root_view_on_main(window).map_err(|error| Failure::new(MISSING_DOCUMENT, error))?;
        }
        let data = window_data(window).map_err(|e| Failure::new(MISSING_DOCUMENT, e))?;
        self.0.state::<Exposure>().relay.request(&label, |id| {
            if !data.ready.load(Ordering::Relaxed) {
                return Err("the main page is not ready".to_string());
            }
            window
                .emit(
                    "exposure-request",
                    json!({"id": id, "method": method, "params": params}),
                )
                .map_err(|error| error.to_string())?;
            // The end of the connection of the endpoint request ends the page request; a connection that already ended
            // ends it here, in the turn of the send.
            if let Some(reply) = reply {
                let app = self.0.clone();
                reply.after_connection_end(move || app.state::<Exposure>().relay.end(id));
            }
            sent();
            Ok(())
        })
    }

    /// The current menu language that host.menu reports. It is the same value as the state that decides whether the
    /// menu is not rebuilt.
    fn menu_language(&self) -> Result<String, Failure> {
        let state = self.0.state::<crate::menu::MenuLanguage>();
        let language = state.0.lock();
        // default: a lock that a panicking thread poisoned still holds the menu language, which is only read; the panic
        // hook records the panic.
        let language = language.unwrap_or_else(PoisonError::into_inner);
        Ok(language.clone())
    }

    /// Runs the request of a name whose owner is host.
    fn host_entry(
        &self,
        window: &Window,
        method: &str,
        name: &str,
        params: &Map<String, Value>,
        reply: Option<&crate::endpoint::ReplyScope>,
    ) -> Result<Value, Failure> {
        let unknown = || Failure::new(UNKNOWN_NAME, undeclared_text(method, name));
        match (method, name) {
            ("status.get", "host.window") => window_status(window),
            ("status.get", "host.screens") => {
                let platform = platform::current().map_err(internal)?;
                on_main(window, move || platform.screens()).map_err(internal)
            }
            ("status.get", "host.windows") => windows::list(&self.0).map_err(internal),
            ("status.get", "host.sidecars") => Ok(sidecars_status(&self.0)),
            ("status.get", "host.buttons") => self
                .0
                .try_state::<crate::buttons::Buttons>()
                .map(|buttons| buttons.value())
                .ok_or_else(|| internal("the mouse buttons are not watched")),
            ("status.get", "host.dialog") => Ok(window
                .state::<crate::dialog::Dialogs>()
                .value(window.label())),
            ("status.watch" | "status.unwatch", "host.dialog") => {
                // The requests of the host wait from the start of the watch, before the pages are held, and the end of
                // the watch answers them before it releases the pages.
                let on = method == "status.watch";
                let dialogs = window.state::<crate::dialog::Dialogs>();
                if on {
                    dialogs.watched(window.label(), true);
                }
                hold_page_dialogs(window, on);
                if !on {
                    dialogs.watched(window.label(), false);
                }
                Ok(Value::Null)
            }
            ("status.get", "host.log") => self
                .0
                .try_state::<crate::LogNoticeState>()
                .map(|state| json!(state.0.value()))
                .ok_or_else(|| internal("the log notices are not started")),
            ("status.get", "host.dock") => {
                let platform = platform::current().map_err(internal)?;
                on_main(window, move || platform.dock_items()).map_err(internal)
            }
            ("status.get", "host.menu") => {
                // The language is read from the host state. It is not inferred from the title (Application menu in
                // docs/spec/host-contract.md).
                let language = self.menu_language()?;
                let platform = platform::current().map_err(internal)?;
                let menus = on_main(window, move || platform.menu_items()).map_err(internal)?;
                Ok(json!({ "language": language, "menus": menus }))
            }
            (
                "status.watch" | "status.unwatch",
                "host.window" | "host.windows" | "host.screens" | "host.dock" | "host.menu"
                | "host.sidecars" | "host.buttons" | "host.log",
            ) => Ok(Value::Null),
            ("command.run", _) => {
                // The endpoint has checked that the params are absent, null or an object.
                let arguments = match params.get("params") {
                    Some(Value::Object(arguments)) => arguments.clone(),
                    _ => Map::new(),
                };
                self.host_command(window, name, &arguments, reply)
                    .ok_or_else(unknown)?
            }
            _ => Err(unknown()),
        }
    }

    fn host_command(
        &self,
        window: &Window,
        name: &str,
        arguments: &Map<String, Value>,
        reply: Option<&crate::endpoint::ReplyScope>,
    ) -> Option<Result<Value, Failure>> {
        let done =
            |result: crate::framework::Result<()>| result.map(|_| Value::Null).map_err(internal);
        Some(match name {
            "host.window.close" => done(window.close()),
            "host.window.maximize" => match arguments.get("on") {
                None | Some(Value::Bool(true)) => done(window.maximize()),
                Some(Value::Bool(false)) => done(window.unmaximize()),
                Some(_) => Err(Failure::params("on must be a boolean")),
            },
            "host.window.fullscreen" => match arguments.get("on") {
                None | Some(Value::Bool(true)) => fullscreen(window, true),
                Some(Value::Bool(false)) => fullscreen(window, false),
                Some(_) => Err(Failure::params("on must be a boolean")),
            },
            "host.window.resize" => content_size(arguments)
                .and_then(|(width, height)| done(window.set_size(LogicalSize::new(width, height)))),
            "host.window.reload" => reload(self, window, reply),
            "host.window.presented" => window_presented(self, window, reply)
                .map(|displayed| json!({"displayed": displayed})),
            "host.window.move" => (|| {
                let x = number(arguments, "x")?;
                let y = number(arguments, "y")?;
                let platform = platform::current().map_err(internal)?;
                with_native_owner(window, move |handle| platform.move_window(handle, x, y))
                    .map_err(native_failure(window.label(), -32603))?;
                Ok(Value::Null)
            })(),
            "host.window.raise" | "host.window.lower" => (|| {
                let platform = platform::current().map_err(internal)?;
                let raise = name == "host.window.raise";
                with_native_owner(window, move |handle| {
                    if raise {
                        platform.raise_window(handle)
                    } else {
                        platform.lower_window(handle)
                    }
                })
                .map_err(native_failure(window.label(), -32603))?;
                Ok(Value::Null)
            })(),
            "host.menu.select" => (|| {
                let text = |name: &str| {
                    arguments
                        .get(name)
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .ok_or_else(|| Failure::params(format!("{name} must be a string")))
                };
                let (menu, title) = (text("menu")?, text("title")?);
                let platform = platform::current().map_err(internal)?;
                let requested_window = window.clone();
                // A quit that the menu item requests follows the response of this request. The framework delivers the
                // event of an item of the host, such as Quit, through its main-thread queue after the native action, and
                // a main-thread step queued after the action runs after that event, so the event belongs to this request.
                crate::quit::with_response_owner(reply, || {
                    menu_select_from_worker(
                        menu,
                        title,
                        move |task| platform.enqueue_ui(task),
                        move |menu, title| {
                            let handle = windows::open_owner(&requested_window)?
                                .ok_or_else(|| "menu action window is closed".to_string())?;
                            platform.menu_select(handle, &menu, &title)
                        },
                    )
                    .and_then(|()| on_main(window, || Ok(())))
                })
                .map_err(internal)?;
                Ok(Value::Null)
            })(),
            "host.dock.select" => (|| {
                let title = arguments
                    .get("title")
                    .and_then(Value::as_str)
                    .ok_or_else(|| Failure::params("title must be a string"))?
                    .to_string();
                let platform = platform::current().map_err(internal)?;
                // A quit that the Dock item requests follows the response of this request.
                crate::quit::with_response_owner(reply, || {
                    on_main(window, move || platform.dock_select(&title))
                })
                .map_err(internal)?;
                Ok(Value::Null)
            })(),
            "host.hit" => (|| hit(window, number(arguments, "x")?, number(arguments, "y")?))(),
            // The quit follows the response of this request, so the client receives the response before the endpoint
            // closes; a request without a response quits at once.
            "host.quit" => {
                let app = self.0.clone();
                let quit = move || {
                    crate::event_record::quit_with_cause(
                        "quit-command",
                        crate::event_record::host_quit_source("quit-command"),
                        || app.quit(),
                    )
                };
                match reply {
                    Some(reply) => reply.after_response(move |_| quit()),
                    None => quit(),
                }
                Ok(Value::Null)
            }
            _ => return None,
        })
    }

    /// Delivers pointer input on the main thread. When activate is set, the window is activated first.
    pub(crate) fn input_pointer(
        &self,
        window: &Window,
        pointer: Pointer,
    ) -> Result<Value, Failure> {
        let platform = platform::current().map_err(|e| Failure::new(NO_INPUT, e))?;
        if pointer.activate {
            let (tx, rx) = mpsc::channel();
            with_native_owner(window, move |handle| {
                platform.input_activate(
                    handle,
                    pointer.x,
                    pointer.y,
                    Box::new(move |result| {
                        match tx.send(result) {
                            Ok(()) => {}
                            // A failure after the request ended was not reported by that request, so it is left as an
                            // error line.
                            Err(mpsc::SendError(Err(error))) => log_error("activation", error),
                            Err(mpsc::SendError(Ok(()))) => crate::application_log::log_info(
                                "exposure",
                                "activation result arrived after its request ended",
                            ),
                        }
                    }),
                )
            })
            .map_err(native_failure(window.label(), NO_INPUT))?;
            // The library calls done with the stopped stage at the event that ended it, so the result always arrives.
            rx.recv()
                .map_err(|e| e.to_string())
                .and_then(|result| result)
                .map_err(|e| Failure::new(NOT_ACTIVE, e))?;
        }
        let (tx, rx) = mpsc::channel();
        let target = window.clone();
        // The delivery takes the pointer, so the answer keeps its own copy of the name.
        let phase = pointer.phase;
        let name = pointer.pointer.clone();
        with_native_owner(window, move |handle| {
            platform.input_pointer(
                handle,
                pointer,
                Box::new(move |delivery, view| {
                    // A direct injection does not pass through the AppKit local event monitor, so the host publishes its surface
                    // press from the web view that the delivered press reached, while the window is open in this main thread step.
                    let pressed = match view {
                        Some(view) if phase == 1 => crate::surfaces::surface_of_view(&target, view),
                        _ => Ok(None),
                    };
                    if tx.send((delivery, pressed)).is_err() {
                        crate::application_log::log_info(
                            "exposure",
                            "pointer delivery arrived after its request ended",
                        );
                    }
                }),
            )
        })
        .map_err(native_failure(window.label(), NO_INPUT))?;
        // The library calls done with Unreceived at the event that ended the wait without the receipt, so the result always arrives.
        let (delivery, pressed) = rx
            .recv()
            .map_err(|e| Failure::new(NO_INPUT, e.to_string()))?;
        match delivery {
            Delivery::Delivered => {
                let pressed = pressed.map_err(|error| {
                    native_failure(window.label(), NO_INPUT)(NativeFailure::Failed(error))
                })?;
                if let Some(id) = pressed {
                    crate::windows::emit_window(window, "surface-pressed", id).map_err(
                        |error| {
                            native_failure(window.label(), NO_INPUT)(NativeFailure::Failed(
                                error.to_string(),
                            ))
                        },
                    )?;
                }
                // A press or release answers after the workbench handled it (docs/spec/exposure.md#methods).
                if phase == 1 || phase == 3 {
                    handled_input(window)?;
                }
                Ok(Value::Null)
            }
            Delivery::Inactive => Err(Failure::new(NOT_ACTIVE, "the window is not active")),
            Delivery::Rejected(reason) => {
                Err(Failure::new(INVALID_PARAMS, rejected_message(&reason)))
            }
            Delivery::Unreceived => Err(Failure::new(
                TIMED_OUT,
                "the document did not receive the input",
            )),
            Delivery::ButtonHeld(held) => {
                Err(Failure::new(BUTTON_HELD, button_held_message(&held)))
            }
            Delivery::PressOpen => Err(Failure::new(
                PRESS_OPEN,
                format!(
                    "pointer {name} holds an open press of this button; send up before the next down"
                ),
            )),
            Delivery::PointerHeld(held) => {
                Err(Failure::new(POINTER_HELD, pointer_held_message(&held)))
            }
            Delivery::ResizeEdge(message) => Err(Failure::new(INVALID_PARAMS, message)),
            Delivery::Interrupted(message) => Err(Failure::new(INTERRUPTED, message)),
        }
    }

    /// Gives one step of a composition on the main thread.
    fn input_text(&self, window: &Window, text: TextInput) -> Result<Value, Failure> {
        let platform = platform::current().map_err(|e| Failure::new(NO_INPUT, e))?;
        match with_native_owner(window, move |handle| platform.input_text(handle, &text)) {
            Ok(Delivery::Delivered) => Ok(Value::Null),
            Ok(_) => Err(Failure::new(
                INVALID_PARAMS,
                "the window has no text input client that takes the text",
            )),
            Err(failure) => Err(native_failure(window.label(), NO_INPUT)(failure)),
        }
    }

    /// Delivers key input on the main thread.
    /// input.virtual.end ends the virtual key window of the window with the reason of its ender; it is idempotent and
    /// leaves one native.input.virtual record of the reason (docs/spec/exposure.md#virtual-key-window).
    fn input_virtual_end(
        &self,
        window: &Window,
        params: &Map<String, Value>,
    ) -> Result<Value, Failure> {
        let reason = params
            .get("reason")
            .and_then(Value::as_str)
            .filter(|reason| !reason.is_empty())
            .ok_or_else(|| Failure::new(INVALID_PARAMS, "input.virtual.end requires a reason"))?;
        let platform = platform::current().map_err(|e| Failure::new(NO_INPUT, e))?;
        let held = reason.to_string();
        with_native_owner(window, move |_handle| platform.virtual_key_end(&held))
            .map_err(native_failure(window.label(), NO_INPUT))?;
        Ok(Value::Null)
    }

    fn input_key(&self, window: &Window, key: Key) -> Result<Value, Failure> {
        let platform = platform::current().map_err(|e| Failure::new(NO_INPUT, e))?;
        match with_native_owner(window, move |handle| platform.input_key(handle, &key)) {
            Ok(Delivery::Delivered) => Ok(Value::Null),
            Ok(Delivery::Inactive) => Err(Failure::new(
                NOT_ACTIVE,
                "keys reach only the key window of the active application",
            )),
            Ok(Delivery::Rejected(reason)) => {
                Err(Failure::new(INVALID_PARAMS, rejected_message(&reason)))
            }
            Ok(other) => Err(Failure::new(
                INVALID_PARAMS,
                format!("the key input answered {other:?}, which a key does not answer"),
            )),
            Err(failure) => Err(native_failure(window.label(), NO_INPUT)(failure)),
        }
    }
}

impl Service for Host {
    fn windows(&self) -> Result<Value, Failure> {
        windows::list(&self.0).map_err(internal)
    }

    fn exists(&self, window: &str) -> bool {
        windows::find(&self.0, window).is_some()
    }

    fn process_surface(&self, pid: u32) -> Result<String, crate::sidecars::ProcessSurfaceError> {
        self.0
            .state::<crate::sidecars::WindowSidecars>()
            .process_surface(pid)
    }

    fn unwatched(&self, window: &str, name: &str) {
        if name == "host.window" {
            window_unwatched(&self.0, window);
        }
    }

    fn call(
        &self,
        window: &str,
        method: &str,
        params: Map<String, Value>,
        reply: Option<crate::endpoint::ReplyScope>,
    ) -> Result<Box<RawValue>, Failure> {
        let window = windows::find(&self.0, window).ok_or_else(|| missing_window(window))?;
        // The time and result of every endpoint method are recorded in the performance trace (V5-104). A rejection is
        // recorded as it is: a mismatched value is contained in the error string.
        let started = std::time::Instant::now();
        let outcome = self.dispatch(&window, method, params, reply.as_ref());
        crate::performance::observe("host", || {
            let (ok, error) = match &outcome {
                Ok(_) => (true, None),
                Err(failure) => (false, Some(failure.message.clone())),
            };
            let mut fields = serde_json::json!({
                "name": method, "us": started.elapsed().as_micros() as u64, "ok": ok,
            });
            if let Some(message) = error {
                fields["error"] = serde_json::Value::String(message);
            }
            fields["event"] = serde_json::Value::String("endpoint".into());
            fields
        });
        outcome
    }
}

impl Host {
    fn dispatch(
        &self,
        window: &crate::framework::Window,
        method: &str,
        params: Map<String, Value>,
        reply: Option<&crate::endpoint::ReplyScope>,
    ) -> Result<Box<RawValue>, Failure> {
        match method {
            "input.pointer" => raw(&self.input_pointer(window, pointer(&params)?)?),
            "input.key" => raw(&self.input_key(window, key(&params)?)?),
            "input.virtual.end" => raw(&self.input_virtual_end(window, &params)?),
            "input.text" => raw(&self.input_text(window, text_input(&params)?)?),
            "input.dialog.answer" => {
                let answer = dialog_answer(&params)?;
                window
                    .state::<crate::dialog::Dialogs>()
                    .answer(window.label(), answer)
                    .map_err(Failure::params)?;
                raw(&Value::Null)
            }
            #[cfg(feature = "diagnostics")]
            _ if method.starts_with("diagnostics.") => raw(&crate::diagnostics::call(
                self, window, method, params, reply,
            )?),
            _ => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    // default: a request without a name is not a host entry, so it is sent to the page as it is, and
                    // the page checks the arguments.
                    .unwrap_or_default()
                    .to_string();
                if name == "host" || name.starts_with("host.") {
                    return raw(&self.host_entry(window, method, &name, &params, reply)?);
                }
                let surface = params
                    .get("surface")
                    .is_some_and(|surface| !surface.is_null());
                // A page request has no time limit: it ends by the answer of the page, the end of the page or the end
                // of the endpoint connection of the request.
                let answer = self.page(window, method, params, reply)?;
                // The workbench of a window without a main page states its frames in window points already, so its reply goes
                // on as received and no main web view of the window facts is read (as PageRequest of the Go host does).
                if !self.0.framework().main_page() {
                    return Ok(answer);
                }
                match method {
                    "status.get" if name == "core.surfaces" && !surface => {
                        main_page_in_window(window, method, &answer, surfaces_in_window)
                    }
                    "element.rect" => {
                        main_page_in_window(window, method, &answer, element_rect_in_window)
                    }
                    "exposure.snapshot" => {
                        main_page_in_window(window, method, &answer, snapshot_in_window)
                    }
                    "command.run" if name == "core.layout.plan" || name == "core.layout.apply" => {
                        main_page_in_window(window, method, &answer, |plan, facts| {
                            layout_plan_in_window(&name, plan, facts)
                        })
                    }
                    _ => Ok(answer),
                }
            }
        }
    }
}

#[cfg(test)]
mod reply_tests {
    use super::*;

    // An error member of a document reply names its code and its message. A reply without either is refused, as the Go host refuses
    // it, so no code 0 or empty message is delivered to the request that waits for it.
    // contract: exposure.reply.error-member-names-code-and-message
    #[test]
    fn a_reply_error_without_a_code_or_a_message_is_refused() {
        let relay = Relay::default();
        let no_code =
            RawValue::from_string(r#"{"id": 1, "error": {"message": "failed"}}"#.into()).unwrap();
        assert_eq!(
            relay.reply("probe", &no_code).expect_err("no code"),
            "error has no code"
        );
        let no_message =
            RawValue::from_string(r#"{"id": 1, "error": {"code": -32000}}"#.into()).unwrap();
        assert_eq!(
            relay.reply("probe", &no_message).expect_err("no message"),
            "error has no message"
        );
    }
}

#[cfg(test)]
#[path = "window_activation_observation_test.rs"]
mod activation_observation_tests;

#[cfg(test)]
#[path = "window_pageless_processes_test.rs"]
mod pageless_processes_tests;

#[cfg(test)]
#[path = "window_cursor_test.rs"]
mod cursor_tests;

#[cfg(test)]
#[path = "window_sheet_test.rs"]
mod sheet_tests;

#[cfg(test)]
#[path = "window_order_test.rs"]
mod order_tests;
