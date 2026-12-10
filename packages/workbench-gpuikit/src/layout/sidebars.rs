//! The sidebars of a card: the stored choice of each side in `data.sidebars`, its set, size and fold, and the
//! presentation of the open sides in the rectangle of the card ([example model](../../../../docs/spec/example-model.md)).

use serde_json::{Map, Value, json};

use super::number::text;

/// The sides of a card, in the order in which a side is preferred when only one fits.
pub const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];

/// The declared size of a sidebar and its bounds.
#[derive(Clone, Copy, Debug)]
pub struct SidebarSizes {
    pub size: f64,
    pub min: f64,
    pub max: f64,
}

/// The sets of the settings, by id.
pub type Sets = Map<String, Value>;

fn check_side(side: &str) -> Result<(), String> {
    if SIDES.contains(&side) {
        Ok(())
    } else {
        Err(format!("unknown sidebar side {side}"))
    }
}

/// The stored choice of `side`, after the stored state of every side is checked.
fn stored_choice<'a>(
    card: &str,
    data: &'a Value,
    side: &str,
    sizes: Option<SidebarSizes>,
) -> Result<Option<&'a Map<String, Value>>, String> {
    let Value::Object(members) = data else {
        return Err(format!("card {card} has no content"));
    };
    check_side(side)?;
    if members.contains_key("panels") || members.contains_key("sidebar") {
        return Err(format!("obsolete card sidebar state on card {card}"));
    }
    let Some(sidebars) = members.get("sidebars") else {
        return Ok(None);
    };
    let Value::Object(sidebars) = sidebars else {
        return Err("invalid card sidebars state".into());
    };
    for (stored, entry) in sidebars {
        let Value::Object(entry) = entry else {
            return Err("invalid card sidebar state".into());
        };
        if !SIDES.contains(&stored.as_str()) {
            return Err("invalid card sidebar state".into());
        }
        for (field, value) in entry {
            match field.as_str() {
                "set" => match value {
                    Value::String(set) if !set.is_empty() && set != "inherit" => {}
                    _ => return Err("invalid sidebar set".into()),
                },
                "size" => {
                    let Some(size) = value.as_f64() else {
                        return Err("invalid sidebar size".into());
                    };
                    if let Some(sizes) = sizes
                        && !(sizes.min..=sizes.max).contains(&size)
                    {
                        return Err(format!(
                            "invalid sidebar size outside {} to {} points",
                            text(sizes.min),
                            text(sizes.max)
                        ));
                    }
                }
                "collapsed" => {
                    if !value.is_boolean() {
                        return Err("invalid sidebar collapsed state".into());
                    }
                }
                other => return Err(format!("invalid sidebar field {other}")),
            }
        }
    }
    Ok(sidebars.get(side).and_then(Value::as_object))
}

/// The set that `side` shows: its explicit set, or without one the linked set; `None` for a side that is off and
/// for a set that the settings do not hold.
pub fn resolve_sidebar_set(
    card: &str,
    data: &Value,
    side: &str,
    sizes: SidebarSizes,
    linked: Option<&Value>,
    sets: &Sets,
) -> Result<Option<Value>, String> {
    let choice = stored_choice(card, data, side, Some(sizes))?;
    let id = match choice
        .and_then(|choice| choice.get("set"))
        .and_then(Value::as_str)
    {
        Some("off") => return Ok(None),
        Some(set) => Some(set.to_string()),
        None => linked
            .and_then(|set| set.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    Ok(id.and_then(|id| sets.get(&id).cloned()))
}

/// The sidebar that `side` shows, `{set, size, collapsed}`, or `None` when it shows none.
pub fn effective_sidebar(
    card: &str,
    data: &Value,
    side: &str,
    sizes: SidebarSizes,
    linked: Option<&Value>,
    sets: &Sets,
) -> Result<Option<Value>, String> {
    let Some(set) = resolve_sidebar_set(card, data, side, sizes, linked, sets)? else {
        return Ok(None);
    };
    let choice = stored_choice(card, data, side, Some(sizes))?;
    let field = |name: &str| choice.and_then(|choice| choice.get(name)).cloned();
    Ok(Some(json!({
        // default: a set without an id reports the set null.
        "set": set.get("id").cloned().unwrap_or(Value::Null),
        // default: a choice without a size takes the declared size of the sidebar.
        "size": field("size").unwrap_or(json!(sizes.size)),
        // default: a choice without the member collapsed is not collapsed.
        "collapsed": field("collapsed").unwrap_or(Value::Bool(false)),
    })))
}

fn entry<'a>(data: &'a mut Value, side: &str) -> &'a mut Map<String, Value> {
    // Stored data of another form is replaced by an object, whose error is queued once, so a write of a side never stops the
    // window.
    fn object<'b>(value: &'b mut Value, what: &str) -> &'b mut Map<String, Value> {
        if !value.is_object() {
            *value = crate::components::fell_back(
                format!("{what} is {value}, not an object"),
                Value::Object(Map::new()),
            );
        }
        // invariant: the value was made an object above.
        value.as_object_mut().expect("an object")
    }
    let members = object(data, "the data of a content card");
    let sidebars = object(
        members
            .entry("sidebars")
            .or_insert_with(|| Value::Object(Map::new())),
        "the stored sidebars",
    );
    object(
        sidebars
            .entry(side)
            .or_insert_with(|| Value::Object(Map::new())),
        "a stored side",
    )
}

/// Chooses the set of `side`: a known set, `off`, or `inherit`, which removes the explicit set and keeps the size
/// and the fold.
pub fn set_sidebar(
    card: &str,
    data: &mut Value,
    side: &str,
    value: &str,
    sets: &Sets,
) -> Result<(), String> {
    stored_choice(card, data, side, None)?;
    match value {
        "inherit" => {
            entry(data, side).remove("set");
        }
        "off" => {
            entry(data, side).insert("set".into(), Value::String("off".into()));
        }
        set if sets.contains_key(set) => {
            entry(data, side).insert("set".into(), Value::String(set.into()));
        }
        set => return Err(format!("unknown sidebar set {set}")),
    }
    Ok(())
}

fn shown(
    card: &str,
    data: &Value,
    side: &str,
    sizes: SidebarSizes,
    linked: Option<&Value>,
    sets: &Sets,
) -> Result<(), String> {
    match effective_sidebar(card, data, side, sizes, linked, sets)? {
        Some(_) => Ok(()),
        None => Err(format!("card {card} has no {side} sidebar")),
    }
}

/// A click on the control of `side`: it folds a side shown open and opens a side shown folded, and keeps the size.
pub fn toggle_sidebar(
    card: &str,
    data: &mut Value,
    side: &str,
    sizes: SidebarSizes,
    linked: Option<&Value>,
    sets: &Sets,
    shown_collapsed: bool,
) -> Result<(), String> {
    shown(card, data, side, sizes, linked, sets)?;
    entry(data, side).insert("collapsed".into(), Value::Bool(!shown_collapsed));
    Ok(())
}

/// A drag of the divider of `side`: it stores the size and an open choice.
pub fn size_sidebar(
    card: &str,
    data: &mut Value,
    side: &str,
    size: f64,
    sizes: SidebarSizes,
    linked: Option<&Value>,
    sets: &Sets,
) -> Result<(), String> {
    shown(card, data, side, sizes, linked, sets)?;
    if !(sizes.min..=sizes.max).contains(&size) {
        return Err(format!(
            "sidebar size must be {} to {} points",
            text(sizes.min),
            text(sizes.max)
        ));
    }
    let stored = entry(data, side);
    stored.insert("collapsed".into(), Value::Bool(false));
    stored.insert("size".into(), json!(size));
    Ok(())
}

/// The measures of a card that the presentation of its sidebars reads.
#[derive(Clone, Copy, Debug)]
pub struct CardMetrics {
    pub width: f64,
    pub height: f64,
    pub header: f64,
    pub footer: f64,
    pub border: f64,
    pub divider: f64,
    pub minimum_width: f64,
    pub minimum_height: f64,
    pub sidebar_minimum: f64,
}

/// The presentation of the requested sides `{side: {set?, size, collapsed}}` in a card. `prefer` names, per axis
/// (`width`, `height`), the side operated last, which opens when only one side fits.
pub fn present_sidebars(
    requested: &Map<String, Value>,
    metrics: CardMetrics,
    prefer: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let lengths = [
        metrics.width,
        metrics.height,
        metrics.header,
        metrics.footer,
        metrics.border,
        metrics.divider,
        metrics.sidebar_minimum,
    ];
    if lengths
        .iter()
        .any(|length| !length.is_finite() || *length < 0.0)
        || metrics.minimum_width.is_nan()
        || metrics.minimum_width <= 0.0
        || metrics.minimum_height.is_nan()
        || metrics.minimum_height <= 0.0
    {
        return Err("invalid sidebar presentation geometry".into());
    }
    let mut sides = Vec::new();
    for (side, state) in requested {
        check_side(side)?;
        let size = state.get("size").and_then(Value::as_f64);
        let collapsed = state.get("collapsed").and_then(Value::as_bool);
        let (Some(size), Some(collapsed)) = (size, collapsed) else {
            return Err("invalid sidebar presentation state".into());
        };
        if !size.is_finite() || size < 0.0 {
            return Err("invalid sidebar presentation state".into());
        }
        sides.push((side.as_str(), size, collapsed));
    }
    let mut result = Map::new();
    for (axis, pair, extent, reason) in [
        (
            "width",
            ["left", "right"],
            metrics.width - 2.0 * metrics.border - metrics.minimum_width,
            "insufficient-width",
        ),
        (
            "height",
            ["top", "bottom"],
            metrics.height
                - 2.0 * metrics.border
                - metrics.header
                - metrics.footer
                - metrics.minimum_height,
            "insufficient-height",
        ),
    ] {
        let present: Vec<(&str, f64, bool)> = pair
            .iter()
            .filter_map(|name| sides.iter().find(|(side, ..)| side == name).copied())
            .collect();
        let chosen_folded = present
            .iter()
            .filter(|(_, _, collapsed)| *collapsed)
            .count();
        let room = extent - metrics.divider * chosen_folded as f64;
        let open: Vec<(&str, f64)> = present
            .iter()
            .filter(|(_, _, collapsed)| !collapsed)
            .map(|(side, size, _)| (*side, *size))
            .collect();
        let total: f64 = open.iter().map(|(_, size)| size).sum();
        // The shown size of each open side, `None` for a side that folds for lack of room.
        let mut shown: Vec<(&str, Option<f64>)> = Vec::new();
        if total <= room {
            shown = open
                .iter()
                .map(|(side, size)| (*side, Some(*size)))
                .collect();
        } else {
            let factor = if total > 0.0 { room / total } else { 0.0 };
            if open
                .iter()
                .all(|(_, size)| size * factor >= metrics.sidebar_minimum)
            {
                shown = open
                    .iter()
                    .map(|(side, size)| (*side, Some(size * factor)))
                    .collect();
            } else {
                let preferred = prefer
                    .get(axis)
                    .and_then(Value::as_str)
                    .filter(|side| open.iter().any(|(open, _)| open == side))
                    .or_else(|| open.first().map(|(side, _)| *side));
                let others = open.len().saturating_sub(1);
                let left = room - metrics.divider * others as f64;
                for (side, size) in &open {
                    if Some(*side) == preferred && left >= metrics.sidebar_minimum {
                        shown.push((side, Some(size.min(left))));
                    } else {
                        shown.push((side, None));
                    }
                }
            }
        }
        for (side, _, collapsed) in present {
            // default: a side without a requested state starts from no member.
            let mut state = requested[side].as_object().cloned().unwrap_or_default();
            let shown_size = shown
                .iter()
                .find(|(open, _)| *open == side)
                .and_then(|(_, size)| *size);
            let auto = !collapsed && shown_size.is_none();
            state.insert("collapsed".into(), Value::Bool(collapsed || auto));
            state.insert("requestedCollapsed".into(), Value::Bool(collapsed));
            state.insert("autoCollapsed".into(), Value::Bool(auto));
            state.insert(
                "collapseReason".into(),
                if auto {
                    Value::String(reason.into())
                } else {
                    Value::Null
                },
            );
            state.insert(
                "shownSize".into(),
                shown_size.map_or(Value::Null, |size| json!(size)),
            );
            result.insert(side.to_string(), Value::Object(state));
        }
    }
    Ok(result)
}
