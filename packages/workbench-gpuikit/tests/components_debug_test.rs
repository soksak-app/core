//! The debug view components in a window of the GPUI test platform: each draws its object with the measures of the declaration of the
//! workbench ([debug view](../../../docs/spec/debug.md)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Render, ScrollHandle, Style, Styled,
    TestAppContext, VisualTestContext, Window, base::test_support, div, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element as Recorded, Facts, Press},
    components::read_font_families,
    components_binder::Root,
    components_cards::CardButton,
    components_debug::{
        DebugActions, DebugBar, DebugCaption, DebugFileText, DebugNote, DebugPath, DebugRow,
        DebugSaveRow, DebugStyle, debug_file_row, debug_head, debug_pane, debug_progress,
        debug_timeline_row, debug_view,
    },
    declarations::declarations,
};

/// The width and the height of the window of the tests.
const WINDOW: (f32, f32) = (1200., 800.);

/// style is the style of the theme midnight in the dark scheme at the base text size.
fn style() -> DebugStyle {
    DebugStyle::declared("midnight", "dark", number("text-base", ""))
        .expect("the declaration holds the style")
}

/// number is the chrome metric name of the declaration, a number that ends with unit.
fn number(name: &str, unit: &str) -> f32 {
    declarations().unit(name, unit)
}

/// metric is the chrome metric name of the declaration in points.
fn metric(name: &str) -> Pixels {
    declarations().length(name)
}

/// Control is the fixture of an element of another component: an element of the name name and of a fixed size, which records its
/// bounds in the tree of the frame.
struct Control {
    binder: Rc<Binder>,
    name: &'static str,
    width: f32,
    height: f32,
}

impl Element for Control {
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
        let style = Style {
            size: size(px(self.width).into(), px(self.height).into()),
            flex_shrink: 0.,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
        self.binder.record(
            self.name.into(),
            "".into(),
            Some(bounds),
            None,
            None,
            None,
            None,
            false,
            Facts::default(),
        );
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

/// Draw is what a page draws into the root of its window.
type Draw = Box<dyn Fn(&Rc<Binder>, &mut Window, &mut App) -> AnyElement>;

/// Page draws the root of the window and in it what draw returns.
struct Page {
    binder: Rc<Binder>,
    draw: Draw,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child((self.draw)(&self.binder, window, cx))
    }
}

/// Drawn is a frame of a window: its element tree and its texts.
struct Drawn {
    tree: Vec<Recorded>,
    texts: Vec<test_support::TextSnapshot>,
}

impl Drawn {
    /// element is the first element of the name name.
    fn element(&self, name: &str) -> &Recorded {
        self.tree
            .iter()
            .find(|element| element.name == name)
            .unwrap_or_else(|| panic!("no element {name}"))
    }

    /// elements is each element of the name name.
    fn elements(&self, name: &str) -> Vec<&Recorded> {
        self.tree
            .iter()
            .filter(|element| element.name == name)
            .collect()
    }

    /// bounds is the bounds of the first element of the name name.
    fn bounds(&self, name: &str) -> Bounds<Pixels> {
        self.element(name)
            .bounds
            .unwrap_or_else(|| panic!("the element {name} has no bounds"))
    }

    /// text is the bounds of the text text.
    fn text(&self, text: &str) -> Bounds<Pixels> {
        self.texts
            .iter()
            .find(|snapshot| snapshot.text() == text)
            .unwrap_or_else(|| panic!("no text {text:?}"))
            .bounds()
    }
}

/// window opens a window of the test platform that draws draw, draws a frame and gives the window and the frame to check.
fn window(
    draw: impl Fn(&Rc<Binder>, &mut Window, &mut App) -> AnyElement + 'static,
    check: impl FnOnce(&mut VisualTestContext, Drawn),
) {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::base::init(cx);
        read_font_families(cx);
    });
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        draw: Box::new(draw),
    });
    cx.simulate_resize(size(px(WINDOW.0), px(WINDOW.1)));
    let texts = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.draw(cx).clear(cx);
        test_support::texts(window)
    });
    let drawn = Drawn {
        tree: binder.tree(),
        texts,
    };
    check(cx, drawn);
}

/// counted is a press that counts its runs in count.
fn counted(count: &Rc<RefCell<u32>>) -> Press {
    let count = count.clone();
    Rc::new(move |_, _| *count.borrow_mut() += 1)
}

/// press runs the press handler of the first element of the name name in a step of the window.
fn press(cx: &mut VisualTestContext, drawn: &Drawn, name: &str) {
    let press = drawn
        .element(name)
        .press
        .clone()
        .unwrap_or_else(|| panic!("the element {name} has no press"));
    cx.update(|window, cx| press(window, cx));
}

#[test]
fn the_view_draws_its_card_over_the_scrim_and_escape_closes_it_and_enter_does_not() {
    let closed = Rc::new(RefCell::new(0));
    let close = counted(&closed);
    window(
        move |binder, window, cx| {
            let style = style();
            let scroll = ScrollHandle::new();
            let head = debug_head(
                &style,
                "debug",
                Control {
                    binder: binder.clone(),
                    name: "close",
                    width: 24.,
                    height: 24.,
                },
            );
            let body = Control {
                binder: binder.clone(),
                name: "body",
                width: 100.,
                height: 2000.,
            };
            let pane = debug_pane(&style, &scroll, None::<gpui_kit::Div>, body);
            debug_view(
                window,
                cx,
                binder,
                &style,
                "debug",
                close.clone(),
                head,
                pane,
                None,
            )
            .into_any_element()
        },
        |cx, drawn| {
            let style = style();
            let scrim = drawn.element("core.debug.scrim");
            assert_eq!(scrim.role, Some("group"));
            assert_eq!(
                scrim.bounds.expect("the scrim in the layout").size,
                size(px(WINDOW.0), px(WINDOW.1))
            );
            let card = drawn.element("core.debug.card");
            assert_eq!(card.role, Some("dialog"));
            let place = card.bounds.expect("the card in the layout");
            assert_eq!(place.origin.y, metric("set-card-top"));
            // The width of the card is the step w-debug-card of the scale, which the generated card draws.
            let steps = declarations().scale_steps(declarations().number("text-base"), 10.);
            assert_eq!(place.size.width, px(steps["w-debug-card"]));
            assert_eq!(place.origin.x, (px(WINDOW.0) - place.size.width) / 2.);
            assert_eq!(
                place.size.height,
                px(WINDOW.1 * number("set-card-max-h", "vh") / 100.)
            );
            let close = drawn.bounds("close");
            let edge = place.origin.x + place.size.width - style.border;
            assert_eq!(
                close.origin.x + close.size.width,
                edge - metric("set-card-head-pad-end")
            );
            // The head is set-card-head-h high with its edge line inside that height, and the close control stands in the middle above
            // the line.
            assert_eq!(
                close.origin.y + close.size.height / 2.,
                place.origin.y + style.border + (metric("set-card-head-h") - style.border) / 2.
            );
            assert!(
                drawn.text("debug").origin.x >= place.origin.x + metric("set-card-head-pad-start")
            );
            // The view takes Enter as the modal layer and runs nothing for it; Escape runs close.
            cx.simulate_keystrokes("enter");
            cx.simulate_keystrokes("escape");
        },
    );
    assert_eq!(*closed.borrow(), 1);
}

/// A file row, the element core.debug.file with the role row, draws its path, its facts and its actions dbg-act-w wide and u-4
/// apart; a file without a state keeps the column of the state action, so the actions of all rows stand in the same columns, and a press
/// of an action runs its handler (docs/spec/debug.md#files).
#[test]
fn the_file_rows_keep_their_action_columns_and_a_press_runs_its_handler() {
    let viewed = Rc::new(RefCell::new(0));
    let view = counted(&viewed);
    window(
        move |binder, _, _| {
            let style = style();
            let none: Press = Rc::new(|_, _| {});
            let rows = [true, false].map(|state| {
                debug_file_row(
                    binder,
                    &style,
                    "logs/app.log",
                    "512 B",
                    state.then(|| {
                        CardButton::new(
                            binder,
                            "core.debug.state",
                            "state",
                            "logs/app.log",
                            "",
                            "",
                            false,
                            true,
                            false,
                            style.look.unframed(),
                        )
                        .on_press(none.clone())
                    }),
                    CardButton::new(
                        binder,
                        "core.debug.view",
                        "view",
                        "logs/app.log",
                        "",
                        "",
                        false,
                        true,
                        false,
                        style.look.unframed(),
                    )
                    .on_press(view.clone()),
                    CardButton::new(
                        binder,
                        "core.debug.save",
                        "save",
                        "logs/app.log",
                        "",
                        "",
                        false,
                        true,
                        false,
                        style.look.unframed(),
                    )
                    .on_press(none.clone()),
                )
            });
            div().w(px(640.)).children(rows).into_any_element()
        },
        |cx, drawn| {
            let rows = drawn.elements("core.debug.file");
            assert_eq!(rows.len(), 2);
            assert!(rows.iter().all(|row| row.role == Some("row")));
            let first = rows[0].bounds.expect("a row in the layout");
            assert!(first.size.height >= metric("dbg-row-h"));
            let views = drawn.elements("core.debug.view");
            let saves = drawn.elements("core.debug.save");
            let state = drawn.bounds("core.debug.state");
            let (view, save) = (views[0].bounds.unwrap(), saves[0].bounds.unwrap());
            assert_eq!(view.size.width, metric("dbg-act-w"));
            assert_eq!(state.size.width, metric("dbg-act-w"));
            assert_eq!(
                view.origin.x,
                state.origin.x + state.size.width + metric("u-4")
            );
            assert_eq!(
                save.origin.x + save.size.width,
                first.origin.x + first.size.width
            );
            assert_eq!(views[1].bounds.unwrap().origin.x, view.origin.x);
            assert_eq!(drawn.elements("core.debug.state").len(), 1);
            let facts: Vec<Pixels> = drawn
                .texts
                .iter()
                .filter(|snapshot| snapshot.text() == "512 B")
                .map(|snapshot| snapshot.bounds().origin.x)
                .collect();
            assert_eq!(facts.len(), 2);
            assert_eq!(
                facts[1], facts[0],
                "the facts of a file without a state stay in their column"
            );
            assert!(facts[0] < state.origin.x);
            assert_eq!(views[0].role, Some("button"));
            press(cx, &drawn, "core.debug.view");
        },
    );
    assert_eq!(*viewed.borrow(), 1);
}

/// A disabled button has no press, and the actions stand set-actions-gap apart under the caption, whose gap u-6 is its own
/// (docs/spec/debug.md#files).
#[test]
fn a_disabled_action_runs_no_press_and_the_actions_follow_the_caption() {
    window(
        |binder, _, _| {
            let style = style();
            let none: Press = Rc::new(|_, _| {});
            div()
                .w(px(600.))
                .child(DebugCaption::new("the files", style.look.unframed()))
                .child(
                    DebugActions::new(style.look.unframed())
                        .child(
                            CardButton::new(
                                binder,
                                "core.debug.save-all",
                                "save all",
                                "",
                                "",
                                "",
                                true,
                                false,
                                false,
                                style.look.unframed(),
                            )
                            .on_press(none.clone()),
                        )
                        .child(
                            CardButton::new(
                                binder,
                                "core.debug.timeline",
                                "timeline",
                                "",
                                "",
                                "",
                                false,
                                false,
                                false,
                                style.look.unframed(),
                            )
                            .on_press(none),
                        ),
                )
                .into_any_element()
        },
        |_, drawn| {
            let save_all = drawn.element("core.debug.save-all");
            assert!(save_all.press.is_none());
            assert!(drawn.element("core.debug.timeline").press.is_some());
            let (first, second) = (
                save_all.bounds.unwrap(),
                drawn.bounds("core.debug.timeline"),
            );
            assert_eq!(
                second.origin.x,
                first.origin.x + first.size.width + metric("set-actions-gap")
            );
            // The caption holds its gap u-6 as the padding below its text, inside the bounds that its text records.
            let caption = drawn.text("the files");
            assert!(first.origin.y >= caption.origin.y + caption.size.height);
            let style = style();
            assert!(caption.size.height >= style.look.unframed().step("u-6") + style.text_small);
        },
    );
}

/// The bar stays at the top of the pane while its body scrolls, a tail view shows the end of the body, and the text of a shown file is
/// the element core.debug.text (docs/spec/debug.md#viewing).
#[test]
fn the_bar_stays_above_the_body_and_a_tail_view_shows_the_end() {
    let scroll = ScrollHandle::new();
    let drawn_scroll = scroll.clone();
    window(
        move |binder, _, _| {
            let style = style();
            let none: Press = Rc::new(|_, _| {});
            let bar = DebugBar::new(style.look.unframed())
                .part(
                    CardButton::new(
                        binder,
                        "core.debug.list",
                        "list",
                        "",
                        "",
                        "",
                        false,
                        false,
                        false,
                        style.look.unframed(),
                    )
                    .on_press(none),
                )
                .part(DebugPath::new(
                    "logs/app.log · 512 B",
                    style.look.unframed(),
                ))
                .part(DebugNote::new("start cut", style.look.unframed()));
            let body = div()
                .child(
                    DebugFileText::new(
                        binder,
                        "core.debug.text",
                        "first line",
                        true,
                        style.look.unframed(),
                    )
                    .scrolled_by(&drawn_scroll),
                )
                .child(Control {
                    binder: binder.clone(),
                    name: "long",
                    width: 100.,
                    height: 3000.,
                });
            div()
                .flex()
                .flex_col()
                .w(px(640.))
                .h(px(400.))
                .child(debug_pane(&style, &drawn_scroll, Some(bar), body))
                .into_any_element()
        },
        |_, drawn| {
            let style = style();
            let list = drawn.bounds("core.debug.list");
            assert_eq!(
                (list.origin.x, list.origin.y),
                (style.pane_pad_x, style.pane_top + style.space1)
            );
            let path = drawn.text("logs/app.log · 512 B");
            assert_eq!(
                path.origin.x,
                list.origin.x + list.size.width + metric("dbg-bar-gap")
            );
            assert!(drawn.text("start cut").origin.x > path.origin.x);
            let text = drawn.element("core.debug.text");
            assert!(text.bounds.is_some());
            assert!(
                text.facts
                    .text
                    .as_deref()
                    .is_some_and(|text| !text.is_empty()),
                "the shown file states its text"
            );
            assert!(scroll.offset().y < px(0.));
            assert_eq!(scroll.offset().y, -scroll.max_offset().y);
        },
    );
}

/// A timeline row draws its select and context buttons and its text core.debug.timeline.row; the save row draws its warning
/// core.debug.timeline.warning with the role note (docs/spec/debug.md#timeline).
#[test]
fn a_timeline_row_draws_its_buttons_and_its_text_and_the_save_row_its_warning() {
    window(
        |binder, _, _| {
            let style = style();
            let none: Press = Rc::new(|_, _| {});
            let rows = [false, true].map(|selected| {
                debug_timeline_row(
                    binder,
                    &style,
                    CardButton::new(
                        binder,
                        "core.debug.timeline.select",
                        "o",
                        "",
                        "",
                        "select the row",
                        false,
                        false,
                        true,
                        style.look.unframed(),
                    )
                    .on_press(none.clone()),
                    CardButton::new(
                        binder,
                        "core.debug.timeline.context",
                        "around",
                        "",
                        "",
                        "",
                        false,
                        false,
                        true,
                        style.look.unframed(),
                    )
                    .on_press(none.clone()),
                    DebugRow {
                        item: format!("{selected}").into(),
                        line: format!("line {selected}").into(),
                        context: !selected,
                        selected,
                    },
                )
            });
            div()
                .w(px(600.))
                .child(
                    DebugSaveRow::new(style.look.unframed())
                        .child(
                            CardButton::new(
                                binder,
                                "core.debug.timeline.save",
                                "save",
                                "",
                                "",
                                "",
                                false,
                                false,
                                false,
                                style.look.unframed(),
                            )
                            .on_press(none.clone()),
                        )
                        .child(
                            DebugNote::new("the file can hold typed text", style.look.unframed())
                                .named(binder, "core.debug.timeline.warning"),
                        ),
                )
                .children(rows)
                .into_any_element()
        },
        |_, drawn| {
            let warning = drawn.element("core.debug.timeline.warning");
            assert_eq!(warning.role, None);
            assert_eq!(
                warning.facts.text.as_deref(),
                Some("the file can hold typed text")
            );
            let save = drawn.bounds("core.debug.timeline.save");
            assert_eq!(
                warning.bounds.unwrap().origin.x,
                save.origin.x + save.size.width + metric("u-4")
            );
            let rows = drawn.elements("core.debug.timeline.row");
            assert_eq!(rows.len(), 2);
            assert_eq!(
                rows.iter()
                    .map(|row| row.facts.text.as_deref())
                    .collect::<Vec<_>>(),
                [Some("line false"), Some("line true")]
            );
            let context = drawn.elements("core.debug.timeline.context")[0]
                .bounds
                .unwrap();
            assert_eq!(
                rows[0].bounds.unwrap().origin.x,
                context.origin.x + context.size.width + metric("u-4")
            );
            assert!(drawn.text("line false").origin.y < drawn.text("line true").origin.y);
        },
    );
}

/// The progress of a save of the logs folder is the bar core.debug.progress with the role progressbar, u-2 high, which takes
/// the room of its row up to the text of the written and listed megabytes, u-4 after it; the accessibility tree reports the bar as
/// a progress indicator (docs/spec/debug.md, docs/spec/hosts.md#gpuikit-component-set).
#[test]
fn the_progress_of_a_save_is_a_progress_bar_beside_its_megabytes() {
    let style = style();
    window(
        move |binder, _, _| {
            div()
                .w(px(600.))
                .child(debug_progress(binder, &style, 0.25, "1.0 / 4.0 MB"))
                .into_any_element()
        },
        |cx, drawn| {
            let bar = drawn.element("core.debug.progress");
            assert_eq!(bar.role, Some("progressbar"));
            let place = bar.bounds.expect("the bar in the layout");
            assert_eq!(place.size.height, metric("u-2"));
            assert_eq!(place.origin.x, px(0.));
            let text = drawn.text("1.0 / 4.0 MB");
            assert_eq!(
                text.origin.x,
                place.origin.x + place.size.width + metric("u-4")
            );
            assert_eq!(text.origin.x + text.size.width, px(600.));
            let indicators = cx.update(|window, _| {
                test_support::snapshots(window)
                    .into_iter()
                    .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::ProgressIndicator))
                    .count()
            });
            assert_eq!(indicators, 1);
        },
    );
}
