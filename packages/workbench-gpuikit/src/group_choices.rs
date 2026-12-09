//! The choices of an owned group ([owned groups](../../../docs/spec/groups.md#owned-groups)): the owner tab offers the arrangements of
//! its members in the header of its group with `core.group.choices`, the header draws them as a Segmented, and a press of a segment runs
//! `core.group.choice`, which stores nothing and asks the owner through the event `group-choice` (contract
//! `layout.group-choice.owner`).

use serde_json::{Map, Value, json};

use crate::{
    card_commands::{node_ids, same_json},
    layout_plan::{box_data, box_data_mut},
    shell::Model,
};

/// CHOICE_COMMANDS are the commands that [Model::choice_command] runs.
pub const CHOICE_COMMANDS: [&str; 2] = ["core.group.choices", "core.group.choice"];

/// CHOICE_EVENT is the host event that a view subscribes to through `runtime.native.on` to receive the choices that a person asks of
/// the groups that its tab owns.
pub const CHOICE_EVENT: &str = "group-choice";

/// Asked is what [Model::choice_command] did: Stored when `core.group.choices` changed the stored choices, Kept when nothing changed,
/// and Ask when `core.group.choice` asks the owner tab owner for the choice with the data of the event.
#[derive(Debug, PartialEq)]
pub enum Asked {
    Stored,
    Kept,
    Ask { owner: String, data: Value },
}

/// value_text is the JSON text of a value of a request in a refusal of the choices of a group; an absent value is undefined, as
/// JSON.stringify of the page writes it.
fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "undefined".to_string(),
    }
}

/// group_name tells whether value is a group name as stored: a text of 1 to 40 characters without white space at either end.
fn group_name(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| (1..=40).contains(&text.chars().count()) && text.trim() == text)
}

/// stored_choices returns the choices and the choice of the data of a group box, or None for a group without choices.
pub fn stored_choices(data: &Value) -> Option<(Vec<String>, String)> {
    let choices = data["choices"]
        .as_array()?
        .iter()
        .map(|choice| choice.as_str().map(str::to_string))
        .collect::<Option<Vec<_>>>()?;
    let choice = data["choice"].as_str()?.to_string();
    Some((choices, choice))
}

impl Model {
    /// owned_group returns the data of the box of the group card id of the shown space and its owner tab. An id that the shown space
    /// does not hold, a card that is no group card and a group of the person are refused in the order of the page.
    fn owned_group(&self, id: &str) -> Result<(Value, String), String> {
        let root = self
            .opened()
            .and_then(|project| project.active_space())
            .map(|space| space["layout"]["state"]["root"].clone())
            .ok_or_else(|| "no project is shown".to_string())?;
        let Some(data) = box_data(&root, id) else {
            return Err(match node_ids(&root).iter().any(|held| held == id) {
                true => format!("card {id} is not a group"),
                false => self.out_of_layout(id),
            });
        };
        let owner = data["owner"]
            .as_str()
            .ok_or_else(|| format!("group {id} has no owner"))?;
        Ok((data.clone(), owner.to_string()))
    }

    /// group_choices returns the choices and the choice that the owner of the group card id of the shown space offers in its header,
    /// or None.
    pub fn group_choices(&self, id: &str) -> Option<(Vec<String>, String)> {
        let space = self.opened()?.active_space()?;
        stored_choices(box_data(&space["layout"]["state"]["root"], id)?)
    }

    /// choice_command runs the command of [CHOICE_COMMANDS] for caller.
    pub fn choice_command(
        &mut self,
        command: &str,
        params: &Value,
        caller: &Value,
    ) -> Result<Asked, String> {
        match command {
            "core.group.choices" => self.set_group_choices(params, caller),
            "core.group.choice" => self.choose_group_choice(params),
            _ => Err(format!("{command} is no choice command")),
        }
    }

    /// set_group_choices runs `core.group.choices {group, choices, choice}`: it stores the choices and the choice in the data of the
    /// box of the group card, or removes both with choices null. Only the owner tab, as the caller, may; values equal to the stored
    /// ones write nothing.
    fn set_group_choices(&mut self, params: &Value, caller: &Value) -> Result<Asked, String> {
        // default: a request without a text group names the empty card, which no card has.
        let id = params["group"].as_str().unwrap_or_default();
        let (data, owner) = self.owned_group(id)?;
        // A caller that is no surface is no owner.
        if caller["kind"] != "surface" || caller["surface"] != owner.as_str() {
            return Err(format!(
                "group {id} belongs to {owner}; only its owner changes it"
            ));
        }
        let choices = params.get("choices");
        let named = match choices {
            Some(Value::Null) => true,
            Some(Value::Array(names)) => {
                names.len() >= 2
                    && names.iter().all(group_name)
                    && names
                        .iter()
                        .enumerate()
                        .all(|(at, name)| !names[..at].contains(name))
            }
            _ => false,
        };
        if !named {
            return Err(
                "choices must be two or more different names of 1 to 40 characters".to_string(),
            );
        }
        let choice = params.get("choice");
        let held = match choices {
            Some(Value::Array(names)) => choice.is_some_and(|choice| names.contains(choice)),
            _ => matches!(choice, None | Some(Value::Null)),
        };
        if !held {
            return Err(format!(
                "choice {} is not one of the choices",
                value_text(choice)
            ));
        }
        // default: a box of a group holds an object of data.
        let mut next: Map<String, Value> = data.as_object().cloned().unwrap_or_default();
        next.remove("choices");
        next.remove("choice");
        if let (Some(names @ Value::Array(_)), Some(choice)) = (choices, choice) {
            next.insert("choices".to_string(), names.clone());
            next.insert("choice".to_string(), choice.clone());
        }
        let next = Value::Object(next);
        if same_json(&next, &data) {
            return Ok(Asked::Kept);
        }
        let layout = self.shown_layout_mut()?;
        let stored = box_data_mut(&mut layout["state"]["root"], id)
            .ok_or_else(|| format!("group {id} has no box"))?;
        *stored = next;
        Ok(Asked::Stored)
    }

    /// choose_group_choice runs `core.group.choice {group, choice}`: it asks the owner of the group card for the choice, one of the
    /// choices of its header, and stores nothing. A choice equal to the stored one asks nothing.
    fn choose_group_choice(&self, params: &Value) -> Result<Asked, String> {
        // default: a request without a text group names the empty card, which no card has.
        let id = params["group"].as_str().unwrap_or_default();
        let (data, owner) = self.owned_group(id)?;
        if data.get("choices").is_none() {
            return Err(format!("group {id} offers no choices"));
        }
        let choice = params.get("choice");
        // default: stored choices that do not read offer no choice.
        let (choices, stored) = stored_choices(&data).unwrap_or_default();
        let Some(chosen) = choice
            .and_then(Value::as_str)
            .filter(|chosen| choices.iter().any(|held| held == chosen))
        else {
            return Err(format!(
                "choice {} is not one of the choices",
                value_text(choice)
            ));
        };
        if chosen == stored {
            return Ok(Asked::Kept);
        }
        Ok(Asked::Ask {
            owner,
            data: json!({"group": id, "choice": chosen}),
        })
    }
}
