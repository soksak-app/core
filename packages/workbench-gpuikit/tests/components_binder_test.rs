//! The elements of the binder in a window of the GPUI test platform: the root element commits the element tree of a frame when
//! its paint begins, and the binder element records each element of a name in that tree
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Element, ElementId, FontWeight, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Render, Style, Styled,
    TestAppContext, Window, div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Facts, Press, Value},
    components_binder::{Bound, Root},
};

/// Probe records an element of the name core.card in its prepaint and keeps the names of the tree that the binder holds when its own
/// paint runs, after the root began its paint.
struct Probe {
    binder: Rc<Binder>,
    seen: Rc<RefCell<Vec<String>>>,
}

impl Element for Probe {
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
            size: size(px(30.).into(), px(40.).into()),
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
            "core.card".into(),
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
        *self.seen.borrow_mut() = self
            .binder
            .tree()
            .iter()
            .map(|element| format!("{}#{}", element.name, element.index))
            .collect();
    }
}

/// Page draws a root whose content holds as many probes as probes, at the offset 10, 20 of the window.
struct Page {
    binder: Rc<Binder>,
    seen: Rc<RefCell<Vec<String>>>,
    probes: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let probes: Vec<AnyElement> = (0..self.probes)
            .map(|_| {
                Probe {
                    binder: self.binder.clone(),
                    seen: self.seen.clone(),
                }
                .into_any_element()
            })
            .collect();
        Root::new(self.binder.clone()).child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(20.))
                .flex_col()
                .children(probes),
        )
    }
}

#[test]
fn the_root_commits_the_tree_of_the_frame_when_its_paint_begins() {
    let binder = Rc::new(Binder::default());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    let (page, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        seen: seen.clone(),
        probes: 2,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        *seen.borrow(),
        ["core.card#0", "core.card#1"],
        "the paint of a probe saw another tree"
    );
    let tree = binder.tree();
    assert_eq!(tree.len(), 2);
    assert_eq!(
        tree[0].bounds,
        Some(Bounds::new(point(px(10.), px(20.)), size(px(30.), px(40.))))
    );
    assert_eq!(
        tree[1].bounds,
        Some(Bounds::new(point(px(10.), px(60.)), size(px(30.), px(40.))))
    );

    // The next frame that GPUI draws replaces the tree of the last frame.
    cx.update(|window, cx| {
        page.update(cx, |page, _| page.probes = 1);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.index)
            .collect::<Vec<_>>(),
        [0]
    );
}

#[test]
fn a_frame_that_was_prepainted_and_not_painted_leaves_no_element_in_the_next_tree() {
    let binder = Rc::new(Binder::default());
    let seen = Rc::new(RefCell::new(Vec::new()));
    binder.record(
        "core.card".into(),
        "".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        seen: seen.clone(),
        probes: 1,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(*seen.borrow(), ["core.card#0"]);
}

/// Tree draws bound elements in a column at the offset 10, 20 of the window: two tabs, a tab that its head keeps out of the
/// layout, and a text field.
struct Tree {
    binder: Rc<Binder>,
}

impl Render for Tree {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let press: Press = Rc::new(|_, _| {});
        let value: Value = Rc::new(|_, _, _| {});
        Root::new(binder.clone()).child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(20.))
                .flex_col()
                .child(
                    Bound::new(binder.clone(), "core.card.tab", div().w(px(30.)).h(px(40.)))
                        .role("button")
                        .on_press(press.clone()),
                )
                .child(
                    Bound::absent(binder.clone(), "core.card.tab")
                        .role("button")
                        .on_press(press.clone()),
                )
                .child(
                    Bound::new(binder.clone(), "core.card.tab", div().w(px(50.)).h(px(10.)))
                        .role("button")
                        .on_press(press),
                )
                .child(
                    Bound::new(
                        binder.clone(),
                        "core.home.search",
                        div().w(px(80.)).h(px(24.)),
                    )
                    .role("textbox")
                    .on_value(value),
                ),
        )
    }
}

#[test]
fn the_binder_element_records_the_name_index_bounds_role_and_handlers_of_each_element() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Tree {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree: Vec<_> = binder
        .tree()
        .into_iter()
        .map(|element| {
            (
                element.name.to_string(),
                element.index,
                element.bounds,
                element.role,
                element.press.is_some(),
                element.value.is_some(),
            )
        })
        .collect();
    let at = |x: f32, y: f32, width: f32, height: f32| {
        Some(Bounds::new(
            point(px(x), px(y)),
            size(px(width), px(height)),
        ))
    };
    assert_eq!(
        tree,
        [
            (
                "core.card.tab".into(),
                0,
                at(10., 20., 30., 40.),
                Some("button"),
                true,
                false
            ),
            ("core.card.tab".into(), 1, None, Some("button"), true, false),
            (
                "core.card.tab".into(),
                2,
                at(10., 60., 50., 10.),
                Some("button"),
                true,
                false
            ),
            (
                "core.home.search".into(),
                0,
                at(10., 70., 80., 24.),
                Some("textbox"),
                false,
                true
            ),
        ]
    );
}

/// Stated draws two bound tabs in a column whose font size is 15: the first states its text, that it is disabled and its params
/// and draws its own font and corner radii, and the second draws neither.
struct Stated {
    binder: Rc<Binder>,
}

impl Render for Stated {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .text_size(px(15.))
                .child(
                    Bound::new(
                        self.binder.clone(),
                        "core.card.tab",
                        div()
                            .w(px(30.))
                            .h(px(10.))
                            .text_size(px(13.))
                            .font_weight(FontWeight(600.))
                            .rounded_t(px(6.)),
                    )
                    .role("tab")
                    .text("열기")
                    .disabled(true)
                    .params(serde_json::json!({"card": "a"})),
                )
                .child(Bound::new(
                    self.binder.clone(),
                    "core.card.tab",
                    div().w(px(30.)).h(px(10.)),
                )),
        )
    }
}

/// The binder element records the facts that the component of its element states, and the font and the corner radii that GPUI
/// draws the element with: its own font over the font that it inherits, and no radius where it draws none.
#[test]
fn the_binder_element_records_the_facts_of_its_element() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Stated {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(
        tree[0].facts,
        Facts {
            text: Some("열기".into()),
            disabled: Some(true),
            font: Some((13., 600)),
            radius: Some([6., 6., 0., 0.]),
            params: Some(serde_json::json!({"card": "a"})),
            level: None,
            checked: None,
            expanded: None,
        }
    );
    assert_eq!(
        tree[1].facts,
        Facts {
            font: Some((15., 400)),
            radius: Some([0., 0., 0., 0.]),
            ..Facts::default()
        }
    );
}

/// Headed draws a bound heading of the level 2, as the generated component of a text of the role heading draws it.
struct Headed {
    binder: Rc<Binder>,
}

impl Render for Headed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            Bound::new(
                self.binder.clone(),
                "core.card.tab",
                div().w(px(30.)).h(px(10.)),
            )
            .role("heading")
            .level(2)
            .text("설정"),
        )
    }
}

/// The binder element records the level of a heading with its role, as mygo records the level of the role heading and the page
/// draws the heading h2 ([structure fields](../../../docs/spec/host-parity.md#structure-fields)).
#[test]
fn the_binder_element_records_the_level_of_a_heading() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Headed {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(tree[0].role, Some("heading"));
    assert_eq!(tree[0].facts.level, Some(2));
}

/// Chosen draws two bound radios of a filter row, the first checked, as the generated component of a radio draws them.
struct Chosen {
    binder: Rc<Binder>,
}

impl Render for Chosen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone())
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.notices.filter",
                    div().w(px(30.)).h(px(10.)),
                )
                .role("radio")
                .checked(true)
                .text("전체 2"),
            )
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.notices.filter",
                    div().w(px(30.)).h(px(10.)),
                )
                .role("radio")
                .checked(false)
                .text("진행 중 0"),
            )
    }
}

/// The binder element records the checked state of a radio, as mygo marks the element Checked and the page sets aria-checked
/// (F1987-6.4), so the element tree shows which choice of a row is checked.
#[test]
fn the_binder_element_records_the_checked_state_of_a_radio() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Chosen {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(tree[0].role, Some("radio"));
    assert_eq!(tree[0].facts.checked, Some(true));
    assert_eq!(tree[1].facts.checked, Some(false));
}

/// Opened draws a bound button that opens a list, open, as the generated component of a button of the state expanded draws it.
struct Opened {
    binder: Rc<Binder>,
}

impl Render for Opened {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            Bound::new(
                self.binder.clone(),
                "core.card.tab",
                div().w(px(30.)).h(px(10.)),
            )
            .role("button")
            .expanded(true)
            .text("열기"),
        )
    }
}

/// The binder element records the expanded state of a button, as mygo marks the element Expanded and the page sets
/// aria-expanded ([structure fields](../../../docs/spec/host-parity.md#structure-fields)).
#[test]
fn the_binder_element_records_the_expanded_state_of_a_button() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Opened {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(tree[0].role, Some("button"));
    assert_eq!(tree[0].facts.expanded, Some(true));
}

/// Commanded draws a tab whose press runs a command that the binder knows and a tab whose press runs a handler without a command.
struct Commanded {
    binder: Rc<Binder>,
    known: Press,
    plain: Press,
}

impl Render for Commanded {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .child(
                    Bound::new(
                        self.binder.clone(),
                        "core.card.tab",
                        div().w(px(30.)).h(px(10.)),
                    )
                    .on_press(self.known.clone()),
                )
                .child(
                    Bound::new(
                        self.binder.clone(),
                        "core.card.tab",
                        div().w(px(30.)).h(px(10.)),
                    )
                    .on_press(self.plain.clone()),
                ),
        )
    }
}

/// An element whose press runs a command that the binder knows for the press records that command and its params, as the page
/// element carries `data-command` and `data-params`; an element whose press runs no known command records none.
#[test]
fn the_binder_element_records_the_command_and_the_params_of_its_press() {
    let binder = Rc::new(Binder::default());
    let known: Press = Rc::new(|_, _| {});
    let plain: Press = Rc::new(|_, _| {});
    binder.command_press(&known, "core.tab.select", serde_json::json!({"tab": "a"}));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Commanded {
        binder: binder.clone(),
        known,
        plain,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    assert_eq!(
        (
            tree[0].command.as_ref().map(|command| command.to_string()),
            tree[0].facts.params.clone()
        ),
        (
            Some("core.tab.select".to_string()),
            Some(serde_json::json!({"tab": "a"}))
        )
    );
    assert_eq!(
        (tree[1].command.clone(), tree[1].facts.params.clone()),
        (None, None)
    );
}

/// Keyed draws two bound rows of one name with their row keys as items, in the order b, a, and a row of the name without an item.
struct Keyed {
    binder: Rc<Binder>,
}

impl Render for Keyed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .child(
                    Bound::new(
                        self.binder.clone(),
                        "core.card.tab",
                        div().w(px(30.)).h(px(10.)),
                    )
                    .item("b"),
                )
                .child(
                    Bound::new(
                        self.binder.clone(),
                        "core.card.tab",
                        div().w(px(30.)).h(px(10.)),
                    )
                    .item("a"),
                )
                .child(Bound::new(
                    self.binder.clone(),
                    "core.card.tab",
                    div().w(px(30.)).h(px(10.)),
                )),
        )
    }
}

/// The binder element records the item of its element, the row key of a keyed list, as mygo keys the element Exposed{Name, Item} and
/// the page sets data-key: the same row has the same item on every host whatever its index, and an element without one records "" (F2117).
#[test]
fn the_binder_element_records_the_item_of_its_element() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Keyed {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    let items: Vec<(usize, &str)> = tree
        .iter()
        .map(|element| (element.index, element.item.as_ref()))
        .collect();
    assert_eq!(items, vec![(0, "b"), (1, "a"), (2, "")]);
}
