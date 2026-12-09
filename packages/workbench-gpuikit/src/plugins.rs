//! The plugins that a window loaded, as the settings and the add menu of a card read them from the plugin.json of each plugin: the
//! id, the display name, whether the plugin has a surface, its mark and icon and the `surface.params` schema of its tabs, its
//! sections, the plugin categories that it serves and its tab overlays ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// TabOverlay is a tab overlay that a loaded plugin declares in `tabOverlays`: its id in the plugin, the label of its toggle, the
/// plugin category of the tabs that it matches and the program names that it limits them to, or None for every tab of the category,
/// the view composition whose page draws it and the form of its overlay state, None for an overlay that keeps none
/// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[derive(Clone, Debug, PartialEq)]
pub struct TabOverlay {
    pub id: String,
    pub label: String,
    pub category: String,
    pub apps: Option<Vec<String>>,
    pub composition: Value,
    pub state: Option<StateForm>,
}

/// StateForm is the form `{format, maxBytes}` of `surface.unload` and of the `state` of a tab overlay: the format of the state that
/// the view writes and the most bytes of its JSON text ([memory saver](../../../docs/spec/plugins.md#memory-saver),
/// [overlay state](../../../docs/spec/plugins.md#overlay-state)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateForm {
    pub format: u64,
    pub max_bytes: u64,
}

impl StateForm {
    /// read returns the form of declared, None for a value that is not `{format, maxBytes}` with positive integers, which the
    /// caller refuses with its declaration.
    fn read(declared: &Value) -> Option<Self> {
        match (declared["format"].as_u64(), declared["maxBytes"].as_u64()) {
            (Some(format), Some(max_bytes)) if format > 0 && max_bytes > 0 => {
                Some(Self { format, max_bytes })
            }
            _ => None,
        }
    }
}

/// Section is a sidebar section that a loaded plugin declares in `sections`: its id, `<plugin id>.<name>`, the name that the set
/// editor and the tabs of a `tabs` set show, the `view` composition of its section surface, its height and whether it has a caption
/// row in a `list` set ([sections](../../../docs/spec/plugins.md#sections)).
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub id: String,
    pub name: String,
    pub composition: Value,
    pub height: SectionHeight,
    pub caption: bool,
}

/// SectionHeight is the declared `height` of a section: a positive number of points, or `"fill"`, a share of the height that the
/// other sections leave ([sections](../../../docs/spec/plugins.md#sections)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SectionHeight {
    Points(u32),
    Fill,
}

impl SectionHeight {
    /// value returns the height as plugin.json and `core.sidebars` write it: the number of points or `"fill"`.
    pub fn value(self) -> Value {
        match self {
            Self::Points(points) => Value::from(points),
            Self::Fill => Value::from("fill"),
        }
    }
}

/// section_of reads the section declaration section of the plugin id, with the refusals of the readers of plugin.json
/// ([sections](../../../docs/spec/plugins.md#sections)).
fn section_of(id: &str, section: &Value) -> Result<Section, String> {
    let id_of = section["id"]
        .as_str()
        .ok_or_else(|| format!("plugin {id}: the id of a section is {}", section["id"]))?;
    let name = section["name"].as_str().ok_or_else(|| {
        format!(
            "plugin {id}: the name of section {id_of} is {}",
            section["name"]
        )
    })?;
    let required = |field: &str| {
        section
            .get(field)
            .ok_or_else(|| format!("plugin {id}: section {id_of} requires {field}"))
    };
    let composition = required("composition")?.clone();
    let height = match required("height")? {
        Value::String(fill) if fill == "fill" => SectionHeight::Fill,
        Value::Number(points) => match points
            .as_u64()
            // silent: a height too large for u32 is refused by the height refusal below.
            .and_then(|points| u32::try_from(points).ok())
        {
            Some(points) if points > 0 => SectionHeight::Points(points),
            _ => return Err(height_refused(id, id_of)),
        },
        _ => return Err(height_refused(id, id_of)),
    };
    let caption = match section.get("caption") {
        // default: a section without caption has no caption row, as plugin.json states.
        None => false,
        Some(Value::Bool(caption)) => *caption,
        Some(_) => {
            return Err(format!(
                "plugin {id}: section {id_of} caption must be a boolean"
            ));
        }
    };
    Ok(Section {
        id: id_of.to_string(),
        name: name.to_string(),
        composition,
        height,
        caption,
    })
}

/// dialogs returns the composition of each dialog that `dialogs` of manifest, the plugin.json of the plugin id, declares, the view
/// composition of its page with its regions, and refuses a `dialogs` that is no object and an entry that is not `{page, regions?}` with
/// the texts of the readers ([dialogs](../../../docs/spec/plugins.md#dialogs)); the installer checked the rest of each entry.
fn dialogs(id: &str, manifest: &Value) -> Result<BTreeMap<String, Value>, String> {
    let declared = match manifest.get("dialogs") {
        // default: dialogs is an optional member of plugin.json; a plugin without it declares no dialog.
        None => return Ok(BTreeMap::new()),
        Some(Value::Object(declared)) => declared,
        Some(_) => return Err(format!("plugin {id}: dialogs must be an object")),
    };
    declared
        .iter()
        .map(|(name, dialog)| {
            let entry = dialog.as_object().filter(|entry| {
                entry.get("page").is_some_and(Value::is_string)
                    && entry.keys().all(|key| key == "page" || key == "regions")
            });
            let entry = entry
                .ok_or_else(|| format!("plugin {id}: dialogs.{name} must be {{page, regions?}}"))?;
            let mut composition = json!({"kind": "view", "page": entry["page"]});
            if let Some(regions) = entry.get("regions") {
                composition["regions"] = regions.clone();
            }
            Ok((name.clone(), composition))
        })
        .collect()
}

/// height_refused is the refusal of a section height that is neither `"fill"` nor a positive integer.
fn height_refused(id: &str, section: &str) -> String {
    format!("plugin {id}: section {section} height must be \"fill\" or a positive integer")
}

/// LoadedPlugin is a plugin that the window loaded: its id, its display name, its description and dependencies, whether it has a surface, the mark and the icon, SVG
/// elements for a 16×16 view box, of a plugin with a surface, which the add menu shows, the status that carries the program state of
/// its tabs, the `surface.params` schema of its tabs, None when it declares none, the sections that it declares, the plugin
/// categories that it serves and the tab overlays that it declares.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedPlugin {
    pub id: String,
    pub name: String,
    /// description is the description of plugin.json, None for a manifest without one.
    pub description: Option<String>,
    /// dependencies is the range of each package that `dependencies` of plugin.json names, the sidecars and the plugins that the
    /// plugin needs ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub dependencies: BTreeMap<String, String>,
    pub surface: bool,
    pub mark: Option<String>,
    pub icon: Option<String>,
    /// program is the status that `surface.program` names, which carries the program state of the tabs of the plugin, or None
    /// when the plugin declares none ([declaration](../../../docs/spec/program-state.md#declaration)).
    pub program: Option<String>,
    /// activities are the statuses that the plugin declares with `activity: true` in `exposes.status`, which carry the activity of
    /// its tabs, in the order of their declaration ([declaration](../../../docs/spec/activity.md#declaration)).
    pub activities: Vec<String>,
    /// params is the `surface.params` schema of the tabs of the plugin, or None when the plugin declares none.
    pub params: Option<Map<String, Value>>,
    /// opens holds the file name extensions of `surface.opens`, empty when the plugin declares none.
    pub opens: Vec<String>,
    /// presentations holds the places of `surface.presentations` where core presents the surface, `["tab"]` when the plugin
    /// declares none ([presentations](../../../docs/spec/plugins.md#presentations)).
    pub presentations: Vec<String>,
    pub sections: Vec<Section>,
    pub categories: Vec<String>,
    pub overlays: Vec<TabOverlay>,
    /// menu is `surface.menu`, the context menu of the surface as its items `(command, title)` in order, empty for a plugin that
    /// declares none ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub menu: Vec<(String, String)>,
    /// drop is `surface.drop`, the command that takes the files dropped on the surface, or None for a plugin that takes none
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub drop: Option<String>,
    /// accounts is the declaration `accounts` of the plugin, or None ([accounts](../../../docs/spec/plugins.md#accounts)).
    pub accounts: Option<crate::accounts::Declared>,
    /// data holds the declaration of each key of the project data of the plugin, `data` of plugin.json
    /// ([project data](../../../docs/spec/plugins.md#project-data)).
    pub data: Map<String, Value>,
    /// composition is `surface.composition` as plugin.json declares it, None for a plugin without one; the placement of a surface
    /// of the plugin declares it to the host ([view surfaces](../../../docs/spec/plugins.md#view-surfaces)).
    pub composition: Option<Value>,
    /// programs is `programs` of plugin.json, the empty object for a plugin that declares none, which the placement of a surface of
    /// the plugin carries ([program runs](../../../docs/spec/native-surfaces.md#program-runs)).
    pub programs: Value,
    /// exposes is `exposes` of plugin.json, the empty object for a plugin that declares none, whose entries the start values of a
    /// view of the plugin carry after the entries of a surface document
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    pub exposes: Map<String, Value>,
    /// service is the page of `service` of plugin.json, None for a plugin without a service; each window that loads the plugin runs
    /// one service of it ([services](../../../docs/spec/plugins.md#services)).
    pub service: Option<String>,
    /// dialogs holds the composition `{kind: "view", page, regions?}` of each dialog that `dialogs` of plugin.json declares, by its
    /// name, which a view of the plugin opens as the dialog surface of its window ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub dialogs: BTreeMap<String, Value>,
    /// unload is `surface.unload` of plugin.json, the form of the tab state of the tabs of the plugin, None for a plugin that
    /// declares none, whose tabs keep no tab state ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub unload: Option<StateForm>,
    /// background is whether plugin.json declares `background`, whose session keeps the program of a hidden tab, so the memory
    /// saver never unloads a tab of the plugin ([background sessions](../../../docs/spec/plugins.md#background-sessions)).
    pub background: bool,
    /// ui is `ui.surfaces` of plugin.json by its key: the spec and the maxBytes of each spec surface that a composition of the kind
    /// `spec` names ([plugin UI](../../../docs/spec/plugin-ui.md#declaration)).
    pub ui: BTreeMap<String, crate::spec_host::SpecUi>,
}

impl LoadedPlugin {
    /// read returns the loaded plugin of the plugin.json manifest, and fails for a manifest without an id, without a name, with a
    /// surface without a mark or an icon, with `surface.params` that is no object, with a section without an id, with categories that
    /// are no list of texts, with tab overlays that are no list of overlays, with a service that is not `{page}` or with a
    /// `surface.unload` that is not `{format, maxBytes}` with positive integers, naming the plugin.
    pub fn read(manifest: &Value) -> Result<Self, String> {
        let id = manifest["id"].as_str().ok_or_else(|| {
            format!(
                "plugin.json: the id of a loaded plugin is {}",
                manifest["id"]
            )
        })?;
        let name = manifest["name"]
            .as_str()
            .ok_or_else(|| format!("plugin {id}: the name is {}, not a text", manifest["name"]))?;
        let surface = manifest.get("surface").is_some();
        // plugin.json requires the mark and the icon of a plugin with a surface only, and the window reads neither of another plugin.
        let surface_text = |name: &str| match surface {
            false => Ok(None),
            true => manifest[name].as_str().map(Some).ok_or_else(|| {
                format!("plugin {id}: the {name} is {}, not a text", manifest[name])
            }),
        };
        let mark = surface_text("mark")?;
        let icon = surface_text("icon")?;
        let program = match manifest["surface"].get("program") {
            // default: surface.program is an optional member of plugin.json; a plugin without it reports no program state.
            None => None,
            Some(Value::String(program)) => Some(program.clone()),
            Some(program) => {
                return Err(format!(
                    "plugin {id}: the surface program is {program}, not a text"
                ));
            }
        };
        let activities = activity_statuses(id, manifest)?;
        let params = match manifest["surface"].get("params") {
            // default: surface.params is an optional member of plugin.json; a plugin without it declares no tab params.
            None => None,
            Some(Value::Object(schema)) => Some(schema.clone()),
            Some(params) => {
                return Err(format!(
                    "plugin {id}: surface.params is {params}, not an object"
                ));
            }
        };
        let opens = match manifest["surface"].get("opens") {
            // default: surface.opens is an optional member of plugin.json; a plugin without it opens no file.
            None => Vec::new(),
            Some(opens) => opens["extensions"]
                .as_array()
                .ok_or_else(|| {
                    format!("plugin {id}: surface.opens is {opens}, not {{extensions}}")
                })?
                .iter()
                .map(|extension| {
                    extension.as_str().map(str::to_string).ok_or_else(|| {
                        format!(
                            "plugin {id}: the extension {extension} of surface.opens is not a text"
                        )
                    })
                })
                .collect::<Result<_, _>>()?,
        };
        let presentations = match manifest["surface"].get("presentations") {
            // default: surface.presentations is an optional member of plugin.json; a surface without it is presented as a tab only.
            None => vec!["tab".to_string()],
            Some(Value::Array(presentations)) => presentations
                .iter()
                .map(|presentation| {
                    presentation.as_str().map(str::to_string).ok_or_else(|| {
                        format!("plugin {id}: the presentation {presentation} is not a text")
                    })
                })
                .collect::<Result<_, _>>()?,
            Some(presentations) => {
                return Err(format!(
                    "plugin {id}: surface.presentations is {presentations}, not a list"
                ));
            }
        };
        let sections = match manifest.get("sections") {
            // default: sections is an optional member of plugin.json; a plugin without it has no sections.
            None => Vec::new(),
            Some(Value::Array(sections)) => sections
                .iter()
                .map(|section| section_of(&id, section))
                .collect::<Result<_, _>>()?,
            Some(sections) => {
                return Err(format!("plugin {id}: sections is {sections}, not a list"));
            }
        };
        let categories = match manifest.get("categories") {
            // default: categories is an optional member of plugin.json; a plugin without it serves no plugin category.
            None => Vec::new(),
            Some(Value::Array(categories)) => categories
                .iter()
                .map(|category| {
                    category.as_str().map(str::to_string).ok_or_else(|| {
                        format!("plugin {id}: the category {category} is not a text")
                    })
                })
                .collect::<Result<_, _>>()?,
            Some(categories) => {
                return Err(format!(
                    "plugin {id}: categories is {categories}, not a list"
                ));
            }
        };
        let overlays = match manifest.get("tabOverlays") {
            // default: tabOverlays is an optional member of plugin.json; a plugin without it declares no tab overlay.
            None => Vec::new(),
            Some(Value::Array(overlays)) => overlays
                .iter()
                .map(|overlay| TabOverlay::read(id, overlay))
                .collect::<Result<_, _>>()?,
            Some(overlays) => {
                return Err(format!(
                    "plugin {id}: tabOverlays is {overlays}, not a list"
                ));
            }
        };
        let menu = surface_menu(id, manifest)?;
        let drop = surface_drop(id, manifest)?;
        let exposes = match manifest.get("exposes") {
            // default: exposes is an optional member of plugin.json; a plugin without it declares no entry.
            None => Map::new(),
            Some(Value::Object(exposes)) => exposes.clone(),
            Some(exposes) => {
                return Err(format!("plugin {id}: exposes is {exposes}, not an object"));
            }
        };
        let description = match manifest.get("description") {
            // default: a plugin without a description shows no description line
            // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
            None => None,
            Some(Value::String(description)) => Some(description.clone()),
            Some(description) => {
                return Err(format!(
                    "plugin {id}: the description is {description}, not a text"
                ));
            }
        };
        let service = match manifest.get("service") {
            // default: service is an optional member of plugin.json; a plugin without it runs no service.
            None => None,
            Some(Value::Object(service))
                if service.len() == 1 && service.get("page").is_some_and(Value::is_string) =>
            {
                service["page"].as_str().map(str::to_string)
            }
            Some(_) => return Err(format!("plugin {id}: service must be {{page}}")),
        };
        let dialogs = dialogs(id, manifest)?;
        let unload = match manifest["surface"].get("unload") {
            // default: surface.unload is optional; a plugin without it keeps no tab state.
            None => None,
            Some(unload) => Some(StateForm::read(unload).ok_or_else(|| {
                format!(
                    "plugin {id}: surface.unload must be {{format, maxBytes}} with positive integers"
                )
            })?),
        };
        Ok(Self {
            id: id.to_string(),
            name: name.to_string(),
            description,
            dependencies: soksak_sok::install::manifest_dependencies(manifest)
                .map_err(|error| format!("plugin {id}: {error}"))?,
            surface,
            service,
            dialogs,
            unload,
            background: manifest.get("background").is_some(),
            ui: crate::spec_host::spec_uis(id, manifest)?,
            composition: manifest["surface"].get("composition").cloned(),
            // default: programs is an optional member of plugin.json; a plugin without it declares no program.
            programs: manifest
                .get("programs")
                .cloned()
                // default: | Value::Object(Map::new())),|a manifest without programs declares none.
                .unwrap_or_else(|| Value::Object(Map::new())),
            exposes,
            mark: mark.map(str::to_string),
            icon: icon.map(str::to_string),
            program,
            activities,
            params,
            opens,
            presentations,
            sections,
            categories,
            overlays,
            menu,
            drop,
            accounts: crate::accounts::declared(manifest)?,
            data: crate::project_data::declared(manifest)?,
        })
    }

    /// tab_params returns the params of a new tab of the plugin, None for absent or null params, and fails for params of a plugin
    /// that declares no tab params, params that do not match its `surface.params` and params with a member that the declaration does
    /// not name, the first in code point order, with the texts of `checkTabParams` of `@soksak/plugin-api`
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn tab_params(&self, params: Option<&Value>) -> Result<Option<Value>, String> {
        let Some(params) = params.filter(|params| !params.is_null()) else {
            return Ok(None);
        };
        let id = &self.id;
        let declaration = self
            .params
            .as_ref()
            .ok_or_else(|| format!("plugin {id} declares no tab params"))?;
        if !soksak_sok::matches_schema(declaration, params) {
            return Err(format!("params do not match {id} surface.params"));
        }
        // default: a declaration without properties names no parameter.
        let declared = declaration.get("properties").and_then(Value::as_object);
        let mut members: Vec<&String> = params
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, _)| key)
            .collect();
        members.sort();
        if let Some(unknown) = members
            .into_iter()
            .find(|key| !declared.is_some_and(|declared| declared.contains_key(key.as_str())))
        {
            return Err(format!(
                "params do not match {id} surface.params: unknown parameter {unknown}"
            ));
        }
        Ok(Some(params.clone()))
    }
}

impl TabOverlay {
    /// read returns the tab overlay of the entry overlay of `tabOverlays` of the plugin plugin, and fails for an entry whose id,
    /// label or category is no text, whose apps are no list of texts, whose composition is no view composition or whose state is not
    /// `{format, maxBytes}` with positive integers, naming the plugin. The installer checks the rest of the
    /// declaration ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    fn read(plugin: &str, overlay: &Value) -> Result<Self, String> {
        let text = |value: &Value, name: &str| {
            value.as_str().map(str::to_string).ok_or_else(|| {
                format!("plugin {plugin}: the {name} of a tab overlay is {value}, not a text")
            })
        };
        let apps = match overlay["on"].get("apps") {
            // default: on.apps is optional; an overlay without it matches every tab of its category.
            None => None,
            Some(Value::Array(apps)) => Some(
                apps.iter()
                    .map(|app| text(app, "app"))
                    .collect::<Result<_, _>>()?,
            ),
            Some(apps) => {
                return Err(format!(
                    "plugin {plugin}: the apps of a tab overlay are {apps}, not a list"
                ));
            }
        };
        let id = text(&overlay["id"], "id")?;
        let composition = overlay
            .get("composition")
            .filter(|composition| composition["kind"] == "view")
            .cloned()
            .ok_or_else(|| {
                format!("plugin {plugin}: tab overlay {id} requires a view composition")
            })?;
        let state = match overlay.get("state") {
            // default: state is optional; an overlay without it keeps no overlay state.
            None => None,
            Some(state) => Some(StateForm::read(state).ok_or_else(|| {
                format!(
                    "plugin {plugin}: tab overlay {id} state must be {{format, maxBytes}} with positive integers"
                )
            })?),
        };
        Ok(Self {
            label: text(&overlay["label"], "label")?,
            category: text(&overlay["on"]["category"], "category")?,
            id,
            apps,
            composition,
            state,
        })
    }

    /// name returns the overlay name `<plugin id>.<overlay id>` of the overlay of the plugin plugin.
    pub fn name(&self, plugin: &str) -> String {
        format!("{plugin}.{}", self.id)
    }
}

/// is_plugin_id returns whether id has the form of a plugin id: a lower-case letter, then lower-case letters, digits and `-`.
pub fn is_plugin_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-')
}

/// activity_statuses returns the names of the statuses of the plugin id that its manifest declares with `activity: true` in
/// `exposes.status`, in their order, and fails for an entry whose `activity` is not true with `<plugin> exposes <status>: activity
/// must be true` and for a status list or an entry of another form ([declaration](../../../docs/spec/activity.md#declaration)).
fn activity_statuses(id: &str, manifest: &Value) -> Result<Vec<String>, String> {
    let entries = match manifest["exposes"].get("status") {
        // default: exposes.status is an optional member of plugin.json; a plugin without it declares no status.
        None => return Ok(Vec::new()),
        Some(Value::Array(entries)) => entries,
        Some(entries) => {
            return Err(format!(
                "plugin {id}: exposes.status is {entries}, not a list"
            ));
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry["name"]
            .as_str()
            .ok_or_else(|| format!("plugin {id}: the name of a status is {}", entry["name"]))?;
        match entry.get("activity") {
            None => {}
            Some(Value::Bool(true)) => names.push(name.to_string()),
            Some(_) => return Err(format!("{id} exposes {name}: activity must be true")),
        }
    }
    Ok(names)
}

/// open_path returns file in the normal form of the path of a tab: without `.` segments, empty segments or a final `/`, and in Unicode
/// NFC, so `./a.md` and `a.md` name one file ([plugin.json](../../../docs/spec/plugins.md#pluginjson)). An absolute path, a path with a
/// `..` segment and a path that names no file below the root are refused.
pub fn open_path(file: &str) -> Result<String, String> {
    let refused = || format!("path must be relative to the project root: {file}");
    if file.starts_with('/') || file.split('/').any(|part| part == "..") {
        return Err(refused());
    }
    let parts: Vec<&str> = file
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.is_empty() {
        return Err(refused());
    }
    Ok(icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
        .normalize(&parts.join("/"))
        .into_owned())
}

/// choose_opener returns the id of the one plugin of plugins whose `surface.opens` declares the extension of file, in lowercase
/// letters, and fails with `no plugin opens <file>` when none or the file has no extension, and with `<file> is opened by <a> and
/// <b>` when several declare it ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
pub fn choose_opener(plugins: &[LoadedPlugin], file: &str) -> Result<String, String> {
    // default: a path without a slash is its own file name.
    let name = file.rsplit('/').next().unwrap_or(file);
    let extension = name
        .rfind('.')
        .filter(|dot| *dot > 0)
        .map(|dot| name[dot + 1..].to_lowercase());
    let openers: Vec<&str> = plugins
        .iter()
        .filter(|plugin| {
            extension
                .as_ref()
                .is_some_and(|extension| plugin.opens.contains(extension))
        })
        .map(|plugin| plugin.id.as_str())
        .collect();
    match openers[..] {
        [] => Err(format!("no plugin opens {file}")),
        [opener] => Ok(opener.to_string()),
        _ => Err(format!("{file} is opened by {}", openers.join(" and "))),
    }
}

/// exposed_commands returns the names of the commands that the manifest exposes.
fn exposed_commands(manifest: &Value) -> Vec<&str> {
    manifest["exposes"]["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|command| command["name"].as_str())
        .collect()
}

/// surface_drop reads `surface.drop` of the manifest of the plugin id, the command that the plugin exposes and that takes the files
/// dropped on its surface, and refuses any other value ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
fn surface_drop(id: &str, manifest: &Value) -> Result<Option<String>, String> {
    match manifest["surface"].get("drop") {
        // default: surface.drop is an optional member of plugin.json; a plugin without it takes no dropped files.
        None => Ok(None),
        Some(Value::String(command)) if exposed_commands(manifest).contains(&command.as_str()) => {
            Ok(Some(command.clone()))
        }
        Some(drop) => Err(format!(
            "plugin {id}: surface.drop {drop} is no command that the plugin exposes"
        )),
    }
}

/// surface_menu reads `surface.menu` of the manifest of the plugin id: a non-empty list of at most 16 items `{command, title}`, each
/// command a command that the plugin exposes and different from the others, each title 1 to 40 characters, and refuses any other
/// form with the item that breaks it ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
fn surface_menu(id: &str, manifest: &Value) -> Result<Vec<(String, String)>, String> {
    let items = match manifest["surface"].get("menu") {
        // default: surface.menu is an optional member of plugin.json; a plugin without it declares no context menu.
        None => return Ok(Vec::new()),
        Some(Value::Array(items)) if (1..=16).contains(&items.len()) => items,
        Some(Value::Array(items)) => {
            return Err(format!(
                "plugin {id}: surface.menu is a list of {} items, not a list of 1 to 16 items",
                items.len()
            ));
        }
        Some(menu) => {
            return Err(format!(
                "plugin {id}: surface.menu is {menu}, not a list of 1 to 16 items"
            ));
        }
    };
    let exposed = exposed_commands(manifest);
    let mut menu: Vec<(String, String)> = Vec::new();
    for item in items {
        let (Some(command), Some(title)) = (item["command"].as_str(), item["title"].as_str())
        else {
            return Err(format!(
                "plugin {id}: the surface.menu item {item} is not {{command, title}}"
            ));
        };
        if !exposed.contains(&command) {
            return Err(format!(
                "plugin {id}: the surface.menu item {command} is no command that the plugin exposes"
            ));
        }
        if menu.iter().any(|(known, _)| known == command) {
            return Err(format!(
                "plugin {id}: surface.menu names the command {command} twice"
            ));
        }
        if !(1..=40).contains(&title.chars().count()) {
            return Err(format!(
                "plugin {id}: the title of the surface.menu item {command} must be 1 to 40 characters"
            ));
        }
        menu.push((command.to_string(), title.to_string()));
    }
    Ok(menu)
}
