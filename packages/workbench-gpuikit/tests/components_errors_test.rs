//! The toast components in a window of the GPUI test platform: the box of a toast keeps the declared padding around its body, and its
//! close control and the count of the toasts that the stack does not show record their names and run their press
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    App, Context, IntoElement, ParentElement, Render, ScrollHandle, Styled, TestAppContext, Window,
    div, px,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{Look, Palette},
    components_binder::{Bound, Root},
    components_errors::{ToastBody, ToastBox, ToastClose, ToastMore, ToastStack, ToastTitle},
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
        // The stack lies toast-right from the right edge of a window 800 high, so its toasts start at 20, and toast-bottom above the
        // status bar at 400 + toast-bottom, so they end at 400.
        let window = px(20.) + declarations().length("toast-right") + width;
        let bar = px(400.) + declarations().length("toast-bottom");
        let stack = ToastStack::new(
            "card",
            false,
            window,
            bar,
            px(800.),
            ScrollHandle::new(),
            look.unframed(),
        );
        Root::new(binder.clone()).child(
            div().relative().w(window).h(px(800.)).child(
                [
                    ToastMore::new(binder, "core.toasts.more", "+2", "", look.unframed())
                        .on_press(self.press("more"))
                        .into_any_element(),
                    // The stack holds the box toast-width wide, as the toasts of the window hold it.
                    div()
                        .w(width)
                        .flex()
                        .flex_col()
                        .child(
                            ToastBox::new(look.unframed())
                                .part(
                                    ToastBody::new(look.unframed())
                                        .part(ToastTitle::new(
                                            "The save failed.",
                                            look.palette.fg,
                                            look.unframed(),
                                        ))
                                        .part(Bound::new(
                                            binder.clone(),
                                            "core.notices.action",
                                            div().w_full().h(px(BODY)),
                                        )),
                                )
                                .part(
                                    ToastClose::new(
                                        binder,
                                        "core.notices.close",
                                        "Close",
                                        "settings-close",
                                        "e1",
                                        look.unframed(),
                                    )
                                    .on_press(self.press("close")),
                                ),
                        )
                        .into_any_element(),
                ]
                .into_iter()
                .fold(stack, |stack, item| stack.part(item)),
            ),
        )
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
    // The box draws a line of the width bw of the palette on each side inside its width (toastBox of docs/spec/components/toast.json).
    let bw: f32 = look().palette.bw.into();
    assert_eq!(body.origin.x, px(20. + bw + pad_x));
    assert!(
        body.origin.y > px(100. + pad_top),
        "the title stands below the body"
    );
    assert_eq!(body.size.height, px(BODY));
    // The close control ends at the right padding of the box, and the body takes the width that it leaves.
    assert_eq!(
        close_bounds.origin.x + close_bounds.size.width,
        px(20. + width - bw - pad_right)
    );
    assert_eq!(
        body.origin.x + body.size.width,
        close_bounds.origin.x - px(gap)
    );
    assert_eq!(close.role, Some("button"));

    let more = find("core.toasts.more");
    assert_eq!(more.role, Some("button"));
    let more_bounds = more.bounds.expect("the count has no bounds");
    assert_eq!(
        more_bounds.origin.x + more_bounds.size.width,
        px(20. + width),
        "the count stands at the right edge of the stack of the card form"
    );
    for name in ["core.notices.close", "core.toasts.more"] {
        let press = find(name).press.clone().expect("a control has no press");
        cx.update(|window, cx| press(window, cx));
    }
    assert_eq!(*log.borrow(), ["close", "more"]);
    let facts = |name: &str| (find(name).facts.text.clone(), find(name).facts.disabled);
    assert_eq!(
        facts("core.notices.close"),
        (Some("Close".into()), Some(false))
    );
    assert_eq!(facts("core.toasts.more"), (Some("+2".into()), Some(false)));
}

/// The stack stands at the bottom of its popup, as the toasts of the design rise from the bottom of the window: the box of the last
/// toast ends at the bottom edge of the popup ([toasts](../../../docs/spec/notifications.md#toasts)).
#[test]
fn the_toast_stack_stands_at_the_bottom_of_its_popup() {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Toasts {
        binder: binder.clone(),
        log: Rc::default(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let body = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.notices.action")
        .and_then(|element| element.bounds)
        .expect("the body of the toast in the layout");
    // The box ends one border line below its bottom padding: toastBox frames its four sides in edge.
    let pad_bottom: f32 = declarations().length("toast-pad-bottom").into();
    // The box draws its bottom line of the width bw inside its height, below the padding of the body (toastBox of the spec).
    let bw = look().palette.bw;
    assert_eq!(
        body.origin.y + body.size.height + px(pad_bottom) + bw,
        px(100. + 300.)
    );
}
