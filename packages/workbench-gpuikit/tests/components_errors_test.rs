//! The toast components in a window of the GPUI test platform: the box of a toast keeps the declared padding around its body, and its
//! close control and the count of the toasts that the stack does not show record their names and run their press
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    App, Bounds, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div,
    point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{Look, Palette},
    components_binder::{Bound, Root},
    components_errors::{
        Align, toast_body, toast_box, toast_close, toast_more, toast_popup, toast_stack,
        toast_title,
    },
    declarations::declarations,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

const BODY: f32 = 40.;

struct Toasts {
    binder: Rc<Binder>,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Toasts {
    fn press(&self, entry: &'static str) -> Press {
        let log = self.log.clone();
        Rc::new(move |_: &mut Window, _: &mut App| log.borrow_mut().push(entry))
    }
}

impl Render for Toasts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let width = declarations().length("toast-width");
        Root::new(binder.clone())
            .child(toast_popup(
                Bounds::new(point(px(20.), px(100.)), size(width, px(300.))),
                toast_stack(
                    Align::End,
                    toast_box(
                        &look,
                        px(10.),
                        width,
                        vec![
                            toast_body(div().child(toast_title(&look, "The save failed.")).child(
                                Bound::new(
                                    binder.clone(),
                                    "core.notices.action",
                                    div().w_full().h(px(BODY)),
                                ),
                            ))
                            .into_any_element(),
                            toast_close(binder, &look, "e1", "Close", self.press("close"))
                                .into_any_element(),
                        ],
                    ),
                ),
            ))
            .child(toast_more(
                binder,
                &look,
                px(30.),
                px(60.),
                "+2",
                self.press("more"),
            ))
    }
}

#[test]
fn a_toast_keeps_the_declared_padding_and_its_controls_record_their_press() {
    let binder = Rc::new(Binder::default());
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Toasts {
        binder: binder.clone(),
        log: log.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    let find = |name: &str| {
        tree.iter()
            .find(|element| element.name == name)
            .unwrap_or_else(|| panic!("the tree holds no {name}"))
    };
    let body = find("core.notices.action")
        .bounds
        .expect("the body has no bounds");
    let close = find("core.notices.close");
    let close_bounds = close.bounds.expect("the close control has no bounds");
    let declared = declarations();
    let (pad_x, pad_top, pad_right, gap): (f32, f32, f32, f32) = (
        declared.length("toast-pad-x").into(),
        declared.length("toast-pad-top").into(),
        declared.length("toast-pad-right").into(),
        declared.length("toast-gap").into(),
    );
    let width: f32 = declared.length("toast-width").into();
    assert_eq!(body.origin.x, px(20. + pad_x));
    assert!(
        body.origin.y > px(100. + pad_top),
        "the title stands below the body"
    );
    assert_eq!(body.size.height, px(BODY));
    // The close control ends at the right padding of the box, and the body takes the width that it leaves.
    assert_eq!(
        close_bounds.origin.x + close_bounds.size.width,
        px(20. + width - pad_right)
    );
    assert_eq!(
        body.origin.x + body.size.width,
        close_bounds.origin.x - px(gap)
    );
    assert_eq!(close.role, Some("button"));

    let more = find("core.toasts.more");
    assert_eq!(more.role, Some("button"));
    assert_eq!(
        more.bounds.map(|bounds| bounds.origin),
        Some(point(px(30.), px(60.)))
    );
    for name in ["core.notices.close", "core.toasts.more"] {
        let press = find(name).press.clone().expect("a control has no press");
        cx.update(|window, cx| press(window, cx));
    }
    assert_eq!(*log.borrow(), ["close", "more"]);
}
