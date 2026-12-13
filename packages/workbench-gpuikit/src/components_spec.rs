//! The drawing half of the spec surface renderer ([spec surface renderer](../../../docs/spec/spec-renderer.md)): the dispatcher that
//! draws each resolved node of the shadow tree (spec_surface.rs) with the generated component of its kind, the readings of a node for
//! the generated drawers, the text widgets with their suggestion lists, the clocks and the windowed lists. It builds elements, so it is
//! a component file of the component set; the shadow tree draws nothing.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, ElementId, Entity, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::{
        ElementExt,
        input::{InputBaseState, InputEvent, InputModeKind, InputState, TextareaState},
        slider::{SliderEvent, SliderState},
    },
    div, point, px,
};
use serde_json::Value;

use crate::binder::Press;
use crate::components::FrameLook;
use crate::components_controls::{Choice, SelectOption};
use crate::components_spec_kinds::spec_token;
use crate::components_spec_place::{SpecContent, SpecPlaced, SpecRects};
use crate::spec_surface::{SpecDrawn, word};

/// SpecDrawer draws a resolved node with the generated component of its kind, with the drawn children of the node. It is a type of the
/// component set, so no file exports an alias of a GPUI closure; it calls as the closure that it holds.
#[derive(Clone)]
pub struct SpecDrawer(Rc<SpecDraw>);

type SpecDraw = dyn Fn(&SpecDrawn, Vec<AnyElement>, &mut Window, &mut App) -> AnyElement;

impl SpecDrawer {
    /// new returns the drawer that draws a node by draw.
    pub fn new(
        draw: impl Fn(&SpecDrawn, Vec<AnyElement>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self(Rc::new(draw))
    }
}

impl std::ops::Deref for SpecDrawer {
    type Target = SpecDraw;

    fn deref(&self) -> &SpecDraw {
        &*self.0
    }
}

/// SpecDispatcher draws each resolved node by its kind. The kinds come from its sources: the generated code of the app and, for a
/// plugin installed at run time, the plan interpreter. A kind of no source is a gap, reported once, and draws nothing.
pub struct SpecDispatcher {
    host: String,
    report: Rc<dyn Fn(String)>,
    kinds: HashMap<String, SpecDrawer>,
    gaps: RefCell<BTreeSet<String>>,
    /// rects is the placement of the surface that the dispatcher draws, whose boxes it wraps each drawn node in
    /// ([placement](../../../docs/spec/spec-layout.md#placement)); none draws the nodes unplaced.
    rects: Option<SpecRects>,
}

impl SpecDispatcher {
    /// new returns the dispatcher of host with the kinds of sources; report receives the error of each gap.
    pub fn new(
        host: &str,
        report: Rc<dyn Fn(String)>,
        sources: Vec<BTreeMap<String, SpecDrawer>>,
    ) -> Self {
        let kinds = sources.into_iter().flatten().collect();
        Self {
            host: host.into(),
            report,
            kinds,
            gaps: RefCell::default(),
            rects: None,
        }
    }

    /// placed returns the dispatcher that wraps each drawn node in a box that the layout engine places at rects.
    pub fn placed(mut self, rects: SpecRects) -> Self {
        self.rects = Some(rects);
        self
    }

    /// drawer_of returns the drawer of kind, or records kind as a gap of surface.
    pub fn drawer_of(&self, surface: &str, kind: &str) -> Option<SpecDrawer> {
        if let Some(draw) = self.kinds.get(kind) {
            return Some(draw.clone());
        }
        if self.gaps.borrow_mut().insert(kind.into()) {
            (self.report)(format!(
                "ui {surface}: kind {kind} has no component in {}",
                self.host
            ));
        }
        None
    }

    /// gaps are the kinds that no source drew, sorted.
    pub fn gaps(&self) -> Vec<String> {
        self.gaps.borrow().iter().cloned().collect()
    }

    /// draw draws nodes of surface, each with the drawer of its kind and its children inside it.
    pub fn draw(
        &self,
        surface: &str,
        nodes: &[SpecDrawn],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        match self.rects.clone() {
            Some(rects) => rects.drawing(|| self.draw_nodes(surface, nodes, window, cx)),
            None => self.draw_nodes(surface, nodes, window, cx),
        }
    }

    fn draw_nodes(
        &self,
        surface: &str,
        nodes: &[SpecDrawn],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        nodes
            .iter()
            .filter_map(|node| {
                let draw = self.drawer_of(surface, &node.kind)?;
                let mut children = self.draw_nodes(surface, &node.children, window, cx);
                // A windowed list scrolls in its scroll part, which holds the space of its content (spec_list).
                if let Some(rects) = &self.rects
                    && node.list.is_none()
                    && SpecPlaced::scrolls(&node.kind)
                {
                    children.push(
                        SpecContent::new(node.path.clone(), rects.clone()).into_any_element(),
                    );
                }
                let element = draw(node, children, window, cx);
                // The box of the drawn node, which the layout engine places at its rect; a leaf is drawn a second time, which the root
                // lays out alone to read the size of its content. A windowed list placed its parts itself.
                Some(match &self.rects {
                    Some(rects) if node.list.is_none() => {
                        if SpecPlaced::is_leaf(&node.kind) {
                            rects.leaf(&node.path, draw(node, Vec::new(), window, cx));
                        }
                        SpecPlaced::new(node.path.clone(), element, rects.clone())
                            .into_any_element()
                    }
                    _ => element,
                })
            })
            .collect()
    }
}

// The readings of a resolved node for the generated drawers (components_spec_kinds.rs): each reads one prop or one event of the node. A prop
// that is missing or of another shape reads as the zero of its type, as a param that the caller leaves out.

/// SpecPress runs the event of a drawn node by its element name, its row item and the event name, with the chosen value of a select. A
/// text widget reports through it too: "draft" with its text, "Enter", "Shift+Enter" or "Mod+Enter" for its keys and "blur"
/// (spec_input).
/// It is a type of the component set, so no file exports an alias of a GPUI closure; it calls as the closure that it holds.
#[derive(Clone)]
pub struct SpecPress(Rc<SpecRun>);

type SpecRun = dyn Fn(&str, &str, &str, Option<SharedString>, &mut Window, &mut App);

impl SpecPress {
    /// new returns the press that runs the event of a node by run.
    pub fn new(
        run: impl Fn(&str, &str, &str, Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(Rc::new(run))
    }
}

impl std::ops::Deref for SpecPress {
    type Target = SpecRun;

    fn deref(&self) -> &SpecRun {
        &*self.0
    }
}

/// spec_text is the text of the prop of n: a string, or the JSON text of a number or a boolean.
pub fn spec_text(n: &SpecDrawn, prop: &str) -> String {
    n.props.get(prop).and_then(word).unwrap_or_default() // default: a missing or non-word text prop draws the empty text
}

/// spec_name is the element name of the part prop of n: the name of n, a dot and prop; none when n has no name.
pub fn spec_name(n: &SpecDrawn, prop: &str) -> String {
    if n.expose.is_empty() {
        return String::new();
    }
    format!("{}.{prop}", n.expose)
}

/// spec_flag is the boolean prop of n.
pub fn spec_flag(n: &SpecDrawn, prop: &str) -> bool {
    n.props.get(prop).and_then(Value::as_bool).unwrap_or(false) // default: a missing flag prop is off, as the spec declares
}

/// spec_choices is the options prop of n: each option an object {value, text, icon, count, disabled}, or a word that is its value and its text.
pub fn spec_choices(n: &SpecDrawn, prop: &str) -> Vec<Choice> {
    let Some(options) = n.props.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .map(|option| match option.as_object() {
            Some(object) => Choice {
                value: object
                    .get("value")
                    .and_then(word)
                    .unwrap_or_default() // default: an option without a word value has the empty value
                    .into(),
                text: object
                    .get("text")
                    .or_else(|| object.get("label"))
                    .and_then(word)
                    .unwrap_or_default() // default: an option without a word label shows the empty label
                    .into(),
                icon: object.get("icon").and_then(word).map(SharedString::from),
                count: object
                    .get("count")
                    .and_then(Value::as_u64)
                    .map(|count| count as usize),
                disabled: object
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false), // default: an option without the disabled flag is enabled
            },
            None => {
                let text: SharedString = word(option).unwrap_or_default().into(); // default: an option that is no word shows the empty text
                Choice {
                    value: text.clone(),
                    text,
                    icon: None,
                    count: None,
                    disabled: false,
                }
            }
        })
        .collect()
}

/// spec_now is the value prop of n, none when the prop is missing or null.
pub fn spec_now(n: &SpecDrawn, prop: &str) -> Option<String> {
    n.props
        .get(prop)
        .filter(|value| !value.is_null())
        .and_then(word)
}

/// spec_fraction is the fraction prop of n, none when it is no number.
pub fn spec_fraction(n: &SpecDrawn, prop: &str) -> Option<f32> {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        .map(|fraction| fraction as f32)
}

/// spec_count is the whole number prop of n, none while the prop is missing or no whole number of 0 or more.
pub fn spec_count(n: &SpecDrawn, prop: &str) -> Option<u32> {
    n.props
        .get(prop)
        .and_then(Value::as_u64)
        .and_then(|count| u32::try_from(count).ok()) // silent: a count beyond u32 is no whole number of the prop, so none
}

/// SpecInput is the input state of the text widget of a drawn node, the draft that it last took from the surface and the subscription
/// that reports its events.
pub struct SpecInput<M: InputModeKind> {
    state: Entity<InputBaseState<M>>,
    seen: Rc<RefCell<String>>,
    /// open tells whether the suggestion list of the widget shows, so its keys go to the list.
    open: Rc<Cell<bool>>,
    _subscription: Subscription,
    _keys: Subscription,
}

/// SpecSlider is the slider state of a range of a drawn node: the state of the range, and the value of the drag that has not ended.
pub struct SpecSlider {
    state: Entity<SliderState>,
    dragged: Rc<Cell<Option<i64>>>,
    _subscription: Subscription,
}

/// spec_slider is the slider state of the range of n, which the window keeps under the drawn path of n. It takes its bounds min and max,
/// its step (1 when the node gives none) and its value from the number props of n. While no drag runs, it follows the value of the node; the
/// release of a drag reports the released value through press as the event "press" with the value as text
/// (docs/spec/components/controls.json, controlsSliderRange).
pub fn spec_slider(
    press: &SpecPress,
    n: &SpecDrawn,
    min: &str,
    max: &str,
    step: &str,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SliderState> {
    let (min, max, value) = (
        spec_number(n, min),
        spec_number(n, max),
        spec_number(n, value),
    );
    // A step that the node gives no positive number for is 1, the step of the range without a step.
    let step = match spec_number(n, step) {
        step if step > 0.0 => step,
        _ => 1.0,
    };
    let slider = window.use_keyed_state(
        ElementId::Name(format!("spec-slider/{}", n.path).into()),
        cx,
        move |window, cx| {
            let state = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(value)
            });
            let dragged: Rc<Cell<Option<i64>>> = Rc::default();
            let subscription = cx.subscribe_in(&state, window, {
                let (press, expose, item, dragged) = (
                    press.clone(),
                    n.expose.clone(),
                    n.item.clone(),
                    dragged.clone(),
                );
                move |_, _, event: &SliderEvent, window, cx| match event {
                    SliderEvent::Change(moved) => dragged.set(Some(moved.end().round() as i64)),
                    SliderEvent::Release(released) => {
                        dragged.set(None);
                        let text: SharedString = released.end().round().to_string().into();
                        press(&expose, &item, "press", Some(text), window, cx);
                    }
                }
            });
            SpecSlider {
                state,
                dragged,
                _subscription: subscription,
            }
        },
    );
    let (state, dragged) = {
        let slider = slider.read(cx);
        (slider.state.clone(), slider.dragged.get())
    };
    if dragged.is_none() && state.read(cx).value().end() != value {
        state.update(cx, |state, cx| state.set_value(value, window, cx));
    }
    state
}

/// spec_number is the number prop of n as a float, 0 when the node gives none.
pub fn spec_number(n: &SpecDrawn, prop: &str) -> f32 {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        // default: a node without the number prop gives 0, as the doc comment states.
        .unwrap_or_default() as f32
}

/// spec_input is the input state of the text widget of n, which the window keeps under the drawn path of n: it shows the text prop
/// placeholder while it is empty and grows from the rows of n to its maxRows (docs/spec/spec-renderer.md#generic-kinds). Through press
/// it reports each change of its text as the event "draft" with the text, an Enter as "Enter", "Shift+Enter" or "Mod+Enter" (none
/// during a composition), and the loss of the focus as "blur"; the host sets the draft, commits by commit_key or on blur, and clears
/// the draft after a commit that ran. A draft that the surface changed, as a commit that cleared it, replaces the text.
pub fn spec_input(
    press: &SpecPress,
    n: &SpecDrawn,
    placeholder: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    spec_input_of(press, n, placeholder, InputState::new, window, cx)
}

/// spec_textarea is the input state of the text widget of n as spec_input is, in the multi-line Textarea of gpui-base, which wraps its
/// text and grows with it from the count prop rows of n to its count prop most (docs/spec/spec-renderer.md#generic-kinds, F2150.1): a
/// node of no rows is one row high, and a most below the rows is the rows.
pub fn spec_textarea(
    press: &SpecPress,
    n: &SpecDrawn,
    placeholder: &str,
    rows: &str,
    most: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextareaState> {
    // default: a text area without a rows count shows one line, as a textarea of the page.
    let rows = spec_count(n, rows).unwrap_or(1).max(1) as usize;
    // default: a text area without a most count grows to no more lines than its rows count.
    let most = (spec_count(n, most).unwrap_or(0) as usize).max(rows);
    spec_input_of(
        press,
        n,
        placeholder,
        move |window, cx| TextareaState::new(window, cx).auto_grow(rows, most),
        window,
        cx,
    )
}

/// spec_input_of is the input state of the text widget of n that make creates, kept and reported as spec_input states.
fn spec_input_of<M: InputModeKind>(
    press: &SpecPress,
    n: &SpecDrawn,
    placeholder: &str,
    make: impl FnOnce(&mut Window, &mut Context<InputBaseState<M>>) -> InputBaseState<M> + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputBaseState<M>> {
    let hint = spec_text(n, placeholder);
    let draft = n.draft.clone();
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    let input = window.use_keyed_state(
        // The state belongs to the element and its row: the path of a row is its index, which another row takes when a row goes.
        ElementId::Name(format!("spec-input/{}/{}/{}", n.path, n.expose, n.item).into()),
        cx,
        move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = make(window, cx).submit_on_enter(true).placeholder(hint);
                state.set_value(draft.clone(), window, cx);
                state
            });
            let seen = Rc::new(RefCell::new(draft));
            // The keys of the open suggestion list go to the list before the bindings of the input see them: GPUI dispatches the
            // actions of the bindings (Enter, MoveUp, MoveDown, Escape, IndentInline) before any key listener of an element, so only an
            // interceptor that stops the keystroke keeps them from the input (docs/spec/spec-renderer.md#generic-kinds).
            let open = Rc::new(Cell::new(false));
            let keys = {
                let (press, expose, item, open) =
                    (press.clone(), expose.clone(), item.clone(), open.clone());
                let (focus, input) = (state.read(cx).focus_handle(cx), state.downgrade());
                cx.intercept_keystrokes(move |event, window, cx| {
                    let Some(name) = SPEC_SUGGEST_KEYS
                        .iter()
                        .find(|(key, _)| *key == event.keystroke.key)
                        .map(|(_, name)| *name)
                    else {
                        return;
                    };
                    let composing = input
                        .upgrade()
                        .is_some_and(|input| input.read(cx).is_composing());
                    if !open.get()
                        || event.keystroke.modifiers.modified()
                        || composing
                        || !focus.is_focused(window)
                    {
                        return;
                    }
                    press(&expose, &item, name, None, window, cx);
                    cx.stop_propagation();
                })
            };
            let subscription = cx.subscribe_in(&state, window, {
                let seen = seen.clone();
                move |_, state, event: &InputEvent, window, cx| {
                    let (text, composing) = {
                        let state = state.read(cx);
                        (state.value(), state.is_composing())
                    };
                    match event {
                        InputEvent::Change => {
                            if *seen.borrow() != text.as_ref() {
                                seen.replace(text.to_string());
                                press(&expose, &item, "draft", Some(text.clone()), window, cx);
                            }
                            // The caret, in code points, at which the suggestion list of the widget shows.
                            let cursor = state.read(cx).cursor().min(text.len());
                            let caret = text[..cursor].chars().count().to_string();
                            press(&expose, &item, "caret", Some(caret.into()), window, cx);
                        }
                        InputEvent::PressEnter { secondary, shift } if !composing => {
                            let key = match (*shift, *secondary) {
                                (true, _) => "Shift+Enter",
                                (false, true) => "Mod+Enter",
                                (false, false) => "Enter",
                            };
                            press(&expose, &item, key, None, window, cx);
                        }
                        InputEvent::Blur => press(&expose, &item, "blur", None, window, cx),
                        _ => {}
                    }
                }
            });
            SpecInput {
                state,
                seen,
                open,
                _subscription: subscription,
                _keys: keys,
            }
        },
    );
    let (state, seen) = {
        let input = input.read(cx);
        input.open.set(
            n.suggestion
                .as_ref()
                .is_some_and(|shown| !shown.rows.is_empty()),
        );
        (input.state.clone(), input.seen.clone())
    };
    if *seen.borrow() != n.draft {
        seen.replace(n.draft.clone());
        let (draft, caret) = (n.draft.clone(), n.caret);
        state.update(cx, |state, cx| {
            state.set_value(draft.clone(), window, cx);
            // The caret that the answer of a suggestion gave, in code points, as a UTF-8 offset.
            if let Some(caret) = caret {
                let at = draft
                    .char_indices()
                    .nth(caret)
                    .map_or(draft.len(), |(at, _)| at);
                state.set_selected_range(at..at, cx);
            }
        });
    }
    state
}

/// spec_suggest_name is the element name of the rows of the suggestion list of the text widget n, `<expose>.suggest`; none for a node of
/// no name.
pub fn spec_suggest_name(n: &SpecDrawn) -> String {
    if n.expose.is_empty() {
        String::new()
    } else {
        format!("{}.suggest", n.expose)
    }
}

/// SPEC_SUGGEST_KEYS are the keys that an open suggestion list takes, by the name of GPUI and the name of the surface.
const SPEC_SUGGEST_KEYS: [(&str, &str); 5] = [
    ("down", "ArrowDown"),
    ("up", "ArrowUp"),
    ("escape", "Escape"),
    ("enter", "Enter"),
    ("tab", "Tab"),
];

/// spec_suggest_field draws field, the text input of n, with the suggestion list of its surface (docs/spec/spec-renderer.md#generic-kinds):
/// while n holds an open suggestion, children are the drawn nodes of its rows, which list, the generated suggestion list, shows
/// against the bounds of the field. While it is open, the arrows, Escape, Enter and Tab of no modifier are its keys: press reports each
/// by its name ("ArrowDown", "ArrowUp", "Escape", "Enter", "Tab") and the field does not see it; a press of a row reports "pick" and the
/// pointer over another row "mark", each with the key of the row. The host runs them through suggest_key, suggest_pick and
/// suggest_mark, and the answer of a command through suggested.
#[allow(clippy::too_many_arguments)]
pub fn spec_suggest_field(
    press: &SpecPress,
    n: &SpecDrawn,
    _look: FrameLook,
    children: Vec<AnyElement>,
    field: AnyElement,
    window: &mut Window,
    cx: &mut App,
    list: impl FnOnce(
        SharedString,
        Bounds<Pixels>,
        Vec<(SharedString, AnyElement)>,
    ) -> crate::components_generic::GenericSuggest,
) -> AnyElement {
    let id = format!("spec-suggest/{}", n.path);
    // The bounds of the field and of the caret of its input at the last prepaint, in window points: the list stands at the caret, as wide
    // as the field from it, or at the field while the input has drawn no caret. The input is the one that the field of n keeps.
    let bounds = window.use_keyed_state(ElementId::Name(id.clone().into()), cx, |_, _| {
        None::<(Bounds<Pixels>, Option<Bounds<Pixels>>)>
    });
    let input = spec_textarea(press, n, "hint", "rows", "maxRows", window, cx);
    let anchor = bounds.read(cx).map(|(field, caret)| match caret {
        Some(caret) => Bounds {
            origin: caret.origin,
            size: gpui_kit::size(
                (field.right() - caret.origin.x).max(px(0.)),
                caret.size.height,
            ),
        },
        None => field,
    });
    let open = n.suggestion.as_ref().filter(|shown| !shown.rows.is_empty());
    let shown = open.zip(anchor).map(|(shown, anchor)| {
        // The drawn nodes of the rows follow one another in children.
        let mut children = children.into_iter();
        let rows = shown
            .rows
            .iter()
            .map(|row| {
                let content = div()
                    .flex()
                    .items_center()
                    .children(children.by_ref().take(row.nodes.len()))
                    .into_any_element();
                (SharedString::from(row.key.clone()), content)
            })
            .collect();
        let (pick, mark) = (press.clone(), press.clone());
        let (expose, item) = (n.expose.clone(), n.item.clone());
        let (to, at) = (expose.clone(), item.clone());
        list(id.clone().into(), anchor, rows)
            .mark(shown.mark.clone().map(SharedString::from))
            .on_pick(move |key, window, cx| {
                pick(&expose, &item, "pick", Some(key.clone()), window, cx)
            })
            .on_hover(move |key, window, cx| mark(&to, &at, "mark", Some(key.clone()), window, cx))
    });
    // The keys of the open list reach it through the interceptor of spec_input.
    div()
        .relative()
        .w_full()
        .child(field)
        .children(shown)
        .on_prepaint(move |placed, _, cx| {
            let caret = input
                .read(cx)
                .prepaint_caret_geometry()
                .map(|geometry| geometry.cursor_bounds());
            if *bounds.read(cx) != Some((placed, caret)) {
                bounds.update(cx, |bounds, cx| {
                    *bounds = Some((placed, caret));
                    cx.notify();
                });
            }
        })
        .into_any_element()
}

/// spec_length is the required length prop of n in pixels; the mount refuses a node without it, so the reader never stands a length in.
pub fn spec_length(n: &SpecDrawn, prop: &str) -> Pixels {
    px(n.props
        .get(prop)
        .and_then(Value::as_f64)
        .unwrap_or_default() as f32) // default: the mount refuses a node without the length, so this is never read
}

/// spec_length_or is the length prop of n in pixels. A missing length reads fallback, the default of the spec param (bw for the top
/// line of a status bar).
pub fn spec_length_or(n: &SpecDrawn, prop: &str, fallback: Pixels) -> Pixels {
    match n.props.get(prop).and_then(Value::as_f64) {
        Some(length) => px(length as f32),
        None => fallback,
    }
}

/// spec_text_or is the text prop of n, or fallback, the default of its spec param, when the prop is missing or null.
pub fn spec_text_or(n: &SpecDrawn, prop: &str, fallback: &str) -> String {
    spec_now(n, prop).unwrap_or_else(|| fallback.to_string()) // default: a missing text prop takes the fallback the caller names
}

/// spec_optional_text is the text prop of n, none when the prop is missing or null.
pub fn spec_optional_text(n: &SpecDrawn, prop: &str) -> Option<SharedString> {
    spec_now(n, prop).map(SharedString::from)
}

/// spec_depth is the depth prop of n, a count of levels; a missing or negative one is 0.
pub fn spec_depth(n: &SpecDrawn, prop: &str) -> u32 {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        .map_or(0, |depth| depth.max(0.) as u32)
}

/// spec_select_options is the options prop of n as the options of a select: each a value, its text and its hint.
pub fn spec_select_options(n: &SpecDrawn, prop: &str) -> Vec<SelectOption> {
    let Some(options) = n.props.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .map(|option| match option.as_object() {
            Some(object) => SelectOption {
                value: object
                    .get("value")
                    .and_then(word)
                    .unwrap_or_default() // default: an option without a word value has the empty value
                    .into(),
                text: object
                    .get("text")
                    .or_else(|| object.get("label"))
                    .and_then(word)
                    .unwrap_or_default() // default: an option without a word label shows the empty label
                    .into(),
                hint: object.get("hint").and_then(word).map(SharedString::from),
            },
            None => {
                let word: SharedString = word(option).unwrap_or_default().into(); // default: an option that is no word shows the empty text
                SelectOption {
                    value: word.clone(),
                    text: word,
                    hint: None,
                }
            }
        })
        .collect()
}

/// SpecLength is one axis of a size parameter of the spec: px, the content (null, which the layout gives) or the fill of the room that
/// the holder leaves on that axis (docs/spec/host-parity.md#components-from-one-spec).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpecLength {
    Px(f32),
    Content,
    Fill,
}

impl SpecLength {
    /// px is the px length of the axis, or None for the content and the fill, which the box does not set.
    pub fn px(self) -> Option<Pixels> {
        match self {
            SpecLength::Px(value) => Some(px(value)),
            SpecLength::Content | SpecLength::Fill => None,
        }
    }
}

/// spec_axis reads one axis of the size prop of n: a number is px, a string fill is the fill, and null or a missing axis is the content.
fn spec_axis(n: &SpecDrawn, prop: &str, at: usize) -> SpecLength {
    match n
        .props
        .get(prop)
        .and_then(Value::as_array)
        .and_then(|size| size.get(at))
    {
        Some(value) if value.as_str() == Some("fill") => SpecLength::Fill,
        Some(value) => value
            .as_f64()
            .map_or(SpecLength::Content, |value| SpecLength::Px(value as f32)),
        None => SpecLength::Content,
    }
}

/// spec_size is the size prop of n, an array [width, height] of an axis per SpecLength.
pub fn spec_size(n: &SpecDrawn, prop: &str) -> (SpecLength, SpecLength) {
    (spec_axis(n, prop, 0), spec_axis(n, prop, 1))
}

/// spec_color is the color of the theme token that the required color prop of n names. The mount refuses a literal that names no token
/// and the apply a token of the state that names none, so the reader never stands a color in.
pub fn spec_color(look: &FrameLook, n: &SpecDrawn, prop: &str) -> Rgba {
    spec_token(look, &spec_text_or(n, prop, "")).unwrap_or_default() // default: a color prop naming no token is refused at mount, so never drawn
}

/// spec_color_or is the color of the theme token that the color prop of n names; a missing color prop names fallback, the default
/// token of its spec param.
pub fn spec_color_or(look: &FrameLook, n: &SpecDrawn, prop: &str, fallback: &str) -> Rgba {
    spec_token(look, &spec_text_or(n, prop, fallback)).unwrap_or_default() // default: a color prop naming no token is refused at mount, so never drawn
}

/// spec_press is the press of the event of n, which runs it through press.
pub fn spec_press(press: &SpecPress, n: &SpecDrawn, event: &'static str) -> Press {
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    Rc::new(move |window, cx| press(&expose, &item, event, None, window, cx))
}

/// spec_choose is the handler of a chosen value of n, which runs its select event through press with the value.
/// It is the on_choose of a select: each chosen value gives the press that runs with the window and the app.
pub fn spec_choose(press: &SpecPress, n: &SpecDrawn) -> impl Fn(&SharedString) -> Press + 'static {
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    move |value: &SharedString| -> Press {
        let (press, expose, item, value) =
            (press.clone(), expose.clone(), item.clone(), value.clone());
        Rc::new(move |window, cx| press(&expose, &item, "select", Some(value.clone()), window, cx))
    }
}

/// spec_elapsed is the label of the time ms since a start: 5s, 1m 5s, 1h 2m
/// ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)).
pub fn spec_elapsed(ms: i64) -> String {
    let seconds = (ms / 1000).max(0);
    if seconds < 60 {
        return format!("{seconds}s");
    }
    if seconds < 3600 {
        return format!("{}m {}s", seconds / 60, seconds % 60);
    }
    format!("{}h {}m", seconds / 3600, seconds / 60 % 60)
}

/// spec_local_offset is the offset of the local time of the system at the clock ms, in minutes east of UTC.
pub fn spec_local_offset(ms: i64) -> i64 {
    jiff::Timestamp::from_millisecond(ms)
        .map(|at| i64::from(jiff::tz::TimeZone::system().to_offset(at).seconds()) / 60)
        .unwrap_or(0) // default: a clock outside the range of jiff is drawn at UTC
}

/// SPEC_MONTHS are the English names of the months of a date label.
const SPEC_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// spec_civil is the year, the month 1-12 and the day of the month of the day days since 1970-01-01 (the civil calendar).
fn spec_civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// spec_days is the days since 1970-01-01 of January 1 of year.
fn spec_days(year: i64) -> i64 {
    let y = year - 1;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    // March 1 of year - 1 counted as the civil algorithm counts it, then the 306 days to January 1 of year.
    let doe = yoe * 365 + yoe / 4 - yoe / 100;
    era * 146_097 + doe - 719_468 + 306
}

/// spec_time_label is the label of a clock time at, in the local time of offset, against the clock now (C199 of the room): HH:mm on the
/// day of now, the date before it on another day of its year (Dec 7 23:59, month 12 day 7 23:59) and with the year on another year (Jan 2,
/// 2025 08:00, year 2025 month 1 day 2 08:00), in Korean for a lang of ko; and the clock of the next change of the label, none for none.
fn spec_time_label(
    at: i64,
    now: i64,
    lang: &str,
    offset: &dyn Fn(i64) -> i64,
) -> (String, Option<i64>) {
    const DAY: i64 = 86_400_000;
    let local = at + offset(at) * 60_000;
    let shifted = now + offset(now) * 60_000;
    let (year, month, date) = spec_civil(local.div_euclid(DAY));
    let (today_year, _, _) = spec_civil(shifted.div_euclid(DAY));
    let minutes = local.rem_euclid(DAY) / 60_000;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let korean = lang.starts_with("ko");
    if local.div_euclid(DAY) == shifted.div_euclid(DAY) {
        // The label changes at the next local midnight, where the day of now ends.
        return (
            clock,
            Some(shifted.div_euclid(DAY) * DAY + DAY - offset(now) * 60_000),
        );
    }
    let name = SPEC_MONTHS[(month - 1) as usize];
    if year == today_year {
        let new_year = spec_days(year + 1) * DAY;
        let next = Some(new_year - offset(new_year) * 60_000);
        return match korean {
            true => (format!("{month}월 {date}일 {clock}"), next),
            false => (format!("{name} {date} {clock}"), next),
        };
    }
    match korean {
        true => (format!("{year}년 {month}월 {date}일 {clock}"), None),
        false => (format!("{name} {date}, {year} {clock}"), None),
    }
}

/// spec_elapsed_label is the text of the ElapsedText node n at the frame clock now, in milliseconds, in the local time of the system
/// (spec_elapsed_label_at).
pub fn spec_elapsed_label(n: &SpecDrawn, now: u64) -> (String, Option<u64>) {
    spec_elapsed_label_at(n, now, &spec_local_offset)
}

/// spec_elapsed_label_at is the text of the ElapsedText node n at the frame clock now, in milliseconds: its prefix and the label of the
/// time since its start, and the clock of the next change of the label, at which the host draws its next frame; none for a node of no
/// start, which draws only its prefix. A node of the form time draws the time since its start for an hour and then the clock time of
/// its start (spec_time_label) in the local time of offset ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)).
pub fn spec_elapsed_label_at(
    n: &SpecDrawn,
    now: u64,
    offset: &dyn Fn(i64) -> i64,
) -> (String, Option<u64>) {
    let prefix = spec_text(n, "prefix");
    let Some(start) = n.props.get("start").and_then(Value::as_f64) else {
        return (prefix, None);
    };
    let (start, now) = (start as i64, now as i64);
    if spec_text(n, "form") == "time" && now - start >= 3_600_000 {
        let (label, next) = spec_time_label(start, now, &spec_text(n, "lang"), offset);
        return (
            format!("{prefix}{label}"),
            next.and_then(|at| u64::try_from(at).ok()), // silent: a next change before the epoch has no next clock
        );
    }
    let seconds = ((now - start) / 1000).max(0);
    let step = if seconds < 3600 { 1000 } else { 60000 };
    let next = start + (seconds * 1000 / step + 1) * step;
    (
        format!("{prefix}{}", spec_elapsed(now - start)),
        u64::try_from(next).ok(), // silent: a next change before the epoch has no next clock
    )
}

/// SpecClock is the one timer of a window that draws its elapsed texts again
/// ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)): a drawn label wants the next change of its text, the timer is
/// armed at the earliest such change, and the end of a frame that drew no elapsed text of a start stops it, as the tickers of mygo and
/// of the page do.
#[derive(Default)]
pub struct SpecClock {
    at: Option<u64>,
    drawn: bool,
    task: Option<gpui_kit::Task<()>>,
}

impl SpecClock {
    /// frame starts a frame of the window: no label of it was drawn yet.
    pub fn frame(&mut self) {
        self.drawn = false;
    }

    /// wants records that a drawn label changes at next and tells whether the timer is to be armed at next: none is armed, or it is
    /// armed later.
    pub fn wants(&mut self, next: u64) -> bool {
        self.drawn = true;
        if self.at.is_some_and(|at| at <= next) {
            return false;
        }
        self.at = Some(next);
        true
    }

    /// framed ends a frame of the window and tells whether it stopped the timer: one is armed and the frame drew no elapsed text of a
    /// start. Dropping the task cancels the timer.
    pub fn framed(&mut self) -> bool {
        if self.drawn || self.at.is_none() {
            return false;
        }
        self.at = None;
        self.task = None;
        true
    }

    /// fired records that the timer ran.
    pub fn fired(&mut self) {
        self.at = None;
        self.task = None;
    }
}

/// SpecClocks holds the clock of each window that draws spec trees; a window whose clock is idle at the end of a frame holds none.
#[derive(Default)]
struct SpecClocks(std::collections::HashMap<gpui_kit::WindowId, SpecClock>);

impl gpui_kit::Global for SpecClocks {}

/// spec_clock_frame starts a frame of the spec trees of window: call it before the window draws them.
pub fn spec_clock_frame(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    cx.default_global::<SpecClocks>()
        .0
        .entry(id)
        .or_default()
        .frame();
}

/// spec_clock_framed ends a frame of the spec trees of window: call it after the window drew them. The timer of the window stops when
/// the frame drew no elapsed text of a start.
pub fn spec_clock_framed(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let clocks = &mut cx.default_global::<SpecClocks>().0;
    if let Some(clock) = clocks.get_mut(&id) {
        clock.framed();
        if clock.at.is_none() {
            clocks.remove(&id);
        }
    }
}

/// spec_clock is the text of the ElapsedText node n at the clock of the system, and arms the one timer of its window at the next change
/// of its label, which draws the window again.
pub fn spec_clock(n: &SpecDrawn, window: &mut Window, cx: &mut App) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let (text, next) = spec_elapsed_label(n, now);
    let Some(next) = next else {
        return text;
    };
    let handle = window.window_handle();
    let id = handle.window_id();
    if !cx
        .default_global::<SpecClocks>()
        .0
        .entry(id)
        .or_default()
        .wants(next)
    {
        return text;
    }
    // timer clock elapsed text label: the label of an ElapsedText changes with time alone, so the next change of a drawn label is the
    // event.
    let timer = cx
        .background_executor()
        .timer(std::time::Duration::from_millis(next.saturating_sub(now)));
    let task = cx.spawn(async move |cx| {
        timer.await;
        cx.update(|cx| {
            if let Some(clock) = cx.default_global::<SpecClocks>().0.get_mut(&id) {
                clock.fired();
            }
            // silent: a window that closed before its timer fired has nothing to draw.
            let _ = handle.update(cx, |_, window, _| window.refresh());
        });
    });
    if let Some(clock) = cx.default_global::<SpecClocks>().0.get_mut(&id) {
        clock.task = Some(task);
    }
    text
}

/// SpecListMeasure is the scroll of a drawn list: from and count are the first drawn row and the number of drawn rows, length the length
/// of the list, top the scroll offset, viewport the visible height and content the scrolled height, which holds the space before and
/// after the drawn rows ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListMeasure {
    pub from: usize,
    pub count: usize,
    pub length: usize,
    pub top: f32,
    pub viewport: f32,
    pub content: f32,
    pub before: f32,
    pub after: f32,
}

/// SpecListView is the view of a drawn list that its scroll measures: the height of a row, 0 while none is known, the first visible
/// row, the number of visible rows, whether the view is at the end, and the space of the rows before and after the drawn rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListView {
    pub row: f32,
    pub first: usize,
    pub visible: usize,
    pub at_end: bool,
    pub before: f32,
    pub after: f32,
}

/// spec_list_measure is the view of a drawn list from its scroll m: the height of a row is the drawn height over the drawn rows; with
/// it, the first visible row is the row at the offset and the visible rows those that fill the viewport, else the drawn rows. The list
/// is at its end when the viewport reaches the end of the content.
pub fn spec_list_measure(m: &SpecListMeasure) -> SpecListView {
    let drawn = m.content - m.before - m.after;
    let row = if m.count > 0 && drawn > 0.0 {
        drawn / m.count as f32
    } else {
        0.0
    };
    let (first, visible) = if row > 0.0 {
        // The offset and the viewport are not negative here, so the floor and the ceiling are whole numbers of rows.
        let first = ((m.top / row).floor().max(0.0) as usize).min(m.length.saturating_sub(1));
        let visible = ((m.viewport / row).ceil().max(1.0) as usize).min(m.length - first);
        (first, visible)
    } else {
        (m.from, m.count)
    };
    SpecListView {
        row,
        first,
        visible,
        at_end: m.top + m.viewport >= m.content - 0.5,
        before: m.from as f32 * row,
        after: m.length.saturating_sub(m.from + m.count) as f32 * row,
    }
}

/// SpecListHeights is a drawn list of rows of their own heights: heights holds the measured height of each row of the list, 0 for a
/// row not measured yet, from and count are the drawn rows, top the scroll offset and viewport the visible height
/// ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecListHeights {
    pub heights: Vec<f32>,
    pub from: usize,
    pub count: usize,
    pub top: f32,
    pub viewport: f32,
}

/// SpecListPlaced is the places of the rows of a SpecListHeights: the estimate of an unmeasured row, the sum of all heights, the
/// heights of the rows before and after the drawn rows, the first visible row, the number of visible rows, whether the view is at the
/// end, and the offset that shows the end row whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListPlaced {
    pub estimate: f32,
    pub content: f32,
    pub before: f32,
    pub after: f32,
    pub first: usize,
    pub visible: usize,
    pub at_end: bool,
    pub end_top: f32,
}

/// spec_list_rows places the rows of h: an unmeasured row takes the mean of the measured rows, 0 while none is measured; first is the
/// row at the offset and visible the rows that start inside the viewport, the drawn rows while no row is measured.
pub fn spec_list_rows(h: &SpecListHeights) -> SpecListPlaced {
    let measured: Vec<f32> = h
        .heights
        .iter()
        .copied()
        .filter(|height| *height > 0.0)
        .collect();
    let mut p = SpecListPlaced::default();
    if !measured.is_empty() {
        p.estimate = measured.iter().sum::<f32>() / measured.len() as f32;
    }
    for (index, height) in h.heights.iter().enumerate() {
        let height = if *height > 0.0 { *height } else { p.estimate };
        if index < h.from {
            p.before += height;
        } else if index >= h.from + h.count {
            p.after += height;
        }
        if p.content <= h.top {
            p.first = index;
        }
        if p.content < h.top + h.viewport && p.content + height > h.top {
            p.visible += 1;
        }
        p.content += height;
    }
    if p.estimate == 0.0 {
        (p.first, p.visible) = (h.from, h.count);
    }
    p.at_end = h.top + h.viewport >= p.content - 0.5;
    p.end_top = (p.content - h.viewport).max(0.0);
    p
}

/// spec_stick_end tells whether the drawn list n keeps its view at its end: a list of stick end whose view was at its end.
pub fn spec_stick_end(n: &SpecDrawn, at_end: bool) -> bool {
    n.list.as_ref().is_some_and(|list| list.stick == "end") && at_end
}

/// SpecListKept is the scroll of a drawn list, which its scroll container keeps, the geometry of its last draw (its drawn rows, its
/// length, the space before and after them), the height of a row, whether its view was at its end, and its last reported view.
struct SpecListKept {
    scroll: ScrollHandle,
    from: usize,
    count: usize,
    length: usize,
    before: f32,
    after: f32,
    row: f32,
    at_end: bool,
    reported: Option<(usize, usize)>,
    /// The measured height of each row by its key and the key of each drawn index
    /// ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
    heights: HashMap<String, f32>,
    keys: HashMap<usize, String>,
}

/// spec_list draws the rows of the drawn List n, the elements children, each in the row box of row, in the generated list box of
/// list_box, inside a scroll container at look that fills its room ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)). Each
/// row box is measured by the key of its row when it is prepainted, and the space of the rows before and after the window is a box at the
/// sum of the heights of those rows, an unmeasured row at the mean (spec_list_rows). The scroll and the bounds
/// of the last draw give the view of the list, which the drawer reports to the surface for its next frame and asks a frame for when it
/// changed; the container then takes the ui.scroll of the service, else keeps the end of a list of stick end whose view was at its end.
pub fn spec_list(
    n: &SpecDrawn,
    children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
    look: FrameLook,
    list_box: impl FnOnce(Vec<AnyElement>) -> AnyElement,
    row: impl Fn(AnyElement) -> AnyElement,
) -> AnyElement {
    // The rows, and the scroll and the spaces of a windowed list, are boxes of the layout engine at the paths of the parts of the list
    // ([the drawn tree](../../../docs/spec/spec-layout.md#the-drawn-tree)).
    let rects = SpecRects::current();
    let part = |path: String, element: AnyElement| match &rects {
        Some(rects) => {
            SpecPlaced::new(format!("{}{path}", n.path), element, rects.clone()).into_any_element()
        }
        None => element,
    };
    let Some(list) = n.list.clone() else {
        let rows = children.into_iter().enumerate();
        return list_box(
            rows.map(|(i, child)| part(format!("/row/{i}"), row(child)))
                .collect(),
        );
    };
    let id = format!("spec-list {} {}", list.surface, list.id);
    let kept = window.use_keyed_state(ElementId::Name(id.into()), cx, |_, _| SpecListKept {
        scroll: ScrollHandle::new(),
        from: 0,
        count: 0,
        length: 0,
        before: 0.0,
        after: 0.0,
        row: 0.0,
        at_end: true,
        reported: None,
        heights: HashMap::new(),
        keys: HashMap::new(),
    });
    // default: a list node always holds its from and its length, whole numbers that the surface wrote.
    let count_of = |prop: &str| {
        n.props
            .get(prop)
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize // default: a list node always holds its from and length that the surface wrote
    };
    let (from, count, length) = (count_of("from"), children.len(), count_of("length"));
    // Each row box is measured by the key of its row when it is prepainted; a changed height asks one more frame. An empty row, which
    // core does not hold, is not measured.
    let keys: Vec<Option<String>> = n
        .children
        .iter()
        .map(|child| (!child.empty && !child.item.is_empty()).then(|| child.item.clone()))
        .collect();
    let rows: Vec<AnyElement> = children
        .into_iter()
        .zip(keys.iter().cloned())
        .enumerate()
        .map(|(i, (child, key))| {
            let kept = kept.clone();
            div()
                .flex()
                .flex_col()
                .on_children_prepainted(move |bounds, window, cx| {
                    let (Some(key), Some(bounds)) = (key.clone(), bounds.first()) else {
                        return;
                    };
                    let height = f32::from(bounds.size.height);
                    let changed = kept.update(cx, |kept, _| {
                        height > 0.0 && kept.heights.insert(key, height) != Some(height)
                    });
                    if changed {
                        window.request_animation_frame();
                    }
                })
                .child(part(format!("/row/{i}"), row(child)))
                .into_any_element()
        })
        .collect();
    let (scroll, before, after, changed) = kept.update(cx, |kept, _| {
        for (i, key) in keys.iter().enumerate() {
            if let Some(key) = key {
                kept.keys.insert(from + i, key.clone());
            }
        }
        let heights = |kept: &SpecListKept, length: usize| -> Vec<f32> {
            (0..length)
                .map(|index| {
                    kept.keys
                        .get(&index)
                        .and_then(|key| kept.heights.get(key))
                        .copied()
                        .unwrap_or_default() // default: a row not measured yet has height zero until its first draw
                })
                .collect()
        };
        // The view of the last draw, from the scroll that the container laid out and the heights that its rows measured; a list of no
        // last draw has no bounds and shows its drawn rows.
        let viewport = f32::from(kept.scroll.bounds().size.height);
        let view = spec_list_rows(&SpecListHeights {
            heights: heights(kept, kept.length),
            from: kept.from,
            count: kept.count,
            top: -f32::from(kept.scroll.offset().y),
            viewport,
        });
        let seen = if viewport > 0.0 {
            kept.at_end = view.at_end;
            (view.first, view.visible)
        } else {
            (from, count)
        };
        kept.row = view.estimate;
        let changed = kept.reported != Some(seen);
        kept.reported = Some(seen);
        list.reports.view(&list.id, seen.0, seen.1);
        (kept.from, kept.count, kept.length) = (from, count, length);
        let placed = spec_list_rows(&SpecListHeights {
            heights: heights(kept, length),
            from,
            count,
            top: -f32::from(kept.scroll.offset().y),
            viewport,
        });
        kept.before = placed.before;
        kept.after = placed.after;
        // The container lays the frame out after this draw, at the offset that it reads then.
        if list.scroll == "start" {
            kept.scroll.set_offset(point(px(0.0), px(0.0)));
        } else if list.scroll == "end" || (list.scroll.is_empty() && spec_stick_end(n, kept.at_end))
        {
            kept.scroll.scroll_to_bottom();
        }
        (kept.scroll.clone(), kept.before, kept.after, changed)
    });
    if !list.scroll.is_empty() {
        list.reports.took(&list.id);
    }
    if changed || !list.scroll.is_empty() {
        window.request_animation_frame();
    }
    // The rows scroll in the generated scroll box of the list between the generated spaces of the rows before and after them, as the page
    // and mygo draw a List; the scroll keeps its position in the scroll handle of the list, which its keyed state holds.
    let space = |path: &str, height: f32| {
        if let Some(rects) = &rects {
            rects.space(&format!("{}{path}", n.path), height);
        }
        let space = crate::components_generic::GenericListSpace::new(px(height), look);
        part(path.into(), space.into_any_element())
    };
    let mut scroller = crate::components_generic::GenericListScroll::new(&scroll, look)
        .child(space("/before", before))
        .child(part(String::new(), list_box(rows)))
        .child(space("/after", after));
    if let Some(rects) = &rects {
        scroller = scroller.child(SpecContent::new(
            format!("{}/scroll", n.path),
            rects.clone(),
        ));
    }
    part("/scroll".into(), scroller.into_any_element())
}
