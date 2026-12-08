//! The badge of a member card: the owner tab of an owned group puts a short text in a tone on the head of a member card with
//! `core.card.badge`, and `core.grid` reports it ([owned groups](../../../docs/spec/groups.md#owned-groups)). The window holds the
//! badges and stores none.

use serde_json::{Value, json};

use crate::{components_controls::Tone, layout::tree::is_place, shell::Model};

/// BADGE_COMMANDS are the commands that [Model::badge_command] runs.
pub const BADGE_COMMANDS: [&str; 1] = ["core.card.badge"];

/// CardBadge is a badge that the owner of a group put on a member card: its text and tone, and the group and the owner that hold it.
#[derive(Clone, Debug, PartialEq)]
pub struct CardBadge {
    pub text: String,
    pub tone: String,
    group: String,
    owner: String,
}

/// TONES are the tones of a card badge, those of the Badge of the view component kit
/// ([view component kit](../../../docs/spec/plugins.md#view-component-kit)).
const TONES: [&str; 5] = ["ok", "warn", "err", "acc", "neutral"];

/// tone returns the tone of the Badge component for a checked tone name.
pub fn tone(name: &str) -> Tone {
    match name {
        "ok" => Tone::Ok,
        "warn" => Tone::Warn,
        "err" => Tone::Err,
        "neutral" => Tone::Neutral,
        // default: the reader of the command accepts only the five tones, and acc is the last of them.
        _ => Tone::Acc,
    }
}

/// owner_in returns, for the card id in the stored tree node, the nearest owned group that holds it with its owner tab: None when the
/// tree holds no such content card, Some(None) for a card in no owned group.
fn owner_in(
    node: &Value,
    id: &str,
    held: Option<(String, String)>,
) -> Option<Option<(String, String)>> {
    if node["card"] == id && node.get("box").is_none() {
        return Some(held);
    }
    if let Some(inner) = node.get("inner") {
        let held = match (node["box"].as_str(), node["data"]["owner"].as_str()) {
            (Some(group), Some(owner)) => Some((group.to_string(), owner.to_string())),
            _ => held,
        };
        return owner_in(inner, id, held);
    }
    node["kids"]
        .as_array()?
        .iter()
        .find_map(|kid| owner_in(&kid["node"], id, held.clone()))
}

impl Model {
    /// owner_of_card returns the nearest owned group of the content card id of the shown space with its owner tab: None for no such
    /// card, Some(None) for a card in no owned group.
    fn owner_of_card(&self, id: &str) -> Option<Option<(String, String)>> {
        if is_place(id) {
            return None;
        }
        let space = self.opened()?.active_space()?;
        owner_in(&space["layout"]["state"]["root"], id, None)
    }

    /// card_badge returns the badge `{text, tone}` on the head of the content card id, or None. A badge holds while the card stays in
    /// the group whose owner put it and that owner holds the group; otherwise the card has none.
    pub fn card_badge(&self, id: &str) -> Option<&CardBadge> {
        let put = self.badges.get(id)?;
        let (group, owner) = self.owner_of_card(id)??;
        (group == put.group && owner == put.owner).then_some(put)
    }

    /// badge_value returns the member `badge` of the card id in `core.grid`: `{text, tone}`, or null.
    pub fn badge_value(&self, id: &str) -> Value {
        self.card_badge(id).map_or(
            Value::Null,
            |badge| json!({"text": badge.text, "tone": badge.tone}),
        )
    }

    /// badge_command runs the command of [BADGE_COMMANDS] for caller and reports whether the badge changed.
    pub fn badge_command(
        &mut self,
        command: &str,
        params: &Value,
        caller: &Value,
    ) -> Result<bool, String> {
        match command {
            "core.card.badge" => self.put_badge(params, caller),
            _ => Err(format!("{command} is no badge command")),
        }
    }

    /// put_badge runs `core.card.badge` for caller: it puts the badge on the head of a member card of an owned group, or removes it
    /// with null text. Only the owner tab of the nearest owned group of the card may. It reports whether the badge changed.
    fn put_badge(&mut self, params: &Value, caller: &Value) -> Result<bool, String> {
        // default: a request without a text card names the empty card, which no card has.
        let id = params["card"].as_str().unwrap_or_default();
        let Some(held) = self.owner_of_card(id) else {
            return Err(format!("no card {id}"));
        };
        let Some((group, owner)) = held else {
            return Err(format!("card {id} is in no owned group"));
        };
        if caller["kind"] != "surface" || caller["surface"] != owner.as_str() {
            return Err(format!(
                "card {id} belongs to the group {group} of {owner}; only its owner changes it"
            ));
        }
        let before = self.card_badge(id).cloned();
        if params["text"].is_null() {
            self.badges.remove(id);
        } else {
            // default: a text that is no string is refused as a text outside 1 to 12 characters.
            let text = params["text"].as_str().unwrap_or_default().trim();
            if !(1..=12).contains(&text.chars().count()) {
                return Err("badge text must be 1 to 12 characters".to_string());
            }
            let tone = match params.get("tone") {
                None => "acc",
                Some(tone) => tone
                    .as_str()
                    .filter(|tone| TONES.contains(tone))
                    .ok_or("badge tone must be ok, warn, err, acc or neutral")?,
            };
            self.badges.insert(
                id.to_string(),
                CardBadge {
                    text: text.to_string(),
                    tone: tone.to_string(),
                    group,
                    owner,
                },
            );
        }
        Ok(before.as_ref() != self.card_badge(id))
    }
}
