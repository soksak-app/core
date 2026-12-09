//! The arrangement of the fixed window sidebars of a plane
//! ([fixed placement and persistence](../../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).

use serde_json::{Map, Value, json};
use soksak_sok::json_write::Finite;

use super::grid::Grid;
use super::state::Axis;

/// The four sides; the card of the window sidebar of a side has the name of the side as its id.
pub const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// The axis of the sidebar of a side: `x` for left and right, `y` for top and bottom.
fn axis_of(side: &str) -> Axis {
    if side == "left" || side == "right" {
        Axis::X
    } else {
        Axis::Y
    }
}

/// The member of a record that holds the size of a side.
fn member_of(side: &str) -> &'static str {
    match axis_of(side) {
        Axis::X => "width",
        Axis::Y => "height",
    }
}

/// The px size of the record of a side.
fn recorded(records: &Map<String, Value>, side: &str) -> Option<f64> {
    records.get(side)?.get(member_of(side))?.as_f64()
}

/// The span of each window sidebar of the grid, in the lines of the grid, and whether it is fixed, by side.
fn spans(grid: &Grid) -> Vec<(String, [usize; 4], bool)> {
    let mut spans: Vec<(String, [usize; 4], bool)> = grid
        .cards()
        .iter()
        .filter(|card| SIDES.contains(&card.id.as_str()))
        .map(|card| {
            (
                card.id.clone(),
                [card.c0, card.c1, card.r0, card.r1],
                card.fixed,
            )
        })
        .collect();
    spans.sort();
    spans
}

/// One text that changes when the plane changes: the count of the cards, the lines of both axes and the size of the
/// plane.
fn plane_token(grid: &Grid) -> String {
    format!(
        "{}|{:?}|{:?}|{}x{}",
        grid.cards().len(),
        grid.lines(Axis::X),
        grid.lines(Axis::Y),
        grid.width(),
        grid.height()
    )
}

/// Arranges the window sidebars of `grid` by `order`: the sides in `sides` (those with a choice) whose switch is in
/// `shown` hold a sidebar, inserted in the reverse of the order at the border line of the side, fixed, at its size in
/// `records` or else at `initial`. A plane that does not hold a size takes the largest whole px size below it and from
/// `least` up that an insertion at the border line holds, found in steps of 1 px. When the sides or the places of the
/// sidebars differ from what the order gives, or a sidebar is not fixed, every window sidebar is withdrawn and the
/// sidebars are arranged again. A `least` that is no positive number is refused. `records` keeps the size of every
/// sidebar that stood or stands; a sidebar card without a px size or a record takes `initial`. Returns whether the
/// plane changed; a side that no size holds is skipped and named in the refusal, after the other sides stand, and an
/// arrangement of the same sides on the plane state that such a refusal left changes nothing.
pub fn arrange_window_sidebars(
    grid: &mut Grid,
    order: &[String],
    sides: &[String],
    shown: &[String],
    records: &mut Map<String, Value>,
    initial: f64,
    least: f64,
) -> Result<bool, String> {
    if !initial.is_finite() || initial <= 0.0 {
        return Err("invalid initial window sidebar width".into());
    }
    if !least.is_finite() || least <= 0.0 {
        return Err("invalid minimum window sidebar width".into());
    }
    if let Some(side) = order.iter().find(|side| !SIDES.contains(&side.as_str())) {
        return Err(format!(
            "window sidebar order names the unknown side {side}"
        ));
    }
    for card in grid.cards() {
        if !SIDES.contains(&card.id.as_str()) {
            continue;
        }
        // A card without a px size has no size of its own: a sidebar without a saved size starts at the initial size,
        // not at the size that the fractions of the plane draw it at.
        match card.size(axis_of(&card.id)) {
            Some(size) => {
                let size = Finite::at(&format!("{}.size", card.id), size)?;
                records.insert(card.id.clone(), json!({ member_of(&card.id): size }));
            }
            None if !records.contains_key(&card.id) => {
                let initial = Finite::at("initial", initial)?;
                records.insert(card.id.clone(), json!({ member_of(&card.id): initial }));
            }
            None => {}
        }
    }
    let wanted: Vec<String> = order
        .iter()
        .filter(|side| sides.contains(side) && shown.contains(side))
        .cloned()
        .collect();
    // A dock that this plane state already refused is not attempted again, so a plane that holds no size for a
    // sidebar keeps answering.
    if grid.dock_refused.as_ref() == Some(&(plane_token(grid), wanted.clone())) {
        return Ok(false);
    }
    let mut trial = grid.clone();
    withdraw_all(&mut trial)?;
    let mut kept = records.clone();
    let skipped = insert_all(&mut trial, &wanted, &mut kept, initial, least)?;
    if skipped.is_empty() && spans(&trial) == spans(grid) {
        return Ok(false);
    }
    *grid = trial;
    *records = kept;
    grid.dock_refused = (!skipped.is_empty()).then(|| (plane_token(grid), wanted));
    if skipped.is_empty() {
        Ok(true)
    } else {
        Err(format!(
            "the plane holds no window sidebar of {} at {least} px or more",
            skipped.join(", ")
        ))
    }
}

/// Withdraws every window sidebar, each after clearing its `fixed` flag, since the layout withdraws no fixed card. A
/// sidebar whose withdraw is refused, as the last card apart from the other window sidebars, is withdrawn after them;
/// when none of the rest can leave, the withdraw is refused with each refusal.
fn withdraw_all(grid: &mut Grid) -> Result<(), String> {
    let mut rest: Vec<String> = grid
        .cards()
        .iter()
        .filter(|card| SIDES.contains(&card.id.as_str()))
        .map(|card| card.id.clone())
        .collect();
    while !rest.is_empty() {
        let mut refusals = Vec::new();
        let mut left = Vec::new();
        for id in &rest {
            grid.set_fixed(id, false);
            match grid.withdraw(id) {
                Ok(_) => {}
                Err(error) => {
                    grid.set_fixed(id, true);
                    refusals.push(format!("{id}: {error}"));
                    left.push(id.clone());
                }
            }
        }
        if left.len() == rest.len() {
            return Err(format!(
                "the window sidebars {} do not leave the plane: {}",
                left.join(", "),
                refusals.join("; ")
            ));
        }
        rest = left;
    }
    Ok(())
}

/// Inserts the sidebars of `wanted` in the reverse of its order and returns the sides that no size holds.
fn insert_all(
    grid: &mut Grid,
    wanted: &[String],
    records: &mut Map<String, Value>,
    initial: f64,
    least: f64,
) -> Result<Vec<String>, String> {
    let mut skipped = Vec::new();
    for side in wanted.iter().rev() {
        // default: a window sidebar without a recorded size takes the initial size.
        let size = recorded(records, side).unwrap_or(initial);
        match insert_side(grid, side, size, least)? {
            Some(drawn) => {
                records.insert(side.to_string(), json!({ member_of(side): drawn }));
            }
            None => skipped.push(side.to_string()),
        }
    }
    skipped.reverse();
    Ok(skipped)
}

/// Inserts the sidebar of `side` at its border line, at `size` or else at the largest whole px size from `least` that
/// the insertion holds, and returns the size it stands at.
fn insert_side(grid: &mut Grid, side: &str, size: f64, least: f64) -> Result<Option<f64>, String> {
    let axis = axis_of(side);
    let line = if side == "left" || side == "top" {
        0.0
    } else {
        (grid.lines(axis).len() - 1) as f64
    };
    let place = |grid: &mut Grid, px: f64| -> Result<bool, String> {
        let placed = inserts_at(grid, axis, line, side, px)?;
        if placed {
            grid.set_fixed(side, true);
        }
        Ok(placed)
    };
    if place(grid, size)? {
        return Ok(Some(size));
    }
    let (mut low, mut high) = (least.ceil(), size.ceil() - 1.0);
    if low > high || !inserts_at(&mut grid.clone(), axis, line, side, low)? {
        return Ok(None);
    }
    while low < high {
        let middle = ((low + high + 1.0) / 2.0).floor();
        if inserts_at(&mut grid.clone(), axis, line, side, middle)? {
            low = middle;
        } else {
            high = middle - 1.0;
        }
    }
    Ok(place(grid, low)?.then_some(low))
}

/// The px below which a drawn size counts as smaller than the size it was given: the shares of the layout are floating
/// point.
const DRAWN_SIZE_TOLERANCE: f64 = 1e-6;

/// Inserts the sidebar of `side` at `px` at the border line `line` of `axis` and keeps it only when the plane draws it
/// at `px` on `axis`. [Grid::insert_at] keeps every other card at the layout's minimum by drawing the inserted card
/// smaller than its size, so an insertion that it accepts does not by itself hold the size; one that draws the sidebar
/// smaller leaves `grid` as it was. Returns whether the sidebar stands at `px`.
fn inserts_at(grid: &mut Grid, axis: Axis, line: f64, side: &str, px: f64) -> Result<bool, String> {
    let mut trial = grid.clone();
    if trial
        .insert_at(
            axis,
            line,
            &json!({"id": side, "size": Finite::at("size", px)?}),
        )
        .is_none()
    {
        return Ok(false);
    }
    let drawn = trial
        .rect(side)
        .ok_or_else(|| format!("the inserted window sidebar {side} has no rectangle"))?;
    let extent = match axis {
        Axis::X => drawn.w,
        Axis::Y => drawn.h,
    };
    if extent < px - DRAWN_SIZE_TOLERANCE {
        return Ok(false);
    }
    *grid = trial;
    Ok(true)
}

/// The place that the order gives the sidebar of an arranged side, in lines of the grid: the axis of the side, the line of its side
/// on that axis, and its range on the other axis.
struct Place {
    axis: Axis,
    line: usize,
    from: usize,
    to: usize,
}

/// The place of the sidebar of each side of `arranged`, in that order: the line of its side on its axis, and on the other axis the
/// range from the border, or from the inner line of the sidebar of an earlier side of that axis, to the opposite border, or to the
/// inner line of such a sidebar ([fixed placement and persistence](../../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
fn arranged_places(grid: &Grid, arranged: &[String]) -> Vec<Place> {
    let last = |axis: Axis| grid.lines(axis).len().saturating_sub(1);
    arranged
        .iter()
        .enumerate()
        .map(|(index, side)| {
            let axis = axis_of(side);
            let (cross, low, high) = match axis {
                Axis::X => (Axis::Y, "top", "bottom"),
                Axis::Y => (Axis::X, "left", "right"),
            };
            let earlier = &arranged[..index];
            let card = |name: &str| {
                earlier
                    .iter()
                    .any(|side| side == name)
                    .then(|| grid.card(name))
                    .flatten()
            };
            Place {
                axis,
                line: if side == "left" || side == "top" {
                    0
                } else {
                    last(axis)
                },
                from: card(low).map_or(0, |card| card.hi(cross)),
                to: card(high).map_or(last(cross), |card| card.lo(cross)),
            }
        })
        .collect()
}

/// Whether the window sidebars of `grid` stand where the order places the sides of `arranged`, and no other window sidebar stands on
/// the plane: each is fixed, at the line of its side and across its range.
fn sidebars_arranged(grid: &Grid, arranged: &[String]) -> bool {
    let present: Vec<&str> = grid
        .cards()
        .iter()
        .filter(|card| SIDES.contains(&card.id.as_str()))
        .map(|card| card.id.as_str())
        .collect();
    if present.len() != arranged.len()
        || arranged
            .iter()
            .any(|side| !present.contains(&side.as_str()))
    {
        return false;
    }
    arranged
        .iter()
        .zip(arranged_places(grid, arranged))
        .all(|(side, place)| {
            let Some(card) = grid.card(side) else {
                return false;
            };
            let cross = match place.axis {
                Axis::X => Axis::Y,
                Axis::Y => Axis::X,
            };
            let at_side = match side.as_str() {
                "left" | "top" => card.lo(place.axis) == place.line,
                _ => card.hi(place.axis) == place.line,
            };
            card.fixed && at_side && card.lo(cross) == place.from && card.hi(cross) == place.to
        })
}

/// window_sidebars_placed returns whether the window sidebars of `grid` stand where `order` places them
/// ([verification](../../../../docs/spec/external-sidebars.md#verification)): each is fixed, stands at the border line of its side,
/// reaches along the other axis between the sidebars of earlier sides of that axis, and is drawn no larger on its axis than its saved
/// size.
pub fn window_sidebars_placed(grid: &Grid, order: &[String]) -> bool {
    let rects = grid.rects();
    let extent = |id: &str| {
        let card = grid.card(id);
        let drawn = rects
            .iter()
            .find(|(card, _)| card == id)
            .map(|(_, rect)| *rect);
        match (card.and_then(|card| card.size(axis_of(id))), drawn) {
            (Some(saved), Some(rect)) => {
                let size = match axis_of(id) {
                    Axis::X => rect.w,
                    Axis::Y => rect.h,
                };
                size <= saved + 0.5
            }
            _ => true,
        }
    };
    let places: Vec<&str> = grid
        .cards()
        .iter()
        .map(|card| card.id.as_str())
        .filter(|id| SIDES.contains(id))
        .collect();
    let arranged: Vec<String> = order
        .iter()
        .filter(|side| places.contains(&side.as_str()))
        .cloned()
        .collect();
    places.iter().all(|id| extent(id)) && sidebars_arranged(grid, &arranged)
}
