//! The status bar and its items in a window of the GPUI test platform: the bar is a group of its size, a named text is an element,
//! the button runs its press, and the spacer moves the items after it to the end of the bar.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{IntoElement, ParentElement, TestAppContext, px};
use soksak_workbench_gpuikit::{
    binder::Press,
    components_bars::{StatusBar, StatusButton, StatusSpacer, StatusText},
    declarations::declarations,
};
use window::{draw, frame_look, named, press};

#[gpui_kit::test]
fn a_status_bar_holds_its_items_from_both_ends(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(0));
    let pressed: Press = {
        let seen = seen.clone();
        Rc::new(move |_, _| *seen.borrow_mut() += 1)
    };
    let look = frame_look(1.);
    let height = declarations().length("statusbar-h");
    let (binder, _, cx) = draw(app, (0, 600.), move |binder, _| {
        let p = look.palette;
        vec![
            StatusBar::new(binder, "core.chrome.bottom", (px(600.), height), p.bw, look)
                .child(StatusText::new("core", p.fg2, look).named(binder, "core.statusbar.project"))
                .child(StatusText::new("·", p.muted, look))
                .child(StatusSpacer)
                .child(
                    StatusButton::new(binder, "core.statusbar.theme", "midnight", p.fg2, look)
                        .on_press(pressed.clone()),
                )
                .into_any_element(),
        ]
    });
    let bars = named(&binder, "core.chrome.bottom");
    assert_eq!(bars[0].role, Some("group"));
    let bar = bars[0].bounds.unwrap();
    assert_eq!((bar.size.width, bar.size.height), (px(600.), height));
    let branch = named(&binder, "core.statusbar.project")[0].bounds.unwrap();
    assert_eq!(
        branch.origin.x - bar.origin.x,
        declarations().length("statusbar-pad"),
        "the first item stands at the padding of the bar"
    );
    assert_eq!(
        branch.size.height,
        look.line(declarations().length("statusbar-text"))
    );
    let notices = named(&binder, "core.statusbar.theme");
    assert_eq!(notices[0].role, Some("button"));
    assert_eq!(
        bar.right() - notices[0].bounds.unwrap().right(),
        declarations().length("statusbar-pad"),
        "the spacer moves the button to the end of the bar"
    );
    press(cx, &notices[0]);
    assert_eq!(*seen.borrow(), 1);
}

#[gpui_kit::test]
fn an_unnamed_status_bar_is_no_element_and_its_items_are(app: &mut TestAppContext) {
    let look = frame_look(1.);
    let height = declarations().length("statusbar-h");
    let (binder, _, _) = draw(app, (0, 600.), move |binder, _| {
        let p = look.palette;
        vec![
            StatusBar::unnamed((px(600.), height), p.bw, look)
                .child(StatusText::new("core", p.fg2, look).named(binder, "core.statusbar.project"))
                .into_any_element(),
        ]
    });
    let names: Vec<_> = binder
        .tree()
        .into_iter()
        .map(|element| element.name.to_string())
        .collect();
    assert_eq!(names, ["core.statusbar.project"]);
}
