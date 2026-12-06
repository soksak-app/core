//! The search of the settings tab and the filter of Installed ([search](../../../docs/spec/settings.md#search),
//! [installed](../../../docs/spec/settings.md#installed)): the settings of the declared core pages and plugin pages, the installed
//! plugins and the catalog plugins that a query matches, and the filter that `core.settings-tab.filter` keeps.

use serde_json::Value;

use crate::{declarations::declarations, shell::Model};

/// FILTERS are the filters of Installed in the order of their choices.
const FILTERS: [&str; 5] = ["all", "active", "disabled", "updates", "problems"];

/// SearchResults is the result of a query that is not blank: the trimmed query, the groups of the matching settings by page, the
/// rows of the plugin list of the matching installed plugins, the updates `{id, installed, latest}` of the status `core.plugins` and
/// the names of the matching catalog plugins that are not installed.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchResults {
    pub query: String,
    pub groups: Vec<ResultGroup>,
    pub plugins: Vec<Value>,
    pub updates: Vec<Value>,
    pub catalog: Vec<String>,
}

/// ResultGroup is the group of the matching settings of one page: its heading, the page name for a core page and Plugins › `<name>`
/// for a plugin page, the plugin of a plugin page, and its rows in declaration order.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultGroup {
    pub heading: String,
    pub plugin: Option<String>,
    pub rows: Vec<ResultRow>,
}

/// ResultRow is a matching setting: the label of its section, which the row shows above it, its key, `<plugin>.<key>` for a plugin
/// setting and the command for an item without a key, and its declared item.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultRow {
    pub group: String,
    pub key: String,
    pub item: Value,
}

/// text returns the text of value, or the empty text for a member that a declaration leaves out.
fn text(value: &Value) -> &str {
    // default: a member that a declaration leaves out is the empty text.
    value.as_str().unwrap_or_default()
}

/// matches returns whether one of fields holds query, which is in lower case, without regard to case.
fn matches<'a>(query: &str, fields: impl IntoIterator<Item = &'a str>) -> bool {
    fields
        .into_iter()
        .any(|field| field.to_lowercase().contains(query))
}

/// page_rows returns the rows of the items of page that query matches by their label, description, section label, key and the
/// further fields: the items with a key, whose stored key is prefix and the key, and the items with a command and no key, which the
/// result names by their command. An item with neither, such as the set list, stores no setting and is not matched.
fn page_rows(page: &Value, prefix: &str, query: &str, further: &[&str]) -> Vec<ResultRow> {
    let mut rows = Vec::new();
    for section in page["sections"].as_array().into_iter().flatten() {
        let group = text(&section["label"]);
        for item in section["items"].as_array().into_iter().flatten() {
            let (key, shown) = match (item["key"].as_str(), item["command"].as_str()) {
                (Some(key), _) => (format!("{prefix}{key}"), key),
                (None, Some(command)) => (command.to_string(), command),
                (None, None) => continue,
            };
            let fields = [
                text(&item["label"]),
                text(&item["description"]),
                group,
                shown,
            ];
            if matches(query, fields.into_iter().chain(further.iter().copied())) {
                rows.push(ResultRow {
                    group: group.to_string(),
                    key,
                    item: item.clone(),
                });
            }
        }
    }
    rows
}

impl Model {
    /// filter_installed keeps the filter of Installed that `core.settings-tab.filter` names, and refuses another value.
    pub(crate) fn filter_installed(&mut self, params: &Value) -> Result<(), String> {
        // default: a filter that is no text matches no filter and is refused below.
        let filter = params["filter"].as_str().unwrap_or_default();
        if !FILTERS.contains(&filter) {
            return Err(format!(
                "core.settings-tab.filter: the filter {} is not all, active, disabled, updates or problems",
                match &params["filter"] {
                    Value::String(filter) => filter.clone(),
                    other => other.to_string(),
                }
            ));
        }
        self.settings.filter = filter.to_string();
        Ok(())
    }

    /// search_results returns the result of the menu search, or None while its trimmed text is empty. A setting of a core page
    /// matches by its label, description, section label and key, and a plugin setting also by its plugin name; an installed plugin
    /// matches by its name, id, description and the label of each of its categories, and a catalog plugin that is not installed by
    /// its name, id and description.
    pub fn search_results(&self) -> Option<SearchResults> {
        let query = self.settings.find.trim();
        if query.is_empty() {
            return None;
        }
        let lower = query.to_lowercase();
        let mut groups: Vec<ResultGroup> = declarations()
            .settings_pages()
            .iter()
            .map(|page| ResultGroup {
                heading: text(&page["label"]).to_string(),
                plugin: None,
                rows: page_rows(page, "", &lower, &[]),
            })
            .collect();
        for loaded in &self.plugin_pages {
            let name = self
                .plugins
                .iter()
                .find(|plugin| plugin.id == loaded.id)
                .map_or(loaded.id.as_str(), |plugin| plugin.name.as_str());
            groups.push(ResultGroup {
                heading: format!("플러그인 › {name}"),
                plugin: Some(loaded.id.clone()),
                rows: loaded
                    .pages
                    .iter()
                    .flat_map(|page| page_rows(page, &format!("{}.", loaded.id), &lower, &[name]))
                    .collect(),
            });
        }
        groups.retain(|group| !group.rows.is_empty());
        let list =
            // default: a status without the list holds no entry.
            |status: &Value, name: &str| status[name].as_array().cloned().unwrap_or_default();
        let (rows, updates) = match self.plugins_status() {
            Ok(status) => (list(&status, "plugins"), list(&status, "updates")),
            // silent: the status core.plugins carries the failed read of the plugin state, which its display shows; the search then
            // matches no plugin.
            Err(_) => (Vec::new(), Vec::new()),
        };
        let (catalog, installed): (Vec<Value>, Vec<Value>) = rows
            .into_iter()
            .partition(|row| row["state"] == "available");
        let plugins = installed
            .into_iter()
            .filter(|row| {
                let id = text(&row["id"]);
                let loaded = self.plugins.iter().find(|plugin| plugin.id == id);
                let categories: Vec<&str> = match &row["categories"] {
                    Value::Array(categories) => categories.iter().map(text).collect(),
                    _ => loaded
                        .map(|plugin| plugin.categories.iter().map(String::as_str).collect())
                        // default: a plugin that is not loaded has no categories.
                        .unwrap_or_default(),
                };
                matches(
                    &lower,
                    [text(&row["name"]), id, text(&row["description"])]
                        .into_iter()
                        .chain(
                            categories
                                .into_iter()
                                .map(|name| declarations().category_label(name)),
                        ),
                )
            })
            .collect();
        let catalog = catalog
            .into_iter()
            .filter(|row| {
                matches(
                    &lower,
                    [
                        text(&row["name"]),
                        text(&row["id"]),
                        text(&row["description"]),
                    ],
                )
            })
            .map(|row| text(&row["name"]).to_string())
            .collect();
        Some(SearchResults {
            query: query.to_string(),
            groups,
            plugins,
            updates,
            catalog,
        })
    }
}
