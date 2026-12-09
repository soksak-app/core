//! The runtime calls of a view that read the window ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): the
//! values of the settings of the plugin of the view and their follow, the follow of the log levels, the rows of the shortcut table
//! that hold while a view has the keyboard, the connected items of an extension point of the plugin and their failure, and the error
//! line of an error that a view shows on its own page; and the reports of a tab and the notices of a tab and of a page, which take
//! the checks and the texts of `packages/plugin-api/tab-notice.js`.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::{
    contributions, declarations::Shortcut, layout::card_data, notices::CardNotice,
    settings_plugins::Form, shell::Model, tab_overlays::cards_of,
};

/// CORE_ROOT is the core root of a view, from which it imports the module of a contribution item
/// ([plugin processes](../../../docs/spec/plugin-processes.md), rule 4).
pub const CORE_ROOT: &str = "soksak://core";

/// Follow is the follow of a view: the generation of its document, its plugin and the value that the window sent it last, None
/// before the window sent it one.
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    pub generation: u64,
    pub plugin: String,
    pub sent: Option<Value>,
}

/// Follows holds by surface the views that follow the settings of their plugin with `runtime.settings.on` and those that follow the
/// log levels with `runtime.log.levels.on`, and the levels of the policy in force that the host event `log-policy` gave last, None
/// before the first one.
#[derive(Debug, Default)]
pub struct Follows {
    pub settings: HashMap<String, Follow>,
    pub levels: HashMap<String, Follow>,
    pub policy: Option<Value>,
}

impl Follows {
    /// view_ended ends the follows of the view of surface up to generation, whose view process ended.
    pub fn view_ended(&mut self, surface: &str, generation: u64) {
        for follows in [&mut self.settings, &mut self.levels] {
            follows.retain(|held, follow| held != surface || follow.generation > generation);
        }
    }

    /// keep keeps the follows of the surfaces that placed holds, and ends the follows of the surfaces that left the window.
    pub fn keep(&mut self, placed: impl Fn(&str) -> bool) {
        for follows in [&mut self.settings, &mut self.levels] {
            follows.retain(|surface, _| placed(surface));
        }
    }

    /// follow_levels makes the view of surface at generation follow the log levels; a view that follows them already at that
    /// generation keeps the levels that it was sent last.
    pub fn follow_levels(&mut self, surface: &str, generation: u64, plugin: &str) {
        if self
            .levels
            .get(surface)
            .is_some_and(|follow| follow.generation == generation)
        {
            return;
        }
        self.levels.insert(
            surface.to_string(),
            Follow {
                generation,
                plugin: plugin.to_string(),
                sent: None,
            },
        );
    }

    /// take_policy reads published, the value `{classes}` of the host event `log-policy`, keeps its classes as the levels of the
    /// policy in force and returns the event `log.levels` with them for each following view whose levels differ from the levels
    /// that it was sent last, in the order of the surfaces ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    /// A value of another form is refused with that value.
    pub fn take_policy(&mut self, published: &Value) -> Result<Vec<Value>, String> {
        let classes = match (published["classes"].as_object(), published.as_object()) {
            (Some(classes), Some(members)) if members.len() == 1 => Value::Object(classes.clone()),
            _ => {
                return Err(format!(
                    "log-policy: the event is not {{classes}}: {published}"
                ));
            }
        };
        self.policy = Some(classes.clone());
        let mut events: Vec<Value> = self
            .levels
            .iter_mut()
            .filter(|(_, follow)| follow.sent.as_ref() != Some(&classes))
            .map(|(surface, follow)| {
                follow.sent = Some(classes.clone());
                json!({"surface": surface, "generation": follow.generation, "event": "log.levels", "data": classes})
            })
            .collect();
        events.sort_by(|one, other| one["surface"].as_str().cmp(&other["surface"].as_str()));
        Ok(events)
    }
}

/// shortcuts returns the rows of table that hold while a view has the keyboard, a row of the workbench and a row of the view, as
/// `{key, owner, command}` in the order of the table; a row of another owner holds only while the window has the keyboard
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
pub fn shortcuts(table: &[Shortcut]) -> Value {
    table
        .iter()
        .filter(|row| row.owner == "workbench" || row.owner == "view")
        .map(|row| json!({"key": row.key, "owner": row.owner, "command": row.command}))
        .collect()
}

/// error_line reads the params `{where, text}` of the view call `runtime.error`: where is a non-empty text without a control
/// character and without `: `, because the record splits the line at its first `: `, and text a non-empty text; another value is
/// refused with the text of the page.
pub fn error_line(params: &Value) -> Result<(&str, &str), String> {
    let place = params["where"]
        .as_str()
        .filter(|place| {
            !place.is_empty()
                && !place.contains(": ")
                && !place
                    .chars()
                    .any(|c| matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'))
        })
        .ok_or_else(|| {
            "view call runtime.error requires a non-empty where without a control character or \": \""
                .to_string()
        })?;
    let text = params["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "view call runtime.error requires a non-empty text".to_string())?;
    Ok((place, text))
}

/// NOTICE_FIELDS are the fields of a notice of `tab.notify` and `page.notify`.
const NOTICE_FIELDS: [&str; 5] = ["kind", "title", "text", "action", "system"];

/// NOTICE_KINDS are the kinds of a notice.
const NOTICE_KINDS: [&str; 5] = ["success", "info", "warning", "error", "progress"];

/// TITLE_ERROR, TEXT_ERROR and ID_ERROR are the refusals of a notice title, a notice text and a notice id of another form.
const TITLE_ERROR: &str = "a notice title must be 1 to 120 characters without control characters";
const TEXT_ERROR: &str = "a notice text must be 0 to 1024 characters without control characters";
const ID_ERROR: &str = "a notice id must be a non-empty string";

/// FOOTER_ERROR is the refusal of a footer of another form.
const FOOTER_ERROR: &str = "a tab footer must be 1 to 1024 characters without control characters";

/// length returns the length of text in characters, Unicode scalar values, as every workbench counts a text limit
/// ([text limits](../../../docs/spec/text-limits.md#unit)).
fn length(text: &str) -> usize {
    text.chars().count()
}

/// controlled returns whether text holds a control character, U+0000 to U+001F or U+007F to U+009F.
fn controlled(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}'))
}

/// plain returns the members of value, an object whose keys are among allowed, and refuses another value or a key outside allowed
/// with the text of the page, which names the object as name.
fn plain<'a>(
    value: &'a Value,
    allowed: &[&str],
    name: &str,
) -> Result<&'a Map<String, Value>, String> {
    let members = value
        .as_object()
        .ok_or_else(|| format!("{name} must be an object"))?;
    if let Some(extra) = members.keys().find(|key| !allowed.contains(&key.as_str())) {
        // default: every caller allows at least one key.
        let (last, first) = allowed.split_last().unwrap_or((&"", &[][..]));
        return Err(format!(
            "{name} takes only {} and {last}; found {extra}",
            first.join(", ")
        ));
    }
    Ok(members)
}

/// is_title returns whether value is a notice title: a text of 1 to 120 characters without control characters.
fn is_title(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| (1..=120).contains(&length(text)) && !controlled(text))
}

/// check_action returns the action `{label, command, params?}` of a notice with a label of 1 to 24 characters, a non-empty command
/// and params that are an object, and refuses another value with the text of the page.
fn check_action(value: &Value) -> Result<Value, String> {
    let action = plain(value, &["label", "command", "params"], "a notice action")?;
    if !action
        .get("label")
        .and_then(Value::as_str)
        .is_some_and(|label| (1..=24).contains(&length(label)))
    {
        return Err("a notice action label must be 1 to 24 characters".to_string());
    }
    if !action
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| !command.is_empty())
    {
        return Err("a notice action command must be a non-empty string".to_string());
    }
    let mut checked = json!({"label": action["label"], "command": action["command"]});
    if let Some(params) = action.get("params") {
        if !params.is_object() {
            return Err("a notice action params must be an object".to_string());
        }
        checked["params"] = params.clone();
    }
    Ok(checked)
}

/// check_notice returns the fields of a notice of `tab.notify` or `page.notify` as `{kind, title, text, action?, system?}`: kind and
/// title are required, and an absent text is the empty text. Another value is refused with the text of the page.
pub fn check_notice(params: &Value) -> Result<Map<String, Value>, String> {
    let notice = plain(params, &NOTICE_FIELDS, "a notice")?;
    let kind = notice
        .get("kind")
        .and_then(Value::as_str)
        .filter(|kind| NOTICE_KINDS.contains(kind))
        .ok_or_else(|| {
            "a notice kind must be success, info, warning, error or progress".to_string()
        })?;
    let title = notice
        .get("title")
        .filter(|title| is_title(title))
        .ok_or_else(|| TITLE_ERROR.to_string())?;
    // default: a notice without a text has the empty text.
    let text = notice.get("text").cloned().unwrap_or_else(|| json!(""));
    if !text
        .as_str()
        .is_some_and(|text| length(text) <= 1024 && !controlled(text))
    {
        return Err(TEXT_ERROR.to_string());
    }
    let mut checked = Map::from_iter([
        ("kind".to_string(), json!(kind)),
        ("title".to_string(), title.clone()),
        ("text".to_string(), text),
    ]);
    if let Some(action) = notice.get("action") {
        checked.insert("action".to_string(), check_action(action)?);
    }
    if let Some(system) = notice.get("system") {
        if !system.is_boolean() {
            return Err("a notice system must be true or false".to_string());
        }
        checked.insert("system".to_string(), system.clone());
    }
    Ok(checked)
}

/// check_progress returns the fields `{id, progress}` of `tab.progress` or `page.progress`: a non-empty id and a progress from 0 to 1,
/// or null while the amount is unknown. Another value is refused with the text of the page.
pub fn check_progress(params: &Value) -> Result<Value, String> {
    let fields = plain(params, &["id", "progress"], "a notice progress")?;
    let id = notice_id(fields)?;
    let progress = fields
        .get("progress")
        .filter(|progress| {
            progress.is_null()
                || progress
                    .as_f64()
                    .is_some_and(|amount| (0. ..=1.).contains(&amount))
        })
        .ok_or_else(|| {
            "a notice progress must be a number from 0 to 1, or null while the amount is unknown"
                .to_string()
        })?;
    Ok(json!({"id": id, "progress": progress}))
}

/// check_done returns the fields `{id, kind, title}` of `tab.done` or `page.done`: a non-empty id, the kind success or error and a
/// notice title. Another value is refused with the text of the page.
pub fn check_done(params: &Value) -> Result<Value, String> {
    let fields = plain(params, &["id", "kind", "title"], "a finished notice")?;
    let id = notice_id(fields)?;
    let kind = fields
        .get("kind")
        .and_then(Value::as_str)
        .filter(|kind| matches!(*kind, "success" | "error"))
        .ok_or_else(|| "a finished notice must be success or error".to_string())?;
    let title = fields
        .get("title")
        .filter(|title| is_title(title))
        .ok_or_else(|| TITLE_ERROR.to_string())?;
    Ok(json!({"id": id, "kind": kind, "title": title}))
}

/// notice_id returns the member id of fields, a non-empty text.
fn notice_id(fields: &Map<String, Value>) -> Result<&str, String> {
    fields
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| ID_ERROR.to_string())
}

/// footer reads the params of `tab.footer`: a text of 1 to 1024 characters without control characters, which the content footer
/// of the card of the tab shows while the tab is active, or null, which removes it; another value is refused with the text of the
/// page ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub fn footer(params: &Value) -> Result<Option<String>, String> {
    match params {
        Value::Null => Ok(None),
        Value::String(text) if (1..=1024).contains(&length(text)) && !controlled(text) => {
            Ok(Some(text.clone()))
        }
        _ => Err(FOOTER_ERROR.to_string()),
    }
}

impl Model {
    /// tab_card returns the content card of an open project of the window that holds the tab tab, a tab of a layer with a home in
    /// its home card, or None for a tab that no card holds.
    pub fn tab_card(&self, tab: &str) -> Option<String> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
            .flat_map(|space| cards_of(&space["layout"]["state"]["root"]))
            .find(|node| {
                card_data::tabs_of(&node["data"])
                    .iter()
                    .any(|held| held["id"] == tab)
            })
            .and_then(|node| node["card"].as_str())
            .map(str::to_string)
    }

    /// tab_notify answers the view call `tab.notify` of the view of the tab tab: it checks the notice as the page does, gives the card
    /// that holds the tab the notice with the tab as its source and answers its id. A tab that no card holds is refused with `no tab
    /// <tab>` ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
    pub fn tab_notify(&mut self, tab: &str, params: &Value) -> Result<Value, String> {
        let notice = check_notice(params)?;
        let card = self.tab_card(tab).ok_or_else(|| format!("no tab {tab}"))?;
        // default: check_notice gives the kind, the title and the text as texts.
        let text = |key: &str| notice[key].as_str().unwrap_or_default().to_string();
        let actions = notice.get("action").cloned().into_iter().collect();
        self.give_card_notice(CardNotice {
            card,
            tab: tab.to_string(),
            kind: text("kind"),
            title: text("title"),
            text: text("text"),
            actions,
        })
        .map(Value::from)
    }

    /// page_notify answers the view call `page.notify` of a view of plugin: it checks the notice as the page does and gives plugin
    /// the notice through `core.notices.add {plugin}`, which belongs to no card, and answers its id
    /// ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
    pub fn page_notify(&mut self, plugin: &str, params: &Value) -> Result<Value, String> {
        let mut notice = check_notice(params)?;
        notice.insert("plugin".to_string(), json!(plugin));
        self.notice_command("core.notices.add", &Value::Object(notice))
            .map_err(|refusal| refusal.message)
    }

    /// notice_report answers the view call `tab.progress`, `page.progress`, `tab.done` or `page.done` command: it checks the fields as
    /// the page does and runs `core.notices.progress` or `core.notices.done` with them
    /// ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
    pub fn notice_report(&mut self, command: &str, params: &Value) -> Result<(), String> {
        let (checked, run) = match command.ends_with(".progress") {
            true => (check_progress(params)?, "core.notices.progress"),
            false => (check_done(params)?, "core.notices.done"),
        };
        self.notice_command(run, &checked)
            .map(drop)
            .map_err(|refusal| refusal.message)
    }

    /// view_settings returns the values of the settings of plugin by their local keys, each the applied value of the setting. A secret
    /// setting has no member: no settings file holds its value, and only its consumer reads it through
    /// `core.settings.secret.read` ([secret settings](../../../docs/spec/settings.md#secret-settings)).
    pub fn view_settings(&self, plugin: &str) -> Value {
        let prefix = format!("{plugin}.");
        let values: Map<String, Value> = self
            .plugin_settings
            .iter()
            .filter(|setting| !matches!(setting.form, Form::Secret(_)))
            .filter_map(|setting| {
                let local = setting.key.strip_prefix(&prefix)?;
                Some((local.to_string(), self.applied(&setting.key).0))
            })
            .collect();
        Value::Object(values)
    }

    /// view_contributions answers the view call `runtime.contributions {point}` of a view of plugin: the connected items of the
    /// extension point point of plugin as `{plugin, index, item, module, folder}`, with the module under the core root, in the order
    /// of the resolve; a point that plugin does not declare is refused
    /// ([extension points](../../../docs/spec/plugins.md#extension-points)).
    pub fn view_contributions(&self, plugin: &str, params: &Value) -> Result<Value, String> {
        let name = self.point_name(plugin, params)?;
        Ok(self
            .contributions
            .iter()
            .filter(|item| item["point"] == name.as_str() && item["state"] == "connected")
            .map(|item| {
                json!({"plugin": item["plugin"], "index": item["index"], "item": item["item"],
                    // default: resolve gives each connected item its module as text.
                    "module": format!("{CORE_ROOT}{}", item["module"].as_str().unwrap_or_default()),
                    "folder": item["folder"]})
            })
            .collect())
    }

    /// fail_contribution answers the view call `runtime.contributions.fail {point, plugin, index, reason}` of a view of provider: the
    /// connected item index of plugin to the point point of provider becomes `invalid` with the reason `extend failed: <reason>`,
    /// which `core.contributions` reports, and the error display shows its line at its place as for an item that is invalid at the
    /// load; the other items stay connected. An empty reason and an item that is not connected are refused
    /// ([extension points](../../../docs/spec/plugins.md#extension-points)).
    pub fn fail_contribution(&mut self, provider: &str, params: &Value) -> Result<(), String> {
        let command = "view call runtime.contributions.fail";
        let reason = params["reason"]
            .as_str()
            .filter(|reason| !reason.is_empty())
            .ok_or_else(|| format!("{command} requires a non-empty reason"))?;
        let name = self.point_name(provider, params)?;
        // default: a point, a plugin or an index that is absent or of another form names no connected item.
        let point = params["point"].as_str().unwrap_or_default();
        let plugin = params["plugin"].as_str().unwrap_or_default();
        let index = &params["index"];
        let item = self
            .contributions
            .iter_mut()
            .find(|item| {
                item["point"] == name.as_str()
                    && item["state"] == "connected"
                    && item["plugin"] == plugin
                    && &item["index"] == index
            })
            .ok_or_else(|| {
                format!("{command}: {point} has no connected item {index} of {plugin}")
            })?;
        item["state"] = json!("invalid");
        item["reason"] = json!(format!("extend failed: {reason}"));
        let (place, line) = (contributions::place(item), contributions::line(item));
        self.fail(&place, line);
        Ok(())
    }

    /// point_name returns the name `<plugin>.<point>` of the extension point that the member point of params names, which plugin
    /// declares in `extends`, and refuses a point that plugin does not declare with `extension point <point> is not declared by
    /// <plugin>`.
    fn point_name(&self, plugin: &str, params: &Value) -> Result<String, String> {
        // default: a point that is absent or no text is a point that no plugin declares.
        let point = params["point"].as_str().unwrap_or_default();
        match self
            .points
            .get(plugin)
            .is_some_and(|points| points.iter().any(|declared| declared == point))
        {
            true => Ok(format!("{plugin}.{point}")),
            false => Err(format!(
                "extension point {point} is not declared by {plugin}"
            )),
        }
    }
}
