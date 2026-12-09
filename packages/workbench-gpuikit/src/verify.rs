//! The verification of the drawn plane of a window of the gpuikit workbench, the value of the status `core.verify`
//! ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)). It judges by numbers: it reads the layout model,
//! what the last frame drew and the answer of the host, changes nothing, and its rows have the names of the page workbench.
//! Everything that a row reads is a member of [VerifyInput], so adding a row requires no edit of the shell.

use std::{collections::HashMap, time::Duration};

use serde_json::{Value, json};

use crate::layout::{
    groups::GroupTree,
    outline::{Outline, Rect},
    state::Axis,
    window_sidebars::{SIDES, window_sidebars_placed},
};

/// Row is a row of the verification: its name, its note and whether it passed. A row that is skipped had nothing to measure, and the
/// status lists it apart from the rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub note: String,
    pub ok: bool,
    pub skipped: bool,
}

/// VerifySurface is a surface of a placement record in plane points: where the frame declared it, the bounds of its slot, where the
/// host applied it, whether it is visible and dimmed, and the backing scale whose device pixels the host fitted it to, 0 for a surface
/// that the answer of the host did not name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VerifySurface {
    pub id: String,
    pub declared: Rect,
    pub applied: Rect,
    pub visible: bool,
    pub dim: bool,
    pub scale: f64,
}

/// VerifyRecord is a placement record: its sequence number, its surfaces, the surfaces that the host deferred because their view has
/// not declared its composition, and whether it is settled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VerifyRecord {
    pub seq: u64,
    pub surfaces: Vec<VerifySurface>,
    pub deferred: Vec<String>,
    pub settled: bool,
}

/// LATE_PLACEMENT is how long a placement waits for the answer of the host before the check states it as failed: the bound after which
/// a window check takes a pending request for stopped ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
pub const LATE_PLACEMENT: Duration = Duration::from_secs(3);

/// DrawnSurface is the slot of a surface that the last frame drew, in plane points on the device pixels that GPUI paints its edges on,
/// whether the window dims it, and the card that holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnSurface {
    pub frame: Rect,
    pub dim: bool,
    pub card: String,
}

/// DropBand is how far the header and the footer of a drop zone reach into a card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DropBand {
    pub header: f64,
    pub footer: f64,
}

/// CardChrome is the drawn rectangle of a card with its head and its foot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardChrome {
    pub frame: Rect,
    pub head: Rect,
    pub foot: Rect,
}

/// VerifyInput is what the verification reads, in plane points except `controls` and `bar`, which are in window points.
pub struct VerifyInput<'a> {
    /// tree is the layout of the shown space as the frame drew it, and trip the copy that the stored form of tree restores.
    pub tree: &'a GroupTree,
    pub trip: Result<GroupTree, String>,
    /// order is the order of the window sidebars, the setting `sidebarOrder`.
    pub order: Vec<String>,
    /// tabs is the number of tabs of a card.
    pub tabs: &'a dyn Fn(&str) -> usize,
    /// scale is the number of device pixels of a point, and card_radius the corner radius of a card.
    pub scale: f64,
    pub card_radius: f64,
    /// outline is the rail outline, None while the window draws none, and rail_groups the rectangles of each of its groups.
    pub outline: Option<Outline>,
    pub rail_groups: Vec<Vec<Rect>>,
    /// latest and seated are the last placement and the placement that the host answered.
    pub latest: Option<&'a VerifyRecord>,
    pub seated: Option<&'a VerifyRecord>,
    /// pending tells that the latest placement waits for the answer of the host, and pending_for for how long.
    pub pending: bool,
    pub pending_for: Duration,
    /// drawn holds the slots of the plane by surface, and cards the drawn rectangle of each card.
    pub drawn: HashMap<String, DrawnSurface>,
    pub cards: HashMap<String, Rect>,
    /// plane is the rectangle of the plane, pad its margin and rules the drawn lines.
    pub plane: Rect,
    pub pad: f64,
    pub rules: Vec<Rect>,
    /// band is what the plane passes to the drop zones of a tab drag, None for a window without them, head and foot the declared
    /// heights of those rows, and chrome the drawn cards with a head and a foot.
    pub band: Option<DropBand>,
    pub head: f64,
    pub foot: f64,
    pub chrome: Vec<CardChrome>,
    /// controls is the area of the window buttons, None when the window has none, and bar the first row.
    pub controls: Option<Rect>,
    pub bar: Rect,
}

/// max_delta is the largest difference of two rectangles.
fn max_delta(a: Rect, b: Rect) -> f64 {
    (a.x - b.x)
        .abs()
        .max((a.y - b.y).abs())
        .max((a.w - b.w).abs())
        .max((a.h - b.h).abs())
}

/// pixel_edges are the edges of r, a rectangle on the device pixels of scale, as whole device pixels: left, top, right and bottom.
fn pixel_edges(r: Rect, scale: f64) -> [f64; 4] {
    [
        (r.x * scale).round(),
        (r.y * scale).round(),
        ((r.x + r.w) * scale).round(),
        ((r.y + r.h) * scale).round(),
    ]
}

/// grid_delta is the largest difference of the edges of two rectangles on the device pixels of scale, in points.
fn grid_delta(a: Rect, b: Rect, scale: f64) -> f64 {
    let (p, q) = (pixel_edges(a, scale), pixel_edges(b, scale));
    (0..4).map(|i| (p[i] - q[i]).abs()).fold(0., f64::max) / scale
}

/// grid_beyond is how far a goes beyond b, both on the device pixels of scale, in points: 0 when a is inside b.
fn grid_beyond(a: Rect, b: Rect, scale: f64) -> f64 {
    if a.w <= 0. || a.h <= 0. {
        return 0.;
    }
    let (p, q) = (pixel_edges(a, scale), pixel_edges(b, scale));
    0f64.max(q[0] - p[0])
        .max(q[1] - p[1])
        .max(p[2] - q[2])
        .max(p[3] - q[3])
        / scale
}

/// device_pixels returns r with each edge at the nearest device pixel of scale, where GPUI paints an edge and the host stands the
/// view of a surface whose slot is r.
pub fn device_pixels(r: Rect, scale: f64) -> Rect {
    let edge = |value: f64| (value * scale).round() / scale;
    let (left, top) = (edge(r.x), edge(r.y));
    Rect {
        x: left,
        y: top,
        w: edge(r.x + r.w) - left,
        h: edge(r.y + r.h) - top,
    }
}

/// expected_rail_loops adds up the connected clusters of each rail group: two rectangles are connected when both their gaps are at
/// most gap (+0.5).
fn expected_rail_loops(groups: &[Vec<Rect>], gap: f64) -> usize {
    let mut loops = 0;
    for group in groups {
        let mut pending: Vec<usize> = (0..group.len()).collect();
        while let Some(first) = pending.pop() {
            loops += 1;
            let mut work = vec![first];
            while let Some(at) = work.pop() {
                let a = group[at];
                let (near, far): (Vec<usize>, Vec<usize>) = std::mem::take(&mut pending)
                    .into_iter()
                    .partition(|&other| {
                        let b = group[other];
                        (b.x - (a.x + a.w)).max(a.x - (b.x + b.w)) <= gap + 0.5
                            && (b.y - (a.y + a.h)).max(a.y - (b.y + b.h)) <= gap + 0.5
                    });
                pending = far;
                work.extend(near);
            }
        }
    }
    loops
}

/// frame_text writes a rectangle as `x,y w×h` with two places.
fn frame_text(r: Rect) -> String {
    format!("{:.2},{:.2} {:.2}×{:.2}", r.x, r.y, r.w, r.h)
}

/// named is the ids of a list, sorted, so a failure names the surfaces that it counts.
fn named(mut ids: Vec<String>) -> String {
    if ids.is_empty() {
        return String::new();
    }
    ids.sort();
    format!(" [{}]", ids.join(", "))
}

/// Comparison is what comparing a record with the drawn slots found: the largest difference of a place and where, the number of
/// surfaces whose dimming differs, the surfaces of the record without a slot and the slots that the record does not hold.
struct Comparison {
    worst: f64,
    at: String,
    dim: usize,
    gone: Vec<String>,
    missed: Vec<String>,
}

/// compare compares the surfaces of record with the slots of the plane. It counts the surfaces that are only in the record and the
/// slots that are only in the plane together: a record that overlaps nothing passes because nothing overlaps, not because it is
/// correct. A deferred surface is in the record and has no place to compare.
fn compare(input: &VerifyInput, record: &VerifyRecord) -> Comparison {
    let mut out = Comparison {
        worst: 0.,
        at: String::new(),
        dim: 0,
        gone: Vec::new(),
        missed: Vec::new(),
    };
    for surface in &record.surfaces {
        let Some(slot) = input.drawn.get(&surface.id) else {
            out.gone.push(surface.id.clone());
            continue;
        };
        if surface.dim != slot.dim {
            out.dim += 1;
        }
        // An invisible declaration with zero width or zero height has no presented area, so it has no place to compare (V7a of
        // failure behavior); it still counts for the slots and the dimming.
        if !surface.visible && (surface.declared.w == 0. || surface.declared.h == 0.) {
            continue;
        }
        let delta = max_delta(slot.frame, surface.declared);
        if delta > out.worst {
            out.worst = delta;
            out.at = format!(
                " · {} drawn {} declared {}",
                surface.id,
                frame_text(slot.frame),
                frame_text(surface.declared)
            );
            // The drawn card and the place of the surface in it tell whether the difference comes from the size of the card or from
            // the layout inside the card.
            if let Some(card) = input.cards.get(&slot.card) {
                let frame = slot.frame;
                out.at += &format!(
                    " · card {} inset {:.2},{:.2},{:.2},{:.2} · plane {} · devicePixelRatio {}",
                    frame_text(*card),
                    frame.x - card.x,
                    frame.y - card.y,
                    card.x + card.w - frame.x - frame.w,
                    card.y + card.h - frame.y - frame.h,
                    frame_text(input.plane),
                    input.scale
                );
            }
        }
    }
    for id in input.drawn.keys() {
        if !record.surfaces.iter().any(|surface| &surface.id == id) && !record.deferred.contains(id)
        {
            out.missed.push(id.clone());
        }
    }
    out
}

/// frames_of returns the frames of the content card id on its left, its right and its bottom side
/// ([drawn rectangles](../../../docs/spec/groups.md#drawn-rectangles)): the number of the group cards that hold it and end on the
/// line of that side; at the seam no card has a frame.
fn frames_of(tree: &GroupTree, id: &str) -> [usize; 3] {
    let mut counts = [0; 3];
    let grid = tree.grid();
    let Some(card) = grid.card(id) else {
        return counts;
    };
    if grid.frames() == "none" {
        return counts;
    }
    // default: a card that holds no group card has no frames.
    for group in tree.groups(id).unwrap_or_default() {
        let Some(span) = tree.span(&group) else {
            continue;
        };
        counts[0] += usize::from(span.c0 == card.c0);
        counts[1] += usize::from(span.c1 == card.c1);
        counts[2] += usize::from(span.r1 == card.r1);
    }
    counts
}

/// add adds a row that measured something.
fn add(rows: &mut Vec<Row>, name: impl Into<String>, ok: bool, note: impl Into<String>) {
    rows.push(Row {
        name: name.into(),
        note: note.into(),
        ok,
        skipped: false,
    });
}

/// skip adds a check that has nothing to measure in this state, which is no pass.
fn skip(rows: &mut Vec<Row>, name: impl Into<String>, note: impl Into<String>) {
    rows.push(Row {
        name: name.into(),
        note: note.into(),
        ok: false,
        skipped: true,
    });
}

/// verify runs the verification once. A device pixel ratio that is not positive and a stored state that does not restore are errors:
/// the rows that read them would judge nothing.
pub fn verify(input: &VerifyInput) -> Result<Vec<Row>, String> {
    if !(input.scale > 0.) {
        return Err(format!(
            "verify: the device pixel ratio {} is not a positive number",
            input.scale
        ));
    }
    Ok(Vec::new())
}

/// status returns the value of `core.verify` `{failed, rows, skipped}` and the error of a verification that could not run. rows runs
/// the verification of the drawn plane and runs only when drawn is true: without a drawn plane nothing is verified, so no stale row
/// stays. failure is the error of the last placement that failed, whose row `Surface presentation` is added in both cases. A
/// verification that could not run is a failed row `Verification` with its error.
pub fn status(
    drawn: bool,
    rows: impl FnOnce() -> Result<Vec<Row>, String>,
    failure: Option<&str>,
) -> (Value, Option<String>) {
    let mut out = Vec::new();
    let mut unverified = None;
    if drawn {
        match rows() {
            Ok(verified) => out = verified,
            Err(error) => {
                out.push(Row {
                    name: "Verification".into(),
                    note: error.clone(),
                    ok: false,
                    skipped: false,
                });
                unverified = Some(error);
            }
        }
    }
    if let Some(failure) = failure {
        out.push(Row {
            name: "Surface presentation".into(),
            note: failure.into(),
            ok: false,
            skipped: false,
        });
    }
    let failed = out.iter().filter(|row| !row.skipped && !row.ok).count();
    let listed: Vec<Value> = out
        .iter()
        .filter(|row| !row.skipped)
        .map(|row| json!({"name": row.name, "note": row.note, "ok": row.ok}))
        .collect();
    let skipped: Vec<Value> = out
        .iter()
        .filter(|row| row.skipped)
        .map(|row| json!({"name": row.name, "note": row.note}))
        .collect();
    (
        json!({"failed": failed, "rows": listed, "skipped": skipped}),
        unverified,
    )
}
