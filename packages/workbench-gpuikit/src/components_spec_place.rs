//! The placement of a spec surface on gpuikit by the one layout engine ([placement](../../../docs/spec/spec-layout.md#placement), F2183),
//! the structure of spec-place.js of the page and spec_place.go of mygo. The dispatcher wraps the element that the generated drawer of
//! each node built in a [`SpecPlaced`] box by its path, a List the elements of its parts, and gives each leaf a second element that the
//! root measures. The root [`CardSpecPlaced`] fills its seat: in the prepaint that knows the size of the seat it measures the leaves by
//! their content, solves the drawn tree with the crate, measures the leaves that the engine asks for at their width, and lays out the
//! boxes at their rects in the same frame. No GPUI flex places a spec node: a box is of the size of its rect, stands at its rect from
//! the box that holds it, and the element in it fills it.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Display, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Point, Position, Style, TextStyle,
    TextStyleRefinement, Window, point, px, size,
};
use soksak_layout::{Drawn, DrawnAnswer, DrawnInput, Rect, Seat};

use crate::{
    components::FrameLook, components_spec_kinds::spec_theme_length, spec_surface::SpecDrawn,
};

/// SpecPlaced is the box of a drawn node or part of a spec surface at its path, around the element that its drawer built: an absolute node
/// at the rect that the engine gave the path, which the element fills.
pub struct SpecPlaced {
    path: String,
    element: Option<AnyElement>,
    rects: SpecRects,
}

impl SpecPlaced {
    /// new returns the box of the drawn node or part at path around element, placed at the rects of the draw.
    pub fn new(path: String, element: impl IntoElement, rects: SpecRects) -> Self {
        Self {
            path,
            element: Some(element.into_any_element()),
            rects,
        }
    }

    /// is_leaf tells whether the box of kind holds no child of the engine, so its drawer draws it a second time to measure it.
    pub fn is_leaf(kind: &str) -> bool {
        kinds().holder.get(kind) != Some(&true)
    }

    /// scrolls tells whether a box of kind can scroll its content, so it holds a [`SpecContent`].
    pub fn scrolls(kind: &str) -> bool {
        kinds().scrolls.contains(kind)
    }
}

thread_local! {
    /// DRAWING is the placement of the surface whose nodes a dispatcher draws, which the drawer of a List reads to place its parts.
    static DRAWING: RefCell<Vec<SpecRects>> = const { RefCell::new(Vec::new()) };
}

/// SpecRects is the placement of one spec surface: the leaves of the draw under way, the last input and answer of the engine, and the box
/// that each path stood at in the last frame.
#[derive(Clone, Default)]
pub struct SpecRects(Rc<RefCell<SpecPlacement>>);

/// Two handles are equal when they are the placement of one surface: a placement changes with each frame, which is no change of the model
/// that holds it.
impl PartialEq for SpecRects {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for SpecRects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpecRects")
            .field("answer", &self.0.borrow().answer)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
struct SpecPlacement {
    /// leaves holds a second element of the drawer of each leaf of the draw, which the root lays out alone to read the size of its content
    /// and never paints: GPUI lays an element out once a frame, and the element of the box is laid out at its rect.
    leaves: BTreeMap<String, AnyElement>,
    /// spaces is the height of each space of a windowed list, the height of the rows that it stands for.
    spaces: BTreeMap<String, f32>,
    /// styles is the text style that the box of each leaf inherited in the last frame, which its measure reads.
    styles: BTreeMap<String, TextStyle>,
    input: Option<DrawnInput>,
    answer: Option<Result<DrawnAnswer, String>>,
    /// holding is the boxes being prepainted, from the root to the innermost, which a box stands in.
    holding: Vec<Held>,
    /// drawn is the box that each path stood at in the last frame, relative to the seat at no scroll.
    drawn: BTreeMap<String, [f32; 4]>,
}

/// Held is a box being prepainted: its place in the window, its rect, its place from the seat and the element offset inside it.
#[derive(Clone, Copy)]
struct Held {
    at: Point<Pixels>,
    rect: Rect,
    drawn: [f32; 2],
    offset: Point<Pixels>,
}

impl SpecPlacement {
    fn rect(&self, path: &str) -> Option<Rect> {
        match &self.answer {
            Some(Ok(answer)) => answer.rects.get(path).copied(),
            _ => None,
        }
    }
}

impl SpecRects {
    /// rects returns the rect of each path of the last placement.
    pub fn rects(&self) -> BTreeMap<String, Rect> {
        match &self.0.borrow().answer {
            Some(Ok(answer)) => answer.rects.clone(),
            _ => BTreeMap::new(),
        }
    }

    /// drawn returns the box of each path that the last frame laid out, [x, y, w, h] relative to the seat at no scroll, which a check
    /// compares with the rects of the engine.
    pub fn drawn(&self) -> BTreeMap<String, [f32; 4]> {
        self.0.borrow().drawn.clone()
    }

    /// status returns the entry of the surface in the status `core.ui.layout`
    /// ([placement](../../../docs/spec/spec-layout.md#the-recorded-placement)): the last input and answer of the engine and the drawn boxes;
    /// none before the first placement.
    pub fn status(&self, surface: &str) -> Option<serde_json::Value> {
        let placement = self.0.borrow();
        let answer = match placement.answer.as_ref()? {
            Ok(answer) => serde_json::json!(answer),
            Err(error) => serde_json::json!({ "error": error }),
        };
        Some(serde_json::json!({
            "surface": surface, "input": placement.input.as_ref()?, "answer": answer, "drawn": placement.drawn,
        }))
    }

    /// drawing runs draw, the draw of the nodes of the surface, whose List drawers place their parts in this placement.
    pub fn drawing<R>(&self, draw: impl FnOnce() -> R) -> R {
        DRAWING.with(|drawing| drawing.borrow_mut().push(self.clone()));
        let out = draw();
        DRAWING.with(|drawing| drawing.borrow_mut().pop());
        out
    }

    /// current returns the placement of the draw under way, none for a draw that the engine does not place.
    pub fn current() -> Option<Self> {
        DRAWING.with(|drawing| drawing.borrow().last().cloned())
    }

    /// leaf gives the leaf at path the element measure, a second element of its drawer, to read the size of its content.
    pub fn leaf(&self, path: &str, measure: AnyElement) {
        self.0.borrow_mut().leaves.insert(path.into(), measure);
    }

    /// space gives the space of a windowed list at path its height.
    pub fn space(&self, path: &str, height: f32) {
        self.0.borrow_mut().spaces.insert(path.into(), height);
    }
}

/// The drawn tree of the engine of the drawn nodes of a surface, as the dispatcher drew them.
fn drawn_of(nodes: &[SpecDrawn]) -> Vec<Drawn> {
    nodes
        .iter()
        .map(|n| Drawn {
            kind: n.kind.clone(),
            path: n.path.clone(),
            // The props that a modifier or a length of the kinds table reads: words, numbers and flags.
            props: n
                .props
                .iter()
                .filter(|(_, value)| value.is_string() || value.is_number() || value.is_boolean())
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            children: if SpecPlaced::is_leaf(&n.kind) {
                Vec::new()
            } else {
                drawn_of(&n.children)
            },
            windowed: n.list.is_some(),
        })
        .collect()
}

/// The kinds table of the engine as gpuikit reads it: the kinds that hold children, and the tokens that the looks name.
struct Kinds {
    holder: BTreeMap<String, bool>,
    /// scrolls holds the kinds of a look or a modifier of scroll.
    scrolls: BTreeSet<String>,
    tokens: Vec<String>,
}

fn kinds() -> &'static Kinds {
    static KINDS: std::sync::OnceLock<Kinds> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| {
        // default: the crate embeds the table that its own tests read, so it parses.
        let table: serde_json::Value =
            serde_json::from_str(soksak_layout::kinds_json()).unwrap_or_default();
        let holder = table
            .get("kinds")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, kind)| {
                let holds = kind.get("holder").and_then(serde_json::Value::as_bool) == Some(true);
                (name.clone(), holds)
            })
            .collect();
        let scrolls = table
            .get("kinds")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, kind)| {
                let modifiers = kind.get("modifiers").and_then(serde_json::Value::as_array);
                std::iter::once(*kind)
                    .chain(modifiers.into_iter().flatten())
                    .any(|each| each.pointer("/look/scroll").is_some())
            })
            .map(|(name, _)| name.clone())
            .collect();
        let tokens = table
            .get("tokens")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str().map(String::from))
            .collect();
        Kinds {
            holder,
            scrolls,
            tokens,
        }
    })
}

/// The length in points of each token that the kinds table names on gpuikit: a step of the scale or a chrome length at the
/// frame factor of look, or a theme length of its palette.
pub fn spec_lengths(look: FrameLook) -> BTreeMap<String, f32> {
    let declared = crate::declarations::declarations();
    let steps = declared.scale_steps(look.size, f32::from(look.palette.r));
    let mut lengths = BTreeMap::new();
    for name in &kinds().tokens {
        let value = spec_theme_length(&look, name).map(f32::from).or_else(|| {
            steps
                .get(name)
                .copied()
                .or_else(|| declared.chrome_number(name))
                .map(|value| value * look.frame)
        });
        if let Some(value) = value {
            lengths.insert(name.clone(), value);
        }
    }
    lengths
}

/// refinement_of is the text style as the refinement that sets each field that gives a text its size.
fn refinement_of(style: TextStyle) -> TextStyleRefinement {
    TextStyleRefinement {
        font_family: Some(style.font_family),
        font_features: Some(style.font_features),
        font_fallbacks: style.font_fallbacks,
        font_size: Some(style.font_size),
        line_height: Some(style.line_height),
        font_weight: Some(style.font_weight),
        font_style: Some(style.font_style),
        white_space: Some(style.white_space),
        word_break: Some(style.word_break),
        text_overflow: style.text_overflow,
        line_clamp: style.line_clamp,
        letter_spacing: Some(style.letter_spacing),
        ..TextStyleRefinement::default()
    }
}

/// CardSpecPlaced is the generated root of a spec surface, placed by the engine: it fills its seat, solves the drawn tree in it and holds
/// the boxes of the drawn roots, which stand at their rects.
pub struct CardSpecPlaced {
    roots: Vec<AnyElement>,
    tree: Vec<SpecDrawn>,
    lengths: BTreeMap<String, f32>,
    rects: SpecRects,
    /// content tells that the root takes the height of its content, as a region in a scrolling page.
    content: bool,
}

impl CardSpecPlaced {
    /// new returns the root of a spec surface of the drawn tree tree, whose roots drew the boxes roots at rects, with the token lengths
    /// of look.
    pub fn new(
        roots: impl IntoIterator<Item = impl IntoElement>,
        tree: Vec<SpecDrawn>,
        look: FrameLook,
        rects: SpecRects,
    ) -> Self {
        Self {
            roots: roots
                .into_iter()
                .map(IntoElement::into_any_element)
                .collect(),
            tree,
            lengths: spec_lengths(look),
            rects,
            content: false,
        }
    }

    /// of_content returns the root at the width of its place and the height of its content, as a region in a scrolling page.
    pub fn of_content(mut self) -> Self {
        self.content = true;
        self
    }

    /// content_height is the height of the content in the last answer of the engine, 0 before the first one.
    fn content_height(&self) -> f32 {
        let placement = self.rects.0.borrow();
        self.tree
            .iter()
            .filter_map(|node| placement.rect(&node.path))
            .fold(0., |bottom, rect| bottom.max(rect.y + rect.h))
    }

    /// place measures the leaves of the draw and solves the tree in the seat, by the procedure of the engine: the natural box of each leaf,
    /// then the height of each leaf that the engine asks for at its width.
    fn place(&self, seat: Seat, window: &mut Window, cx: &mut App) {
        let (mut leaves, spaces, styles) = {
            let placement = &mut *self.rects.0.borrow_mut();
            (
                std::mem::take(&mut placement.leaves),
                std::mem::take(&mut placement.spaces),
                placement.styles.clone(),
            )
        };
        let mut size_of = |path: &str, width: AvailableSpace, window: &mut Window, cx: &mut App| {
            // default: the engine asks only for a leaf of the tree, which the dispatcher gave an element; another has no box.
            let Some(leaf) = leaves.get_mut(path) else {
                return [0., 0.];
            };
            let style = styles.get(path).cloned().map(refinement_of);
            let measured = window.with_text_style(style, |window| {
                leaf.layout_as_root(size(width, AvailableSpace::MaxContent), window, cx)
            });
            [f32::from(measured.width), f32::from(measured.height)]
        };
        let mut measure: BTreeMap<String, [f32; 2]> = spaces
            .into_iter()
            .map(|(path, height)| (path, [0., height]))
            .collect();
        for path in leaf_paths(&self.tree) {
            let natural = size_of(&path, AvailableSpace::MaxContent, window, cx);
            measure.insert(path, natural);
        }
        let mut input = DrawnInput {
            drawn: drawn_of(&self.tree),
            seat,
            lengths: self.lengths.clone(),
            measure,
            heights: BTreeMap::new(),
        };
        let mut answer = soksak_layout::solve_drawn(&input);
        while let Ok(DrawnAnswer { ask, .. }) = &answer
            && !ask.is_empty()
        {
            for (path, width) in ask {
                let [_, height] = size_of(path, AvailableSpace::Definite(px(*width)), window, cx);
                input.heights.insert(path.clone(), [*width, height]);
            }
            answer = soksak_layout::solve_drawn(&input);
        }
        // The refusal of a tree goes to the errors of the draw, once a text, and its boxes have no rect.
        if let Err(refusal) = &answer {
            crate::components::draw_error(format!("the layout engine of spec surfaces: {refusal}"));
        }
        let placement = &mut *self.rects.0.borrow_mut();
        placement.input = Some(input);
        placement.answer = Some(answer);
    }
}

/// leaf_paths is the path of each leaf of the engine of the drawn nodes.
fn leaf_paths(nodes: &[SpecDrawn]) -> Vec<String> {
    nodes
        .iter()
        .flat_map(|n| {
            if SpecPlaced::is_leaf(&n.kind) {
                vec![n.path.clone()]
            } else {
                leaf_paths(&n.children)
            }
        })
        .collect()
}

impl Element for CardSpecPlaced {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = gpui_kit::relative(1.).into();
        style.size.height = match self.content {
            true => px(self.content_height()).into(),
            false => gpui_kit::relative(1.).into(),
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let seat = Seat {
            w,
            h: (!self.content).then_some(h),
        };
        self.place(seat, window, cx);
        // The root of a region took the height of the last answer: a content of another height lays out again at the next frame.
        if self.content && self.content_height() != h {
            window.request_animation_frame();
        }
        {
            let placement = &mut *self.rects.0.borrow_mut();
            placement.drawn.clear();
            placement.holding = vec![Held {
                at: bounds.origin,
                rect: Rect::default(),
                drawn: [0., 0.],
                offset: bounds.origin,
            }];
        }
        let seat = size(
            AvailableSpace::Definite(bounds.size.width),
            AvailableSpace::Definite(bounds.size.height),
        );
        for root in &mut self.roots {
            root.prepaint_as_root(bounds.origin, seat, window, cx);
        }
        self.rects.0.borrow_mut().holding.clear();
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for root in &mut self.roots {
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
        let inherited = window.text_style();
        let rect = {
            let placement = &mut *self.rects.0.borrow_mut();
            // A leaf whose holder sets another text style than the last frame is measured with it in the next one.
            if placement.styles.get(&self.path) != Some(&inherited) {
                placement.styles.insert(self.path.clone(), inherited);
                window.request_animation_frame();
            }
            placement.rect(&self.path)
        };
        // The box is a grid of one cell of the size of its rect, whose item stretches on both axes, so the element fills it.
        let mut style = Style {
            position: Position::Absolute,
            display: Display::Grid,
            ..Style::default()
        };
        if let Some(rect) = rect {
            style.size.width = px(rect.w).into();
            style.size.height = px(rect.h).into();
        }
        let id = element.request_layout(window, cx);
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
        // The box stands at its rect from the box that holds it, whatever wrapper of a component stands between them, moved by the scroll
        // of that box: the element offset that came since the holder less the one inside it.
        let (held, rect) = {
            let placement = self.rects.0.borrow();
            (
                placement.holding.last().copied(),
                placement.rect(&self.path),
            )
        };
        let (Some(held), Some(rect)) = (held, rect) else {
            element.prepaint(window, cx);
            return;
        };
        let from = [rect.x - held.rect.x, rect.y - held.rect.y];
        let scrolled = window.element_offset() - held.offset;
        let at = held.at + point(px(from[0]), px(from[1])) + scrolled;
        let shift = at - bounds.origin;
        let drawn = [held.drawn[0] + from[0], held.drawn[1] + from[1]];
        self.rects.0.borrow_mut().drawn.insert(
            self.path.clone(),
            [
                drawn[0],
                drawn[1],
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ],
        );
        window.with_element_offset(shift, |window| {
            let offset = window.element_offset();
            self.rects.0.borrow_mut().holding.push(Held {
                at,
                rect,
                drawn,
                offset,
            });
            element.prepaint(window, cx);
            self.rects.0.borrow_mut().holding.pop();
        });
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

/// SpecContent is the space of the content of a box that scrolls: the boxes in it are absolute and give it no height, so this space of the
/// content height of the engine stands at its top, as the page and mygo hold one.
pub struct SpecContent {
    path: String,
    rects: SpecRects,
}

impl SpecContent {
    /// new returns the space of the content of the box at path.
    pub fn new(path: String, rects: SpecRects) -> Self {
        Self { path, rects }
    }
}

impl Element for SpecContent {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        // default: a box that the engine placed at no rect, or that does not scroll, has no content height.
        let rect = self.rects.0.borrow().rect(&self.path).unwrap_or_default();
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = px(0.).into();
        style.size.height = px((rect.content - rect.inset[1]).max(0.)).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
