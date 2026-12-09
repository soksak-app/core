//! The placement of the surfaces of a window of the gpuikit workbench ([native views](../../../docs/spec/hosts.md#native-views)): the
//! lines that a frame left ([surfaces](crate::surfaces)) become the request of the preparation `syncSurfaces`, with the declaration
//! of each composition that the host does not hold yet, which the workbench sends before the request, and the start values of each
//! view that the host does not hold ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use std::collections::{HashMap, HashSet};

use gpui_kit::{Pixels, px};
use serde_json::{Map, Value, json};

use crate::{
    declarations::declarations,
    layers::Layer,
    layout::{spaces::space_tabs, state::read_state},
    plugins::{LoadedPlugin, TabOverlay},
    shell::{Model, Project, Screen},
    sidebar_sections::{DrawnSection, DrawnSidebar},
    surfaces::{Placement, Shape, TopItem},
};

/// KINDS are the kinds of the declaration entries of the start values of a view, in the order of their members.
const KINDS: [&str; 3] = ["status", "commands", "element"];

/// The layer of the seat of a card, a sidebar, a hidden mount and a service, and the layer of the seat of a layer, which order the
/// surface hosts of the window ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)).
const CARD_LAYER: u8 = 10;
const LAYER_LAYER: u8 = 20;
/// The layer of the seat of a dialog surface, above every other surface host of the window
/// ([dialog seat](../../../docs/spec/native-surfaces.md#dialog-seat)).
const DIALOG_LAYER: u8 = 30;

/// Held is what the host of the window holds from the preparations that it took: the surfaces whose composition it holds, the start
/// values of each view as they were sent, the entries of the surfaces of the last preparation and that preparation without its
/// start values, which a request with the same layout and the same start values repeats, and the refusal of each tab whose view
/// did not start, which a later placement of the same refusal does not show again. frames holds the declared frame `{x, y, w, h}`
/// of each surface of the placement in window points, the bounds of its slot, which `core.surfaces` states beside the applied frame
/// of the request. resend is whether the host refused the last request: it then holds no start values, and the next request carries
/// the start values of each view ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub declared: HashSet<String>,
    pub starts: HashMap<String, Value>,
    pub surfaces: Vec<Value>,
    pub last: Option<Value>,
    pub refused: HashMap<String, String>,
    pub frames: HashMap<String, Value>,
    pub resend: bool,
}

/// Built is the placement of the lines of a frame: the arguments of `compositionDeclare` that precede the request, in the order of
/// the surfaces, the argument of `syncSurfaces`, the refusal of each tab whose view does not start, what the host holds after it
/// takes the request, and the services that the host holds with other start values, which the window restarts with `viewReload`
/// after the placement ([services](../../../docs/spec/plugins.md#services)).
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub declares: Vec<Value>,
    pub request: Value,
    pub refusals: Vec<String>,
    pub held: Held,
    pub reloads: Vec<String>,
}

/// SERVICE is the start of the id of a service surface, `service/<window>/<plugin>`
/// ([services](../../../docs/spec/plugins.md#services)).
pub const SERVICE: &str = "service/";

/// OVERLAY is the start of the id of a tab overlay surface, `overlay/<tab id>/<overlay>`
/// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
pub const OVERLAY: &str = "overlay/";

/// DIALOG is the start of the id of a dialog surface, `dialog/<window>/<plugin>/<name>`
/// ([dialogs](../../../docs/spec/plugins.md#dialogs)).
pub const DIALOG: &str = "dialog/";

/// SurfaceKind is the kind of a view surface of a window: a tab, the service of a plugin, a tab overlay, or a dialog. The window tells it from
/// what it holds ([Model::surface_kind]); the form of an id tells it only for an id that the window does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Tab,
    Service,
    Overlay,
    Dialog,
}

impl SurfaceKind {
    /// of returns the kind that the form of the surface id states: a service for an id that starts with `service/`, a tab overlay for
    /// an id that starts with `overlay/`, and a tab otherwise. A tab id may have either form, so only an id that the window does not
    /// hold as a tab is read this way ([surface ids](../../../docs/spec/exposure.md#surface-ids)).
    pub fn of(id: &str) -> Self {
        if id.starts_with(SERVICE) {
            Self::Service
        } else if id.starts_with(OVERLAY) {
            Self::Overlay
        } else if id.starts_with(DIALOG) {
            Self::Dialog
        } else {
            Self::Tab
        }
    }

    /// name returns the kind as `core.surfaces` reports it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Service => "service",
            Self::Overlay => "overlay",
            Self::Dialog => "dialog",
        }
    }
}

impl Model {
    /// surface_kind returns the kind of the surface id from what the window holds, not from the form of the id
    /// ([surface ids](../../../docs/spec/exposure.md#surface-ids)).
    /// A tab that a space of the window holds is a tab whatever its id holds, as no form limits a tab id; any other id has the form
    /// that its kind states.
    pub fn surface_kind(&self, id: &str) -> SurfaceKind {
        if held_tab(self, id) {
            SurfaceKind::Tab
        } else {
            SurfaceKind::of(id)
        }
    }

    /// is_spec_surface returns whether a space of the window holds the tab id of plugin and plugin declares the spec composition
    /// `{kind: "spec", ui}` for its surface ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    pub fn is_spec_surface(&self, plugin: &str, id: &str) -> bool {
        self.surface_kind(id) == SurfaceKind::Tab
            && self
                .held_tabs()
                .iter()
                .any(|tab| tab["id"] == id && tab["plugin"] == plugin)
            && self.plugins.iter().any(|loaded| {
                loaded.id == plugin
                    && loaded
                        .composition
                        .as_ref()
                        .is_some_and(|composition| composition["kind"] == "spec")
            })
    }

    /// overlay_parts returns the tab id and the overlay name of the surface id of a tab overlay, None for a surface of another kind,
    /// a tab whose id has the form of an overlay id included.
    pub fn overlay_parts<'a>(&self, id: &'a str) -> Option<(&'a str, &'a str)> {
        if self.surface_kind(id) == SurfaceKind::Overlay {
            overlay_of(id)
        } else {
            None
        }
    }
}

/// service_id returns the id of the service surface of plugin in the window named window.
pub fn service_id(window: &str, plugin: &str) -> String {
    format!("{SERVICE}{window}/{plugin}")
}

/// overlay_id returns the id of the surface of the tab overlay overlay over the tab tab.
pub fn overlay_id(tab: &str, overlay: &str) -> String {
    format!("{OVERLAY}{tab}/{overlay}")
}

/// overlay_of returns the tab id and the overlay name of an id of the form of a tab overlay surface id, None for an id of another form.
/// The overlay name `<plugin>.<id>` holds no `/`, so the last `/` ends the tab id, which may hold one
/// ([surface ids](../../../docs/spec/exposure.md#surface-ids)).
pub fn overlay_of(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(OVERLAY)?.rsplit_once('/')
}

/// declared_overlay returns the plugin that declares the overlay named name among the loaded plugins of model and its declaration,
/// None for a name that no loaded plugin declares.
pub fn declared_overlay<'a>(
    model: &'a Model,
    name: &str,
) -> Option<(&'a LoadedPlugin, &'a TabOverlay)> {
    model.plugins.iter().find_map(|plugin| {
        plugin
            .overlays
            .iter()
            .find(|overlay| overlay.name(&plugin.id) == name)
            .map(|overlay| (plugin, overlay))
    })
}

/// held_service returns the id of the service of the plugin plugin that held states that the host holds in the window named window,
/// and refuses a plugin without a service in that placement with `plugin <plugin> has no service in this window`
/// ([services](../../../docs/spec/plugins.md#services)).
pub fn held_service(held: &Held, window: &str, plugin: &Value) -> Result<String, String> {
    let named = plugin.as_str().ok_or_else(|| {
        format!("core.service.reload: the parameter plugin is {plugin}, not a text")
    })?;
    let id = service_id(window, named);
    match held.declared.contains(&id) {
        true => Ok(id),
        false => Err(format!("plugin {named} has no service in this window")),
    }
}

/// Service is the service surface of a loaded plugin with `service`: its id, its plugin, its composition `{kind: "view", page}`, the
/// programs of the plugin and its start values.
struct Service {
    id: String,
    plugin: String,
    composition: Value,
    programs: Value,
    start: Value,
}

/// view_process returns the value of the setting `viewProcess`, `plugin` or `view`, and refuses another value.
fn view_process(model: &Model) -> Result<String, String> {
    match model.applied("viewProcess").0 {
        Value::String(process) if process == "plugin" || process == "view" => Ok(process),
        other => Err(format!(
            "the setting viewProcess is {other}, not plugin or view"
        )),
    }
}

/// services returns the service surface of each loaded plugin with `service` in the window that model shows, in the order of the
/// plugins: its start values carry `params` null, the origin `{directory: null}`, the project of the window or null, and `section`
/// and `dialog` null ([services](../../../docs/spec/plugins.md#services)).
fn services(model: &Model, process: &str) -> Result<Vec<Service>, String> {
    let project = model.opened().map_or(
        Value::Null,
        |project| json!({"id": project.id, "root": project.root}),
    );
    let mut services = Vec::new();
    for plugin in &model.plugins {
        let Some(page) = &plugin.service else {
            continue;
        };
        services.push(Service {
            id: service_id(&model.window, &plugin.id),
            plugin: plugin.id.clone(),
            composition: json!({"kind": "view", "page": page}),
            programs: plugin.programs.clone(),
            start: json!({
                "params": null,
                "origin": {"directory": null},
                "project": project,
                "declarations": declarations_of(plugin)?,
                "diagnostics": null,
                "section": null,
                "dialog": null,
                "icon": null,
                "process": process,
            }),
        });
    }
    Ok(services)
}

/// services_pending returns whether the services of the window that model shows differ from the services that held states that the
/// host holds: a service that the host does not hold, one whose start values changed and a held service of a plugin that is no
/// longer loaded each need a placement, also when no frame drew other lines.
pub fn services_pending(model: &Model, held: &Held) -> Result<bool, String> {
    let services = services(model, &view_process(model)?)?;
    let changed = services
        .iter()
        .any(|service| held.starts.get(&service.id) != Some(&service.start));
    let left = held.surfaces.iter().any(|placed| {
        placed["id"].as_str().is_some_and(|id| {
            model.surface_kind(id) == SurfaceKind::Service
                && !services.iter().any(|service| service.id == id)
        })
    });
    Ok(changed || left)
}

/// declarations_of returns the declarations of the start values of a view of plugin: for each kind, the entries of that kind that a
/// surface document registers, in the order of `exposure.json`, and then the entries of that kind of the `exposes` of the plugin, in
/// the order of plugin.json. An `exposes` member of a kind that is not a list is refused with the plugin and the kind.
pub fn declarations_of(plugin: &LoadedPlugin) -> Result<Value, String> {
    let mut declared = Map::new();
    for kind in KINDS {
        let mut entries = declarations().surface_document(kind).to_vec();
        match plugin.exposes.get(kind) {
            // default: a plugin without entries of a kind adds none.
            None => {}
            Some(Value::Array(own)) => entries.extend(own.iter().cloned()),
            Some(other) => {
                return Err(format!(
                    "plugin {}: exposes.{kind} is {other}, not a list",
                    plugin.id
                ));
            }
        }
        declared.insert(kind.to_string(), Value::Array(entries));
    }
    Ok(Value::Object(declared))
}

/// shown_tab returns the id of the card and the entry of the tab id in the active space of project, or None when no card of that
/// space holds the tab.
fn shown_tab(project: &Project, id: &str) -> Result<Option<(String, Value)>, String> {
    let Some(space) = project.active_space() else {
        return Ok(None);
    };
    let root = read_state(&space["layout"]["state"])
        .map_err(|error| format!("project {}: {error}", project.id))?;
    Ok(root.cards().into_iter().find_map(|card| {
        let tabs = card.data.as_ref()?.get("tabs")?.as_array()?;
        tabs.iter()
            .find(|tab| tab["id"].as_str() == Some(id))
            .map(|tab| (card.id.clone(), tab.clone()))
    }))
}

/// held_tab returns whether a space of a project that the window opened holds the tab id in its layout or as a layer, which keeps
/// the view of the tab in the window while another space or screen shows.
fn held_tab(model: &Model, id: &str) -> bool {
    model.is_layer(id)
        || model
            .open
            .iter()
            .filter_map(|project| model.project(project))
            .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
            // silent: the reader of the project refused a space whose state does not read and showed that error.
            .filter_map(|space| read_state(&space["layout"]["state"]).ok())
            .any(|root| {
                root.cards().iter().any(|card| {
                    card.data
                        .as_ref()
                        .and_then(|data| data["tabs"].as_array())
                        .is_some_and(|tabs| tabs.iter().any(|tab| tab["id"].as_str() == Some(id)))
                })
            })
}

/// origin_of returns the origin of the view tab tab of the plugin plugin, `{directory}` with an absolute path or null, and refuses
/// a missing origin and one of another form with the tab and its plugin ([tab origin](../../../docs/spec/projects.md#tab-origin)).
fn origin_of(tab: &Value, id: &str, plugin: &str) -> Result<Value, String> {
    // default: a tab without origin is refused below as a missing origin.
    let origin = tab.get("origin").unwrap_or(&Value::Null);
    let valid = origin.as_object().is_some_and(|members| {
        members.len() == 1
            && match members.get("directory") {
                Some(Value::Null) => true,
                Some(Value::String(path)) => path.starts_with('/'),
                _ => false,
            }
    });
    match valid {
        true => Ok(origin.clone()),
        false => Err(format!(
            "tab {id} of plugin {plugin}: the origin {origin} is not {{directory}} with an absolute path or null, so its view does not start"
        )),
    }
}

/// start_icon returns the start value icon of the view of the surface id of plugin: the icon of the plugin for the view of a tab, and
/// null for a tab overlay and a tab of a plugin without an icon, because only a tab becomes a layer, whose head draws the icon
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
fn start_icon(id: &str, plugin: &LoadedPlugin) -> Value {
    match (SurfaceKind::of(id), &plugin.icon) {
        (SurfaceKind::Tab, Some(icon)) => Value::String(icon.clone()),
        _ => Value::Null,
    }
}

/// View is the view of a slot of a tab or of a tab overlay: the plugin whose page draws it, its composition, and the `params` and
/// the `origin` of its start values.
struct View<'a> {
    plugin: &'a LoadedPlugin,
    composition: &'a Value,
    params: Value,
    origin: Value,
}

/// Refused is why a slot has no view: an error that fails the placement, or the refusal of the origin of its tab, which leaves the
/// slot out of the request.
enum Refused {
    Placement(String),
    Origin(String),
}

/// view_of returns the view of the slot id over the stored tab tab of the shown space. A tab takes the view composition of its
/// plugin and its own `params`; a tab overlay `overlay/<tab id>/<overlay>` takes the composition of the overlay of the plugin that
/// declares it and the `params` `{tab: <tab id>}`. Both take the origin of the tab ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
fn view_of<'a>(model: &'a Model, id: &str, tab: &Value) -> Result<View<'a>, Refused> {
    // default: a stored tab may have no plugin (layout/stored.json), and the empty plugin names no loaded plugin.
    let tab_plugin = tab["plugin"].as_str().unwrap_or_default();
    if let Some((tab_id, name)) = model.overlay_parts(id) {
        let (plugin, overlay) = declared_overlay(model, name).ok_or_else(|| {
            Refused::Placement(format!(
                "surface {id}: no loaded plugin declares the tab overlay {name}"
            ))
        })?;
        return Ok(View {
            plugin,
            composition: &overlay.composition,
            params: json!({"tab": tab_id}),
            origin: origin_of(tab, tab_id, tab_plugin).map_err(Refused::Origin)?,
        });
    }
    let plugin = model
        .plugins
        .iter()
        .find(|plugin| plugin.surface && plugin.id == tab_plugin)
        .ok_or_else(|| {
            Refused::Placement(format!("surface {id}: plugin {tab_plugin} has no surface"))
        })?;
    let composition = plugin
        .composition
        .as_ref()
        .filter(|composition| composition["kind"] == "view")
        .ok_or_else(|| {
            Refused::Placement(format!(
                "plugin {tab_plugin}: surface.composition is {}, not a view composition",
                // default: the error names a missing composition as null.
                plugin.composition.clone().unwrap_or(Value::Null)
            ))
        })?;
    Ok(View {
        plugin,
        composition,
        // default: a tab without params gives its view the params null.
        params: tab.get("params").cloned().unwrap_or(Value::Null),
        origin: origin_of(tab, id, tab_plugin).map_err(Refused::Origin)?,
    })
}

/// kept returns whether the host keeps the held surface id as invisible: a tab that a space of the window still holds, and a tab
/// overlay whose tab a space of the window still holds and whose overlay a loaded plugin declares, so a hidden overlay keeps its view
/// until its tab closes or its plugin leaves ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)). An unloaded tab is not
/// kept, so the host releases its view ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
fn kept(model: &Model, id: &str) -> bool {
    match model.overlay_parts(id) {
        Some((tab, name)) => held_tab(model, tab) && declared_overlay(model, name).is_some(),
        None => held_tab(model, id) && !model.tab_unloaded(id),
    }
}

/// hidden_mounts returns each view tab that the window mounts while it is hidden, with the project whose space holds it: while the
/// setting `memorySaver` is off, each tab of a loaded plugin with a surface in a space of a project that the window opened mounts at
/// startup ([memory saver](../../../docs/spec/plugins.md#memory-saver)). An unloaded tab stays out, so its show restores it.
fn hidden_mounts(model: &Model) -> Vec<(&Project, Value)> {
    if model.applied("memorySaver").0 == Value::Bool(true) {
        return Vec::new();
    }
    let mut mounts = Vec::new();
    for project in model.open.iter().filter_map(|id| model.project(id)) {
        // silent: the reader of the project refused a space whose state does not read and showed that error.
        let Ok(tabs) = space_tabs(&project.record) else {
            continue;
        };
        // The tab of a layer has its seat at the frame of the layer (seated_layers), not a hidden mount.
        for tab in tabs.into_iter().filter(|tab| tab.get("layer").is_none()) {
            let viewed = tab["plugin"].as_str().is_some_and(|plugin| {
                model
                    .plugins
                    .iter()
                    .any(|loaded| has_view(loaded) && loaded.id == plugin)
            });
            let unloaded = tab["id"].as_str().is_none_or(|id| model.tab_unloaded(id));
            // A tab whose stored params do not match its plugin shows the placeholder `params` and has no view, hidden too
            // ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
            let mismatched = model.stored_params_problem(&tab).is_some();
            if viewed && !unloaded && !mismatched {
                mounts.push((project, tab));
            }
        }
    }
    mounts
}

/// layer_seat returns the seat of the layer layer of a project of the window that model shows `{x, y, w, h, visible, raise}`: its
/// frame, visible while the layer is shown and its space is the shown space of the window, and else invisible, so the host keeps its
/// view ([layers](../../../docs/spec/plugins.md#layers)), and the raise of the layer
/// ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)).
fn layer_seat(model: &Model, layer: &Layer) -> Value {
    let shown = model.screen() == Screen::Work
        && model
            .shown_project_and_space()
            .is_some_and(|(project, space)| layer.project == project && layer.space == space);
    json!({
        "x": layer.frame.x,
        "y": layer.frame.y,
        "w": layer.frame.width,
        "h": layer.frame.height,
        "visible": layer.shown && shown,
        "raise": model.layer_raise(layer.id()),
    })
}

/// has_view returns whether loaded has a surface that a view draws: a plugin whose surface composition is a spec has none, as the
/// window draws its tree ([spec_host](crate::spec_host)).
fn has_view(loaded: &LoadedPlugin) -> bool {
    loaded.surface
        && loaded
            .composition
            .as_ref()
            .is_none_or(|composition| crate::spec_host::spec_ui_of(composition).is_none())
}

/// spec_starts returns the start values of each spec surface of a tab, `{params, origin, project, section, dialog}`, as of a view of
/// that surface: each tab of a plugin whose surface composition is a spec, of every space of every open project, with the project
/// whose space holds it, and the spec tab overlay that such a tab shows with the params `{tab}`. A tab that the memory saver unloaded
/// has none ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
pub fn spec_starts(model: &Model) -> Vec<(String, Value)> {
    let spec = |composition: &Value| crate::spec_host::spec_ui_of(composition).is_some();
    let mut starts = Vec::new();
    for project in model.open.iter().filter_map(|id| model.project(id)) {
        // silent: the reader of the project refused a space whose state does not read and showed that error.
        let Ok(tabs) = space_tabs(&project.record) else {
            continue;
        };
        for tab in &tabs {
            let (Some(id), Some(plugin)) = (tab["id"].as_str(), tab["plugin"].as_str()) else {
                continue;
            };
            if model.tab_unloaded(id) {
                continue;
            }
            let start = |params: Value| {
                json!({
                    "params": params,
                    // default: a tab stored without origin starts with the origin of no directory.
                    "origin": tab.get("origin").cloned().unwrap_or_else(|| json!({"directory": null})),
                    "project": {"id": project.id, "root": project.root},
                    "section": null,
                    "dialog": null,
                })
            };
            let drawn = model.plugins.iter().any(|loaded| {
                loaded.surface
                    && loaded.id == plugin
                    && loaded.composition.as_ref().is_some_and(spec)
            });
            if drawn {
                // default: a tab stored without params has the params null.
                starts.push((
                    id.to_string(),
                    start(tab.get("params").cloned().unwrap_or(Value::Null)),
                ));
            }
            if let Some(name) = tab["overlay"].as_str()
                && declared_overlay(model, name)
                    .is_some_and(|(_, overlay)| spec(&overlay.composition))
            {
                starts.push((overlay_id(id, name), start(json!({"tab": id}))));
            }
        }
    }
    starts
}

/// seated_layers returns each layer of a project of the window whose tab is not unloaded, whose plugin the window loaded with a
/// surface and whose stored params match that plugin, with its project.
fn seated_layers(model: &Model) -> Vec<(&Project, Layer)> {
    model
        .window_layers()
        .into_iter()
        // An unloaded tab stays out, as a hidden mount does, so the memory saver restores it ([memory saver](crate::memory_saver)).
        .filter(|layer| model.open.contains(&layer.project) && !model.tab_unloaded(layer.id()))
        .filter(|layer| {
            layer.tab["plugin"].as_str().is_some_and(|plugin| {
                model
                    .plugins
                    .iter()
                    .any(|loaded| has_view(loaded) && loaded.id == plugin)
            })
        })
        // A layer whose stored params do not match its plugin shows the placeholder `params` and has no view.
        .filter(|layer| model.stored_params_problem(&layer.tab).is_none())
        .filter_map(|layer| {
            model
                .project(&layer.project)
                .map(|project| (project, layer))
        })
        .collect()
}

/// layers_pending returns whether the seat of a layer of the window (layer_seat) differs from the seat that held states that the
/// host holds, or the host holds no seat of it, so the window places it also when no frame drew other lines: a place, a show and a
/// hide of a layer change no line of the frame.
pub fn layers_pending(model: &Model, held: &Held) -> bool {
    seated_layers(model).into_iter().any(|(_, layer)| {
        if held.refused.contains_key(layer.id()) {
            return false;
        }
        let seat = layer_seat(model, &layer);
        let seated = model.seat_of(&layer.tab);
        !held.surfaces.iter().any(|placed| {
            placed["id"] == seated.as_str()
                && ["x", "y", "w", "h", "visible", "raise"]
                    .iter()
                    .all(|key| placed[*key] == seat[*key])
        })
    })
}

/// dialog_pending returns whether the window shows a dialog surface, the open dialog or the shown modal, that held does not hold, or
/// held holds the surface of a dialog that is not the shown one, so the window places the dialog also when no frame drew other lines:
/// an open and an end of a dialog or a modal change no line of the frame.
pub fn dialog_pending(model: &Model, held: &Held) -> bool {
    let shown = model.keyboard_modal();
    let open = shown.as_deref();
    open.is_some_and(|id| !held.declared.contains(id))
        || held
            .starts
            .iter()
            .any(|(id, start)| !start["dialog"].is_null() && Some(id.as_str()) != open)
}

/// mounts_pending returns whether a hidden tab that the window mounts (hidden_mounts) is no surface that held states that the host
/// holds and has no refused origin, so the window places it also when no frame drew other lines.
pub fn mounts_pending(model: &Model, held: &Held) -> bool {
    hidden_mounts(model).iter().any(|(_, tab)| {
        tab["id"]
            .as_str()
            .is_some_and(|id| !held.declared.contains(id) && !held.refused.contains_key(id))
    })
}

/// build returns the placement of the lines of placement in the window that model shows, with what held states that the host holds,
/// or None when the request would repeat the last request with the same start values, which is not sent. Each slot is the surface of
/// a tab of the shown space, of the tab overlay that such a tab shows in its seat, or of a section of sidebars, the drawn sidebars of
/// the shown space, whose section surface takes the start values of a section view
/// ([section seats](../../../docs/spec/native-surfaces.md#section-seats)); each other section surface of sidebars follows as
/// invisible with a seat of no area, so every section surface has a seat in each placement. A view tab whose origin is refused stays out of
/// the request, with its refusal when held holds no refusal of the same text for it, and so does its overlay; each other surface
/// that the host holds and that `kept` keeps stays in the request as invisible, so the host keeps its view, and each hidden tab that
/// the window mounts (hidden_mounts) and that the request does not hold yet follows as invisible with a seat of no area.
/// The service of each loaded plugin with `service` follows them with a seat of no area that is never visible, and a service that
/// the host holds with other start values, such as the start values of another project, is a reload of the placement. A
/// slot of no surface of the shown space, a plugin without a view composition and a `viewProcess` that is not `plugin` or `view` fail
/// the placement.
pub fn build(
    model: &Model,
    placement: &Placement,
    held: &Held,
    sidebars: &[DrawnSidebar],
) -> Result<Option<Built>, String> {
    let mut table: Vec<Value> = Vec::new();
    let mut surfaces = Vec::new();
    let mut declares = Vec::new();
    let mut refusals = Vec::new();
    let mut next = Held::default();
    let mut sent = false;
    let mut reloads = Vec::new();
    let process = view_process(model)?;
    let dim = model.applied("dim").0 == Value::Bool(true);
    for slot in &placement.slots {
        let id = slot.surface.to_string();
        let project = model
            .opened()
            .ok_or_else(|| format!("surface {id} is drawn while the window shows no project"))?;
        if let Some(section) = SectionSeat::of(model, sidebars, &id)? {
            let applied = slot.applied();
            let mut entry = section.entry(
                [
                    applied.origin.x,
                    applied.origin.y,
                    applied.size.width,
                    applied.size.height,
                ],
                slot.visible(),
            );
            let bounds = slot.bounds;
            next.frames.insert(
                id.clone(),
                json!({
                    "x": f64::from(f32::from(bounds.origin.x)),
                    "y": f64::from(f32::from(bounds.origin.y)),
                    "w": f64::from(f32::from(bounds.size.width)),
                    "h": f64::from(f32::from(bounds.size.height)),
                }),
            );
            let start = section.start(project, &process)?;
            sent |= seat(
                &mut table,
                &mut next,
                &mut declares,
                &mut surfaces,
                held,
                (&mut entry, start),
                &section,
            );
            continue;
        }
        let tab_id = model.overlay_parts(&id).map_or(id.as_str(), |(tab, _)| tab);
        let (card, tab) = shown_tab(project, tab_id)?.ok_or_else(|| {
            format!(
                "surface {id} is no surface of the shown space of {}",
                project.id
            )
        })?;
        let view = match view_of(model, &id, &tab) {
            Ok(view) => view,
            Err(Refused::Placement(error)) => return Err(error),
            // The refusal of the origin of a tab is held by the tab, so the overlay of the same tab does not show it again.
            Err(Refused::Origin(refusal)) => {
                if held.refused.get(tab_id) != Some(&refusal) {
                    refusals.push(refusal.clone());
                }
                next.refused.insert(tab_id.to_string(), refusal);
                continue;
            }
        };
        let (plugin, composition) = (view.plugin, view.composition);
        let plugin_id = plugin.id.as_str();
        let focused = project
            .active_space()
            .and_then(|space| space["layout"]["focusedId"].as_str());
        let applied = slot.applied();
        // The seat layer orders the surface host among the hosts of the window: 10 for a card, 20 for a layer
        // (docs/spec/native-surfaces.md#surface-host-container).
        let mut entry = json!({
            "id": id,
            "layer": CARD_LAYER,
            "x": f64::from(f32::from(applied.origin.x)),
            "y": f64::from(f32::from(applied.origin.y)),
            "w": f64::from(f32::from(applied.size.width)),
            "h": f64::from(f32::from(applied.size.height)),
            "visible": slot.visible(),
            "dim": dim && focused != Some(card.as_str()),
            "plugin": plugin_id,
            "composition": composition,
            "programs": plugin.programs,
        });
        next.surfaces.push(entry.clone());
        let bounds = slot.bounds;
        next.frames.insert(
            id.clone(),
            json!({
                "x": f64::from(f32::from(bounds.origin.x)),
                "y": f64::from(f32::from(bounds.origin.y)),
                "w": f64::from(f32::from(bounds.size.width)),
                "h": f64::from(f32::from(bounds.size.height)),
            }),
        );
        let start = json!({
            "params": view.params,
            "origin": view.origin,
            "project": {"id": project.id, "root": project.root},
            "declarations": declarations_of(plugin)?,
            "diagnostics": null,
            "section": null,
            "dialog": null,
            "icon": start_icon(&id, plugin),
            "process": process,
        });
        if held.resend || held.starts.get(&id) != Some(&start) {
            entry["start"] = wire_start(&mut table, &start);
            sent = true;
        }
        next.starts.insert(id.clone(), start);
        if !held.declared.contains(&id) {
            declares.push(json!({"surface": id, "plugin": plugin_id, "composition": composition}));
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    // The surface of each layer stands at its frame, visible while it is shown in the shown space, and else invisible with the same
    // frame, so the host keeps its view ([layers](../../../docs/spec/plugins.md#layers)). The shown overlay of the tab of a layer takes
    // its seat, and the tab is kept invisible as a held surface, as under a card
    // ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    for (project, layer) in seated_layers(model) {
        let id = model.seat_of(&layer.tab);
        if next.declared.contains(&id) {
            continue;
        }
        let view = match view_of(model, &id, &layer.tab) {
            Ok(view) => view,
            Err(Refused::Placement(error)) => return Err(error),
            // The refusal of the origin of a tab is held by the tab, so the overlay of the same tab does not show it again.
            Err(Refused::Origin(refusal)) => {
                if held.refused.get(layer.id()) != Some(&refusal) {
                    refusals.push(refusal.clone());
                }
                next.refused.insert(layer.id().to_string(), refusal);
                continue;
            }
        };
        let seat = layer_seat(model, &layer);
        let mut entry = json!({
            "id": id, "layer": LAYER_LAYER, "raise": seat["raise"], "x": seat["x"], "y": seat["y"], "w": seat["w"], "h": seat["h"], "visible": seat["visible"], "dim": false,
            "plugin": view.plugin.id, "composition": view.composition, "programs": view.plugin.programs,
        });
        next.surfaces.push(entry.clone());
        next.frames.insert(
            id.clone(),
            json!({"x": seat["x"], "y": seat["y"], "w": seat["w"], "h": seat["h"]}),
        );
        let start = json!({
            "params": view.params,
            "origin": view.origin,
            "project": {"id": project.id, "root": project.root},
            "declarations": declarations_of(view.plugin)?,
            "diagnostics": null,
            "section": null,
            "dialog": null,
            "icon": start_icon(&id, view.plugin),
            "process": process,
        });
        if held.resend || held.starts.get(&id) != Some(&start) {
            entry["start"] = wire_start(&mut table, &start);
            sent = true;
        }
        next.starts.insert(id.clone(), start);
        if !held.declared.contains(&id) {
            declares.push(
                json!({"surface": id, "plugin": view.plugin.id, "composition": view.composition}),
            );
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    // The open dialog, or else the shown modal, stands at the content of the window below the title bar, sidebars included, above
    // every other surface ([dialog seat](../../../docs/spec/native-surfaces.md#dialog-seat)).
    if let Some(dialog) = &model.shown_dialog()? {
        let id = dialog.surface.clone();
        let plugin = model
            .plugins
            .iter()
            .find(|loaded| loaded.id == dialog.plugin)
            .ok_or_else(|| format!("surface {id}: plugin {} is not loaded", dialog.plugin))?;
        let number = |value: Pixels| f64::from(f32::from(value));
        let top = number(placement.row);
        let (w, h) = (
            number(placement.viewport.width),
            (number(placement.viewport.height) - top).max(0.),
        );
        let mut entry = json!({
            "id": id, "layer": DIALOG_LAYER, "x": 0., "y": top, "w": w, "h": h, "visible": true, "dim": false,
            "plugin": plugin.id, "composition": dialog.composition, "programs": plugin.programs,
        });
        next.surfaces.push(entry.clone());
        next.frames
            .insert(id.clone(), json!({"x": 0., "y": top, "w": w, "h": h}));
        let start = json!({
            "params": dialog.params,
            "origin": {"directory": null},
            "project": model.opened().map_or(Value::Null, |project| json!({"id": project.id, "root": project.root})),
            "declarations": declarations_of(plugin)?,
            "diagnostics": null,
            "section": null,
            "dialog": {"name": dialog.name, "opener": dialog.opener},
            "icon": null,
            "process": process,
        });
        if held.resend || held.starts.get(&id) != Some(&start) {
            entry["start"] = wire_start(&mut table, &start);
            sent = true;
        }
        next.starts.insert(id.clone(), start);
        if !held.declared.contains(&id) {
            declares.push(
                json!({"surface": id, "plugin": plugin.id, "composition": dialog.composition}),
            );
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    for retained in &held.surfaces {
        // default: the placement writes each held surface with its text id; the empty id is not reached.
        let id = retained["id"].as_str().unwrap_or_default();
        if next.declared.contains(id) || !kept(model, id) {
            continue;
        }
        let mut entry = retained.clone();
        entry["visible"] = json!(false);
        next.surfaces.push(entry.clone());
        if let Some(start) = held.starts.get(id) {
            if held.resend {
                entry["start"] = wire_start(&mut table, start);
                sent = true;
            }
            next.starts.insert(id.to_string(), start.clone());
        }
        if let Some(frame) = held.frames.get(id) {
            next.frames.insert(id.to_string(), frame.clone());
        }
        next.declared.insert(id.to_string());
        surfaces.push(entry);
    }
    // Each section surface of a drawn sidebar that the frame does not show keeps a hidden seat of no area, so the host keeps its view
    // hidden and a show places it again without a new view ([sections](../../../docs/spec/plugins.md#sections)).
    if let Some(project) = model.opened() {
        for sidebar in sidebars {
            for drawn in &sidebar.sections {
                // A section of a spec composition has no view: the window draws its tree ([spec_host](crate::spec_host)).
                if next.declared.contains(&drawn.surface_id)
                    || crate::spec_host::spec_ui_of(&drawn.section.composition).is_some()
                {
                    continue;
                }
                let section = SectionSeat::new(model, sidebar, drawn)?;
                let mut entry = section.entry([px(0.); 4], false);
                let start = section.start(project, &process)?;
                sent |= seat(
                    &mut table,
                    &mut next,
                    &mut declares,
                    &mut surfaces,
                    held,
                    (&mut entry, start),
                    &section,
                );
            }
        }
    }
    for (project, tab) in hidden_mounts(model) {
        // default: hidden_mounts takes only a tab with a text id.
        let id = tab["id"].as_str().unwrap_or_default().to_string();
        if next.declared.contains(&id) {
            continue;
        }
        let view = match view_of(model, &id, &tab) {
            Ok(view) => view,
            Err(Refused::Placement(error)) => return Err(error),
            Err(Refused::Origin(refusal)) => {
                if held.refused.get(&id) != Some(&refusal) {
                    refusals.push(refusal.clone());
                }
                next.refused.insert(id, refusal);
                continue;
            }
        };
        let mut entry = json!({
            "id": id, "layer": CARD_LAYER, "x": 0., "y": 0., "w": 0., "h": 0., "visible": false, "dim": false,
            "plugin": view.plugin.id, "composition": view.composition, "programs": view.plugin.programs,
        });
        next.surfaces.push(entry.clone());
        let start = json!({
            "params": view.params,
            "origin": view.origin,
            "project": {"id": project.id, "root": project.root},
            "declarations": declarations_of(view.plugin)?,
            "diagnostics": null,
            "section": null,
            "dialog": null,
            "icon": start_icon(&id, view.plugin),
            "process": process,
        });
        if held.resend || held.starts.get(&id) != Some(&start) {
            entry["start"] = wire_start(&mut table, &start);
            sent = true;
        }
        next.starts.insert(id.clone(), start);
        if !held.declared.contains(&id) {
            declares.push(
                json!({"surface": id, "plugin": view.plugin.id, "composition": view.composition}),
            );
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    for service in services(model, &process)? {
        let id = service.id;
        let mut entry = json!({
            "id": id, "layer": CARD_LAYER, "x": 0., "y": 0., "w": 0., "h": 0., "visible": false, "dim": false,
            "plugin": service.plugin, "composition": service.composition, "programs": service.programs,
        });
        next.surfaces.push(entry.clone());
        match held.starts.get(&id) {
            Some(start) if *start == service.start && !held.resend => {}
            Some(start) if *start == service.start => {
                entry["start"] = wire_start(&mut table, &service.start);
                sent = true;
            }
            stood => {
                if stood.is_some() {
                    reloads.push(id.clone());
                }
                entry["start"] = wire_start(&mut table, &service.start);
                sent = true;
            }
        }
        next.starts.insert(id.clone(), service.start);
        if !held.declared.contains(&id) {
            declares.push(json!({"surface": id, "plugin": service.plugin, "composition": service.composition}));
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    // Each spec surface of a tab holds its start values with the views, so a call of its service for it takes its project; the host
    // starts no view for it, and a changed start places again.
    for (id, start) in spec_starts(model) {
        sent |= held.starts.get(&id) != Some(&start);
        next.starts.insert(id, start);
    }
    let mut layout = json!({
        "settled": true,
        "overlays": [],
        "surfaces": next.surfaces,
        "titlebar": f64::from(f32::from(placement.row)),
        "viewport": {
            "width": f64::from(f32::from(placement.viewport.width)),
            "height": f64::from(f32::from(placement.viewport.height)),
        },
    });
    // The shapes of the frame, which the host applies with the placements; the member is absent while the window shows no shape
    // ([shapes](../../../docs/spec/hosts.md#platform-interface)).
    if !placement.shapes.is_empty() {
        layout["shapes"] = placement.shapes.iter().map(wire_shape).collect();
    }
    // The items of the top layer of the frame; the member is absent while the top layer draws nothing
    // ([top layer](../../../docs/spec/native-surfaces.md#top-layer)).
    if !placement.top_layer.is_empty() {
        layout["topLayer"] = placement.top_layer.iter().map(wire_top_item).collect();
    }
    if !sent && declares.is_empty() && held.last.as_ref() == Some(&layout) {
        return Ok(None);
    }
    let mut request = layout.clone();
    request["declarations"] = Value::Array(table);
    request["surfaces"] = Value::Array(surfaces);
    next.last = Some(layout);
    Ok(Some(Built {
        declares,
        request,
        refusals,
        held: next,
        reloads,
    }))
}

/// wire_shape returns shape as the layout request carries it: `{id, rect, radius, lineWidth, fill, line}` with `rect` its applied
/// rectangle in window points, the coordinates of the surface rectangles.
fn wire_shape(shape: &Shape) -> Value {
    let rect = shape.applied();
    json!({
        "id": shape.id.as_ref(),
        "rect": {
            "x": f64::from(f32::from(rect.origin.x)),
            "y": f64::from(f32::from(rect.origin.y)),
            "w": f64::from(f32::from(rect.size.width)),
            "h": f64::from(f32::from(rect.size.height)),
        },
        "radius": f64::from(f32::from(shape.radius)),
        "lineWidth": f64::from(f32::from(shape.line_width)),
        "fill": shape.fill,
        "line": shape.line,
    })
}

/// wire_top_item returns item as the layout request carries it: `{id, rect, radius}` with `rect` its bounds in window points, the
/// coordinates of the surface rectangles.
fn wire_top_item(item: &TopItem) -> Value {
    json!({
        "id": item.id.as_ref(),
        "rect": {
            "x": f64::from(f32::from(item.bounds.origin.x)),
            "y": f64::from(f32::from(item.bounds.origin.y)),
            "w": f64::from(f32::from(item.bounds.size.width)),
            "h": f64::from(f32::from(item.bounds.size.height)),
        },
        "radius": f64::from(f32::from(item.radius)),
    })
}

/// wire_start returns the start values start as the request carries them: their declarations as the index of the equal entry of
/// table, which gains them when it holds none.
fn wire_start(table: &mut Vec<Value>, start: &Value) -> Value {
    let mut wire = start.clone();
    let index = match table
        .iter()
        .position(|entry| *entry == start["declarations"])
    {
        Some(index) => index,
        None => {
            table.push(start["declarations"].clone());
            table.len() - 1
        }
    };
    wire["declarations"] = json!(index);
    wire
}

/// SectionSeat is a section surface of a drawn sidebar with the loaded plugin that declares its section.
struct SectionSeat<'a> {
    id: &'a str,
    plugin: &'a LoadedPlugin,
    sidebar: &'a DrawnSidebar,
    section: &'a DrawnSection,
}

impl<'a> SectionSeat<'a> {
    /// new returns the seat of the section section of sidebar, whose plugin the window loads.
    fn new(
        model: &'a Model,
        sidebar: &'a DrawnSidebar,
        section: &'a DrawnSection,
    ) -> Result<Self, String> {
        let plugin = model
            .plugins
            .iter()
            .find(|plugin| plugin.id == section.plugin)
            .ok_or_else(|| {
                format!(
                    "surface {}: plugin {} is not loaded",
                    section.surface_id, section.plugin
                )
            })?;
        Ok(Self {
            id: &section.surface_id,
            plugin,
            sidebar,
            section,
        })
    }

    /// of returns the seat of the section surface id of sidebars, or None when no drawn sidebar holds a section of that surface.
    fn of(
        model: &'a Model,
        sidebars: &'a [DrawnSidebar],
        id: &str,
    ) -> Result<Option<Self>, String> {
        for sidebar in sidebars {
            if let Some(section) = sidebar.sections.iter().find(|drawn| drawn.surface_id == id) {
                return Self::new(model, sidebar, section).map(Some);
            }
        }
        Ok(None)
    }

    /// entry returns the entry of the seat at the frame [x, y, w, h] in window points, visible or not. A section view is not dimmed,
    /// as the body of a section is not the body of a card.
    fn entry(&self, [x, y, w, h]: [Pixels; 4], visible: bool) -> Value {
        let number = |value: Pixels| f64::from(f32::from(value));
        // A section surface is a sidebar surface, so its seat has the layer of a card
        // (docs/spec/native-surfaces.md#surface-host-container).
        json!({
            "id": self.id,
            "layer": CARD_LAYER,
            "x": number(x), "y": number(y), "w": number(w), "h": number(h),
            "visible": visible,
            "dim": false,
            "plugin": self.plugin.id,
            "composition": self.section.section.composition,
            "programs": self.plugin.programs,
        })
    }

    /// start returns the start values of the section view in project: no params, the origin `{directory: null}`, and the section
    /// `{id, sidebar, card}`, whose card is null for a window sidebar ([sections](../../../docs/spec/plugins.md#sections)).
    fn start(&self, project: &Project, process: &str) -> Result<Value, String> {
        let card = if self.sidebar.window {
            Value::Null
        } else {
            json!(self.sidebar.card)
        };
        Ok(json!({
            "params": null,
            "origin": {"directory": null},
            "project": {"id": project.id, "root": project.root},
            "declarations": declarations_of(self.plugin)?,
            "diagnostics": null,
            "section": {"id": self.section.section.id, "sidebar": self.sidebar.sidebar, "card": card},
            "dialog": null,
            "process": process,
        }))
    }
}

/// seat adds the entry of the section seat section with its start values to the request, sending the start values when held holds
/// other ones and the declaration of its composition when held holds none, and returns whether it sent start values.
fn seat(
    table: &mut Vec<Value>,
    next: &mut Held,
    declares: &mut Vec<Value>,
    surfaces: &mut Vec<Value>,
    held: &Held,
    (entry, start): (&mut Value, Value),
    section: &SectionSeat,
) -> bool {
    let id = section.id.to_string();
    next.surfaces.push(entry.clone());
    let mut sent = false;
    if held.resend || held.starts.get(&id) != Some(&start) {
        entry["start"] = wire_start(table, &start);
        sent = true;
    }
    next.starts.insert(id.clone(), start);
    if !held.declared.contains(&id) {
        declares.push(json!({
            "surface": id,
            "plugin": section.plugin.id,
            "composition": section.section.section.composition,
        }));
    }
    next.declared.insert(id);
    surfaces.push(entry.clone());
    sent
}
