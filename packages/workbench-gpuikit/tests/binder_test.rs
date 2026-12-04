//! The binder holds the element tree of the last frame that its window drew and answers the element requests from it
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    Window, div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Action, Binder, Press, Rect, Value},
    components_binder::{Bound, Root},
    registry::{FAILED, Refusal, UNREGISTERED},
};

#[test]
fn each_element_takes_the_next_index_of_its_name_in_the_order_of_the_records() {
    let binder = Binder::default();
    binder.begin();
    binder.record("core.tab".into(), None, Some("button"), None, None);
    binder.record("core.save".into(), None, Some("button"), None, None);
    binder.record(
        "core.tab".into(),
        Some(Bounds::new(point(px(1.), px(2.)), size(px(3.), px(4.)))),
        None,
        None,
        None,
    );
    binder.commit();
    let tree: Vec<_> = binder
        .tree()
        .into_iter()
        .map(|element| (element.name.to_string(), element.index, element.role))
        .collect();
    assert_eq!(
        tree,
        [
            ("core.tab".into(), 0, Some("button")),
            ("core.save".into(), 0, Some("button")),
            ("core.tab".into(), 1, None)
        ]
    );
}

#[test]
fn the_tree_of_the_last_frame_stays_until_the_next_commit() {
    let binder = Binder::default();
    binder.begin();
    binder.record("core.tab".into(), None, None, None, None);
    binder.commit();
    binder.begin();
    binder.record("core.save".into(), None, None, None, None);
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.tab"]
    );
    binder.commit();
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.save"]
    );
}

/// Page draws a tab at 10, 20, a tab that its head keeps out of the layout, a text field and a label. Each handler writes what it
/// received into done.
struct Page {
    binder: Rc<Binder>,
    done: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let press = |done: Rc<RefCell<Vec<String>>>, tab: &'static str| -> Press {
            Rc::new(move |_, _| done.borrow_mut().push(tab.into()))
        };
        let done = self.done.clone();
        let value: Value =
            Rc::new(move |text, _, _| done.borrow_mut().push(format!("search {text}")));
        Root::new(binder.clone()).child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(20.))
                .flex_col()
                .child(
                    Bound::new(binder.clone(), "core.tab", div().w(px(30.)).h(px(40.)))
                        .role("button")
                        .on_press(press(self.done.clone(), "tab 0")),
                )
                .child(
                    Bound::absent(binder.clone(), "core.tab")
                        .role("button")
                        .on_press(press(self.done.clone(), "tab 1")),
                )
                .child(
                    Bound::new(binder.clone(), "core.search", div().w(px(80.)).h(px(24.)))
                        .role("textbox")
                        .on_value(value),
                )
                .child(Bound::new(
                    binder.clone(),
                    "core.label",
                    div().w(px(80.)).h(px(24.)),
                )),
        )
    }
}

/// drawn opens a window of Page on the GPUI test platform and draws one frame of it.
fn drawn(
    app: &mut TestAppContext,
) -> (Rc<Binder>, Rc<RefCell<Vec<String>>>, &mut VisualTestContext) {
    let binder = Rc::new(Binder::default());
    let done = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = app.add_window_view(|_, _| Page {
        binder: binder.clone(),
        done: done.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (binder, done, cx)
}

#[test]
fn a_rectangle_is_the_bounds_of_the_element_and_zero_for_an_element_out_of_the_layout() {
    let mut app = TestAppContext::single();
    let (binder, _, _) = drawn(&mut app);
    assert_eq!(
        binder.rect("core.tab", 0),
        Ok(Rect {
            bounds: Bounds::new(point(px(10.), px(20.)), size(px(30.), px(40.))),
            role: Some("button")
        })
    );
    assert_eq!(
        binder.rect("core.tab", 1),
        Ok(Rect {
            bounds: Bounds::default(),
            role: Some("button")
        })
    );
    assert_eq!(binder.rect("core.label", 0).map(|rect| rect.role), Ok(None));
}

#[test]
fn click_and_input_run_the_handlers_of_the_element() {
    let mut app = TestAppContext::single();
    let (binder, done, cx) = drawn(&mut app);
    cx.update(|window, cx| {
        binder
            .act("core.tab", 0, Action::Click, window, cx)
            .unwrap();
        binder
            .act("core.tab", 1, Action::Click, window, cx)
            .unwrap();
        binder
            .act("core.search", 0, Action::Input("abc".into()), window, cx)
            .unwrap();
    });
    assert_eq!(*done.borrow(), ["tab 0", "tab 1", "search abc"]);
}

#[test]
fn dispatch_and_an_action_without_its_handler_fail() {
    let mut app = TestAppContext::single();
    let (binder, done, cx) = drawn(&mut app);
    let refused = |code, message: &str| {
        Err(Refusal {
            code,
            message: message.into(),
        })
    };
    cx.update(|window, cx| {
        assert_eq!(
            binder.act("core.tab", 0, Action::Dispatch, window, cx),
            refused(FAILED, "the gpuikit workbench has no DOM events")
        );
        assert_eq!(
            binder.act("core.label", 0, Action::Click, window, cx),
            refused(FAILED, "element core.label takes no click")
        );
        assert_eq!(
            binder.act("core.tab", 0, Action::Input("x".into()), window, cx),
            refused(FAILED, "element core.tab takes no input")
        );
    });
    assert!(
        done.borrow().is_empty(),
        "a refused action ran a handler: {:?}",
        done.borrow()
    );
}

#[test]
fn a_request_for_a_name_or_an_index_without_an_element_fails() {
    let mut app = TestAppContext::single();
    let (binder, _, cx) = drawn(&mut app);
    assert_eq!(
        binder.rect("core.save", 0),
        Err(Refusal {
            code: UNREGISTERED,
            message: "element core.save has no element".into()
        })
    );
    let refusal = cx.update(|window, cx| binder.act("core.tab", 2, Action::Click, window, cx));
    assert_eq!(
        refusal,
        Err(Refusal {
            code: UNREGISTERED,
            message: "element core.tab has no element at index 2".into()
        })
    );
}
