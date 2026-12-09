//! The runtime calls of a view that read the window ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): the
//! values of the settings of the plugin of the view and their follow, the follow of the log levels, the rows of the shortcut table
//! that hold while a view has the keyboard, the connected items of an extension point of the plugin and their failure, and the error
//! line of an error that a view shows on its own page.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::{contributions, declarations::Shortcut, settings_plugins::Form, shell::Model};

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

impl Model {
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
