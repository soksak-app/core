//! The placement of a spec surface on gpuikit by the one layout engine ([placement](../../../docs/spec/spec-layout.md#placement), F2183),
//! the structure of spec-place.js of the page and spec_place.go of mygo. The dispatcher wraps the element that the generated drawer of
//! each node built in a [`SpecPlaced`] box by its path, a List the elements of its parts. The root [`CardSpecPlaced`] fills its seat:
//! before the window lays out, it measures each leaf by its content in a layout of its own (`layout_as_root` at max-content, and again at
//! the width of its rect when its height follows its width), solves the drawn tree with the crate natively, and gives each box the
//! absolute place of its rect relative to the box of its holder inside the border of the holder. No GPUI flex places a spec node: a box
//! is an absolute node of the size of its rect, and the element in it fills it.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Position, Style, Window, px, size,
};
use soksak_layout::{Drawn, DrawnInput, Rect, Seat};

use crate::{components::FrameLook, spec_surface::SpecDrawn};

/// SpecPlaced is the box of a drawn node or part of a spec surface at its path, around the element that its drawer built: an absolute node
/// at the rect that the engine gave the path, which the element fills. A leaf measures its content in a layout of its own for the next
/// placement.
pub struct SpecPlaced {
    path: String,
    kind: String,
    element: Option<AnyElement>,
    /// measure is, for a leaf, a second element of its drawer, which the box lays out alone to read the size of its content and never
    /// paints: GPUI lays an element out once a frame, and the element of the box is laid out at its rect.
    measure: Option<AnyElement>,
    rects: SpecRects,
}

impl SpecPlaced {
    /// new returns the box of the drawn node or part at path of kind around element, placed at the rects of the draw. The box stands in
    /// the box that drew it: the dispatcher draws the boxes of the children inside the element of their holder.
    pub fn new(path: String, kind: &str, element: AnyElement, rects: SpecRects) -> Self {
        Self {
            path,
            kind: kind.into(),
            element: Some(element),
            measure: None,
            rects,
        }
    }

    /// measured returns the box of a leaf with measure, a second element of its drawer that the box lays out alone to read its size.
    pub fn measured(mut self, measure: AnyElement) -> Self {
        self.measure = Some(measure);
        self
    }

    /// is_leaf tells whether the box of kind holds no child of the engine, so its drawer draws it a second time to measure it.
    pub fn is_leaf(kind: &str) -> bool {
        kinds().holder.get(kind) != Some(&true)
    }
}

thread_local! {
    /// HOLDERS is the path of each box of the draw under way by the path of the box that holds it: a box records the box being laid out
    /// around it as its holder, so a part of a List stands in the part that draws it.
    static HOLDING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// SpecRects is the placement of the draw of one spec surface: the rect of each path that the engine gave, the content size that each
/// leaf measured, and the seat of the root at the last frame. The boxes of the draw read it; the root solves it.
#[derive(Clone, Default)]
pub struct SpecRects(Rc<RefCell<SpecPlacement>>);

#[derive(Default)]
struct SpecPlacement {
    rects: BTreeMap<String, Rect>,
    measured: BTreeMap<String, [f32; 2]>,
    seat: Option<(f32, f32)>,
    /// origin is the window origin of the root at the last frame, and drawn the box that each path laid out there relative to it.
    origin: (f32, f32),
    drawn: BTreeMap<String, [f32; 4]>,
}

impl SpecRects {
    /// rects returns the rect of each path of the last placement, which a check reads.
    pub fn rects(&self) -> BTreeMap<String, Rect> {
        self.0.borrow().rects.clone()
    }

    /// drawn returns the box of each path that the last frame laid out, [x, y, w, h] relative to the seat, which a check compares with
    /// the rects of the engine.
    pub fn drawn(&self) -> BTreeMap<String, [f32; 4]> {
        self.0.borrow().drawn.clone()
    }
}

/// The drawn tree of the engine of the drawn nodes of a surface and the parts of its lists, as the dispatcher drew them.
fn drawn_of(nodes: &[SpecDrawn], holder: &dyn Fn(&str) -> bool) -> Vec<Drawn> {
    nodes
        .iter()
        .map(|n| Drawn {
            kind: n.kind.clone(),
            path: n.path.clone(),
            props: n.props.clone(),
            children: if holder(&n.kind) {
                drawn_of(&n.children, holder)
            } else {
                Vec::new()
            },
            windowed: n.list.is_some(),
        })
        .collect()
}

/// The kinds table of the engine as gpuikit reads it: the kinds that hold children, and the tokens that the looks name.
struct Kinds {
    holder: BTreeMap<String, bool>,
    tokens: Vec<String>,
}

fn kinds() -> &'static Kinds {
    static KINDS: std::sync::OnceLock<Kinds> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| {
        // default: the crate embeds the table that its own tests read, so it parses.
        let table: serde_json::Value =
            serde_json::from_str(soksak_layout::kinds_json()).unwrap_or_default();
        let mut holder = BTreeMap::new();
        let mut tokens = std::collections::BTreeSet::from(["bw".to_string()]);
        let mut add = |look: &serde_json::Value| {
            for key in ["gap", "minHeight", "minWidth"] {
                if let Some(name) = look.get(key).and_then(serde_json::Value::as_str) {
                    tokens.insert(name.into());
                }
            }
            for side in look
                .get("padding")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(name) = side.as_str() {
                    tokens.insert(name.into());
                }
            }
        };
        for (name, kind) in table
            .get("kinds")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flatten()
        {
            holder.insert(
                name.clone(),
                kind.get("holder").and_then(serde_json::Value::as_bool) == Some(true),
            );
            add(&kind["look"]);
            for modifier in kind
                .get("modifiers")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                add(&modifier["look"]);
            }
        }
        tokens.remove("u-0");
        Kinds {
            holder,
            tokens: tokens.into_iter().collect(),
        }
    })
}

/// The length in points of each token that the kinds table names on gpuikit: a step of the scale, a chrome length, and bw the border
/// width of the palette, each at the frame factor of look.
fn spec_lengths(look: FrameLook) -> BTreeMap<String, f32> {
    let declared = crate::declarations::declarations();
    let steps = declared.scale_steps(look.size, f32::from(look.palette.r));
    let mut lengths = BTreeMap::new();
    for name in &kinds().tokens {
        let value = if name == "bw" {
            Some(f32::from(look.palette.bw))
        } else {
            steps
                .get(name)
                .copied()
                .or_else(|| declared.chrome_number(name))
                .map(|value| value * look.frame)
        };
        if let Some(value) = value {
            lengths.insert(name.clone(), value);
        }
    }
    lengths
}

/// CardSpecPlaced is the generated root of a spec surface, placed by the engine: it fills its seat, solves the drawn tree in it before
/// its boxes lay out, and holds the boxes of the drawn roots, which stand at their rects. A seat of a new size places the tree again at
/// the next frame.
pub struct CardSpecPlaced {
    roots: Vec<AnyElement>,
    tree: Vec<SpecDrawn>,
    lengths: BTreeMap<String, f32>,
    rects: SpecRects,
}

impl CardSpecPlaced {
    /// new returns the root of a spec surface of the drawn tree tree, whose roots drew the boxes roots at rects, with the token lengths
    /// of look.
    pub fn new(
        roots: Vec<AnyElement>,
        tree: Vec<SpecDrawn>,
        look: FrameLook,
        rects: SpecRects,
    ) -> Self {
        Self {
            roots,
            tree,
            lengths: spec_lengths(look),
            rects,
        }
    }
}

impl Element for CardSpecPlaced {
    type RequestLayoutState = Vec<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Vec<AnyElement>) {
        // The tree is solved in the seat of the last frame with the sizes that the leaves measured then; the boxes then lay out at their
        // rects. The first frame has no seat and asks for the next.
        // The placement is borrowed only while the tree is solved: the boxes read it as they lay out below.
        let (seat, measured) = {
            let placement = self.rects.0.borrow();
            (placement.seat, placement.measured.clone())
        };
        match seat {
            Some((w, h)) => {
                let input = DrawnInput {
                    drawn: drawn_of(&self.tree, &|kind| kinds().holder.get(kind) == Some(&true)),
                    seat: Seat { w, h },
                    lengths: self.lengths.clone(),
                    measure: measured,
                };
                // silent: a tree that the engine refuses stands unplaced; the case tests of the engine refuse such a tree.
                if let Ok(rects) = soksak_layout::solve_drawn(&input) {
                    self.rects.0.borrow_mut().rects = rects;
                }
            }
            None => window.request_animation_frame(),
        }
        let mut roots = std::mem::take(&mut self.roots);
        let ids: Vec<LayoutId> = roots
            .iter_mut()
            .map(|root| root.request_layout(window, cx))
            .collect();
        let mut style = Style::default();
        style.size.width = gpui_kit::relative(1.).into();
        style.size.height = gpui_kit::relative(1.).into();
        (window.request_layout(style, ids, cx), roots)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        roots: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let seat = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        {
            let placement = &mut *self.rects.0.borrow_mut();
            placement.origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            placement.drawn.clear();
            if placement.seat != Some(seat) {
                placement.seat = Some(seat);
                window.request_animation_frame();
            }
        }
        for root in roots {
            root.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        roots: &mut Vec<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for root in roots {
            root.paint(window, cx);
        }
    }
}

impl Element for SpecPlaced {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        // default: a box holds the element that its drawer built until it is laid out once.
        let mut element = self
            .element
            .take()
            .unwrap_or_else(|| gpui_kit::div().into_any_element());
        // The holder of the box is the box whose layout is under way around it, the surface root for a root.
        let holder_path = HOLDING.with(|holding| holding.borrow().last().cloned());
        let (rect, holder) = {
            let placement = self.rects.0.borrow();
            let rect = placement.rects.get(&self.path).copied();
            (
                rect,
                holder_path.and_then(|path| placement.rects.get(&path).copied()),
            )
        };
        if let Some(mut measure) = self.measure.take() {
            // A leaf measures its content in a layout of its own: at max-content, and its height at the width of its rect when that is
            // less, so the next placement solves with its size.
            let natural = measure.layout_as_root(
                size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                window,
                cx,
            );
            let mut measured = [f32::from(natural.width), f32::from(natural.height)];
            if let Some(rect) = rect
                && rect.w < measured[0]
            {
                let at = measure.layout_as_root(
                    size(
                        AvailableSpace::Definite(px(rect.w)),
                        AvailableSpace::MaxContent,
                    ),
                    window,
                    cx,
                );
                measured[1] = f32::from(at.height);
            }
            let changed = self
                .rects
                .0
                .borrow_mut()
                .measured
                .insert(self.path.clone(), measured)
                != Some(measured);
            if changed {
                window.request_animation_frame();
            }
        }
        // The box is an absolute node of the size of its rect; prepaint moves it to the place of its rect in the window, relative to the
        // root of the surface, whatever wrapper of a component stands between it and its holder.
        let _ = holder;
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        if let Some(rect) = rect {
            style.size.width = px(rect.w).into();
            style.size.height = px(rect.h).into();
        }
        // The boxes of the children lay out inside the element: they stand in this box.
        HOLDING.with(|holding| holding.borrow_mut().push(self.path.clone()));
        let id = element.request_layout(window, cx);
        HOLDING.with(|holding| holding.borrow_mut().pop());
        (window.request_layout(style, [id], cx), element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The box stands at its rect relative to the root of the surface: it moves by the difference between that place and where the
        // layout of the wrappers put it, and the element in it, laid out at the size of the rect, moves with it.
        let (origin, rect) = {
            let placement = self.rects.0.borrow();
            (placement.origin, placement.rects.get(&self.path).copied())
        };
        let shift = match rect {
            Some(rect) => gpui_kit::point(
                px(origin.0 + rect.x) - bounds.origin.x,
                px(origin.1 + rect.y) - bounds.origin.y,
            ),
            None => gpui_kit::point(px(0.), px(0.)),
        };
        let at = bounds.origin + shift;
        self.rects.0.borrow_mut().drawn.insert(
            self.path.clone(),
            [
                f32::from(at.x) - origin.0,
                f32::from(at.y) - origin.1,
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ],
        );
        window.with_element_offset(shift, |window| element.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}
