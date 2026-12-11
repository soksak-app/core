//! The value of `core.verify` for the plane of a window of the gpuikit workbench
//! ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)). A frame computes nothing: a read verifies the
//! plane that the last frame drew, from the slots that the frame recorded ([surfaces](crate::surfaces)), the elements of the cards
//! that the binder kept and the placement of the lines of that frame with the answer of the host
//! ([native views](../../../docs/spec/hosts.md#native-views)).

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Instant};

use gpui_kit::{Bounds, Pixels, Size};
use serde_json::Value;

use crate::{
    binder::Binder,
    cards,
    layout::{card_data, outline::Rect},
    placement::Held,
    shell::{Model, Screen},
    surfaces::{Slot, SurfaceSlots},
    verify::{self, DrawnSurface, Row, VerifyInput, VerifyRecord, VerifySurface},
};

/// Verifying is what the window keeps for its verification: the slots of its frames, the record of the latest placement and the
/// record that the host answered, both in window points, when the running placement began, None while none runs, the area of the
/// window buttons that the last preparation answered, the failure of the last placement that failed, and the lines that the reads
/// of the verification said.
pub struct Verifying {
    pub slots: Rc<SurfaceSlots>,
    pub latest: Option<VerifyRecord>,
    pub seated: Option<VerifyRecord>,
    pub since: Option<Instant>,
    pub controls: Option<Rect>,
    pub failure: Option<String>,
    sequence: u64,
    said: RefCell<Said>,
}

/// Said is the text of the last line that a verification of the drawn plane said and the lines that wait for their record, each
/// with whether it failed ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
#[derive(Default)]
struct Said {
    last: String,
    waiting: Vec<(bool, String)>,
}

/// rect_of returns the rectangle `{x, y, w, h}` of value, None for a value of another form.
fn rect_of(value: &Value) -> Option<Rect> {
    Some(Rect {
        x: value.get("x")?.as_f64()?,
        y: value.get("y")?.as_f64()?,
        w: value.get("w")?.as_f64()?,
        h: value.get("h")?.as_f64()?,
    })
}

/// points returns bounds as a rectangle of points.
fn points(bounds: Bounds<Pixels>) -> Rect {
    Rect {
        x: f64::from(f32::from(bounds.origin.x)),
        y: f64::from(f32::from(bounds.origin.y)),
        w: f64::from(f32::from(bounds.size.width)),
        h: f64::from(f32::from(bounds.size.height)),
    }
}

/// in_plane returns r, a rectangle of the window, in the coordinates of the plane at origin.
fn in_plane(r: Rect, origin: Rect) -> Rect {
    Rect {
        x: r.x - origin.x,
        y: r.y - origin.y,
        ..r
    }
}

impl Verifying {
    /// new returns the verification of a window whose frames record their slots into slots.
    pub fn new(slots: Rc<SurfaceSlots>) -> Self {
        Self {
            slots,
            latest: None,
            seated: None,
            since: None,
            controls: None,
            failure: None,
            sequence: 0,
            said: RefCell::default(),
        }
    }

    /// say keeps line, the text of a verification of the drawn plane with whether it failed, for its record when it differs from the
    /// last line said: an unchanged line is written once.
    fn say(&self, line: (bool, String)) {
        let mut said = self.said.borrow_mut();
        if said.last != line.1 {
            said.last.clone_from(&line.1);
            said.waiting.push(line);
        }
    }

    /// take_lines returns the lines that the reads said since the last call, in order, each with whether it failed.
    pub fn take_lines(&self) -> Vec<(bool, String)> {
        std::mem::take(&mut self.said.borrow_mut().waiting)
    }

    /// placing records the placement that starts for slots, the lines of a frame, with held, what the host holds after the request:
    /// each slot of the request with the rectangle that the request carried for it, its visibility and its dimming. A slot that the
    /// request leaves out, as the view of a tab whose origin is refused, is no surface of the record.
    pub fn placing(&mut self, slots: &[Slot], held: &Held) {
        self.sequence += 1;
        let surfaces = slots
            .iter()
            .filter_map(|slot| {
                let id = slot.surface.as_ref();
                let entry = held.surfaces.iter().find(|entry| entry["id"] == id)?;
                Some(VerifySurface {
                    id: id.to_string(),
                    // The declared rectangle is the one that the request carried, which the host fits.
                    declared: rect_of(entry)?,
                    applied: Rect::default(),
                    visible: entry["visible"] == true,
                    dim: entry["dim"] == true,
                    scale: 0.,
                })
            })
            .collect();
        self.latest = Some(VerifyRecord {
            seq: self.sequence,
            surfaces,
            deferred: Vec::new(),
            settled: true,
        });
        self.since = Some(Instant::now());
    }

    /// placed ends the running placement with its end: the preparation that the host answered for a request that the host presented,
    /// None for a placement that sent no request, or the failure of the placement. The answer seats the latest record: each surface
    /// that a visible placement of the answer names stands where the host applied it on the device pixels of the scale of that
    /// placement, a surface that an invisible placement names is invisible, and a surface that the answer does not name stays unseated,
    /// which V7b names. The answer also gives the area of the window buttons (`chrome.controls`), whose x + w updates `controls_width`
    /// when buttons are present. A failed placement keeps its record unanswered, so the rows that read the placement stay skipped, and states its failure.
    pub fn placed(
        &mut self,
        end: &Result<Option<Value>, String>,
        controls_width: &mut f32,
    ) {
        self.since = None;
        let prepared = match end {
            Err(error) => {
                self.failure = Some(error.clone());
                return;
            }
            Ok(None) => return,
            Ok(Some(prepared)) => prepared,
        };
        self.failure = None;
        if let Some(controls) = prepared.pointer("/chrome/controls").and_then(rect_of) {
            self.controls = Some(controls);
        }
        if let Some(controls) = prepared.pointer("/chrome/controls").and_then(rect_of)
            && controls.w > 0.0
        {
            // `core.chrome.controlsWidth` follows the controls area in each preparation, like the page and mygo.
            // (docs/spec/hosts.md#window-buttons)
            *controls_width = (controls.x + controls.w) as f32;
        }
        let Some(mut record) = self.latest.clone() else {
            return;
        };
        let placements = prepared["placements"]
            .as_array()
            .cloned()
            // default: an answer without placements names no surface.
            .unwrap_or_default();
        record.deferred = prepared["deferred"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        for placement in &placements {
            let Some(surface) = record
                .surfaces
                .iter_mut()
                .find(|surface| placement["id"] == surface.id.as_str())
            else {
                continue;
            };
            if placement["visible"] != true {
                surface.visible = false;
                continue;
            }
            // default: a placement without its rectangle or its scale stands nowhere and on no grid, which V7b states.
            surface.applied = rect_of(placement).unwrap_or_default();
            // default: a placement without its scale stands on no grid, which V7b states.
            surface.scale = placement["scale"].as_f64().unwrap_or_default();
        }
        self.seated = Some(record);
    }
}

/// verify_status returns the value of `core.verify` for the window that shows model, whose elements record into binder: null before
/// the window presented its first frame, and else the rows of the plane that the last frame drew, none while the window draws no
/// plane, as while the project home or the settings tab stands in front of it, with the failure of the last placement.
pub fn verify_status(model: &Model, binder: &Binder, verifying: &Verifying) -> Value {
    if !model.window_view.presented {
        return Value::Null;
    }
    let plane = cards::drawn_plane(binder).filter(|_| model.screen() == Screen::Work);
    let (value, _) = verify::status(
        plane.is_some(),
        // default: rows run only while the last frame drew the plane.
        || {
            plane.map_or(Ok(Vec::new()), |plane| {
                rows(model, binder, plane, verifying)
            })
        },
        verifying.failure.as_deref(),
    );
    // A read that verified the drawn plane says its line; a state without a drawn plane says nothing and keeps the last line.
    // silent: status always makes the rows that line reads.
    if plane.is_some()
        && let Some(line) = verify::line(&value)
    {
        verifying.say(line);
    }
    value
}

/// rows runs the verification of the plane that the last frame drew at plane, in window points.
fn rows(
    model: &Model,
    binder: &Binder,
    plane: Bounds<Pixels>,
    verifying: &Verifying,
) -> Result<Vec<Row>, String> {
    let Some(project) = model.opened() else {
        return Ok(Vec::new());
    };
    let Some(applied) = model.look()? else {
        return Ok(Vec::new());
    };
    let size: Size<Pixels> = plane.size;
    let tree = match cards::space_tree(project, applied.gap, size) {
        None => return Ok(Vec::new()),
        Some(tree) => tree.map_err(|error| format!("{}: {error}", project.title))?,
    };
    let trip = cards::layout_tree(&tree.stored(), applied.gap, size);
    let palette = applied.palette()?;
    let scale = f64::from(model.window_view.scale);
    let origin = points(plane);
    let grid = tree.grid();
    let focused = project
        .active_space()
        .and_then(|space| space["layout"]["focusedId"].as_str());
    let dims = model.applied("dim").0 == Value::Bool(true);
    let sidebars = model.drawn_sidebars(Some(size))?;
    // The card that holds a slot: the card of its tab, or of the tab of its overlay, or the card or the window sidebar of its section.
    let card_of = |id: &str| -> Option<String> {
        let tab = model.overlay_parts(id).map_or(id, |(tab, _)| tab);
        let held = grid.cards().iter().find(|card| {
            card.data.as_ref().is_some_and(|data| {
                card_data::tabs_of(data)
                    .iter()
                    .any(|entry| entry["id"].as_str() == Some(tab))
            })
        });
        if let Some(card) = held {
            return Some(card.id.clone());
        }
        let sidebar = sidebars.iter().find(|sidebar| {
            sidebar
                .sections
                .iter()
                .any(|section| section.surface_id == id)
        })?;
        match sidebar.window {
            true => Some(sidebar.sidebar.clone()),
            false => sidebar.card.clone(),
        }
    };
    let mut drawn = HashMap::new();
    for slot in verifying.slots.lines() {
        let id = slot.surface.to_string();
        // default: a slot of no card is held by none, which no drawn card bounds.
        let card = card_of(&id).unwrap_or_default();
        // A section surface is never dimmed, as its placement states it.
        let section = sidebars.iter().any(|sidebar| {
            sidebar
                .sections
                .iter()
                .any(|section| section.surface_id == id)
        });
        drawn.insert(
            id,
            DrawnSurface {
                frame: in_plane(points(slot.applied()), origin),
                dim: dims && !section && focused != Some(card.as_str()),
                card,
            },
        );
    }
    let mut boxes = HashMap::new();
    for card in grid.cards() {
        if let Some(bounds) = binder.reported_bounds("core.card", &card.id) {
            boxes.insert(card.id.clone(), in_plane(points(bounds), origin));
        }
    }
    let record = |record: &VerifyRecord| VerifyRecord {
        surfaces: record
            .surfaces
            .iter()
            .map(|surface| VerifySurface {
                declared: in_plane(surface.declared, origin),
                applied: in_plane(surface.applied, origin),
                ..surface.clone()
            })
            .collect(),
        ..record.clone()
    };
    let latest = verifying.latest.as_ref().map(record);
    let seated = verifying.seated.as_ref().map(record);
    let pending = match (&latest, &seated) {
        (Some(latest), Some(seated)) => latest.seq > seated.seq,
        (Some(_), None) => true,
        _ => false,
    };
    let seam = applied.gap == 0.;
    let fullscreen = model.fullscreen.as_deref().filter(|id| tree.holds(id));
    let place = model.applied("fullRule").0;
    // default: a value that is not a choice of the setting draws no virtual stretch.
    let place = place.as_str().unwrap_or("none");
    // The drawn lines: every stretch that the plane draws in one of its two layers.
    let rules = match seam && fullscreen.is_none() {
        true => cards::plane_rules(&tree)
            .into_iter()
            .filter(|stretch| {
                cards::rule_drawn(stretch.r#virtual, place, false)
                    || cards::rule_drawn(stretch.r#virtual, place, true)
            })
            .map(|stretch| stretch.rect)
            .collect(),
        false => Vec::new(),
    };
    let tabs = |id: &str| {
        grid.card(id)
            .and_then(|card| card.data.as_ref())
            .map_or(0, |data| card_data::tabs_of(data).len())
    };
    // default: the first row of a window that drew no chrome bar has no height, so no button stands in it.
    let bar = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.chrome.bar")
        .and_then(|element| element.bounds)
        .map_or(Rect::default(), points);
    let input = VerifyInput {
        tree: &tree,
        trip,
        order: model.window_sidebar_order(),
        tabs: &tabs,
        scale,
        card_radius: applied.radius.into(),
        outline: None,
        rail_groups: Vec::new(),
        latest: latest.as_ref(),
        seated: seated.as_ref(),
        pending,
        pending_for: verifying
            .since
            .map(|since| since.elapsed())
            // default: a placement that does not run has waited for no time.
            .unwrap_or_default(),
        drawn,
        cards: boxes,
        plane: Rect {
            x: 0.,
            y: 0.,
            w: origin.w,
            h: origin.h,
        },
        pad: (f64::from(applied.stage_inset(&palette)) - f64::from(f32::from(palette.bw))).max(0.),
        rules,
        band: None,
        head: 0.,
        foot: 0.,
        chrome: Vec::new(),
        controls: verifying.controls,
        bar,
    };
    verify::verify(&input)
}
