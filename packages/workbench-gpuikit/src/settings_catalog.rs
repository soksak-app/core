//! The page before installation of a catalog plugin that is not installed, which the settings tab shows from the plugin rows
//! ([plugin page](../../../docs/spec/settings.md#plugin-page)).

use serde_json::Value;

use crate::{
    declarations::declarations,
    settings_pages::{day_label, installs_label},
    shell::Model,
};

/// NOTE is the line under the box of the page before installation, the note settingsSectionNote of the component set.
pub const NOTE: &str =
    "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.";

/// CatalogPage is the page before installation of a catalog plugin: the name of the card row, its badges as (text, tone), its meta line
/// `<package or key> · v<latest>`, the description of the registry entry, the text of its install button, the info rows as (label, value), the row Requires as (name, badge) for
/// each dependency in id order or None for a plugin without dependencies, and the note under the box.
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogPage {
    pub id: String,
    pub title: String,
    /// about is the description of the registry entry, which the page head shows while no manifest is loaded.
    pub about: String,
    pub badges: Vec<(String, String)>,
    pub meta: String,
    pub install: String,
    pub info: Vec<(String, String)>,
    pub needs: Option<Vec<(String, String)>>,
    pub note: String,
}

/// text returns value as text, empty when it is none.
fn text(value: &Value) -> &str {
    // default: a member that the plugin state leaves out is the empty text.
    value.as_str().unwrap_or_default()
}

/// category_labels returns the labels of the categories of the registry entry of row.
pub(crate) fn category_labels(row: &Value) -> Vec<String> {
    row["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|category| declarations().category_label(text(category)).to_string())
        .collect()
}

/// sidecar_text returns the sidecars of the registry entry of row, each `<name>` or `<name> <range>`, joined by commas, or None.
pub(crate) fn sidecar_text(row: &Value) -> String {
    let sidecars: Vec<String> = row["sidecars"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|sidecar| match sidecar["range"].as_str() {
            Some(range) => format!("{} {range}", text(&sidecar["name"])),
            None => text(&sidecar["name"]).to_string(),
        })
        .collect();
    match sidecars.is_empty() {
        true => "없음".to_string(),
        false => sidecars.join(", "),
    }
}

impl Model {
    /// catalog_page returns the page before installation of the plugin id, or None for a plugin that is installed, which
    /// `installed.json` lists or the window loaded ([menu](../../../docs/spec/settings.md#menu)), or that the plugin state does not
    /// list.
    pub fn catalog_page(&self, id: &str) -> Result<Option<CatalogPage>, String> {
        if self.plugins.iter().any(|plugin| plugin.id == id) {
            return Ok(None);
        }
        let rows = self.plugin_rows();
        let Some(row) = rows.iter().find(|row| row["id"] == id) else {
            return Ok(None);
        };
        if !row["installed"].is_null() {
            return Ok(None);
        }
        let name_of = |dependency: &str| {
            rows.iter()
                .find(|other| other["id"] == dependency)
                .map_or(dependency, |other| text(&other["name"]))
                .to_string()
        };
        let installed = |dependency: &str| {
            rows.iter()
                .any(|other| other["id"] == dependency && !other["installed"].is_null())
        };
        let mut dependencies: Vec<&str> = row["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect();
        dependencies.sort_unstable();
        let missing: Vec<String> = dependencies
            .iter()
            .filter(|dependency| !installed(dependency))
            .map(|dependency| name_of(dependency))
            .collect();
        let install = match missing.is_empty() {
            true => "설치".to_string(),
            false => format!("{}와 함께 설치", missing.join(", ")),
        };
        // default: a plugin that the registry index does not list is keyed by its id, and one without a selected version shows none.
        let key = row["package"].as_str().unwrap_or(id);
        let meta: Vec<String> = [
            Some(key.to_string()),
            row["latest"].as_str().map(|latest| format!("v{latest}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let categories = category_labels(row).join(", ");
        let dash = |value: String| match value.is_empty() {
            true => "—".to_string(),
            false => value,
        };
        let maker = match text(&row["maker"]) {
            "soksak" => "soksak (공식)".to_string(),
            maker => maker.to_string(),
        };
        let updated = row["updated"]
            .as_str()
            .filter(|day| !day.is_empty())
            .map_or_else(String::new, |day| {
                // A day that does not read is shown as it is; the read of the plugin state checks the form.
                // default: a day that does not read is shown as it is; the read of the plugin state checks the form.
                day_label(day, self.now().date()).unwrap_or_else(|| day.to_string())
            });
        let sidecars = sidecar_text(row);
        let needs = (!dependencies.is_empty()).then(|| {
            dependencies
                .iter()
                .map(|dependency| {
                    let badge = match installed(dependency) {
                        true => "있음",
                        false => "함께 설치됨",
                    };
                    (name_of(dependency), badge.to_string())
                })
                .collect()
        });
        Ok(Some(CatalogPage {
            id: id.to_string(),
            title: text(&row["name"]).to_string(),
            about: text(&row["description"]).to_string(),
            badges: match row["maker"] == "soksak" {
                true => vec![("공식".to_string(), "neutral".to_string())],
                false => Vec::new(),
            },
            meta: meta.join(" · "),
            install,
            info: vec![
                ("분류".to_string(), dash(categories)),
                ("만든 이".to_string(), dash(maker)),
                (
                    "설치 수".to_string(),
                    // default: a catalog plugin that the index does not list counts no install.
                    installs_label(row["installs"].as_u64().unwrap_or(0)),
                ),
                ("업데이트".to_string(), dash(updated)),
                ("사이드카".to_string(), sidecars),
                // An uninstalled plugin has no loaded manifest, so the row Contributes is the dash.
                ("더하는 것".to_string(), "—".to_string()),
            ],
            needs,
            note: NOTE.to_string(),
        }))
    }
}
