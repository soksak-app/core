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

/// fitted_inward returns r fitted inward to the device pixels of scale, as the host fits the rectangle of a surface
/// ([native surfaces](../../../docs/spec/native-surfaces.md)): the left and top edges move to the next device pixel and the right and
/// bottom edges to the previous one, and each side stays at least one device pixel. An edge on a device pixel stays there: the frame
/// requests a slot on the device pixels of the window, and its plane points carry the remainders of the subtraction of the plane
/// origin, which are no part of a device pixel.
pub fn fitted_inward(r: Rect, scale: f64) -> Rect {
    const REMAINDER: f64 = 1e-6;
    let step = 1. / scale;
    let next = |value: f64| (value * scale - REMAINDER).ceil() / scale;
    let previous = |value: f64| (value * scale + REMAINDER).floor() / scale;
    let (left, top) = (next(r.x), next(r.y));
    Rect {
        x: left,
        y: top,
        w: (previous(r.x + r.w) - left).max(step),
        h: (previous(r.y + r.h) - top).max(step),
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
    let tree = input.tree;
    let grid = tree.grid();
    let cards = grid.cards();
    let boxes: HashMap<String, Rect> = grid.rects().into_iter().collect();
    let rects: Vec<Rect> = cards
        .iter()
        // default: a card of the grid has a rectangle in the rectangles of the grid.
        .map(|card| boxes.get(&card.id).copied().unwrap_or_default())
        .collect();
    let mut rows = Vec::new();

    // V0: the rail outline has one loop for each connected cluster of each rail group, and its corners are cut straight only for
    // square cards.
    let rail_rects: usize = input.rail_groups.iter().map(Vec::len).sum();
    match &input.outline {
        Some(outline) if !input.rail_groups.is_empty() || !outline.loops.is_empty() => {
            let expected = expected_rail_loops(&input.rail_groups, grid.gap());
            let sharp = if input.card_radius == 0. {
                outline.corners
            } else {
                0
            };
            add(
                &mut rows,
                "V0 레일 외곽선",
                outline.sharp == sharp && outline.loops.len() == expected,
                format!(
                    "{}/{expected}개 루프 · {}개 연결 묶음 · {rail_rects}개 사각형",
                    outline.loops.len(),
                    input.rail_groups.len()
                ),
            );
        }
        _ => skip(&mut rows, "V0 레일 외곽선", "레일이 없다"),
    }

    // V1: cards that read the same line have exactly the same boundary. A card with other frames or other heads on that side reads
    // another boundary, so the edges are kept apart by them. The far side of a card is x + w, so two cards that end on one line can
    // differ in the last bit of that addition, and the check allows only as much as tells that from a misaligned layout.
    const ULP: f64 = 1e-9;
    let (mut drift, mut shared) = (0f64, 0usize);
    for axis in [Axis::X, Axis::Y] {
        let lines = grid.lines(axis).len();
        for line in 1..lines.saturating_sub(1) {
            let mut edges: HashMap<String, Vec<f64>> = HashMap::new();
            for (card, r) in cards.iter().zip(&rects) {
                let frames = frames_of(tree, &card.id);
                let (start, end) = match axis {
                    Axis::X => (r.x, r.x + r.w),
                    Axis::Y => (r.y, r.y + r.h),
                };
                let (low, high) = match axis {
                    Axis::X => (frames[0].to_string(), frames[1].to_string()),
                    Axis::Y => (
                        // default: a card of the grid has heads above it in the grid.
                        grid.heads_above(&card.id).unwrap_or_default().to_string(),
                        frames[2].to_string(),
                    ),
                };
                if card.hi(axis) == line {
                    edges.entry(format!("end {high}")).or_default().push(end);
                }
                if card.lo(axis) == line {
                    edges.entry(format!("start {low}")).or_default().push(start);
                }
            }
            for values in edges.values().filter(|values| values.len() > 1) {
                let most = values.iter().copied().fold(f64::MIN, f64::max);
                let least = values.iter().copied().fold(f64::MAX, f64::min);
                drift = drift.max(most - least);
                shared += 1;
            }
        }
    }
    if shared == 0 {
        skip(
            &mut rows,
            "V1 공유 경계 편차 == 0",
            "경계를 함께 쓰는 카드가 없다",
        );
    } else {
        add(
            &mut rows,
            "V1 공유 경계 편차 == 0",
            drift <= ULP,
            format!("최대 {drift:.1e}px · 허용 {ULP:.0e}px · 경계 {shared}개"),
        );
    }

    // V2: the sum of the slot boxes covers the plane. A card that lost its place in a plane too small is what the library does, so
    // only a card with a negative side violates the rule; such cards cancel each other in the sum, so they are counted.
    let position = |axis: Axis, line: usize| grid.boundary_pos(axis, line as f64);
    let area: f64 = cards
        .iter()
        .map(|card| {
            (position(Axis::X, card.c1) - position(Axis::X, card.c0))
                * (position(Axis::Y, card.r1) - position(Axis::Y, card.r0))
        })
        .sum();
    let inverted = rects.iter().filter(|r| r.w < 0. || r.h < 0.).count();
    let want = grid.width() * grid.height();
    let mut note = format!("Δ {:.1}px²", area - want);
    if inverted > 0 {
        note += &format!(" · 뒤집힌 카드 {inverted}장");
    }
    add(
        &mut rows,
        "V2 판이 빈틈없이 덮임",
        (area - want).abs() < 2. && inverted == 0,
        note,
    );

    // V3: the gap is exactly gap only while the plane has room; a card drawn without sides or gaps that the plane shrinks are the
    // layout of a plane too small, so then the gap only must not be wider.
    let (mut worst, mut overlap) = (f64::INFINITY, 0usize);
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let dx = (b.x - (a.x + a.w)).max(a.x - (b.x + b.w));
            let dy = (b.y - (a.y + a.h)).max(a.y - (b.y + b.h));
            if dx < -0.01 && dy < -0.01 {
                overlap += 1;
                continue;
            }
            worst = worst.min(dx.max(dy));
        }
    }
    let squeezed = rects.iter().any(|r| r.w <= 0. || r.h <= 0.);
    let gap = grid.gap();
    let name = format!("V3 겹침 0 · 통로 {gap}px");
    if overlap == 0 && worst.is_infinite() {
        skip(&mut rows, name, "카드가 하나뿐이다");
    } else {
        let gap_ok = match squeezed {
            true => worst <= gap + 0.5,
            false => (worst - gap).abs() < 0.5,
        };
        let note = match overlap {
            0 if squeezed => format!("최소 {worst:.1}px · 판이 좁아 통로가 줄었다"),
            0 => format!("최소 {worst:.1}px"),
            pairs => format!("겹침 {pairs}쌍"),
        };
        add(&mut rows, name, overlap == 0 && gap_ok, note);
    }

    // V4: capturing the state and restoring it gives the same state. Each frame reads the stored layout of the space, so if they
    // differ the layout changes just by being drawn again. The copy is rebuilt apart, so the live plane does not change.
    let trip = input
        .trip
        .as_ref()
        .map_err(|error| format!("verify: the captured state does not restore: {error}"))?;
    let mut rebuilt = 0f64;
    for (id, was) in trip.grid().rects() {
        rebuilt = match boxes.get(&id) {
            Some(now) => rebuilt.max(max_delta(was, *now)),
            None => f64::INFINITY,
        };
        if rebuilt.is_infinite() {
            break;
        }
    }
    let smallest = rects
        .iter()
        .flat_map(|r| [r.w, r.h])
        .fold(f64::INFINITY, f64::min);
    add(
        &mut rows,
        "V4 담았다 되돌리면 그대로",
        rebuilt == 0.,
        format!("사본 {rebuilt:.4}px · 그려진 최소 변 {smallest:.0}px"),
    );

    // V6: every open card but the last one closes.
    let open: Vec<&str> = cards
        .iter()
        .filter(|card| !card.fixed)
        .map(|card| card.id.as_str())
        .collect();
    if open.len() <= 1 {
        skip(
            &mut rows,
            "V6 마지막 하나 빼고 전부 닫힌다",
            "열린 카드가 하나뿐이다",
        );
    } else {
        let closable = open.iter().filter(|id| grid.can_close(id)).count();
        add(
            &mut rows,
            "V6 마지막 하나 빼고 전부 닫힌다",
            closable == open.len(),
            format!("{closable}/{}", open.len()),
        );
    }

    // V7a: the latest placement holds the surfaces that the plane draws, at the places where it draws them.
    const PENDING: &str = "host placement pending";
    const V7A: &str = "V7a element − declared == 0";
    match input.latest {
        None => skip(&mut rows, V7A, "아직 커밋 없음"),
        Some(latest) if input.pending && input.pending_for >= LATE_PLACEMENT => add(
            &mut rows,
            V7A,
            false,
            format!(
                "host placement unanswered for {} ms (seq {})",
                input.pending_for.as_millis(),
                latest.seq
            ),
        ),
        Some(_) if input.pending => skip(&mut rows, V7A, PENDING),
        Some(latest) if latest.surfaces.is_empty() && input.drawn.is_empty() => {
            skip(&mut rows, V7A, "커밋에도 판에도 표면이 없다")
        }
        Some(latest) => {
            let found = compare(input, latest);
            let deferred: Vec<String> = latest
                .deferred
                .iter()
                .filter(|id| input.drawn.contains_key(*id))
                .cloned()
                .collect();
            let seated = input
                .seated
                .map_or("none".to_string(), |seated| seated.seq.to_string());
            add(
                &mut rows,
                V7A,
                found.gone.is_empty()
                    && found.missed.is_empty()
                    && found.worst < 0.5
                    && found.dim == 0,
                format!(
                    "최대 {:.2}px · 커밋에 없는 표면 {}{} · 사라진 표면 {}{} · 미룬 표면 {}{} · 흐림이 다른 표면 {} · 0이 아니면 커밋이 뒤처진 것 (seq {}, seated {seated}, pending {}){}",
                    found.worst,
                    found.missed.len(),
                    named(found.missed.clone()),
                    found.gone.len(),
                    named(found.gone.clone()),
                    deferred.len(),
                    named(deferred.clone()),
                    found.dim,
                    latest.seq,
                    input.pending,
                    found.at
                ),
            );
        }
    }

    skip(
        &mut rows,
        "V7c 미리 게시한 자리 == 그려진 자리",
        "이 창은 자리를 미리 게시하지 않는다",
    );

    // V7b: the host fits the rectangle that the request carried inward to the device pixels of the scale that seats it, so the applied
    // rectangle is compared with exactly that fit. The frame requests each slot on the device pixels nearest its edges, so the fit
    // changes a request only on a seat of another scale. Each rectangle is judged on the grid of the scale that the host seated it on, in whole device pixels, and a seat
    // of a scale other than that of the window is named: it is off the device pixels of the window until the next placement.
    let (mut land, mut escaped, mut landed, mut landed_at) = (0f64, 0f64, 0usize, String::new());
    let (mut elsewhere, mut unseated) = (Vec::new(), Vec::new());
    if let Some(seated) = input.seated {
        for surface in &seated.surfaces {
            if !surface.visible || surface.declared.w < 1. || surface.declared.h < 1. {
                continue;
            }
            landed += 1;
            // A surface that the answer of the host did not name has no seat and stands on no grid.
            let seat = surface.scale;
            if !(seat > 0.) {
                unseated.push(surface.id.clone());
                continue;
            }
            let standing = fitted_inward(surface.declared, seat);
            let delta = grid_delta(standing, surface.applied, seat);
            if delta > land {
                landed_at = format!(
                    " · {} declared {} applied {}",
                    surface.id,
                    frame_text(surface.declared),
                    frame_text(surface.applied)
                );
            }
            land = land.max(delta);
            escaped = escaped.max(grid_beyond(surface.applied, standing, seat));
            if seat != input.scale {
                elsewhere.push(format!("{} seated at {seat}", surface.id));
            }
        }
    }
    match input.seated {
        Some(seated) if landed > 0 => {
            let state = if seated.settled {
                "정지"
            } else {
                "갱신 중"
            };
            let seats = match elsewhere.is_empty() {
                true => String::new(),
                false => format!(" ({}, display {})", elsewhere.join(", "), input.scale),
            };
            add(
                &mut rows,
                "V7b applied == declared",
                escaped == 0. && land == 0. && elsewhere.is_empty() && unseated.is_empty(),
                format!(
                    "밖으로 {escaped:.2}px · 차이 {land:.2}px · 다른 scale 에 놓인 표면 {}{seats} · 답 없는 표면 {}{} · {state} (seq {}){landed_at}",
                    elsewhere.len(),
                    unseated.len(),
                    named(unseated.clone()),
                    seated.seq
                ),
            );
        }
        _ => skip(&mut rows, "V7b applied == declared", "아직 답 없음"),
    }

    skip(
        &mut rows,
        "V8 뷰가 transform 을 안 쓴다",
        "이 창의 카드에는 transform 이 없다",
    );

    // V9: a stroke of the outline that passes inside a card is covered there by the native surface of the card.
    let (mut on_card, mut samples) = (0usize, 0usize);
    for points in input.outline.iter().flat_map(|outline| &outline.loops) {
        for (i, a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            let steps = ((b.x - a.x).hypot(b.y - a.y) / 6.).ceil().max(1.) as usize;
            for step in 0..=steps {
                samples += 1;
                let part = step as f64 / steps as f64;
                let (x, y) = (a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part);
                if input.cards.values().any(|r| {
                    x > r.x + 2. && x < r.x + r.w - 2. && y > r.y + 2. && y < r.y + r.h - 2.
                }) {
                    on_card += 1;
                }
            }
        }
    }
    if samples == 0 {
        skip(
            &mut rows,
            "V9 레일 획이 카드 안을 안 지난다",
            "레일 획이 없다",
        );
    } else {
        add(
            &mut rows,
            "V9 레일 획이 카드 안을 안 지난다",
            on_card == 0,
            format!("표본 {samples}점 중 {on_card}점 침범"),
        );
    }

    // V10: a native surface is not clipped by its card, so a surface larger than the card is drawn outside it. It is measured where the
    // host seated each surface: the latest record holds no applied rectangle until the answer of the host seats it.
    let (mut escape, mut standing) = (0f64, 0usize);
    for surface in input.seated.iter().flat_map(|seated| &seated.surfaces) {
        let card = input
            .drawn
            .get(&surface.id)
            .and_then(|slot| input.cards.get(&slot.card));
        let (true, Some(card)) = (surface.visible, card) else {
            continue;
        };
        standing += 1;
        let a = surface.applied;
        escape = escape
            .max(card.x - a.x)
            .max(a.x + a.w - (card.x + card.w))
            .max(card.y - a.y)
            .max(a.y + a.h - (card.y + card.h));
    }
    const V10: &str = "V10 표면이 카드를 안 뚫는다";
    if input.pending {
        skip(&mut rows, V10, PENDING);
    } else if standing == 0 {
        skip(&mut rows, V10, "카드 안에 보이는 표면이 없다");
    } else {
        add(
            &mut rows,
            V10,
            escape <= 0.,
            format!("최대 {:.2}px · 표면 {standing}개", escape.max(0.)),
        );
    }

    // R: a line continues from the edge of the plane to the border outside it and no further. It is measured only when the plane has
    // the size that the cards were drawn at: until then the lines are of the earlier size.
    let (painted_width, painted_height) = input.cards.values().fold((0f64, 0f64), |(w, h), r| {
        (w.max(r.x + r.w), h.max(r.y + r.h))
    });
    let laid =
        (input.plane.w - painted_width).abs() < 0.5 && (input.plane.h - painted_height).abs() < 0.5;
    let (mut past, mut lines) = (0f64, 0usize);
    for rule in &input.rules {
        // A line that is not drawn has size 0 and coordinate 0, which would count as going out by the whole plane.
        if rule.w == 0. && rule.h == 0. {
            continue;
        }
        lines += 1;
        let plane = input.plane;
        past = past
            .max(plane.x - rule.x)
            .max(rule.x + rule.w - (plane.x + plane.w))
            .max(plane.y - rule.y)
            .max(rule.y + rule.h - (plane.y + plane.h));
    }
    const R: &str = "R 선은 판 밖으로 여백까지만 나간다";
    if input.pending {
        skip(&mut rows, R, PENDING);
    } else if !laid {
        skip(&mut rows, R, "판이 아직 새 크기로 그려지지 않았다");
    } else if lines == 0 {
        skip(&mut rows, R, "그려진 선이 없다");
    } else {
        add(
            &mut rows,
            R,
            past <= input.pad + 0.01,
            format!("최대 {past:.2}px · 여백 {:.2}px", input.pad),
        );
    }

    // D: the header and the footer of a drop zone end where the drawn head and foot end. A card too low to hold both rows shrinks
    // them, so its drawn rows are not a target to measure.
    const D: &str = "D 드롭 구획이 그려진 머리·발에서 끝난다";
    match input.band {
        None => skip(&mut rows, D, "이 창은 탭 드롭 구획이 없다"),
        Some(band) => {
            let (mut off, mut banded) = (0f64, 0usize);
            for card in &input.chrome {
                if card.head.h < input.head - 0.01 || card.foot.h < input.foot - 0.01 {
                    continue;
                }
                off = off
                    .max((card.head.y + card.head.h - card.frame.y - band.header).abs())
                    .max((card.frame.y + card.frame.h - card.foot.y - band.footer).abs());
                banded += 1;
            }
            if banded == 0 {
                skip(&mut rows, D, "머리와 발을 온전히 담은 카드가 없다");
            } else {
                add(
                    &mut rows,
                    D,
                    off < 0.01,
                    format!(
                        "최대 {off:.2}px · 카드 {banded}장 · 머리 {:.1}px · 발 {:.1}px",
                        band.header, band.footer
                    ),
                );
            }
        }
    }

    // T5: an empty card remains only where the layout cannot close it, such as the last content card.
    let is_place = |id: &str| SIDES.contains(&id);
    let empty = cards
        .iter()
        .filter(|card| {
            !is_place(&card.id)
                && (input.tabs)(&card.id) == 0
                && tree.clone().close(&card.id).is_ok()
        })
        .count();
    add(
        &mut rows,
        "T5 빈 카드 0",
        empty == 0,
        format!("{}/{} 카드가 내용을 가짐", cards.len() - empty, cards.len()),
    );

    // P: every window sidebar stands where the order places it.
    let places = cards.iter().filter(|card| is_place(&card.id)).count();
    if places == 0 {
        skip(&mut rows, "P 자리는 카드다", "창 사이드바가 없다");
    } else {
        add(
            &mut rows,
            "P 자리는 카드다",
            window_sidebars_placed(grid, &input.order),
            format!(
                "{places}개 창 사이드바 · 순서대로 가장자리 · 앞선 변 사이의 범위 · 저장 크기 상한"
            ),
        );
    }

    // W: the buttons stand at the vertical center of the first row. In full screen the window moves them out of the row, so there is
    // nothing to compare, and AppKit aligns them to device pixels, so an odd remainder differs by one pixel.
    const W: &str = "W 창 단추는 첫 행 가운데";
    match input.controls {
        Some(controls) if controls.y + controls.h <= input.bar.y + input.bar.h => {
            let bar = input.bar;
            let above = controls.y - bar.y;
            let below = bar.y + bar.h - (controls.y + controls.h);
            let pixel = 1. / input.scale;
            add(
                &mut rows,
                W,
                (above - below).abs() <= pixel,
                format!(
                    "행 {:.1}px · 단추 {:.1}px · 위 {above:.1} 아래 {below:.1} · device pixel {pixel:.2}px",
                    bar.h, controls.h
                ),
            );
        }
        _ => skip(&mut rows, W, "창 단추가 첫 행에 없다"),
    }
    Ok(rows)
}

/// line returns the text of the record of a verification whose `core.verify` value is value, which follows the place `verify`
/// ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)), and whether it failed: `<n> pass`, or
/// `<n> fail — <name> (<note>) · …` with each failed row in order. None for a value without its rows, which status never makes.
pub fn line(value: &Value) -> Option<(bool, String)> {
    let rows = value.get("rows")?.as_array()?;
    let mut failed = Vec::new();
    for row in rows {
        if row.get("ok")?.as_bool()? {
            continue;
        }
        let (name, note) = (row.get("name")?.as_str()?, row.get("note")?.as_str()?);
        failed.push(format!("{name} ({note})"));
    }
    Some(match failed.is_empty() {
        true => (false, format!("{} pass", rows.len())),
        false => (
            true,
            format!("{} fail — {}", failed.len(), failed.join(" · ")),
        ),
    })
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
