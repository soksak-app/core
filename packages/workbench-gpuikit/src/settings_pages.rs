//! The rows of the plugin pages of the settings tab, Browse and Installed, which the window reads from the status `core.plugins` and the
//! registry index of the last plugin state ([browse](../../../docs/spec/settings.md#browse),
//! [installed](../../../docs/spec/settings.md#installed)).

use std::cmp::Ordering;

use serde_json::{Value, json};

use crate::{declarations::declarations, shell::Model};

/// BrowseRows are the catalog rows of Browse: every row of the catalog in the chosen order, the rows that the search, the maker and the
/// switch keep with the count of each chip among them, the rows that the chosen category keeps from those, and whether a filter
/// applies, which the count line shows ([browse](../../../docs/spec/settings.md#browse)).
pub struct BrowseRows {
    pub total: usize,
    pub counts: Vec<(String, usize)>,
    pub matched: Vec<Value>,
    pub filtered: bool,
}

/// text returns value as text, empty when it is none.
fn text(value: &Value) -> &str {
    // default: a member that the status leaves null is the empty text.
    value.as_str().unwrap_or_default()
}

/// in_category returns whether row is a plugin of category, every row being one of all.
fn in_category(row: &Value, category: &str) -> bool {
    category == "all"
        || row["categories"]
            .as_array()
            .is_some_and(|categories| categories.iter().any(|item| item == category))
}

/// by_name orders two rows by their names in the name order: without letter case, the ASCII characters that are no letters first, then
/// the Hangul syllables, then every other character, and names that differ only in letter case by code point
/// ([installed](../../../docs/spec/settings.md#installed)).
fn by_name(a: &Value, b: &Value) -> Ordering {
    let key = |name: &str| -> Vec<(u8, char)> {
        name.to_lowercase()
            .chars()
            .map(|character| match character {
                'a'..='z' => (2, character),
                '\0'..='\x7f' => (0, character),
                '\u{ac00}'..='\u{d7a3}' => (1, character),
                _ => (2, character),
            })
            .collect()
    };
    let (a, b) = (text(&a["name"]), text(&b["name"]));
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

/// order returns the comparison of the rows of Browse of sort: installs puts the most installs first and a row without a count last,
/// updated the newest update date first and a row without a date last, and name the names; a tie is ordered by name.
fn order(sort: &str) -> impl Fn(&Value, &Value) -> Ordering {
    let sort = sort.to_string();
    move |a: &Value, b: &Value| {
        let first = match sort.as_str() {
            "installs" => match (a["installs"].as_u64(), b["installs"].as_u64()) {
                (Some(a), Some(b)) => b.cmp(&a),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
            // A date has the form YYYY-MM-DD, so its text orders as the day; a row without a date has the empty text, the last.
            "updated" => text(&b["updated"]).cmp(text(&a["updated"])),
            _ => Ordering::Equal,
        };
        first.then_with(|| by_name(a, b))
    }
}

/// installs_label returns the count of installs in the form of the design: the plain count below 1000, else thousands with one decimal
/// below 10000 and none from 10000 on ([browse](../../../docs/spec/settings.md#browse)).
pub fn installs_label(count: u64) -> String {
    match count {
        0..1000 => count.to_string(),
        1000..10000 => format!("{:.1}k", count as f64 / 1000.),
        // A whole thousand rounds half up, as the page rounds it with toFixed.
        _ => format!("{}k", (count as f64 / 1000.).round() as u64),
    }
}

impl Model {
    /// plugin_rows returns the rows of the status `core.plugins`, each with the member `installs`, the installs of its entry of the
    /// registry index or null, or no row when the plugin state did not read.
    pub fn plugin_rows(&self) -> Vec<Value> {
        let rows = match self.plugins_status() {
            // default: a status without the list holds no row.
            Ok(status) => status["plugins"].as_array().cloned().unwrap_or_default(),
            // silent: the status core.plugins carries the failed read of the plugin state, which the page head shows.
            Err(_) => Vec::new(),
        };
        let index = self
            .plugin_state
            .as_ref()
            // silent: a failed plugin state read is shown by the page head, and its rows get no install count.
            .and_then(|read| read.as_ref().ok())
            .and_then(|read| read.index.as_ref())
            // silent: a failed plugin state read is shown by the page head, and its rows get no install count.
            .and_then(|index| index.as_ref().ok());
        rows.into_iter()
            .map(|mut row| {
                let installs = index.and_then(|index| {
                    index
                        .plugins
                        .iter()
                        .find(|plugin| row["id"] == plugin.id.as_str())
                        .map(|plugin| plugin.installs)
                });
                row["installs"] = json!(installs);
                row
            })
            .collect()
    }

    /// browse_rows returns the catalog rows of Browse for the state that its controls chose: the query, matched without case against
    /// the name, the id, the package, the description and the maker; the maker, official for the maker soksak and community for every
    /// other; the switch, which keeps the plugins that are not installed; and the category of the chips.
    pub fn browse_rows(&self) -> BrowseRows {
        let browse = &self.settings.browse;
        let mut all = self.plugin_rows();
        all.sort_by(order(&browse.sort));
        let query = browse.query.trim().to_lowercase();
        let base: Vec<Value> = all
            .iter()
            .filter(|row| !browse.hide_installed || row["installed"].is_null())
            .filter(|row| match browse.maker.as_str() {
                "official" => row["maker"] == "soksak",
                "community" => row["maker"] != "soksak",
                _ => true,
            })
            .filter(|row| {
                query.is_empty()
                    || ["name", "id", "package", "description", "maker"]
                        .iter()
                        .any(|member| text(&row[*member]).to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        let counts = std::iter::once("all".to_string())
            .chain(declarations().category_names())
            .map(|category| {
                let count = base
                    .iter()
                    .filter(|row| in_category(row, &category))
                    .count();
                (category, count)
            })
            .collect();
        let matched = base
            .into_iter()
            .filter(|row| in_category(row, &browse.category))
            .collect();
        BrowseRows {
            total: all.len(),
            counts,
            matched,
            filtered: !query.is_empty()
                || browse.hide_installed
                || browse.maker != "all"
                || browse.category != "all",
        }
    }

    /// browse_shown returns the rows of Browse that show: the first rows of the matched rows up to the number that More reached.
    pub fn browse_shown(&self) -> Vec<Value> {
        self.browse_rows()
            .matched
            .into_iter()
            .take(self.settings.browse.limit)
            .collect()
    }
}

/// day_label returns the update date of a registry entry, a day of the form YYYY-MM-DD, as the relative day from today in the forms of
/// the project list: the today and yesterday labels, `<n>` days ago within the last week, and the `<M>` month `<D>` day date for an older day, or None for another text.
pub fn day_label(updated: &str, today: jiff::civil::Date) -> Option<String> {
    // silent: a registry date that is no day has no relative label, as the function documents.
    let day: jiff::civil::Date = updated.parse().ok()?;
    // silent: a registry date that is no day has no relative label, as the function documents.
    let days = day.until(today).ok()?.get_days();
    Some(match days {
        ..=0 => "오늘".to_string(),
        1 => "어제".to_string(),
        2..7 => format!("{days}일 전"),
        _ => format!("{}월 {}일", day.month(), day.day()),
    })
}

/// browse_meta returns the meta line of a row of Browse: the category labels of its registry entry while every category shows, its
/// maker, the installs part, the updated-day part and the line that no version fits the running core; a part without a value is left out
/// ([browse](../../../docs/spec/settings.md#browse)).
pub fn browse_meta(row: &Value, every: bool, today: jiff::civil::Date, core: &str) -> String {
    let categories = match every {
        true => row["categories"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|category| declarations().category_label(text(category)).to_string())
            .collect::<Vec<String>>()
            .join(", "),
        false => String::new(),
    };
    let installs = row["installs"]
        .as_u64()
        .map(|count| format!("설치 {}", installs_label(count)));
    let updated = day_label(text(&row["updated"]), today).map(|day| format!("업데이트 {day}"));
    let incompatible = (row["incompatible"] == true && row["latest"].is_null())
        .then(|| format!("core {core}에 맞는 버전 없음"));
    [Some(categories), Some(text(&row["maker"]).to_string())]
        .into_iter()
        .flatten()
        .chain(installs)
        .chain(updated)
        .chain(incompatible)
        .filter(|part| !part.is_empty())
        .collect::<Vec<String>>()
        .join(" · ")
}

/// CatalogRow is one row of Browse as it shows: the plugin id, the text of its name button, its badges as (text, tone name), its
/// description, its meta line and its action as (text, kind), where the kind `primary` is the install button and another kind the tone
/// name of the badge of the install state ([browse](../../../docs/spec/settings.md#browse)).
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogRow {
    pub id: String,
    pub title: String,
    pub badges: Vec<(String, String)>,
    pub about: String,
    pub meta: String,
    pub action: (String, String),
}

/// catalog_row returns the row of Browse of the plugin row: the badge Official of the maker soksak and the badge `<need> Requires` of each
/// required plugin that is not installed, the meta line of browse_meta, and the install button of a plugin that is not installed, else
/// the badge Installed of an enabled plugin or Installed · Off of a disabled one.
pub fn catalog_row(row: &Value, every: bool, today: jiff::civil::Date, core: &str) -> CatalogRow {
    let mut badges = Vec::new();
    if row["maker"] == "soksak" {
        badges.push(("공식".to_string(), "neutral".to_string()));
    }
    for need in row["needs"].as_array().into_iter().flatten() {
        badges.push((format!("{} 필요", text(need)), "warn".to_string()));
    }
    let installed = &row["installed"];
    let action = match (installed.is_null(), installed["enabled"] == true) {
        (true, _) => ("설치", "primary"),
        (false, true) => ("설치됨", "ok"),
        (false, false) => ("설치됨 · 꺼짐", "neutral"),
    };
    CatalogRow {
        id: text(&row["id"]).to_string(),
        title: text(&row["name"]).to_string(),
        badges,
        about: text(&row["description"]).to_string(),
        meta: browse_meta(row, every, today, core),
        action: (action.0.to_string(), action.1.to_string()),
    }
}

/// InstalledRows are the rows of Installed: the installed and loaded plugins in the order of the page, a problem first, then an update,
/// then the rest, each group by name; the updates of the status; the count of each filter of the tool row, in the order all, active,
/// disabled, updates and problems; and the rows that the chosen filter and the search keep
/// ([installed](../../../docs/spec/settings.md#installed)).
pub struct InstalledRows {
    pub updates: Vec<Value>,
    pub counts: [usize; 5],
    pub shown: Vec<Value>,
}

/// INSTALLED_FILTERS are the filters of Installed in the order of their choices.
const INSTALLED_FILTERS: [&str; 5] = ["all", "active", "disabled", "updates", "problems"];

impl Model {
    /// category_label_of returns the label of the plugin category that the meta line of the plugin row of row starts with, None for a
    /// plugin without one ([installed](../../../docs/spec/settings.md#installed)).
    pub fn category_label_of(&self, row: &Value) -> Option<String> {
        let loaded = self
            .plugins
            .iter()
            .find(|plugin| row["id"] == plugin.id.as_str());
        let category = match loaded {
            Some(plugin) => plugin.categories.first().map(String::as_str),
            None => None,
        };
        category
            .or_else(|| row["categories"][0].as_str())
            .map(|category| declarations().category_label(category).to_string())
    }

    /// installed_rows returns the rows of Installed for the filter and the search that the tab keeps: a row has a problem when it
    /// misses a required plugin or its state is requires or refused, and the search matches without case the name, the id, the
    /// description and the label of each category of the row.
    pub fn installed_rows(&self) -> InstalledRows {
        let updates = match self.plugins_status() {
            // default: a status without the list holds no update.
            Ok(status) => status["updates"].as_array().cloned().unwrap_or_default(),
            // silent: the status core.plugins carries the failed read of the plugin state, which the page head shows.
            Err(_) => Vec::new(),
        };
        let update = |row: &Value| updates.iter().any(|update| update["id"] == row["id"]);
        let problem = |row: &Value| {
            row["state"] == "requires"
                || row["state"] == "refused"
                || row["needs"]
                    .as_array()
                    .is_some_and(|needs| !needs.is_empty())
        };
        let passes = |filter: &str, row: &Value| match filter {
            "active" => row["state"] == "loaded",
            "disabled" => !row["installed"].is_null() && row["installed"]["enabled"] == false,
            "updates" => update(row),
            "problems" => problem(row),
            _ => true,
        };
        let rank = |row: &Value| match (problem(row), update(row)) {
            (true, _) => 0,
            (false, true) => 1,
            (false, false) => 2,
        };
        let mut rows: Vec<Value> = self
            .plugin_rows()
            .into_iter()
            .filter(|row| row["state"] != "available")
            .collect();
        rows.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| by_name(a, b)));
        let counts =
            INSTALLED_FILTERS.map(|filter| rows.iter().filter(|row| passes(filter, *row)).count());
        let query = self.settings.query.trim().to_lowercase();
        let categories = |row: &Value| -> Vec<String> {
            let id = text(&row["id"]);
            match &row["categories"] {
                Value::Array(categories) => categories
                    .iter()
                    .map(|name| text(name).to_string())
                    .collect(),
                _ => self
                    .plugins
                    .iter()
                    .find(|plugin| plugin.id == id)
                    .map(|plugin| plugin.categories.clone())
                    // default: a plugin that is not loaded and not registered has no categories.
                    .unwrap_or_default(),
            }
        };
        let shown = rows
            .iter()
            .filter(|row| passes(&self.settings.filter, *row))
            .filter(|row| {
                query.is_empty()
                    || [
                        text(&row["name"]),
                        text(&row["id"]),
                        text(&row["description"]),
                    ]
                    .into_iter()
                    .map(str::to_string)
                    .chain(
                        categories(*row)
                            .iter()
                            .map(|name| declarations().category_label(name).to_string()),
                    )
                    .any(|part| part.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        InstalledRows {
            updates,
            counts,
            shown,
        }
    }
}
