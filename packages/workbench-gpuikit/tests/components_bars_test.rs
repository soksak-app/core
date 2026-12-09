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
    chrome::status_key_hint,
    components_bars::{StatusBar, StatusButton, StatusSpacer, StatusText},
    declarations::declarations,
    shortcuts::shortcut_hint,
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
            StatusBar::new(binder, "core.statusbar", (px(600.), height), p.bw, look)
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
    let bars = named(&binder, "core.statusbar");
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
    assert_eq!(
        named(&binder, "core.statusbar.project")[0]
            .facts
            .text
            .as_deref(),
        Some("core")
    );
    let notices = named(&binder, "core.statusbar.theme");
    assert_eq!(notices[0].role, Some("button"));
    assert_eq!(
        (notices[0].facts.text.as_deref(), notices[0].facts.disabled),
        (Some("midnight"), Some(false))
    );
    assert_eq!(
        bar.right() - notices[0].bounds.unwrap().right(),
        declarations().length("statusbar-pad"),
        "the spacer moves the button to the end of the bar"
    );
    press(cx, &notices[0]);
    assert_eq!(*seen.borrow(), 1);
}

/// The status bar of the work screen ends in the key hint of the settings, the key of `core.settings.open` in the key text of the
/// platform and ` 설정`, a text item of the bar after the spacer as the page and mygo draw it (F1987-7.00,
/// [status bar](../../../docs/spec/external-sidebars.md#status-bar)).
#[test]
fn the_work_status_bar_ends_in_the_key_hint_of_the_settings() {
    let key = shortcut_hint("core.settings.open");
    assert!(
        !key.is_empty(),
        "shortcuts.json gives core.settings.open a key"
    );
    assert_eq!(status_key_hint(), Some(format!("{key} 설정")));
}
