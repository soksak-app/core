//! `core.url.open {url, target?}` opens a web address in a web plugin of the window of its caller, as a modal or a tab that its target
//! chooses ([opening an address](../../../docs/spec/cli.md#opening-an-address)). The address and target rules are those of the page
//! (packages/workbench/url-open.js) and of the mygo workbench (packages/workbench-mygo/src/url_open.go), and the cases of
//! `docs/spec/cases/url-open.json` state them for every reader.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{layout::tree::is_place, layout_operations::CURRENT, shell::Model};

/// URL_COMMANDS are the commands that [Model::url_command] runs.
pub const URL_COMMANDS: [&str; 1] = ["core.url.open"];

/// URL_MAX is the longest address that `core.url.open` takes, in characters, Unicode scalar values
/// ([text limits](../../../docs/spec/text-limits.md#unit)).
const URL_MAX: usize = 8192;

/// CALLER names the card of the caller in a parsed place.
const CALLER: &str = "caller";

/// SIDES are the sides of a split place, in the order that the refusal names them.
const SIDES: [&str; 4] = ["right", "left", "bottom", "top"];

/// check_url refuses an address that is not one absolute http or https address of at most URL_MAX characters with a host, without a
/// space or a control character, with `<url> is not an http or https address`.
pub fn check_url(address: &str) -> Result<(), String> {
    let refused = || Err(format!("{address} is not an http or https address"));
    if address.chars().count() > URL_MAX
        || address
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return refused();
    }
    let lower = address.to_ascii_lowercase();
    let Some(scheme) = ["http://", "https://"]
        .into_iter()
        .find(|scheme| lower.starts_with(*scheme))
    else {
        return refused();
    };
    // The host is the text after the scheme up to the first /, ? or #, and it is not empty.
    // default: split yields a first part, empty for an address without a host.
    let host = address[scheme.len()..]
        .split(['/', '?', '#'])
        .next()
        // default: split yields a first part, empty for an address without a host.
        .unwrap_or_default();
    if host.is_empty() {
        return refused();
    }
    Ok(())
}

/// place_of parses one place, `tab`, `card:<id>` or `split:<side>`, to `{card, side}`, the card CALLER for the card of the caller; a
/// text that is no place is Ok(None), and a split place of an unknown side is refused with its reason.
fn place_of(text: &str) -> Result<Option<Value>, String> {
    if text == "tab" {
        return Ok(Some(json!({"card": CALLER, "side": null})));
    }
    if let Some(card) = text.strip_prefix("card:").filter(|card| !card.is_empty()) {
        return Ok(Some(json!({"card": card, "side": null})));
    }
    if let Some(side) = text.strip_prefix("split:") {
        if !SIDES.contains(&side) {
            return Err(format!("{side} is not right, left, bottom or top"));
        }
        return Ok(Some(json!({"card": CALLER, "side": side})));
    }
    Ok(None)
}

/// parse_target parses a target of `core.url.open` by its grammar to `{where, place: {card, side}, plugin}`: where is modal or tab,
/// place is where the tab goes or the place of the modal, `split:right` for a modal without `tab=`, and plugin is the plugin that
/// `plugin=` names or null. An empty target is modal. A target outside the grammar is refused with `target <value>: <reason>`.
pub fn parse_target(text: &str) -> Result<Value, String> {
    let modal = || json!({"card": CALLER, "side": "right"});
    if text.is_empty() {
        return Ok(json!({"where": "modal", "place": modal(), "plugin": null}));
    }
    let refuse = |reason: String| Err(format!("target {text}: {reason}"));
    let mut parts = text.split(',');
    // default: split yields at least one part.
    let first = parts.next().unwrap_or_default();
    // A modal has no place of its own: its place is tab= or split:right.
    let where_ = match first {
        "modal" => None,
        first => match place_of(first) {
            Ok(Some(place)) => Some(place),
            Ok(None) => {
                return refuse(format!(
                    "{first} is not modal, tab, card:<id> or split:<side>"
                ));
            }
            Err(reason) => return refuse(reason),
        },
    };
    let (mut tab, mut plugin) = (None, None);
    for part in parts {
        let not_option = || format!("option {part} is not tab=<place> or plugin=<id>");
        if let Some(value) = part.strip_prefix("tab=") {
            if tab.is_some() {
                return refuse("option tab is given twice".to_string());
            }
            match place_of(value) {
                Ok(Some(place)) => tab = Some(place),
                Ok(None) => return refuse(not_option()),
                Err(reason) => return refuse(reason),
            }
        } else if let Some(id) = part.strip_prefix("plugin=").filter(|id| !id.is_empty()) {
            if plugin.is_some() {
                return refuse("option plugin is given twice".to_string());
            }
            plugin = Some(id.to_string());
        } else {
            return refuse(not_option());
        }
    }
    match where_ {
        Some(_) if tab.is_some() => refuse("tab= applies to modal only".to_string()),
        Some(place) => Ok(json!({"where": "tab", "place": place, "plugin": plugin})),
        // A modal without tab= becomes a tab right of the card of its caller.
        None => Ok(json!({
            "where": "modal",
            // default: a modal without tab= takes the modal place.
            "place": tab.unwrap_or_else(modal),
            "plugin": plugin,
        })),
    }
}

impl Model {
    /// url_command runs `core.url.open {url, target?}` for caller on the shown space, whose plane the last frame drew at the size plane:
    /// it checks the address, the caller and the target, chooses the web plugin and runs `core.layout.open` with the card, the side and
    /// `neighbour: true` of the place, the plugin, `{url}` and for a modal the presentation `modal`, as caller. The answer is
    /// `{target, plugin, card, tab}` with the card and the tab of that open.
    pub fn url_command(
        &mut self,
        command: &str,
        params: &Value,
        caller: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        if command != "core.url.open" {
            return Err(format!("{command} is no command of an address"));
        }
        // default: the declared schema requires url as a text, so a missing one is no address.
        let url = params["url"].as_str().unwrap_or_default();
        check_url(url)?;
        if caller["kind"] != "surface" && caller["kind"] != "core" {
            return Err("core.url.open opens an address for a surface or for core; the caller is outside every surface".to_string());
        }
        // default: an absent target is the empty target, which is modal.
        let target = parse_target(params["target"].as_str().unwrap_or_default())?;
        let plugin = self.web_plugin(target["plugin"].as_str())?;
        let place = &target["place"];
        let card = match place["card"].as_str() {
            Some(CALLER) | None => self.caller_card(caller, plane)?,
            Some(card) => card.to_string(),
        };
        let mut open = json!({"card": card, "plugin": plugin, "params": {"url": url}});
        if let Some(side) = place["side"].as_str() {
            open["side"] = json!(side);
            open["neighbour"] = json!(true);
        }
        if target["where"] == "modal" {
            open["presentation"] = json!("modal");
        }
        let opened = self.open_layout_tab(&open, caller, plane)?;
        Ok(
            json!({"target": target["where"], "plugin": plugin, "card": opened["card"], "tab": opened["tab"]}),
        )
    }

    /// web_plugin returns the web plugin of the window: the one loaded plugin of the category `web`, which `core.plugin-categories`
    /// lists, or the listed plugin that named names ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    fn web_plugin(&self, named: Option<&str>) -> Result<String, String> {
        let listed: Vec<&str> = self
            .plugins
            .iter()
            .filter(|loaded| loaded.categories.iter().any(|category| category == "web"))
            .map(|loaded| loaded.id.as_str())
            .collect();
        match (named, listed.as_slice()) {
            (Some(named), _) if listed.contains(&named) => Ok(named.to_string()),
            (Some(named), _) => Err(format!("plugin {named} is not a web plugin of the window")),
            (None, []) => Err("the window has no web plugin".to_string()),
            (None, [one]) => Ok(one.to_string()),
            (None, several) => Err(format!(
                "the window has the web plugins {}; name one with plugin=<id>",
                several.join(", ")
            )),
        }
    }

    /// caller_card returns the card of caller: the card that holds the tab of its surface, or the tab that its tab overlay covers, and
    /// the focused card for a caller without one, such as a modal or core.
    fn caller_card(&self, caller: &Value, plane: Option<Size<Pixels>>) -> Result<String, String> {
        let tree = self.plane_tree(plane)?;
        let surface = caller["surface"]
            .as_str()
            .filter(|_| caller["kind"] == "surface");
        if let Some(surface) = surface {
            // A tab overlay overlay/<tab>/<overlay> stands in the card of the tab that it covers.
            let tab = self.overlay_parts(surface).map_or(surface, |(tab, _)| tab);
            // A surface named current is no tab of the caller, though a layout operation reads current as the focused card.
            if tab != CURRENT
                && let Ok((card, _)) = self.layout_tab(&tree, tab)
                && !is_place(&card)
            {
                return Ok(card);
            }
        }
        self.layout_card(&tree, CURRENT)
    }
}
