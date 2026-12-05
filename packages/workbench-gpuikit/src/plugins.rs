//! The plugins that a window loaded, as the settings read them from the plugin.json of each plugin: the id, whether the plugin has a
//! surface, the ids of its sections and the plugin categories that it serves ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).

use serde_json::Value;

/// LoadedPlugin is a plugin that the window loaded: its id, whether it has a surface, the ids of the sections that it declares and the
/// plugin categories that it serves.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedPlugin {
    pub id: String,
    pub surface: bool,
    pub sections: Vec<String>,
    pub categories: Vec<String>,
}

impl LoadedPlugin {
    /// read returns the loaded plugin of the plugin.json manifest, and fails for a manifest without an id, with a section without an
    /// id or with categories that are no list of texts, naming the plugin.
    pub fn read(manifest: &Value) -> Result<Self, String> {
        let id = manifest["id"].as_str().ok_or_else(|| {
            format!(
                "plugin.json: the id of a loaded plugin is {}",
                manifest["id"]
            )
        })?;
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
        Ok(Self {
            id: id.to_string(),
            surface: manifest.get("surface").is_some(),
            sections,
            categories,
        })
    }
}

/// is_plugin_id returns whether id has the form of a plugin id: a lower-case letter, then lower-case letters, digits and `-`.
pub fn is_plugin_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-')
}
