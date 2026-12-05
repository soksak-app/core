//! The plugins that a window loaded, as the settings and the add menu of a card read them from the plugin.json of each plugin: the
//! id, the display name, whether the plugin has a surface and its mark, the ids of its sections, the plugin categories that it serves
//! and its tab overlays ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).

use serde_json::Value;

/// TabOverlay is a tab overlay that a loaded plugin declares in `tabOverlays`: its id in the plugin, the label of its toggle, the
/// plugin category of the tabs that it matches and the program names that it limits them to, or None for every tab of the category
/// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[derive(Clone, Debug, PartialEq)]
pub struct TabOverlay {
    pub id: String,
    pub label: String,
    pub category: String,
    pub apps: Option<Vec<String>>,
}

/// LoadedPlugin is a plugin that the window loaded: its id, its display name, whether it has a surface, the mark of a plugin with a
/// surface, which the add menu shows, the status that carries the program state of its tabs, the ids of the sections that it
/// declares, the plugin categories that it serves and the tab overlays that it declares.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedPlugin {
    pub id: String,
    pub name: String,
    pub surface: bool,
    pub mark: Option<String>,
    /// program is the status that `surface.program` names, which carries the program state of the tabs of the plugin, or None
    /// when the plugin declares none ([declaration](../../../docs/spec/program-state.md#declaration)).
    pub program: Option<String>,
    pub sections: Vec<String>,
    pub categories: Vec<String>,
    pub overlays: Vec<TabOverlay>,
}

impl LoadedPlugin {
    /// read returns the loaded plugin of the plugin.json manifest, and fails for a manifest without an id, without a name, with a
    /// surface without a mark, with a section without an id, with categories that are no list of texts or with tab overlays that are
    /// no list of overlays, naming the plugin.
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
        // plugin.json requires the mark of a plugin with a surface only, and the window reads no mark of another plugin.
        let mark = match surface {
            false => None,
            true => Some(manifest["mark"].as_str().ok_or_else(|| {
                format!("plugin {id}: the mark is {}, not a text", manifest["mark"])
            })?),
        };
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
        let sections = match manifest.get("sections") {
            // default: sections is an optional member of plugin.json; a plugin without it has no sections.
            None => Vec::new(),
            Some(Value::Array(sections)) => sections
                .iter()
                .map(|section| {
                    section["id"].as_str().map(str::to_string).ok_or_else(|| {
                        format!("plugin {id}: the id of a section is {}", section["id"])
                    })
                })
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
        Ok(Self {
            id: id.to_string(),
            name: name.to_string(),
            surface,
            mark: mark.map(str::to_string),
            program,
            sections,
            categories,
            overlays,
        })
    }
}

impl TabOverlay {
    /// read returns the tab overlay of the entry overlay of `tabOverlays` of the plugin plugin, and fails for an entry whose id,
    /// label or category is no text or whose apps are no list of texts, naming the plugin. The installer checks the rest of the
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
        Ok(Self {
            id: text(&overlay["id"], "id")?,
            label: text(&overlay["label"], "label")?,
            category: text(&overlay["on"]["category"], "category")?,
            apps,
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
