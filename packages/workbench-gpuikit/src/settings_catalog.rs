//! The catalog pages of the settings tab: the state of 찾아보기 that `core.settings-tab.browse` sets, the rows that it shows from the
//! plugin state, and the page of a catalog plugin that is not installed ([browse](../../../docs/spec/settings.md#browse),
//! [plugin page](../../../docs/spec/settings.md#plugin-page)).

use std::cmp::Ordering;

use serde_json::Value;

use crate::{declarations::declarations, shell::Model};

/// BROWSE_SIZE is the number of catalog rows that 찾아보기 shows at once, and the number that each press of the next rows adds.
pub const BROWSE_SIZE: usize = 30;

/// NOTE is the line under the box of the page before installation, the note settingsSectionNote of the component set.
pub const NOTE: &str =
    "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.";

/// Browse is the state of 찾아보기: the search text, the switch that hides the installed plugins, the maker (`all`, `official` or
/// `community`), the chosen category (`all` or a category name), the sort (`installs`, `updated` or `name`) and the number of rows shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Browse {
    pub query: String,
    pub hide_installed: bool,
    pub maker: String,
    pub category: String,
    pub sort: String,
    pub shown: usize,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            query: String::new(),
            hide_installed: false,
            maker: "all".to_string(),
            category: "all".to_string(),
            sort: "installs".to_string(),
            shown: BROWSE_SIZE,
        }
    }
}

/// CatalogRow is one row of 찾아보기: the plugin id, the text of its name button, its badges as (text, tone), its description, its meta
/// line and its action as (text, kind), where the kind `primary` is the install button and another kind the tone of the badge of the
/// install state.
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogRow {
    pub id: String,
    pub title: String,
    pub badges: Vec<(String, String)>,
    pub about: String,
    pub meta: String,
    pub action: (String, String),
}

/// BrowseList is what 찾아보기 shows: the catalog count, the count of the rows that a filter keeps while one applies, each chip as
/// (value, text, count) in the order of `categoryLabels` after 전체, the rows shown, and the number of rows that the next press adds
/// (0 when every matching row shows).
#[derive(Clone, Debug, PartialEq)]
pub struct BrowseList {
    pub total: usize,
    pub matched: Option<usize>,
    pub categories: Vec<(String, String, usize)>,
    pub rows: Vec<CatalogRow>,
    pub more: usize,
}

/// CatalogPage is the page before installation of a catalog plugin: the name of the card row, its badges as (text, tone), its meta line
/// `<package or key> · v<latest>`, the description of the registry entry, the text of its install button, the info rows as (label, value), the row 필요 as (name, badge) for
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

/// installs_label is the install count in the form of 찾아보기: the plain count below 1000, else thousands with one decimal below 10000
/// and none from 10000 on.
pub fn installs_label(count: u64) -> String {
    match count {
        0..1000 => count.to_string(),
        1000..10000 => format!("{:.1}k", count as f64 / 1000.),
        _ => format!("{:.0}k", count as f64 / 1000.),
    }
}

/// day_label is the relative day of the day YYYY-MM-DD from today, in the forms of the project list: 오늘, 어제, `<n>일 전` within the
/// last week and `<M>월 <D>일` for older days. A day that does not read is shown as it is; the read of the plugin state checks the form.
pub fn day_label(day: &str, today: jiff::civil::Date) -> String {
    let Ok(date) = day.parse::<jiff::civil::Date>() else {
        return day.to_string();
    };
    // default: a span that does not compute counts as today.
    let days = date.until(today).map_or(0, |span| span.get_days());
    match days {
        ..=0 => "오늘".to_string(),
        1 => "어제".to_string(),
        2..7 => format!("{days}일 전"),
        _ => format!("{}월 {}일", date.month(), date.day()),
    }
}

impl Model {
    /// catalog_rows returns the rows of the plugin state, the plugins of `core.plugins`.
    pub fn catalog_rows(&self) -> Result<Vec<Value>, String> {
        let status = self.plugins_status()?;
        // default: a status without plugins lists none.
        Ok(status["plugins"].as_array().cloned().unwrap_or_default())
    }

    /// installs returns the install count of the registry entry of the plugin id.
    fn installs(&self, id: &str) -> Option<u64> {
        match &self.plugin_state {
            Some(Ok(read)) => read.installs(id),
            _ => None,
        }
    }

    /// browse runs `core.settings-tab.browse`: it sets each given member of the state of 찾아보기, shows the first rows again for a
    /// change of the filter and the next rows for `more`, and shows the page 찾아보기 with no plugin and no menu search.
    pub(crate) fn browse(&mut self, params: &Value) -> Result<(), String> {
        let name = "core.settings-tab.browse";
        let mut browse = self.settings.browse.clone();
        let one_of = |member: &str, choices: &[&str]| -> Result<Option<String>, String> {
            match &params[member] {
                Value::Null => Ok(None),
                Value::String(value) if choices.contains(&value.as_str()) => {
                    Ok(Some(value.clone()))
                }
                other => Err(format!(
                    "{name}: {member} must be one of {}, not {other}",
                    choices.join(", ")
                )),
            }
        };
        match &params["query"] {
            Value::Null => {}
            Value::String(query) => {
                browse.query = query.clone();
                browse.shown = BROWSE_SIZE;
            }
            other => return Err(format!("{name}: query must be a string, not {other}")),
        }
        match &params["hideInstalled"] {
            Value::Null => {}
            Value::Bool(hide) => {
                browse.hide_installed = *hide;
                browse.shown = BROWSE_SIZE;
            }
            other => {
                return Err(format!(
                    "{name}: hideInstalled must be a boolean, not {other}"
                ));
            }
        }
        if let Some(maker) = one_of("maker", &["all", "official", "community"])? {
            browse.maker = maker;
            browse.shown = BROWSE_SIZE;
        }
        let categories: Vec<&str> = ["all"]
            .into_iter()
            .chain(
                declarations()
                    .categories()
                    .iter()
                    .map(|(name, _)| name.as_str()),
            )
            .collect();
        if let Some(category) = one_of("category", &categories)? {
            browse.category = category;
            browse.shown = BROWSE_SIZE;
        }
        if let Some(sort) = one_of("sort", &["installs", "updated", "name"])? {
            browse.sort = sort;
            browse.shown = BROWSE_SIZE;
        }
        match &params["more"] {
            Value::Null => {}
            Value::Bool(true) => browse.shown += BROWSE_SIZE,
            other => return Err(format!("{name}: more must be true, not {other}")),
        }
        self.settings.browse = browse;
        self.settings.open = true;
        self.settings.front = true;
        self.settings.page = "browse".to_string();
        self.settings.plugin = None;
        self.settings.find = String::new();
        Ok(())
    }

    /// browse_list returns what 찾아보기 shows for the plugin state and the state of 찾아보기: the rows in the chosen order that the
    /// search (name, id, package, description and maker), the maker, the switch and the chip keep, the first shown of them, and the
    /// chip counts of the rows that the other filters keep.
    pub fn browse_list(&self) -> Result<BrowseList, String> {
        let browse = &self.settings.browse;
        let mut catalog = self.catalog_rows()?;
        // default: a plugin that the index does not list has no installs and sorts last.
        let installs = |row: &Value| self.installs(text(&row["id"])).unwrap_or(0);
        catalog.sort_by(|a, b| {
            let by_name = text(&a["name"]).cmp(text(&b["name"]));
            let first = match browse.sort.as_str() {
                "installs" => installs(b).cmp(&installs(a)),
                "updated" => text(&b["updated"]).cmp(text(&a["updated"])),
                _ => Ordering::Equal,
            };
            first.then(by_name)
        });
        let query = browse.query.trim().to_lowercase();
        let base: Vec<&Value> = catalog
            .iter()
            .filter(|row| !(browse.hide_installed && !row["installed"].is_null()))
            .filter(|row| match browse.maker.as_str() {
                "official" => row["maker"] == "soksak",
                "community" => row["maker"].is_string() && row["maker"] != "soksak",
                _ => true,
            })
            .filter(|row| {
                query.is_empty()
                    || ["name", "id", "package", "description", "maker"]
                        .iter()
                        .any(|member| text(&row[*member]).to_lowercase().contains(&query))
            })
            .collect();
        let in_category = |row: &Value, category: &str| {
            category == "all"
                || row["categories"]
                    .as_array()
                    .is_some_and(|categories| categories.iter().any(|named| named == category))
        };
        let categories = [("all".to_string(), "전체".to_string())]
            .into_iter()
            .chain(declarations().categories().iter().cloned())
            .map(|(value, label)| {
                let count = base.iter().filter(|row| in_category(row, &value)).count();
                (value, label, count)
            })
            .collect();
        let matched: Vec<&Value> = base
            .into_iter()
            .filter(|row| in_category(row, &browse.category))
            .collect();
        let filtered = !query.is_empty()
            || browse.hide_installed
            || browse.maker != "all"
            || browse.category != "all";
        let rows = matched
            .iter()
            .take(browse.shown)
            .map(|row| self.catalog_row(row))
            .collect();
        Ok(BrowseList {
            total: catalog.len(),
            matched: filtered.then_some(matched.len()),
            categories,
            more: matched.len().saturating_sub(browse.shown).min(BROWSE_SIZE),
            rows,
        })
    }

    /// catalog_row returns the row of 찾아보기 of row: the name, the badge 공식 for the maker soksak and `<id> 필요` for each dependency that
    /// is not installed, the description, the meta line `<category labels> · <maker> · 설치 <installs> · 업데이트 <day>`, whose labels show
    /// only while the chip 전체 is chosen, with the line that no version fits the running core, and the install button or the badge of
    /// the install state.
    fn catalog_row(&self, row: &Value) -> CatalogRow {
        let id = text(&row["id"]).to_string();
        let mut badges = Vec::new();
        if row["maker"] == "soksak" {
            badges.push(("공식".to_string(), "neutral".to_string()));
        }
        for need in row["needs"].as_array().into_iter().flatten() {
            badges.push((format!("{} 필요", text(need)), "warn".to_string()));
        }
        let categories = match self.settings.browse.category.as_str() {
            "all" => self.category_labels(row).join(", "),
            _ => String::new(),
        };
        let installs = self
            .installs(&id)
            .map(|count| format!("설치 {}", installs_label(count)));
        let updated = row["updated"]
            .as_str()
            .filter(|day| !day.is_empty())
            .map(|day| format!("업데이트 {}", day_label(day, self.now().date())));
        let incompatible = (row["incompatible"] == true && row["latest"].is_null()).then(|| {
            let status = self.plugins_status();
            // default: a status that does not read names no running core.
            let core = status.as_ref().map_or("", |status| text(&status["core"]));
            format!("core {core}에 맞는 버전 없음")
        });
        let meta: Vec<String> = [
            Some(categories),
            row["maker"].as_str().map(str::to_string),
            installs,
            updated,
            incompatible,
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
        let action = match &row["installed"] {
            Value::Null => ("설치", "primary"),
            installed if installed["enabled"] == false => ("설치됨 · 꺼짐", "neutral"),
            _ => ("설치됨", "ok"),
        };
        CatalogRow {
            title: text(&row["name"]).to_string(),
            about: text(&row["description"]).to_string(),
            meta: meta.join(" · "),
            action: (action.0.to_string(), action.1.to_string()),
            badges,
            id,
        }
    }

    /// category_labels returns the labels of the categories of the registry entry of row.
    fn category_labels(&self, row: &Value) -> Vec<String> {
        row["categories"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|category| declarations().category_label(text(category)).to_string())
            .collect()
    }

    /// catalog_page returns the page before installation of the plugin id, or None for a plugin that is installed or that the plugin
    /// state does not list.
    pub fn catalog_page(&self, id: &str) -> Result<Option<CatalogPage>, String> {
        let rows = self.catalog_rows()?;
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
        let categories = self.category_labels(row).join(", ");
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
            .map_or_else(String::new, |day| day_label(day, self.now().date()));
        let sidecars: Vec<String> = row["sidecars"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|sidecar| match sidecar["range"].as_str() {
                Some(range) => format!("{} {range}", text(&sidecar["name"])),
                None => text(&sidecar["name"]).to_string(),
            })
            .collect();
        let sidecars = match sidecars.is_empty() {
            true => "없음".to_string(),
            false => sidecars.join(", "),
        };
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
                    installs_label(self.installs(id).unwrap_or(0)),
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
