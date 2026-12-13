//! The host of the spec surfaces of a window ([plugin UI](../../../docs/spec/plugin-ui.md#messages),
//! [spec renderer](../../../docs/spec/spec-renderer.md)): the spec surfaces that the window mounts, one for each tab, layer tab, shown
//! tab overlay and section of a composition of the kind `spec`, hidden ones included; the mount of each from the spec of its
//! `ui.surfaces` entry with its maxBytes; `ui.mounted` and `ui.unmounted` to a service that subscribed with `ui.on`; and the messages
//! `ui.state`, `ui.patch` and `ui.rows.reply` of a service to the mounted surfaces of its plugin, which the next frame applies. A spec
//! surface has no view, so the placement never holds it; the window draws its tree with the generated components.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use gpui_kit::IntoElement;

use serde_json::{Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;

use crate::{
    components_top::spec_layer_frame,
    events::Event,
    layers::Frame,
    layout::spaces::space_tabs,
    placement::{declared_overlay, overlay_id},
    registry::{self, Refusal},
    shell::{Model, Screen},
    sidebar_sections::DrawnSidebar,
    spec_surface::{
        SpecAnswer, SpecCall, SpecDrawn, SpecElements, SpecFrame, SpecPluginLoad, SpecSurface,
        spec_load_of, spec_monotonic,
    },
    surfaces::SurfaceSlots,
    view_commands,
};

/// SPEC_CALLS are the view calls of the protocol that a service sends to the spec surfaces of its plugin.
pub const SPEC_CALLS: [&str; 5] = [
    "ui.on",
    "ui.state",
    "ui.patch",
    "ui.rows.reply",
    "ui.scroll",
];

/// SpecUi is an entry of `ui.surfaces` of plugin.json: the path of its surface spec in the plugin release and maxBytes, the cap of
/// bytes of its state, None for the cap stateBytes ([declaration](../../../docs/spec/plugin-ui.md#declaration)).
#[derive(Clone, Debug, PartialEq)]
pub struct SpecUi {
    pub spec: String,
    pub max_bytes: Option<usize>,
}

/// spec_uis reads `ui.surfaces` of the manifest of the plugin id by key, none for a manifest without `ui`. A spec path that is not
/// inside the plugin release and a maxBytes that is no positive integer are refused, naming the plugin and the surface.
pub fn spec_uis(id: &str, manifest: &Value) -> Result<BTreeMap<String, SpecUi>, String> {
    let Some(ui) = manifest.get("ui") else {
        return Ok(BTreeMap::new());
    };
    let surfaces = ui["surfaces"].as_object().ok_or_else(|| {
        format!(
            "plugin {id}: ui.surfaces is {}, not an object",
            ui["surfaces"]
        )
    })?;
    surfaces
        .iter()
        .map(|(name, entry)| {
            let spec = entry["spec"]
                .as_str()
                .filter(|spec| {
                    !spec.is_empty()
                        && !spec.starts_with('/')
                        && !spec.contains(':')
                        && !spec.split('/').any(|part| part == "..")
                })
                .ok_or_else(|| {
                    format!(
                        "plugin {id}: spec {} of ui surface {name} must be a path inside the plugin release",
                        entry["spec"]
                    )
                })?;
            let max_bytes = match entry["state"].get("maxBytes") {
                // default: state.maxBytes is optional; a surface without it keeps the cap stateBytes.
                None => None,
                Some(bytes) => Some(
                    bytes
                        .as_u64()
                        .and_then(|bytes| usize::try_from(bytes).ok()) // silent: a maxBytes beyond usize is refused below by ok_or_else
                        .filter(|bytes| *bytes > 0)
                        .ok_or_else(|| {
                            format!("plugin {id}: maxBytes {bytes} of ui surface {name} is no positive integer")
                        })?,
                ),
            };
            Ok((
                name.clone(),
                SpecUi {
                    spec: spec.to_string(),
                    max_bytes,
                },
            ))
        })
        .collect()
}

/// spec_ui_of returns the key of `ui.surfaces` that a composition of the kind `spec` names, None for a composition of another kind.
pub fn spec_ui_of(composition: &Value) -> Option<&str> {
    match composition["kind"] == "spec" {
        true => composition["ui"].as_str(),
        false => None,
    }
}

/// SpecMount is a spec surface that the window mounts: its id, its plugin, the key of `ui.surfaces` that its composition names and
/// the start values of a view of that surface, `{params, origin, project, section, dialog}`, which `ui.mounted` carries.
#[derive(Clone, Debug, PartialEq)]
pub struct SpecMount {
    pub surface: String,
    pub plugin: String,
    pub ui: String,
    pub start: Value,
}

impl Model {
    /// spec_ui returns the `ui.surfaces` entry ui of plugin, and refuses a plugin that declares none.
    pub fn spec_ui(&self, plugin: &str, ui: &str) -> Result<&SpecUi, String> {
        self.plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.ui.get(ui))
            .ok_or_else(|| format!("plugin {plugin} declares no ui surface {ui}"))
    }

    /// spec_mounts returns the spec surfaces that the window mounts: each tab of a plugin whose surface composition is a spec, of
    /// every space of every open project, a hidden tab and a layer tab included, as a hidden view tab keeps its view; the tab overlay
    /// of a spec composition that such a tab shows; and each section of a spec composition of sidebars, the drawn sidebars of the
    /// shown space. The start of a tab and of its overlay carries the project whose space holds the tab, and the start of a section the
    /// shown project. A tab that the memory saver unloaded has no surface until it loads again
    /// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub fn spec_mounts(&self, sidebars: &[DrawnSidebar]) -> Vec<SpecMount> {
        let shown = self.opened().map_or(
            Value::Null,
            |project| json!({"id": project.id, "root": project.root}),
        );
        let mut mounts = Vec::new();
        for project in self.open.iter().filter_map(|id| self.project(id)) {
            // silent: the reader of the project refused a space whose state does not read and showed that error.
            let Ok(tabs) = space_tabs(&project.record) else {
                continue;
            };
            for tab in &tabs {
                let (Some(id), Some(plugin)) = (tab["id"].as_str(), tab["plugin"].as_str()) else {
                    continue;
                };
                if self.tab_unloaded(id) {
                    continue;
                }
                let start = |params: Value| {
                    json!({
                        "params": params,
                        // default: a tab stored without origin starts with the origin of no directory.
                        "origin": tab.get("origin").cloned().unwrap_or_else(|| json!({"directory": null})),
                        // The project whose space holds the tab, also when the window shows another one.
                        "project": {"id": project.id, "root": project.root},
                        "section": null, "dialog": null,
                    })
                };
                let ui = self
                    .plugins
                    .iter()
                    .find(|loaded| loaded.surface && loaded.id == plugin)
                    .and_then(|loaded| loaded.composition.as_ref())
                    .and_then(spec_ui_of);
                if let Some(ui) = ui {
                    mounts.push(SpecMount {
                        surface: id.to_string(),
                        plugin: plugin.to_string(),
                        ui: ui.to_string(),
                        // default: a tab stored without params has the params null.
                        start: start(tab.get("params").cloned().unwrap_or(Value::Null)),
                    });
                }
                if let Some(name) = tab["overlay"].as_str()
                    && let Some((loaded, overlay)) = declared_overlay(self, name)
                    && let Some(ui) = spec_ui_of(&overlay.composition)
                {
                    mounts.push(SpecMount {
                        surface: overlay_id(id, name),
                        plugin: loaded.id.clone(),
                        ui: ui.to_string(),
                        start: start(json!({"tab": id})),
                    });
                }
            }
        }
        for sidebar in sidebars {
            for drawn in &sidebar.sections {
                if let Some(ui) = spec_ui_of(&drawn.section.composition) {
                    mounts.push(SpecMount {
                        surface: drawn.surface_id.clone(),
                        plugin: drawn.plugin.clone(),
                        ui: ui.to_string(),
                        start: json!({
                            "params": null, "origin": {"directory": null}, "project": shown,
                            "section": {"id": drawn.section.id, "sidebar": sidebar.sidebar, "card": sidebar.card},
                            "dialog": null,
                        }),
                    });
                }
            }
        }
        mounts
    }
}

/// SpecInput is what a report of the text widget of a spec surface did: the draft was set, the commit call runs (and the draft is
/// cleared once it ran when clear holds), the suggest call of its suggestion list runs, or nothing runs ([local input](../../../docs/spec/spec-renderer.md#local-input)).
#[derive(Clone, Debug, PartialEq)]
pub enum SpecInput {
    Drafted,
    Commit(SpecCall, bool),
    /// Suggest is the suggest command of a row of the open suggestion list, whose answer {text, caret} goes to suggested.
    Suggest(SpecCall),
    Kept,
}

/// SpecLayer is a shown layer of the shown space whose seat is a mounted spec surface: the surface, the frame of the layer and its
/// raise. The window draws its tree at the frame above the cards, as it draws its other parts, because a spec surface has no view
/// ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
#[derive(Clone, Debug, PartialEq)]
pub struct SpecLayer {
    pub surface: String,
    pub frame: Frame,
    pub raise: u64,
}

impl Model {
    /// spec_layers returns the shown layers of the shown space on the work screen whose seat, the tab or its shown overlay, is a spec
    /// surface, lowest raise first, so a later one draws above.
    pub fn spec_layers(&self) -> Vec<SpecLayer> {
        if self.screen() != Screen::Work {
            return Vec::new();
        }
        let mounted: BTreeSet<String> = self
            .spec_mounts(&[])
            .into_iter()
            .map(|mount| mount.surface)
            .collect();
        let mut layers: Vec<SpecLayer> = self
            .shown_layers()
            .into_iter()
            .filter(|layer| layer.shown)
            .map(|layer| SpecLayer {
                surface: self.seat_of(&layer.tab),
                frame: layer.frame,
                raise: self.layer_raise(layer.id()),
            })
            .filter(|layer| mounted.contains(&layer.surface))
            .collect();
        layers.sort_by_key(|layer| layer.raise);
        layers
    }
}

/// spec_root returns the root of the drawn tree nodes of a spec surface in its seat: the generated component cardSpecSurface, a column
/// that fills the seat, so a Column of fill in the tree takes the height that its siblings leave, as the page and mygo draw the root
/// ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
pub fn spec_root(
    nodes: impl IntoIterator<Item = impl IntoElement>,
    tree: Vec<crate::spec_surface::SpecDrawn>,
    look: crate::components::FrameLook,
    rects: crate::components_spec_place::SpecRects,
) -> crate::components_spec_place::CardSpecPlaced {
    // The generated root of a spec surface, placed by the layout engine: it fills its seat and places each drawn node at its rect.
    crate::components_spec_place::CardSpecPlaced::new(nodes, tree, look, rects)
}

/// spec_layer_part returns the part that draws tree, the drawn tree of the spec layer layer, at the frame of the layer, an object of the
/// top layer of the slots top as the item `spec <surface>` of radius 0, or of none in the base layer. It takes the presses on its frame
/// from what lies under it ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
pub fn spec_layer_part(
    layer: &SpecLayer,
    tree: impl IntoElement,
    top: Option<&Rc<SurfaceSlots>>,
) -> impl IntoElement {
    spec_layer_frame(&layer.frame, &layer.surface, tree, top)
}

/// spec_request returns the run of call, the event of an element of the spec surface surface, on the view of the service of its
/// plugin: the command with the params that the surface gave at the event, the caller `{kind: "surface", surface}` and `ui {surface, revision}` with the drawn revision ([events of the tree](../../../docs/spec/plugin-ui.md#events-of-the-tree)).
pub fn spec_request(surface: &str, call: SpecCall) -> view_commands::Request {
    view_commands::Request {
        command: call.command,
        params: Value::Object(call.params),
        caller: json!({"kind": "surface", "surface": surface}),
        cids: None,
        ui: Some(json!({"surface": surface, "revision": call.revision})),
    }
}

/// SpecPush is a view event for the service of a plugin: the plugin, the event name and its data.
pub type SpecPush = (String, &'static str, Value);

/// SpecHost holds the mounted spec surfaces of a window, the mounts whose spec failed with their errors, the plugins whose service
/// subscribed with `ui.on`, and the element names of each surface.
#[derive(Default)]
pub struct SpecHost {
    surfaces: BTreeMap<String, SpecSurface>,
    mounts: BTreeMap<String, SpecMount>,
    failed: BTreeMap<String, String>,
    subscribed: BTreeSet<String>,
    elements: SpecElements,
    /// regions are the mounted regions of the workbench, whose events run commands of core.
    pub regions: crate::regions::Regions,
}

impl SpecHost {
    /// sync mounts each spec surface of wanted that is not mounted, with the spec and the maxBytes that read gives for it, and unmounts
    /// each mounted one that wanted no longer holds. It returns `ui.mounted` and `ui.unmounted` for the subscribed services. A spec
    /// that read or the shadow tree refuses keeps the surface as failed with its error, which [statuses](Self::statuses) gives, and
    /// is not read again while the surface stays.
    pub fn sync(
        &mut self,
        wanted: Vec<SpecMount>,
        read: impl Fn(&SpecMount) -> Result<(String, Option<usize>), String>,
    ) -> Vec<SpecPush> {
        let mut pushes = Vec::new();
        let ids: BTreeSet<&str> = wanted.iter().map(|mount| mount.surface.as_str()).collect();
        let gone: Vec<String> = self
            .mounts
            .keys()
            .filter(|id| !ids.contains(id.as_str()))
            .cloned()
            .collect();
        for id in gone {
            let mount = self.mounts.remove(&id);
            self.failed.remove(&id);
            self.elements.unregister(&id);
            if self.surfaces.remove(&id).is_some()
                && let Some(mount) = mount
                && self.subscribed.contains(&mount.plugin)
            {
                pushes.push((mount.plugin, "ui.unmounted", json!({"surface": id})));
            }
        }
        for mount in wanted {
            if self.mounts.contains_key(&mount.surface) {
                continue;
            }
            let id = mount.surface.clone();
            let made = read(&mount).and_then(|(spec, max_bytes)| {
                let mut surface = SpecSurface::new(&mount.plugin, &id, &spec, DEFAULT_UI_CAPS)?;
                surface.set_max_bytes(max_bytes);
                Ok(surface)
            });
            match made {
                Ok(surface) => {
                    self.elements.register(&id, surface.elements());
                    self.surfaces.insert(id.clone(), surface);
                    if self.subscribed.contains(&mount.plugin) {
                        pushes.push(self.mounted(&mount));
                    }
                }
                Err(error) => {
                    self.failed.insert(id.clone(), error);
                }
            }
            self.mounts.insert(id, mount);
        }
        pushes
    }

    /// mounted returns `ui.mounted` of mount: the surface, its key of `ui.surfaces`, its start values and its current revision.
    fn mounted(&self, mount: &SpecMount) -> SpecPush {
        let revision = self
            .surfaces
            .get(&mount.surface)
            .map_or(0, SpecSurface::revision);
        (
            mount.plugin.clone(),
            "ui.mounted",
            json!({"surface": mount.surface, "ui": mount.ui, "start": mount.start, "revision": revision}),
        )
    }

    /// on subscribes the service of plugin and returns `ui.mounted` of each mounted spec surface of plugin.
    pub fn on(&mut self, plugin: &str) -> Vec<SpecPush> {
        self.subscribed.insert(plugin.to_string());
        self.mounts
            .values()
            .filter(|mount| mount.plugin == plugin && self.surfaces.contains_key(&mount.surface))
            .map(|mount| self.mounted(mount))
            .collect()
    }

    /// offer gives the message call (`ui.state`, `ui.patch` or `ui.rows.reply`) of the service of plugin to the surface that params
    /// names, which applies it at its next frame and answers then; a surface that is not a mounted spec surface of plugin is refused.
    pub fn offer(
        &mut self,
        plugin: &str,
        call: &str,
        params: Value,
        answer: SpecAnswer,
    ) -> Result<(), String> {
        // default: params without a text surface name no surface, which no mount holds.
        let id = params["surface"].as_str().unwrap_or_default().to_string();
        let owned = self
            .mounts
            .get(&id)
            .is_some_and(|mount| mount.plugin == plugin);
        match self.surfaces.get_mut(&id) {
            Some(surface) if owned => {
                surface.offer(call, params, answer);
                Ok(())
            }
            _ => Err(format!("ui {id}: not a mounted spec surface of {plugin}")),
        }
    }

    /// scroll keeps `ui.scroll {surface, list, to}` of the service of plugin for the drawer of the drawn list, which scrolls it to the
    /// start or the end at the next frame; a surface that is not a mounted spec surface of plugin, params of another form and a list
    /// that the surface does not draw are refused ([messages](../../../docs/spec/plugin-ui.md#messages)).
    pub fn scroll(&mut self, plugin: &str, params: &Value) -> Result<(), String> {
        // default: params without a text surface name no surface, which no mount holds.
        let id = params["surface"].as_str().unwrap_or_default().to_string();
        let owned = self
            .mounts
            .get(&id)
            .is_some_and(|mount| mount.plugin == plugin);
        let Some(surface) = self.surfaces.get_mut(&id).filter(|_| owned) else {
            return Err(format!("ui {id}: not a mounted spec surface of {plugin}"));
        };
        let shape = "view call ui.scroll params must be {surface, list, to} with to start or end";
        match (
            params.as_object(),
            params["list"].as_str(),
            params["to"].as_str(),
        ) {
            (Some(fields), Some(list), Some(to)) if fields.len() == 3 => surface.scroll(list, to),
            _ => Err(shape.to_string()),
        }
    }

    /// input takes the report of the text widget expose in the row item of the mounted surface id: "draft" with its text sets
    /// the draft and commits on input, "caret" with its caret in code points places the suggestion list, "Enter", "Shift+Enter" and "Mod+Enter" commit by
    /// the key, and "blur" hides the list and commits on blur. While the suggestion list is open, "ArrowDown", "ArrowUp", "Escape",
    /// "Enter" and "Tab" are its keys (suggest_key), "pick" with the key of a row runs it (suggest_pick) and "mark" marks it
    /// (suggest_mark). It returns None for another report or a surface that is not mounted. The widget reports no key during a
    /// composition.
    pub fn input(
        &mut self,
        id: &str,
        expose: &str,
        item: &str,
        report: &str,
        text: Option<&str>,
    ) -> Option<SpecInput> {
        let surface = self.surface_mut(id)?;
        // The caret of the widget, and whether its suggestion list is open at it.
        let caret = surface.caret(expose, item);
        let open =
            caret.is_some_and(|caret| !surface.suggestions(expose, item, caret).rows.is_empty());
        let suggest =
            |call: Option<SpecCall>| Some(call.map_or(SpecInput::Kept, SpecInput::Suggest));
        let call = match report {
            "draft" => {
                // default: a draft report without a text empties the draft.
                surface.set_draft(expose, item, text.unwrap_or_default());
                return Some(
                    surface
                        .commit(expose, item, "input", false)
                        .map_or(SpecInput::Drafted, |call| SpecInput::Commit(call, false)),
                );
            }
            "caret" => {
                // default: a caret that is no count places no list.
                let caret = text.and_then(|text| text.parse::<usize>().ok());
                surface.set_caret(expose, item, caret);
                return Some(SpecInput::Kept);
            }
            "ArrowDown" | "ArrowUp" | "Escape" | "Enter" | "Tab" if open => {
                // default: an open list has its caret.
                let caret = caret.unwrap_or_default();
                return suggest(surface.suggest_key(expose, item, report, caret));
            }
            "pick" | "mark" => {
                let (Some(caret), Some(key)) = (caret, text) else {
                    return Some(SpecInput::Kept);
                };
                if report == "mark" {
                    surface.suggest_mark(expose, item, key, caret);
                    return Some(SpecInput::Kept);
                }
                return suggest(surface.suggest_pick(expose, item, key, caret));
            }
            "Enter" | "Shift+Enter" | "Mod+Enter" => surface
                .commit_key(expose, item, report, false, false)
                .map(|call| SpecInput::Commit(call, true)),
            "blur" => {
                surface.set_caret(expose, item, None);
                surface
                    .commit(expose, item, "blur", false)
                    .map(|call| SpecInput::Commit(call, false))
            }
            "ArrowDown" | "ArrowUp" | "Escape" | "Tab" => return Some(SpecInput::Kept),
            _ => return None,
        };
        Some(call.unwrap_or(SpecInput::Kept)) // default: an input that commits nothing keeps the draft as it is
    }

    /// suggested applies the answer of the suggest command of the text widget expose in the row item of the surface id: its text
    /// becomes the draft and its caret is returned for the widget to place; None for an answer of no text or a surface not mounted.
    pub fn suggested(
        &mut self,
        id: &str,
        expose: &str,
        item: &str,
        answer: &Value,
    ) -> Option<usize> {
        self.surface_mut(id)?.suggested(expose, item, answer)
    }

    /// committed clears the draft of the text widget expose in the row item of the surface id after its commit by Enter ran.
    pub fn committed(&mut self, id: &str, expose: &str, item: &str) {
        if let Some(surface) = self.surface_mut(id) {
            surface.committed(expose, item);
        }
    }

    /// field_set runs `core.ui.field.set {surface, name, item?, value}`: it sets the draft of the drawn text field name in the row item
    /// of the mounted spec surface surface, and commits nothing; an inert surface refuses it with 1010 and the text of an inert element,
    /// another surface or a name that is no drawn text field with -32602
    /// ([local input](../../../docs/spec/spec-renderer.md#local-input)).
    pub fn field_set(&mut self, params: &Value) -> Result<(), Refusal> {
        let text = |key: &str| params[key].as_str().unwrap_or_default(); // default: a missing name or surface is the empty text, which the lookup below refuses
        let (id, name) = (text("surface"), text("name"));
        let invalid = |message: String| Refusal {
            code: registry::INVALID_PARAMS,
            message,
        };
        let Some(surface) = self.surfaces.get_mut(id) else {
            return Err(invalid(format!("ui {id}: not a mounted spec surface")));
        };
        if surface.inert() {
            // default: a mounted surface has its mount.
            let plugin = self
                .mounts
                .get(id)
                .map(|mount| mount.plugin.as_str())
                .unwrap_or_default(); // default: a mounted surface always has its mount, so the empty plugin is never shown
            return Err(Refusal {
                code: registry::INERT,
                message: format!(
                    "element {name} of {id} is inert: the service of {plugin} is not running"
                ),
            });
        }
        surface
            .set_field(name, text("item"), text("value"))
            .map_err(invalid)
    }

    /// frame applies the held messages of every mounted surface and returns the frame of each by its id.
    pub fn frame(&mut self) -> Vec<(String, SpecFrame)> {
        // The views that the List drawers reported in the last draw apply before the frame reports them.
        self.surfaces
            .iter_mut()
            .map(|(id, surface)| {
                surface.take_list_reports();
                (id.clone(), surface.frame())
            })
            .collect()
    }

    /// load returns the entries of `core.ui.load` for the mounted surfaces, each grouped under the service process of its plugin that
    /// process_of names ([load](../../../docs/spec/plugin-ui.md#load)).
    pub fn load(&self, process_of: impl Fn(&str) -> String) -> Vec<SpecPluginLoad> {
        let surfaces: Vec<&SpecSurface> = self.surfaces.values().collect();
        let process = |surface: &SpecSurface| {
            // default: a mounted surface has its mount.
            let plugin = self
                .mounts
                .get(surface.surface())
                .map(|mount| mount.plugin.as_str())
                .unwrap_or_default(); // default: a mounted surface always has its mount, so the empty plugin is never read
            process_of(plugin)
        };
        spec_load_of(&surfaces, process, spec_monotonic())
    }

    /// presented records that the frame which drew the trees was presented.
    pub fn presented(&mut self) {
        for surface in self.surfaces.values_mut() {
            surface.presented();
        }
    }

    /// tree returns the drawn tree of the mounted surface or region id, None for one that is not mounted.
    pub fn tree(&mut self, id: &str) -> Option<Vec<SpecDrawn>> {
        self.surface_mut(id).map(|surface| {
            surface.drawing();
            surface.tree()
        })
    }

    /// surface_mut returns the mounted surface or region id.
    pub fn surface_mut(&mut self, id: &str) -> Option<&mut SpecSurface> {
        match self.regions.holds(id) {
            true => self.regions.surface_mut(id),
            false => self.surfaces.get_mut(id),
        }
    }

    /// statuses returns each mount by its id: its plugin, and None once its surface mounted or the error of its spec.
    pub fn statuses(&self) -> BTreeMap<String, (String, Option<String>)> {
        self.mounts
            .iter()
            .map(|(id, mount)| {
                (
                    id.clone(),
                    (mount.plugin.clone(), self.failed.get(id).cloned()),
                )
            })
            .collect()
    }

    /// elements returns the element names of each mounted surface.
    pub fn elements(&self) -> &SpecElements {
        &self.elements
    }

    /// service_ended makes every mounted surface of plugin inert and returns the place and the text of the error display, once.
    pub fn service_ended(&mut self, plugin: &str) -> Option<(String, String)> {
        let mut shown = None;
        for (id, surface) in &mut self.surfaces {
            if self
                .mounts
                .get(id)
                .is_some_and(|mount| mount.plugin == plugin)
            {
                shown = Some(surface.service_ended());
            }
        }
        shown
    }

    /// inert_refusal returns the refusal of an action on the element name of a mounted spec surface whose service is not running, the
    /// first such surface in the order of the ids, and None for any other name ([service end](../../../docs/spec/plugin-ui.md#service-end)).
    pub fn inert_refusal(&self, name: &str) -> Option<String> {
        self.elements
            .groups()
            .into_iter()
            .filter(|(_, names)| names.iter().any(|each| each == name))
            .find_map(|(id, _)| {
                let inert = self.surfaces.get(&id).is_some_and(SpecSurface::inert);
                let plugin = &self.mounts.get(&id)?.plugin;
                inert.then(|| {
                    format!(
                        "element {name} of {id} is inert: the service of {plugin} is not running"
                    )
                })
            })
    }

    /// surface_of_id returns the mounted spec surface id, and None for any other id.
    pub fn surface_of_id(&self, id: &str) -> Option<&SpecSurface> {
        self.surfaces.get(id)
    }

    /// surface_of returns the mounted spec surface that declares the element name and whether it is inert, the first in the order of
    /// the ids, and None for any other name.
    pub fn surface_of(&self, name: &str) -> Option<(String, bool)> {
        self.elements
            .groups()
            .into_iter()
            .find(|(_, names)| names.iter().any(|each| each == name))
            .map(|(id, _)| {
                let inert = self.surfaces.get(&id).is_some_and(SpecSurface::inert);
                (id, inert)
            })
    }

    /// take_events returns the events of every mounted surface since the last take.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.surfaces
            .values_mut()
            .flat_map(SpecSurface::take_events)
            .collect()
    }
}
