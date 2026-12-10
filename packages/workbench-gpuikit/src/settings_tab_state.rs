//! The state of the settings tab that `core.settings-tab.search`, `core.settings-tab.browse` and `core.settings-tab.undo` keep, the
//! undo toast of a change ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)), and the status `core.settings-tab`
//! ([status](../../../docs/spec/settings.md#status)).

use serde_json::{Map, Value, json};

use crate::{
    binder::{Binder, Element},
    declarations::declarations,
    settings_sets::side_name,
    shell::{Confirm, Model, Screen, SettingChange},
};

/// BROWSE_PAGE is the number of catalog rows that Browse shows at once and that each press of More adds
/// ([browse](../../../docs/spec/settings.md#browse)).
pub const BROWSE_PAGE: usize = 30;

/// UNDO_SPAN is the time in milliseconds that the undo toast of a change stays ([saving and
/// undo](../../../docs/spec/settings.md#saving-and-undo)).
pub const UNDO_SPAN: i64 = 5000;

/// MAKERS are the choices of the segment of the makers of Browse.
const MAKERS: [&str; 3] = ["all", "official", "community"];

/// SORTS are the choices of the select Sort of Browse.
const SORTS: [&str; 3] = ["installs", "updated", "name"];

/// SIDES are the keys of the window sides, whose switches show a toast that names the side.
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// Browse is the state of the page Browse: the search text, the switch Hide installed, the maker, the category and the sort that its
/// controls chose, and the number of rows that it shows at most ([browse](../../../docs/spec/settings.md#browse)).
#[derive(Clone, Debug, PartialEq)]
pub struct Browse {
    pub query: String,
    pub hide_installed: bool,
    pub maker: String,
    pub category: String,
    pub sort: String,
    pub limit: usize,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            query: String::new(),
            hide_installed: false,
            maker: "all".to_string(),
            category: "all".to_string(),
            sort: "installs".to_string(),
            limit: BROWSE_PAGE,
        }
    }
}

/// Undo is the undo toast of a change that the settings tab made: the key of the changed setting, `theme` for a theme, its label,
/// its old and new value as the tab showed them, the text of the toast, the command and the params that restore the old value, and
/// the time of the window in milliseconds at which the toast was shown ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub key: String,
    pub label: String,
    pub old: Value,
    pub new: Value,
    pub text: String,
    pub command: String,
    pub params: Value,
    pub shown: i64,
}

/// Shown is the value of a setting that the settings tab showed before a change, and whether the project of the tab overrode it.
pub(crate) struct Shown {
    key: String,
    value: Value,
    overridden: bool,
}

/// one_of returns value when it is one of choices, and else the refusal of the parameter name with the text of the page.
fn one_of(name: &str, value: &Value, choices: &[&str]) -> Result<String, String> {
    value
        .as_str()
        .filter(|value| choices.contains(value))
        .map(str::to_string)
        .ok_or_else(|| format!("{name} must be one of {}", choices.join(", ")))
}

/// categories returns the categories that the chips of Browse choose: `all` and the categories of `categoryLabels`.
fn categories() -> Vec<String> {
    std::iter::once("all".to_string())
        .chain(declarations().category_names())
        .collect()
}

/// search_query returns the query of `core.settings-tab.search {query}`, and refuses a query that is no text with the text of the
/// page, which the request answers as invalid params.
pub fn search_query(params: &Value) -> Result<String, String> {
    params["query"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "query must be a string".to_string())
}

/// browse_change returns the state of Browse after `core.settings-tab.browse` with params changed state: a query, the switch, the
/// maker, the category or the sort sets its member and shows the first rows again, and `more: true` shows the next rows. Each member
/// of another form is refused with the text of the page, which the request answers as invalid params.
pub fn browse_change(state: &Browse, params: &Value) -> Result<Browse, String> {
    let mut browse = state.clone();
    if let Some(query) = params.get("query") {
        browse.query = query.as_str().ok_or("query must be a string")?.to_string();
        browse.limit = BROWSE_PAGE;
    }
    if let Some(hide) = params.get("hideInstalled") {
        browse.hide_installed = hide.as_bool().ok_or("hideInstalled must be a boolean")?;
        browse.limit = BROWSE_PAGE;
    }
    if let Some(maker) = params.get("maker") {
        browse.maker = one_of("maker", maker, &MAKERS)?;
        browse.limit = BROWSE_PAGE;
    }
    if let Some(category) = params.get("category") {
        let known = categories();
        let known: Vec<&str> = known.iter().map(String::as_str).collect();
        browse.category = one_of("category", category, &known)?;
        browse.limit = BROWSE_PAGE;
    }
    if let Some(sort) = params.get("sort") {
        browse.sort = one_of("sort", sort, &SORTS)?;
        browse.limit = BROWSE_PAGE;
    }
    if let Some(more) = params.get("more") {
        if more != &Value::Bool(true) {
            return Err("more must be true".to_string());
        }
        browse.limit += BROWSE_PAGE;
    }
    Ok(browse)
}

/// NEEDS_THE_TAB are the commands of the content of the settings tab, which a window without a settings tab refuses with [NOT_OPEN],
/// so a closed tab keeps no state that nobody sees ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)).
pub const NEEDS_THE_TAB: [&str; 12] = [
    "core.settings-tab.scope",
    "core.settings-tab.plugin",
    "core.settings-tab.back",
    "core.settings-tab.browse",
    "core.settings-tab.search",
    "core.settings-tab.filter",
    "core.settings-tab.find",
    "core.settings-tab.edit",
    "core.settings-tab.confirm",
    "core.settings-tab.undo",
    "core.settings-tab.account-id",
    "core.settings-tab.account-kind",
];

/// NOT_OPEN is the refusal of a command of [NEEDS_THE_TAB] while the window has no settings tab.
pub const NOT_OPEN: &str = "the settings tab is not open";

/// check_params returns the refusal of the params of a command of the settings tab that the request answers as invalid params, as the
/// page refuses them: a query of `core.settings-tab.search` and a member of `core.settings-tab.browse` of another form.
pub fn check_params(command: &str, params: &Value) -> Result<(), String> {
    match command {
        "core.settings-tab.search" => search_query(params).map(drop),
        "core.settings-tab.browse" => browse_change(&Browse::default(), params).map(drop),
        _ => Ok(()),
    }
}

/// quiet returns whether a change of the setting key shows no toast: the sets, the links and the diagnostic settings. A plugin order is
/// a visible change that the person can undo, so it shows its toast ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
fn quiet(key: &str) -> bool {
    matches!(
        key,
        "sets" | "links" | "diagnostics.log" | "diagnostics.performance"
    )
}

/// plugin_order_label returns the label of the toast of a plugin order, the window-sidebar placement order or the card-sidebar placement order, or None for
/// another key ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
fn plugin_order_label(key: &str) -> Option<&'static str> {
    match key {
        key if key.ends_with(".win.order") => Some("창 사이드바 배치 순서"),
        key if key.ends_with(".card.order") => Some("카드 사이드바 배치 순서"),
        _ => None,
    }
}

/// value_text returns the text of value in a toast: a switch shows On or Off, a declared choice of item its label, and any other
/// value its text.
fn value_text(item: Option<&Value>, value: &Value) -> String {
    if let Some(on) = value.as_bool() {
        return if on { "켬" } else { "끔" }.to_string();
    }
    let label = item
        .and_then(|item| item["values"].as_array())
        .into_iter()
        .flatten()
        .find(|choice| &choice["value"] == value)
        .and_then(|choice| choice["label"].as_str());
    match (label, value) {
        (Some(label), _) => label.to_string(),
        (None, Value::String(text)) => text.clone(),
        (None, other) => other.to_string(),
    }
}

impl Model {
    /// setup_shown returns whether the settings tab shows the SetupStatus group: the agents page in front without a search, in any
    /// scope, since the page is global ([agents](../../../docs/spec/settings.md#agents)).
    pub fn setup_shown(&self) -> bool {
        self.screen() == Screen::Settings
            && self.settings.plugin.is_none()
            && self.settings.page == "agents"
            && self.search_results().is_none()
    }

    /// settings_search runs `core.settings-tab.search {query}`: it keeps the text of the installed-plugin search.
    pub(crate) fn settings_search(&mut self, params: &Value) -> Result<(), String> {
        self.settings.query = search_query(params)?;
        Ok(())
    }

    /// settings_browse runs `core.settings-tab.browse`: it changes the state of Browse as browse_change does and opens the page Browse
    /// from any page, with no plugin page and no menu search ([browse](../../../docs/spec/settings.md#browse)).
    pub(crate) fn settings_browse(&mut self, params: &Value) -> Result<(), String> {
        self.settings.browse = browse_change(&self.settings.browse, params)?;
        self.settings.page = "browse".to_string();
        self.settings.plugin = None;
        self.settings.find = String::new();
        Ok(())
    }

    /// declared_item returns the declared item of the setting key: the item of a core page with that key, or the item of a plugin
    /// page whose plugin id and key make it.
    fn declared_item(&self, key: &str) -> Option<Value> {
        let items = |page: &Value| -> Vec<Value> {
            page["sections"]
                .as_array()
                .into_iter()
                .flatten()
                // default: a declaration without the list holds no entry.
                .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
                .collect()
        };
        let core = declarations()
            .settings_pages()
            .iter()
            .flat_map(items)
            .find(|item| item["key"] == key);
        core.or_else(|| {
            self.plugin_pages.iter().find_map(|loaded| {
                let own = key.strip_prefix(&format!("{}.", loaded.id))?;
                loaded
                    .pages
                    .iter()
                    .flat_map(items)
                    .find(|item| item["key"] == own)
            })
        })
    }

    /// shown_before returns the values of the keys of change as the settings tab shows them in its scope, before the window applies
    /// the change, or None when the change shows no toast: a change that no command of the tab asked for while the tab was in front,
    /// and an undo.
    pub(crate) fn shown_before(&self, change: &SettingChange) -> Option<Vec<Shown>> {
        if change.quiet || self.screen() != Screen::Settings {
            return None;
        }
        let project = self
            .settings_project()
            .filter(|_| self.settings_scope() == "project");
        Some(
            change
                .patch
                .keys()
                .chain(change.remove.iter())
                .map(|key| Shown {
                    key: key.clone(),
                    value: self.shown_setting(key),
                    overridden: project.is_some_and(|project| project.settings.contains_key(key)),
                })
                .collect(),
        )
    }

    /// show_undo shows the undo toast of the change whose values before were before, after the window applied it: the keys whose shown
    /// value changed, without the keys that show no toast, make a toast when they are one key or hold the theme, and the toast
    /// replaces the one shown ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
    pub(crate) fn show_undo(&mut self, before: Vec<Shown>) {
        let changed: Vec<(Shown, Value)> = before
            .into_iter()
            .filter(|shown| !quiet(&shown.key))
            .filter_map(|shown| {
                let after = self.shown_setting(&shown.key);
                (after != shown.value).then_some((shown, after))
            })
            .collect();
        let scope = self.settings_scope();
        let at = self.now().timestamp().as_millisecond();
        if let Some((theme, after)) = changed.iter().find(|(shown, _)| shown.key == "theme") {
            let old_mode = changed
                .iter()
                .find(|(shown, _)| shown.key == "mode")
                .map_or_else(
                    || self.shown_setting("mode"),
                    |(shown, _)| shown.value.clone(),
                );
            let text = format!(
                "테마: {} → {}",
                value_text(None, &theme.value),
                value_text(None, after)
            );
            self.settings.undo = Some(Undo {
                key: "theme".to_string(),
                label: "테마".to_string(),
                old: theme.value.clone(),
                new: after.clone(),
                text,
                command: "core.settings.theme".to_string(),
                params: json!({"name": theme.value, "mode": old_mode, "scope": scope}),
                shown: at,
            });
            return;
        }
        let [(shown, after)] = changed.as_slice() else {
            return;
        };
        let key = shown.key.as_str();
        let item = self.declared_item(key);
        let label = item
            .as_ref()
            .and_then(|item| item["label"].as_str())
            // default: a setting that no page declares is labelled by its key.
            .unwrap_or(key)
            .to_string();
        let old = value_text(item.as_ref(), &shown.value);
        let new = value_text(item.as_ref(), after);
        let sides = |order: &Value| -> String {
            order
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                // default: an order names only the window sides that side_name names.
                .map(|side| side_name(side).unwrap_or(side))
                .collect::<Vec<&str>>()
                .join(" → ")
        };
        let (label, text) = match (SIDES.contains(&key), key) {
            (true, _) => {
                // default: the four keys of SIDES are the window sides that side_name names.
                let side = side_name(key).unwrap_or(key);
                let label = format!("{side} 사이드바 보이기");
                let text = format!("{label}: {old} → {new}");
                (label, text)
            }
            (false, "sidebarOrder") => (label, format!("배치 순서: {}", sides(after))),
            (false, key) if plugin_order_label(key).is_some() => {
                // default: the guard holds the label of the plugin order.
                let label = plugin_order_label(key).unwrap_or_default().to_string();
                let text = format!("{label}: {}", sides(after));
                (label, text)
            }
            _ => {
                let text = format!("{label}: {old} → {new}");
                (label, text)
            }
        };
        // The undo of a project value that did not exist before removes it; every other undo writes the old value to the scope of the
        // tab.
        let (command, params) = match (scope, shown.overridden) {
            ("project", false) => (
                "core.settings.reset",
                json!({"keys": [key], "scope": "project"}),
            ),
            _ => (
                "core.settings.change",
                json!({"key": key, "value": shown.value, "scope": scope}),
            ),
        };
        self.settings.undo = Some(Undo {
            key: key.to_string(),
            label,
            old: shown.value.clone(),
            new: after.clone(),
            text,
            command: command.to_string(),
            params,
            shown: at,
        });
    }

    /// undo_remaining returns the milliseconds left before the undo toast leaves the tab, or None while the tab shows none.
    pub fn undo_remaining(&self) -> Option<i64> {
        let undo = self.settings.undo.as_ref()?;
        let now = self.now().timestamp().as_millisecond();
        Some((UNDO_SPAN - (now - undo.shown)).max(0))
    }

    /// end_undo removes the undo toast whose time passed and answers whether it removed one.
    pub fn end_undo(&mut self) -> bool {
        if self.undo_remaining() == Some(0) {
            self.settings.undo = None;
            return true;
        }
        false
    }

    /// take_undo runs `core.settings-tab.undo`: it removes the undo toast and returns the change that restores the old value through
    /// the command of the change, which shows no toast of its own; without a toast it returns None and changes nothing.
    pub(crate) fn take_undo(&mut self) -> Result<Option<SettingChange>, String> {
        let Some(undo) = self.settings.undo.take() else {
            return Ok(None);
        };
        let mut change = match undo.command.as_str() {
            "core.settings.theme" => self.theme_change(&undo.params)?,
            "core.settings.reset" => self.reset_change(&undo.params)?,
            _ => self.setting_change(&undo.params)?,
        };
        change.quiet = true;
        Ok(Some(change))
    }

    /// settings_tab_status returns the status `core.settings-tab` of the window whose last frame binder holds, or null while the window
    /// has no settings tab ([status](../../../docs/spec/settings.md#status)).
    pub fn settings_tab_status(&self, binder: &Binder) -> Value {
        self.settings_tab_status_of(binder, &binder.tree())
    }

    /// settings_tab_status_behind returns the status of settings_tab_status for a tab behind the shown screen: its members that list
    /// the elements of the page list those of the page that the last frame laid out behind, as the page shows them when the tab comes
    /// to the front ([status](../../../docs/spec/settings.md#status)).
    pub fn settings_tab_status_behind(&self, binder: &Binder) -> Value {
        let mut tree = binder.tree();
        // The title bar holds the chip of the tab in front and behind, so it stays; the page behind takes the place of the screen.
        tree.retain(|element| {
            matches!(&*element.name, "core.settings-tab.chip" | "core.settings-tab.close")
        });
        tree.extend(binder.behind_tree());
        self.settings_tab_status_of(binder, &tree)
    }

    /// settings_tab_status_of returns the status `core.settings-tab` whose controls are the elements of the tab among tree.
    fn settings_tab_status_of(&self, binder: &Binder, tree: &[Element]) -> Value {
        if !self.settings.open {
            return Value::Null;
        }
        let results = self.search_results();
        let controls: Vec<Value> = tree
            .iter()
            .filter(|element| element.name.starts_with("core.settings-tab."))
            .map(|element| {
                let params = element.facts.params.clone();
                let key = params
                    .as_ref()
                    .and_then(|params| params.get("key").or_else(|| params.get("set")))
                    .filter(|key| key.is_string())
                    .cloned()
                    // default: a command without a key or a set names no setting.
                    .unwrap_or(Value::Null);
                let command = element.command.as_ref().map_or(Value::Null, |command| {
                    // default: a command that states no params runs with none.
                    json!({"name": command.to_string(), "params": params.unwrap_or_else(|| json!({}))})
                });
                json!({
                    "name": element.name.to_string(),
                    "index": element.index,
                    "key": key,
                    // default: an element that states no text shows none.
                    "label": element.facts.text.clone().unwrap_or_default(),
                    "command": command,
                    "value": null,
                    // default: an element that states no disabled state is enabled.
                    "disabled": element.facts.disabled.unwrap_or(false),
                    "primary": false,
                    "options": null,
                })
            })
            .collect();
        // The rows of the installed plugins that a search shows hold their actions in document order: an install of each missing
        // required plugin, then the update.
        let busy = crate::plugin_state::running(self.plugin_operation.as_ref());
        let mut actions: Vec<Value> = results
            .iter()
            .flat_map(|results| {
                results.plugins.iter().flat_map(|row| {
                    let id = row["id"].clone();
                    let needs = row["needs"].as_array().map_or(0, Vec::len);
                    let update = results.updates.iter().any(|update| update["id"] == id);
                    std::iter::repeat_n("install-dependency", needs)
                        .chain(update.then_some("update"))
                        .map(
                            move |action| json!({"plugin": id, "action": action, "disabled": busy}),
                        )
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        // Browse lists the rows that show, each with the install of a plugin that is not installed, and Installed the rows that its
        // filter and search keep ([status](../../../docs/spec/settings.md#status)).
        let listed: Vec<Value> = match (results.is_some(), self.settings.page.as_str()) {
            (false, "browse") => {
                let shown = self.browse_shown();
                actions.extend(shown.iter().filter(|row| row["installed"].is_null()).map(
                    |row| json!({"plugin": row["id"], "action": "install", "disabled": busy}),
                ));
                shown.iter().map(|row| row["id"].clone()).collect()
            }
            (false, "installed") => {
                let installed = self.installed_rows();
                for row in &installed.shown {
                    let needs = row["needs"].as_array().map_or(0, Vec::len);
                    let update = installed
                        .updates
                        .iter()
                        .any(|update| update["id"] == row["id"]);
                    actions.extend(
                        std::iter::repeat_n("install-dependency", needs)
                            .chain(update.then_some("update"))
                            .map(|action| json!({"plugin": row["id"], "action": action, "disabled": busy})),
                    );
                }
                installed
                    .shown
                    .iter()
                    .map(|row| row["id"].clone())
                    .collect()
            }
            _ => Vec::new(),
        };
        let rows: Vec<Value> = match (&self.settings.plugin, self.settings.page.as_str()) {
            (Some(plugin), "plugin") => self
                .plugin_pages
                .iter()
                .filter(|loaded| loaded.id == *plugin)
                .flat_map(|loaded| &loaded.pages)
                // default: a declaration without the list holds no entry.
                .flat_map(|page| page["sections"].as_array().cloned().unwrap_or_default())
                // default: a declaration without the list holds no entry.
                .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
                .filter_map(|item| {
                    let key = item["key"].as_str()?;
                    Some(json!({
                        "key": format!("{plugin}.{key}"),
                        "name": item["label"],
                        // default: an item without a description has none.
                        "description": item.get("description").cloned().unwrap_or(Value::Null),
                    }))
                })
                .collect(),
            _ => Vec::new(),
        };
        // The error lines of the tab are its own failures, those of the setup parts among them, and the inline lines of the absent
        // setup parts ([agents](../../../docs/spec/settings.md#agents)).
        let errors: Vec<Value> = self
            .failures
            .iter()
            .filter(|failure| {
                failure.place.starts_with("plugin ")
                    || failure.place.starts_with("settings ")
                    || failure.place.starts_with("setup:")
            })
            .map(|failure| json!({"key": failure.place, "text": failure.text}))
            .chain(
                self.setup
                    .inline
                    .iter()
                    .map(|(key, text)| json!({"key": key, "text": text})),
            )
            .collect();
        let missing: Vec<&str> = self.missing().map(|(key, _)| key).collect();
        let browse = &self.settings.browse;
        let mut status = Map::new();
        status.insert("page".into(), json!(self.settings.page));
        status.insert("scope".into(), json!(self.settings_scope()));
        status.insert("find".into(), json!(self.settings.find));
        status.insert("query".into(), json!(self.settings.query));
        status.insert("filter".into(), json!(self.settings.filter));
        status.insert(
            "browse".into(),
            json!({
                "query": browse.query,
                "hideInstalled": browse.hide_installed,
                "maker": browse.maker,
                "category": browse.category,
                "sort": browse.sort,
                // Browse shows its rows while no search replaces the page; the count comes from the state of the tab, so the tab
                // behind reports the rows that it shows in front ([status](../../../docs/spec/settings.md#status)).
                "shown": match (results.is_some(), self.settings.page.as_str()) {
                    (false, "browse") => self.browse_shown().len(),
                    _ => 0,
                },
            }),
        );
        status.insert("listed".into(), json!(listed));
        status.insert("actions".into(), json!(actions));
        status.insert(
            "plugin".into(),
            match self.settings.page.as_str() {
                "plugin" => json!(self.settings.plugin),
                _ => Value::Null,
            },
        );
        status.insert("back".into(), json!(self.settings.back));
        status.insert("editing".into(), json!(self.settings.editing));
        status.insert("rows".into(), json!(rows));
        status.insert("controls".into(), json!(controls));
        status.insert(
            "scroll".into(),
            binder
                .reported("core.settings-tab.pane", "scroll")
                // default: a frame that drew no pane is at the top.
                .unwrap_or_else(|| json!(0)),
        );
        status.insert(
            "undo".into(),
            self.settings.undo.as_ref().map_or(Value::Null, |undo| {
                json!({"key": undo.key, "label": undo.label, "old": undo.old, "new": undo.new})
            }),
        );
        status.insert(
            "confirm".into(),
            match &self.settings.confirm {
                Some(Confirm::Set(id)) => json!({"kind": "set", "id": id}),
                Some(Confirm::Plugin(id)) => json!({"kind": "plugin", "id": id}),
                None => Value::Null,
            },
        );
        status.insert("errors".into(), json!(errors));
        status.insert(
            "results".into(),
            results.map_or(Value::Null, |results| {
                let settings: Vec<&String> = results
                    .groups
                    .iter()
                    .flat_map(|group| &group.rows)
                    .map(|row| &row.key)
                    .collect();
                let plugins: Vec<&Value> = results.plugins.iter().map(|row| &row["id"]).collect();
                json!({"settings": settings, "plugins": plugins, "catalog": results.catalog.len()})
            }),
        );
        status.insert("missing".into(), json!(missing));
        Value::Object(status)
    }
}

/// RuleFailure is the first violated rule of a declared section over the values that the tab shows: the place `settings <section id>`
/// of its error, the line of the rule, and the key and the value of the fix button of an `inRange` rule with `fix`
/// ([dependency and validation rules](../../../docs/spec/settings.md#dependency-and-validation-rules)).
#[derive(Clone, Debug, PartialEq)]
pub struct RuleFailure {
    pub place: String,
    pub message: String,
    pub fix: Option<(String, Value)>,
}

/// rule_place returns the place of the error of the rules of the declared section section.
pub fn rule_place(section: &Value) -> String {
    // default: none is substituted; a declared section has a text id, which the manifest check requires.
    format!("settings {}", section["id"].as_str().expect("settings section id is not text"))
}

/// number_value returns a number as a setting stores it: an integer for a whole number, so the fix writes what a Slider writes.
fn number_value(number: f64) -> Value {
    match number.fract() == 0.0 && number.abs() < i64::MAX as f64 {
        true => json!(number as i64),
        false => json!(number),
    }
}

impl Model {
    /// rule_failure returns the first violated rule of the declared section section whose keys take prefix, over the values that
    /// the tab shows in its scope: `minBelowMax` for a minimum that is not below its maximum (the message names both labels and bounds
    /// and says the minimum must be below the maximum), and `inRange` for a value outside a non-empty range (the message names the label, the value and the range
    /// and says the value is outside it), whose fix is the value cut to the range; None while every rule holds
    /// ([dependency and validation rules](../../../docs/spec/settings.md#dependency-and-validation-rules)).
    pub fn rule_failure(&self, section: &Value, prefix: &str) -> Option<RuleFailure> {
        let slider = |key: &str| {
            section["items"].as_array().and_then(|items| {
                items
                    .iter()
                    .find(|item| item["key"] == key && item["component"] == "Slider")
            })
        };
        let value = |key: &str| self.shown_setting(&format!("{prefix}{key}")).as_f64();
        let words = |item: &Value| {
            (
                // default: none is substituted; a settings item has a text label, which the manifest check requires.
                item["label"].as_str().expect("settings item label is not text").to_string(),
                // default: a setting without a unit shows no unit.
                item["unit"].as_str().unwrap_or_default().to_string(),
            )
        };
        let rules = section["rules"].as_array()?;
        rules.iter().find_map(|rule| {
            let (min, max) = (rule["min"].as_str()?, rule["max"].as_str()?);
            let (lo, hi) = (value(min)?, value(max)?);
            match rule["rule"].as_str()? {
                "minBelowMax" => {
                    if lo < hi {
                        return None;
                    }
                    let ((min_label, min_unit), (max_label, max_unit)) =
                        (words(slider(min)?), words(slider(max)?));
                    Some(RuleFailure {
                        place: rule_place(section),
                        message: format!(
                            "{min_label}({lo}{min_unit})이 {max_label}({hi}{max_unit})보다 작아야 한다."
                        ),
                        fix: None,
                    })
                }
                "inRange" => {
                    let key = rule["key"].as_str()?;
                    let now = value(key)?;
                    if lo >= hi || (lo..=hi).contains(&now) {
                        return None;
                    }
                    let (label, unit) = words(slider(key)?);
                    let fix = (rule["fix"] == true)
                        .then(|| (format!("{prefix}{key}"), number_value(now.clamp(lo, hi))));
                    Some(RuleFailure {
                        place: rule_place(section),
                        message: format!("{label} {now}{unit}가 범위 {lo}–{hi}{unit} 밖이다."),
                        fix,
                    })
                }
                _ => None,
            }
        })
    }

    /// ruled_sections returns each declared section with rules and the prefix of its keys: the sections of the core pages, and the
    /// sections of the settings pages of the loaded plugins, whose keys take `<plugin>.`.
    fn ruled_sections(&self) -> Vec<(Value, String)> {
        let sections = |page: &Value, prefix: &str| -> Vec<(Value, String)> {
            page["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|section| section.get("rules").is_some())
                .map(|section| (section.clone(), prefix.to_string()))
                .collect()
        };
        let mut ruled: Vec<(Value, String)> = declarations()
            .settings_pages()
            .iter()
            .flat_map(|page| sections(page, ""))
            .collect();
        for plugin in &self.plugin_pages {
            let prefix = format!("{}.", plugin.id);
            ruled.extend(plugin.pages.iter().flat_map(|page| sections(page, &prefix)));
        }
        ruled
    }

    /// show_rule_errors shows the line of the first violated rule of each declared section as an error of the tab at its place, keeps
    /// a line that shows already, and withdraws the line of a section whose rules hold, as the page shows them through the error
    /// display ([layout values](../../../docs/spec/settings.md#layout-values)).
    pub(crate) fn show_rule_errors(&mut self) {
        let ruled = self.ruled_sections();
        let places: Vec<String> = ruled
            .iter()
            .map(|(section, _)| rule_place(section))
            .collect();
        let failed: Vec<RuleFailure> = ruled
            .iter()
            .filter_map(|(section, prefix)| self.rule_failure(section, prefix))
            .collect();
        self.withdraw(|failure| {
            places.contains(&failure.place)
                && !failed
                    .iter()
                    .any(|rule| rule.place == failure.place && rule.message == failure.text)
        });
        for rule in failed {
            if !self
                .failures
                .iter()
                .any(|failure| failure.place == rule.place && failure.text == rule.message)
            {
                self.fail(&rule.place, rule.message);
            }
        }
    }
}
