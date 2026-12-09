//! The data components of a plugin page ([declarations](../../../docs/spec/settings.md#declarations)): a Badge, a Chip with `source`
//! and a Status read a status that their plugin declares, as its surfaces send it, while the plugin page is shown. A value outside the
//! form of the component shows the error `plugin <id> status <name>: the <component> reads <form>, it has <value>` through the error
//! display path and draws as no value, until a value of the form or no value withdraws the error. `<value>` is the text that
//! JSON.stringify gives the sent value, and the key of a chip of a number is the text that String gives the number in JavaScript; both
//! hosts run the cases of `docs/spec/cases/source-refusals.json` and `docs/spec/cases/number-texts.json`. No code of this module draws.
//! It holds the same rules as settings_sources.go of the mygo workbench.

use serde_json::{Map, Value};

use crate::{program_state::page_text, shell::Model};

/// BADGE_FORM, CHIP_FORM and STATUS_FORM are the forms of the value of the source of a Badge, a Chip and a Status as the refusal of a
/// value outside the form writes them, one text in both hosts.
pub const BADGE_FORM: &str = "[{label, tone}] with a tone of ok, warn, err, acc or neutral";
pub const CHIP_FORM: &str = "[{value, label}] with a text or number value and a text label";
pub const STATUS_FORM: &str =
    "[{id, label, path, state}] of texts with a state of ok, diff, missing or error";

/// BADGE_TONES are the tones of an entry of the source of a Badge, the tones of every Badge
/// ([special components](../../../docs/spec/settings.md#special-components)).
const BADGE_TONES: [&str; 5] = ["ok", "warn", "err", "acc", "neutral"];

/// STATUS_BADGES are the badges of the states of a Status row: the state, the label and the tone of its badge.
pub const STATUS_BADGES: [(&str, &str, &str); 4] = [
    ("ok", "설치됨", "ok"),
    ("diff", "다름", "warn"),
    ("missing", "없음", "warn"),
    ("error", "오류", "warn"),
];

/// DATA_COMPONENTS are the components of a plugin item that read a source.
pub const DATA_COMPONENTS: [&str; 3] = ["Badge", "Chip", "Status"];

/// SourceChip is a chip of a Chip with source: its key, the text of its value, its label, and its value as the source sent it, which
/// the × of a removable chip sends.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceChip {
    pub key: String,
    pub label: String,
    pub value: Value,
}

/// SourceStatus is a row of a Status: its id, its label, its path and its state, one of the states of STATUS_BADGES.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceStatus {
    pub id: String,
    pub label: String,
    pub path: String,
    pub state: String,
}

/// Entries are what a data component draws of the value of its source.
#[derive(Clone, Debug, PartialEq)]
pub enum Entries {
    /// Badges are the badges of a Badge, each its label and its tone.
    Badges(Vec<(String, String)>),
    /// Chips are the chips of a Chip with source.
    Chips(Vec<SourceChip>),
    /// Statuses are the rows of a Status.
    Statuses(Vec<SourceStatus>),
}

/// ShownSource is a source that a data item of the shown plugin page reads: the plugin, the status and the component.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShownSource {
    pub plugin: String,
    pub name: String,
    pub component: String,
}

/// form returns the form of the source of component, or None for a component that reads no source.
pub fn form(component: &str) -> Option<&'static str> {
    match component {
        "Badge" => Some(BADGE_FORM),
        "Chip" => Some(CHIP_FORM),
        "Status" => Some(STATUS_FORM),
        _ => None,
    }
}

/// place returns the place of the error of a value of the status name outside the form of its component, which a value of the form
/// withdraws.
pub fn place(name: &str) -> String {
    format!("settings source {name}")
}

/// refusal returns the error of value, the value of the status name of plugin outside the form of component: the value is written as
/// JSON.stringify writes it, with the members in the order in which the surface sent them.
pub fn refusal(plugin: &str, name: &str, component: &str, value: &Value) -> String {
    // default: a component that reads no source has no form, and the caller names only data components.
    let form = form(component).unwrap_or_default();
    format!(
        "plugin {plugin} status {name}: the {component} reads {form}, it has {}",
        page_text(value)
    )
}

/// chip_key returns the key of a chip whose value is value: a text is its own key, and a number is keyed by the text that String gives
/// it in JavaScript, as the web host names it; another value has no key.
pub fn chip_key(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) => Some(page_text(value)),
        _ => None,
    }
}

/// shown_sources returns the source of each data item of sections, the sections of the plugin page of plugin, in the order of the
/// items; a name that two items read is listed once.
pub fn shown_sources(plugin: &str, sections: &[Value]) -> Vec<ShownSource> {
    let mut shown: Vec<ShownSource> = Vec::new();
    for item in sections
        .iter()
        .filter_map(|section| section["items"].as_array())
        .flatten()
    {
        let (Some(component), Some(name)) = (item["component"].as_str(), item["source"].as_str())
        else {
            continue;
        };
        if DATA_COMPONENTS.contains(&component) && !shown.iter().any(|held| held.name == name) {
            shown.push(ShownSource {
                plugin: plugin.to_string(),
                name: name.to_string(),
                component: component.to_string(),
            });
        }
    }
    shown
}

/// entries reads value, the value of the source of component, in the form of the component: null is no value and draws nothing, and
/// a value outside the form, an entry with a member that the form does not name included, fails.
pub fn entries(component: &str, value: &Value) -> Result<Option<Entries>, ()> {
    if value.is_null() {
        return Ok(None);
    }
    let list = value.as_array().ok_or(())?;
    let objects = list
        .iter()
        .map(Value::as_object)
        .collect::<Option<Vec<&Map<String, Value>>>>()
        .ok_or(())?;
    let only = |entry: &Map<String, Value>, names: &[&str]| {
        entry.keys().all(|name| names.contains(&name.as_str()))
    };
    let texts = |entry: &Map<String, Value>, name: &str| {
        entry.get(name).and_then(Value::as_str).map(str::to_string)
    };
    match component {
        "Badge" => objects
            .into_iter()
            .map(|entry| {
                let label = texts(entry, "label").filter(|label| !label.is_empty());
                let tone = texts(entry, "tone").filter(|tone| BADGE_TONES.contains(&tone.as_str()));
                match (only(entry, &["label", "tone"]), label, tone) {
                    (true, Some(label), Some(tone)) => Ok((label, tone)),
                    _ => Err(()),
                }
            })
            .collect::<Result<_, _>>()
            .map(|badges| Some(Entries::Badges(badges))),
        "Chip" => objects
            .into_iter()
            .map(|entry| {
                let value = entry.get("value").cloned().unwrap_or(Value::Null);
                match (
                    only(entry, &["value", "label"]),
                    chip_key(&value),
                    texts(entry, "label"),
                ) {
                    (true, Some(key), Some(label)) => Ok(SourceChip { key, label, value }),
                    _ => Err(()),
                }
            })
            .collect::<Result<_, _>>()
            .map(|chips| Some(Entries::Chips(chips))),
        "Status" => objects
            .into_iter()
            .map(|entry| {
                let known = |state: &String| STATUS_BADGES.iter().any(|(named, ..)| named == state);
                match (
                    only(entry, &["id", "label", "path", "state"]),
                    texts(entry, "id"),
                    texts(entry, "label"),
                    texts(entry, "path"),
                    texts(entry, "state").filter(known),
                ) {
                    (true, Some(id), Some(label), Some(path), Some(state)) => Ok(SourceStatus {
                        id,
                        label,
                        path,
                        state,
                    }),
                    _ => Err(()),
                }
            })
            .collect::<Result<_, _>>()
            .map(|statuses| Some(Entries::Statuses(statuses))),
        _ => Err(()),
    }
}

/// status_badge returns the label and the tone of the badge of state, a state of STATUS_BADGES.
pub fn status_badge(state: &str) -> (&'static str, &'static str) {
    match STATUS_BADGES.iter().find(|(named, ..)| *named == state) {
        Some((_, label, tone)) => (label, tone),
        None => panic!("a Status row has no state {state:?}"),
    }
}

impl Model {
    /// shown_sources returns the sources of the data items of the plugin page that the open settings tab shows, None of another page.
    pub fn shown_sources(&self) -> Vec<ShownSource> {
        let Some(plugin) = self
            .settings
            .plugin
            .as_deref()
            .filter(|_| self.settings.open)
        else {
            return Vec::new();
        };
        let sections: Vec<Value> = self
            .plugin_pages
            .iter()
            .filter(|page| page.id == plugin)
            .flat_map(|page| &page.pages)
            // default: a page without sections reads no source.
            .flat_map(|page| page["sections"].as_array().cloned().unwrap_or_default())
            .collect();
        shown_sources(plugin, &sections)
    }

    /// take_source takes value, the value of the status of source that the surface chosen for it sent last, None while no surface
    /// sent one, and returns whether it changed the value that the plugin page draws. A value outside the form of the component shows
    /// its error at the place of the status, and the next value of the form or no value withdraws that error.
    pub fn take_source(&mut self, source: &ShownSource, value: Option<Value>) -> bool {
        // default: a status that no surface sent has no value, as null.
        let value = value.unwrap_or(Value::Null);
        if self.settings_sources.get(&source.name) == Some(&value) {
            return false;
        }
        let place = place(&source.name);
        self.withdraw(|failure| failure.place == place);
        if entries(&source.component, &value).is_err() {
            let text = refusal(&source.plugin, &source.name, &source.component, &value);
            self.fail(&place, text);
        }
        self.settings_sources.insert(source.name.clone(), value);
        true
    }

    /// source_entries returns what the data item of component draws of the value of its source name: nothing while the source has
    /// no value or a value outside the form, whose error the window shows.
    pub fn source_entries(&self, component: &str, name: &str) -> Option<Entries> {
        let value = self.settings_sources.get(name)?;
        entries(component, value).ok().flatten()
    }
}
