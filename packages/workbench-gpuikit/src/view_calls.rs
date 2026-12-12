//! The calls of the views of a window, which the host sends to the window as the event `view-call` and which a main page answers on
//! the other hosts ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), item 2 of the view call). The shell answers
//! each call and returns its answer as the argument of the host call `viewReply`.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    placement::{Held, SurfaceKind},
    registry::{FAILED, Refusal},
    shell::Model,
    tab_overlays::{active_tabs, active_tabs_mut},
    view_regions::REGION_EVENTS,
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
    /// caller is the service that made a call for its spec surface `surface`, which receives the reply; None for a call of the
    /// surface itself ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    pub caller: Option<String>,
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
            caller: None,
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
    /// A message of the plugin UI protocol to the spec surfaces of the plugin, which the spec host serves to a service
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#messages)).
    Spec,
    TabParams,
    TabModified,
    TabKeep,
    TabFocus,
    TabError,
    TabDirectory,
    TabTitle,
    TabFooter,
    TabNotify,
    PageNotify,
    CommandRegister,
    Data,
    DataOn,
    StatusWatch,
    StatusUnwatch,
    Native,
    NativeOn,
    DataFile,
    State,
    SurfaceMenu,
    TextSizeRead,
    TextSizeOn,
    HostCall,
    CommandRun,
    NoticeReport,
    SettingsRead,
    SettingsOn,
    LogLevelsOn,
    ShortcutsRead,
    Contributions,
    ContributionsFail,
    Error,
    SidecarSend,
    SidecarOn,
    SidecarOnFailure,
    SessionWatch,
    SessionUnwatch,
    Files,
    DialogOpen,
    DialogClose,
    CompositionDeclaration,
    CompositionPlace,
    CompositionReport,
    Region,
    Refused(String),
}

/// route returns the route of command, the command of a call of a view: a `core.*` command runs as `runtime.command` runs it,
/// `tab.params` changes the params of the tab of the view, `tab.modified` reports whether the tab of the view holds changes that
/// are not saved, `tab.keep` reports whether the view has work in progress, `tab.error` reports the error of an operation of the
/// view, `tab.focus` reports the focused exposed element of the view, `tab.directory` reports the working directory of the surface
/// of the view, `tab.title` and `tab.footer` report the title and the footer text of the tab of the view, `tab.notify` gives the
/// card of the tab of the view a notice and `page.notify` gives its plugin one, `tab.progress` and `page.progress` set the progress
/// of a progress notice and `tab.done` and `page.done` end it, `runtime.command.register` registers a command that the view serves,
/// `runtime.data.get`, `set` and `replace` read and write the project data of the plugin of the view, `runtime.data.on` follows its changes, `runtime.status.watch` and
/// `runtime.status.unwatch` start and end the watch of a status, `runtime.native.call` passes the exposure of the view to the host,
/// `runtime.native.on` subscribes the view to a host event, `runtime.dataFile.append`, `read` and `remove` reach the data files
/// of the plugin of the view, `tab.state.read` and `tab.state.write` read and write the tab state of
/// the tab of the view and `overlay.state.read` and `overlay.state.write` the overlay state of a tab overlay, and `surface.menu`
/// opens the context menu of the surface of the view, and `runtime.textSize.read` and `runtime.textSize.on` read and follow the text
/// scale of the view ([rendering](../../../docs/spec/text-size.md#rendering)), `runtime.settings.read` and `runtime.settings.on`
/// read and follow the settings of the plugin of the view, `runtime.log.levels.on` follows the log levels, `runtime.shortcuts.read`
/// reads the shortcut rows of a view, `runtime.contributions` and `runtime.contributions.fail` read and fail the items of an extension
/// point of the plugin, `runtime.error` records an error that the view shows, `tab.footer` reports the footer of the tab of the
/// view, `tab.notify` and `page.notify` give the card of the tab and the plugin of the view a notice, and `tab.progress`, `tab.done`,
/// `page.progress` and `page.done` move a progress notice ([view_runtime](crate::view_runtime)); `runtime.links.open`, the clipboard
/// calls and `runtime.program.run` are answered by a host call ([view_host_calls](crate::view_host_calls)), and `runtime.command.run`
/// runs a command of the plugin on a named surface of its owner. `runtime.sidecar.send`, `runtime.sidecar.on` and
/// `runtime.sidecar.onFailure` send to the sidecar of the view and follow the messages and the failures of its session,
/// `runtime.session.watch` and `runtime.session.unwatch` start and end the screen watch of an owned session of the view, and
/// `runtime.files.watch` and `runtime.files.unwatch` start and end a file watch of the view ([view sidecars](crate::view_sidecars)),
/// and `runtime.dialog.open` and `runtime.dialog.close` open and close the dialog of the window ([dialogs](crate::dialogs)).
/// and `composition.declaration`, `composition.place` and `composition.report` read, place and report the composition of the view
/// ([view regions](crate::view_regions)), and the `document.*` and `image.*` calls run the document and image operations of the
/// surface of the view.
/// `runtime.theme` and `runtime.log.levels` are refused as not served, as every
/// host refuses them; every other call is refused as not implemented in the gpuikit workbench, which serves no other call yet.
pub fn route(command: &str) -> Route {
    match command {
        _ if command.starts_with("core.") => Route::Command,
        "ui.on" | "ui.state" | "ui.patch" | "ui.rows.reply" | "ui.scroll" => Route::Spec,
        "tab.params" => Route::TabParams,
        "tab.modified" => Route::TabModified,
        "tab.keep" => Route::TabKeep,
        "tab.focus" => Route::TabFocus,
        "tab.error" => Route::TabError,
        "tab.directory" => Route::TabDirectory,
        "tab.title" => Route::TabTitle,
        "tab.footer" => Route::TabFooter,
        "tab.notify" => Route::TabNotify,
        "page.notify" => Route::PageNotify,
        "runtime.command.register" => Route::CommandRegister,
        "runtime.data.get" | "runtime.data.set" | "runtime.data.replace" => Route::Data,
        "runtime.data.on" => Route::DataOn,
        "runtime.status.watch" => Route::StatusWatch,
        "runtime.status.unwatch" => Route::StatusUnwatch,
        "runtime.native.call" => Route::Native,
        "runtime.native.on" => Route::NativeOn,
        "runtime.dataFile.append" | "runtime.dataFile.read" | "runtime.dataFile.remove" => {
            Route::DataFile
        }
        "overlay.state.read" | "overlay.state.write" | "tab.state.read" | "tab.state.write" => {
            Route::State
        }
        "surface.menu" => Route::SurfaceMenu,
        "runtime.textSize.read" => Route::TextSizeRead,
        "runtime.textSize.on" => Route::TextSizeOn,
        _ if crate::view_host_calls::COMMANDS.contains(&command) => Route::HostCall,
        "runtime.command.run" => Route::CommandRun,
        "tab.progress" | "tab.done" | "page.progress" | "page.done" => Route::NoticeReport,
        "runtime.settings.read" => Route::SettingsRead,
        "runtime.settings.on" => Route::SettingsOn,
        "runtime.log.levels.on" => Route::LogLevelsOn,
        "runtime.shortcuts.read" => Route::ShortcutsRead,
        "runtime.contributions" => Route::Contributions,
        "runtime.contributions.fail" => Route::ContributionsFail,
        "runtime.error" => Route::Error,
        "runtime.sidecar.send" => Route::SidecarSend,
        "runtime.sidecar.on" => Route::SidecarOn,
        "runtime.sidecar.onFailure" => Route::SidecarOnFailure,
        "runtime.session.watch" => Route::SessionWatch,
        "runtime.session.unwatch" => Route::SessionUnwatch,
        "runtime.files.watch" | "runtime.files.unwatch" => Route::Files,
        "runtime.dialog.open" => Route::DialogOpen,
        "runtime.dialog.close" => Route::DialogClose,
        "composition.declaration" => Route::CompositionDeclaration,
        "composition.place" => Route::CompositionPlace,
        "composition.report" => Route::CompositionReport,
        "document.attach"
        | "document.load"
        | "document.zoom"
        | "document.go"
        | "document.capture"
        | "document.boxes"
        | "document.post"
        | "document.subscribe"
        | "document.unsubscribe"
        | "document.detach"
        | "image.attach"
        | "image.focus"
        | "image.caret"
        | "image.text"
        | "image.detach" => Route::Region,
        "runtime.theme" | "runtime.log.levels" => {
            Route::Refused(format!("view call {command} is not served"))
        }
        _ => Route::Refused(format!(
            "view call {command} is not implemented in the gpuikit workbench"
        )),
    }
}

/// MAX_SAFE_INTEGER is the largest integer that a JavaScript number holds exactly, the bound of `Number.isSafeInteger` that the page
/// checks.
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// data_file reads the params of a data file call of the view of call and returns its host call with its argument: `dataFileAppend
/// {surface, name, text}`, `dataFileRead {surface, name, from, to}`, whose from and to are non-negative integers, and `dataFileRemove
/// {surface, name}`, as the page checks them, with `tab: true` for a tab file of the surface; keeps_tab_files tells whether the surface keeps
/// a tab state, without which a call with `tab: true` is refused. The host checks the name and the range and finds the plugin by the
/// surface ([data files](../../../docs/spec/native-surfaces.md#data-files)).
pub fn data_file(call: &Call, keeps_tab_files: bool) -> Result<(&'static str, Value), String> {
    let (name, mut argument) = data_file_fields(call)?;
    let command = &call.command;
    let tab = match call.params.get("tab") {
        None => false,
        Some(Value::Bool(tab)) => *tab,
        Some(_) => return Err(format!("view call {command} requires tab as a boolean")),
    };
    if tab && !keeps_tab_files {
        return Err(format!(
            "view call {command}: plugin {} declares no surface.unload, so its view keeps no tab files",
            call.plugin
        ));
    }
    if tab {
        argument["tab"] = Value::Bool(true);
    }
    Ok((name, argument))
}

/// data_file_fields reads the members name, text, from and to of a data file call and returns its host call with its argument.
fn data_file_fields(call: &Call) -> Result<(&'static str, Value), String> {
    let command = &call.command;
    if !call.params.is_object() {
        return Err(format!("view call {command} requires an object"));
    }
    let name = call.params["name"]
        .as_str()
        .ok_or_else(|| format!("view call {command} requires a name"))?;
    match command.as_str() {
        "runtime.dataFile.append" => {
            let text = call.params["text"]
                .as_str()
                .ok_or_else(|| format!("view call {command} requires a text"))?;
            Ok((
                "dataFileAppend",
                json!({"surface": call.surface, "name": name, "text": text}),
            ))
        }
        "runtime.dataFile.read" => {
            let bound = |key: &str| {
                call.params[key]
                    .as_u64()
                    .filter(|value| *value <= MAX_SAFE_INTEGER)
            };
            match (bound("from"), bound("to")) {
                (Some(from), Some(to)) => Ok((
                    "dataFileRead",
                    json!({"surface": call.surface, "name": name, "from": from, "to": to}),
                )),
                _ => Err(format!(
                    "view call {command} requires from and to as non-negative integers"
                )),
            }
        }
        "runtime.dataFile.remove" => Ok((
            "dataFileRemove",
            json!({"surface": call.surface, "name": name}),
        )),
        _ => Err(format!("view call {command} is not a data file call")),
    }
}

/// modified reads the params of the view call `tab.modified`, true or false, as the surface context entry `tab.modified(value)` takes
/// its value, and refuses any other value ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub fn modified(params: &Value) -> Result<bool, String> {
    params
        .as_bool()
        .ok_or_else(|| format!("view call tab.modified requires true or false, not {params}"))
}

/// title reads the params of the view call `tab.title`: a text of 1 to 256 characters without control characters, which the tab shows
/// in place of its name, or null, which removes it; any other value is refused with the text of the page
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub fn title(params: &Value) -> Result<Option<String>, String> {
    match params {
        Value::Null => Ok(None),
        Value::String(text)
            if (1..=256).contains(&text.chars().count())
                && !text
                    .chars()
                    .any(|c| matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')) =>
        {
            Ok(Some(text.clone()))
        }
        _ => Err("a tab title must be 1 to 256 characters without control characters".to_string()),
    }
}

/// menu_point reads the params of the view call `surface.menu`, the point `{x, y}` of a right click in the coordinates of the view,
/// and refuses a point that is not two finite numbers ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
pub fn menu_point(params: &Value) -> Result<(f64, f64), String> {
    match (params["x"].as_f64(), params["y"].as_f64()) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x, y)),
        _ => Err("view call surface.menu requires x and y as finite numbers".to_string()),
    }
}

/// not_served returns the refusal of the view call command of a view whose surface has the kind kind when that kind presents nothing:
/// a service refuses the calls that present, `tab.*`, `surface.menu` and `runtime.dialog.open`, with `view call <command> is not
/// served to a service` ([services](../../../docs/spec/plugins.md#services)), a tab overlay refuses them with `view call <command> is
/// not served to a tab overlay` ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)), and None for every other call.
pub fn not_served(kind: SurfaceKind, command: &str) -> Option<String> {
    let presents = command.starts_with("tab.")
        || command == "surface.menu"
        || command == "runtime.dialog.open";
    match kind {
        SurfaceKind::Service if presents => {
            Some(format!("view call {command} is not served to a service"))
        }
        SurfaceKind::Overlay if presents => Some(format!(
            "view call {command} is not served to a tab overlay"
        )),
        _ => None,
    }
}

/// spec_tab_call returns the call of a service that names a spec surface of its plugin, `tab.state.read {surface}`,
/// `tab.state.write {surface, state}`, `tab.params {surface, params}`, `tab.title {surface, title}`, `tab.keep {surface, reason, on}`,
/// `tab.error {surface, text}`, `tab.notify {surface, kind, title, text, action, system}`, a project data call with `surface` or a
/// data file call with `tab: true` and `surface`, as the call of that surface with the params of a tab view,
/// and None for any other call; is_spec tells whether the window holds a surface as a spec surface of the plugin of the call. A spec
/// surface has no view of its own to call them ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn spec_tab_call(call: &Call, is_spec: impl Fn(&str) -> bool) -> Result<Option<Call>, String> {
    let members: &[&str] = match call.command.as_str() {
        "tab.state.read" => &[],
        "tab.state.write" => &["state"],
        "tab.params" => &["params"],
        "tab.title" => &["title"],
        "tab.keep" => &["reason", "on"],
        "tab.error" => &["text"],
        "tab.notify" => &[],
        "runtime.data.get" | "runtime.data.set" | "runtime.data.replace" | "runtime.data.on" => &[],
        "runtime.dataFile.append" | "runtime.dataFile.read" | "runtime.dataFile.remove" => &[],
        _ => return Ok(None),
    };
    let Some(fields) = call.params.as_object() else {
        return Ok(None);
    };
    let Some(named) = fields.get("surface") else {
        return Ok(None);
    };
    let surface = named.as_str().unwrap_or_default(); // default: a surface member that is no text is the empty name, refused below
    // A data file call that names a spec surface names a tab file of that surface, so it holds tab true; the files of the plugin belong
    // to no surface.
    let file = call.command.starts_with("runtime.dataFile.");
    if file && fields.get("tab") != Some(&Value::Bool(true)) {
        return Err(format!(
            "view call {} takes surface only with tab true",
            call.command
        ));
    }
    // A project data call that names a spec surface keeps its other members and reads the project of that surface, a data file call
    // names the tab file of that surface, and a notice keeps its notice fields, which the check of tab.notify checks as for a view.
    if call.command.starts_with("runtime.data.") || file || call.command == "tab.notify" {
        if surface.is_empty() || !is_spec(surface) {
            return Err(format!(
                "ui {surface}: not a mounted spec surface of {}",
                call.plugin
            ));
        }
        let mut rest = fields.clone();
        rest.remove("surface");
        let mut target = call.clone();
        target.surface = surface.to_string();
        target.params = Value::Object(rest);
        target.caller = Some(call.surface.clone());
        return Ok(Some(target));
    }
    if surface.is_empty()
        || fields.len() != members.len() + 1
        || !members.iter().all(|member| fields.contains_key(*member))
    {
        let mut names = vec!["surface"];
        names.extend_from_slice(members);
        return Err(format!(
            "view call {} takes only {}",
            call.command,
            names.join(" and ")
        ));
    }
    if !is_spec(surface) {
        return Err(format!(
            "ui {surface}: not a mounted spec surface of {}",
            call.plugin
        ));
    }
    let mut target = call.clone();
    target.surface = surface.to_string();
    target.caller = Some(call.surface.clone());
    target.params = match call.command.as_str() {
        "tab.state.write" => fields["state"].clone(),
        "tab.params" => json!({"params": fields["params"]}),
        "tab.title" => fields["title"].clone(),
        "tab.keep" => json!({"reason": fields["reason"], "on": fields["on"]}),
        "tab.error" => fields["text"].clone(),
        _ => Value::Null,
    };
    Ok(Some(target))
}

/// status_surface returns the spec surface that the registration `{kind: "status", name, surface}` of the service call names, None
/// for a registration without `surface` or of another surface kind, and refuses a surface that is_spec does not hold as a spec
/// surface of the plugin ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn status_surface(
    call: &Call,
    kind_of_surface: SurfaceKind,
    is_spec: impl Fn(&str) -> bool,
) -> Result<Option<String>, String> {
    let payload = &call.params["payload"];
    let Some(named) = payload.get("surface") else {
        return Ok(None);
    };
    if payload["kind"] != "status" || kind_of_surface != SurfaceKind::Service {
        return Ok(None);
    }
    match named.as_str() {
        Some(surface) if !surface.is_empty() && is_spec(surface) => Ok(Some(surface.to_string())),
        _ => Err(format!(
            "view call registered status {} surface {} is not a spec surface of {}",
            payload["name"].as_str().unwrap_or_default(), // default: a status name that is no text is shown empty in the message
            named
                .as_str()
                .map_or_else(|| named.to_string(), str::to_string),
            call.plugin
        )),
    }
}

/// directory reads the params of the view call `tab.directory`, an absolute path, which the surface of the tab reports as its working
/// directory, or null, which removes it, as the surface context entry `tab.directory(path)` takes its value, and refuses any other
/// value with the text of that entry ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub fn directory(params: &Value) -> Result<Option<String>, String> {
    match params {
        Value::Null => Ok(None),
        Value::String(path) if path.starts_with('/') => Ok(Some(path.clone())),
        _ => Err("a tab directory must be an absolute path".to_string()),
    }
}

/// KINDS are the kinds of a registration, and the kind of the declarations of the start values that holds each
/// ([relay](../../../docs/spec/exposure.md#relay)).
pub const KINDS: [(&str, &str); 3] = [
    ("status", "status"),
    ("command", "commands"),
    ("element", "element"),
];

/// LAYER_FRAME_ELEMENTS are the elements of the layer head, which core registers for the view that draws them with
/// `core.exposure.register`; a surface does not register them itself through `registered`
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
pub const LAYER_FRAME_ELEMENTS: [&str; 7] = [
    "core.layer.chip",
    "core.layer.move",
    "core.layer.resize",
    "core.layer.home",
    "core.tab.overlay",
    "core.layer.hide",
    "core.layer.off",
];

/// core_registration reads the params `{kind, name}` of the core command `core.exposure.register` of call, a view whose surface has
/// the kind kind_of_surface, and returns the registration that core records for that view: only an element of the layer frame, and
/// not for a service, which presents nothing ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
pub fn core_registration(call: &Call, kind_of_surface: SurfaceKind) -> Result<Registration, String> {
    let (Some(kind), Some(entry)) = (call.params["kind"].as_str(), call.params["name"].as_str()) else {
        return Err(format!(
            "core.exposure.register requires {{kind, name}} as texts, not {}",
            call.params
        ));
    };
    if kind != "element" || !LAYER_FRAME_ELEMENTS.contains(&entry) {
        return Err(format!("core does not register {kind} {entry} for a surface"));
    }
    if kind_of_surface == SurfaceKind::Service {
        return Err(format!(
            "core.exposure.register element {entry} is not served to a service"
        ));
    }
    Ok(Registration {
        surface: call.surface.clone(),
        generation: call.generation,
        kind: kind.to_string(),
        name: entry.to_string(),
    })
}

/// DOCUMENT_COMMANDS are the core document commands that a view registers through `registered`
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
pub const DOCUMENT_COMMANDS: [&str; 2] = ["core.surface.hit", "core.surface.clock"];

/// COMPOSITION_CALLS are the host calls of the composition and the regions of a view, which a view operates through its composition
/// and not through `runtime.native.call`.
const COMPOSITION_CALLS: [&str; 2] = ["compositionDeclare", "compositionPlace"];

/// REQUEST_EVENT is the host event that carries a request of the exposure to a view, which a view subscribes to through
/// `runtime.native.on` beside the region events.
pub const REQUEST_EVENT: &str = "exposure-request";

/// holds_view_entries returns whether a view of surface registered an entry that its document answers in a window snapshot: a
/// registration of surface that is not a status that a service registered there, which served lists as (spec surface, service,
/// name). A spec surface has no view, so the statuses of its service alone ask no document of it
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn holds_view_entries(
    registrations: &[Registration],
    served: &[(String, String, String)],
    surface: &str,
) -> bool {
    registrations.iter().any(|entry| {
        entry.surface == surface
            && !served.iter().any(|(spec, _, name)| {
                spec == surface && entry.kind == "status" && *name == entry.name
            })
    })
}

/// Registration is an entry that the view of a surface registered: the generation of its document, the kind and the name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Registration {
    pub surface: String,
    pub generation: u64,
    pub kind: String,
    pub name: String,
}

/// Native is a host call that a view sends through `runtime.native.call`
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), view exposure): the registration of an entry, the reply of
/// the view to a request of the exposure, the argument of the host call `exposureReply`, and a value of a watched status with its
/// name and its version.
#[derive(Debug, PartialEq)]
pub enum Native {
    Registered,
    Reply(Value),
    Changed {
        name: String,
        value: Value,
        version: u64,
    },
}

/// native reads the params of `runtime.native.call` of call. The reply `{id, result}` or `{id, error: {code, message}}` gains the
/// surface of the view, so the host answers the request that it forwarded to that view, and the value of a status keeps its version,
/// which orders the values of the status. A host call of the composition and the regions is refused as not served, and every other host call as
/// not implemented in the gpuikit workbench.
pub fn native(call: &Call) -> Result<Native, String> {
    let name = params_name(&call.params)?;
    let payload = &call.params["payload"];
    match name {
        "registered" => Ok(Native::Registered),
        "exposureReply" => exposure_reply(&call.surface, payload).map(Native::Reply),
        "changed" => {
            let name = payload["name"].as_str().filter(|name| !name.is_empty());
            let version = payload["version"].as_u64().filter(|version| *version > 0);
            match (name, payload.get("value"), version) {
                (Some(name), Some(value), Some(version)) => Ok(Native::Changed {
                    name: name.to_string(),
                    value: value.clone(),
                    version,
                }),
                _ => Err(
                    "view call changed requires a non-empty name, a value and a positive integer version"
                        .to_string(),
                ),
            }
        }
        _ if COMPOSITION_CALLS.contains(&name)
            || name.starts_with("document")
            || name.starts_with("image") =>
        {
            Err(format!(
                "view call runtime.native.call {name} is not served: a view operates its regions through its composition"
            ))
        }
        _ => Err(format!(
            "view call runtime.native.call {name} is not implemented in the gpuikit workbench"
        )),
    }
}

/// changed_surface returns the surface whose watches take the value of the view call `changed` of call: the spec surface that a
/// service names with `surface`, which is_spec holds as a spec surface of its plugin, and the surface of the call otherwise; a named
/// surface of any other view or of another surface is refused
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn changed_surface(
    call: &Call,
    kind_of_surface: SurfaceKind,
    is_spec: impl Fn(&str) -> bool,
) -> Result<String, String> {
    let payload = &call.params["payload"];
    let Some(named) = payload.get("surface") else {
        return Ok(call.surface.clone());
    };
    match named.as_str() {
        Some(surface)
            if kind_of_surface == SurfaceKind::Service
                && !surface.is_empty()
                && is_spec(surface) =>
        {
            Ok(surface.to_string())
        }
        _ => Err(format!(
            "view call changed status {} surface {} is not a spec surface of {}",
            payload["name"].as_str().unwrap_or_default(), // default: a status name that is no text is shown empty in the message
            named
                .as_str()
                .map_or_else(|| named.to_string(), str::to_string),
            call.plugin
        )),
    }
}

/// changed returns the argument of the host call `exposureChanged` that passes value, a value of the status name that the view of
/// surface sent, to the watches of the host: the value is sent as its text with the surface.
pub fn changed(surface: &str, name: &str, value: &Value) -> Value {
    json!({"name": name, "surface": surface, "value": value.to_string()})
}

/// exposure_reply returns the text of the argument of `exposureReply` for payload, the reply of the view of surface: `{id, surface,
/// result}` or `{id, surface, error: {code, message}}` with an integer code and a text message, and refuses another form.
fn exposure_reply(surface: &str, payload: &Value) -> Result<Value, String> {
    let refused = || {
        format!(
            "view call exposureReply requires {{id, result}} or {{id, error: {{code, message}}}}, not {payload}"
        )
    };
    let members = payload.as_object().ok_or_else(refused)?;
    let id = members
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(refused)?;
    let error = |error: &Value| {
        error.as_object().is_some_and(|members| members.len() == 2)
            && error["code"].is_i64()
            && error["message"].is_string()
    };
    let (member, answer) = match (members.get("result"), members.get("error")) {
        (Some(result), None) if members.len() == 2 => ("result", result),
        (None, Some(failure)) if members.len() == 2 && error(failure) => ("error", failure),
        _ => return Err(refused()),
    };
    let mut reply = json!({"id": id, "surface": surface});
    reply[member] = answer.clone();
    Ok(Value::String(reply.to_string()))
}

/// SPEC_EVENTS are the view events of the plugin UI protocol that core sends to a service that subscribed with `ui.on`
/// ([messages](../../../docs/spec/plugin-ui.md#messages), SPEC_EVENTS of view-answer.js).
pub const SPEC_EVENTS: [&str; 4] = ["ui.mounted", "ui.unmounted", "ui.rows", "ui.scrolled"];

/// native_on reads the params `{name}` of `runtime.native.on`, the host event that a view of the kind kind subscribes to:
/// `exposure-request`, `group-choice` and the events of the regions ([REGION_EVENTS]) are served, the events of [SPEC_EVENTS] are
/// served to a service, whose subscription is `ui.on`, and every other name is refused as not served, as the native handle of a plugin
/// page refuses it.
pub fn native_on(params: &Value, kind: SurfaceKind) -> Result<(), String> {
    let name = params["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "view call runtime.native.on requires a non-empty name".to_string())?;
    if SPEC_EVENTS.contains(&name) {
        return match kind {
            SurfaceKind::Service => Ok(()),
            _ => Err(format!("native event {name} is served only to a service")),
        };
    }
    match name {
        REQUEST_EVENT | crate::group_choices::CHOICE_EVENT => Ok(()),
        _ if REGION_EVENTS.contains(&name) => Ok(()),
        _ => Err(format!("native event {name} is not served")),
    }
}

/// registration reads the payload `{kind, name}` of `runtime.native.call {name: "registered"}` of call, a view whose surface has the
/// kind kind_of_surface and whose start values declare declarations, and returns its registration ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), view
/// exposure). A kind or a name that is no text, a kind other than status, command and element, an element of a service, a command
/// other than a core document command and an entry that the declarations do not hold are refused.
pub fn registration(
    call: &Call,
    kind_of_surface: SurfaceKind,
    declarations: &Value,
) -> Result<Registration, String> {
    let payload = &call.params["payload"];
    let (Some(kind), Some(entry)) = (payload["kind"].as_str(), payload["name"].as_str()) else {
        return Err(format!(
            "view call registered requires {{kind, name}} as texts, not {payload}"
        ));
    };
    let Some((_, declared)) = KINDS.iter().find(|(known, _)| *known == kind) else {
        return Err(format!("unknown exposure kind {kind}"));
    };
    if kind == "element" && kind_of_surface == SurfaceKind::Service {
        return Err(format!(
            "view call registered element {entry} is not served to a service"
        ));
    }
    if kind == "command" && !DOCUMENT_COMMANDS.contains(&entry) {
        return Err(format!(
            "view call registered: command {entry} is registered through runtime.command.register"
        ));
    }
    // The elements of the layer frame of a view are registered by core, through core.exposure.register.
    if kind == "element" && LAYER_FRAME_ELEMENTS.contains(&entry) {
        return Err(format!("core element {entry} must be registered by core"));
    }
    if !declares(declarations, declared, entry) {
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

/// declares returns whether declarations, the declarations of the start values of a view, hold name in their member kind.
pub fn declares(declarations: &Value, kind: &str, name: &str) -> bool {
    declarations[kind]
        .as_array()
        .is_some_and(|entries| entries.iter().any(|known| known["name"] == name))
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

/// served_to_a_tab refuses the view call command of the view of surface with `view call <command> is served to a tab only` when the
/// window holds surface as a section or a dialog: the start values that the placement sent for it name its section or its dialog.
/// The kind comes from the surface that the window holds and not from the form of its id, which the spec does not give a tab
/// ([tab parameters](../../../docs/spec/plugins.md#pluginjson)).
pub fn served_to_a_tab(held: &Held, surface: &str, command: &str) -> Result<(), String> {
    match held.starts.get(surface) {
        Some(start) if !start["section"].is_null() || !start["dialog"].is_null() => {
            Err(format!("view call {command} is served to a tab only"))
        }
        _ => Ok(()),
    }
}

impl Model {
    /// replace_tab_params runs the call `tab.params` of the view of the tab surface: it checks params as the open of a tab checks
    /// them and stores them with the tab in the shown layout, removes them for null, and changes nothing for params equal to the
    /// stored ones ([tab parameters](../../../docs/spec/plugins.md#pluginjson)). A tab that the shown layout of the window does not
    /// hold is refused; the caller refuses a section or a dialog first ([served_to_a_tab]).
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
    reply.insert(
        "surface".into(),
        json!(call.caller.as_deref().unwrap_or(&call.surface)), // default: a call without a caller answers to the surface that it named
    );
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
