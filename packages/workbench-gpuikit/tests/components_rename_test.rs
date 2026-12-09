//! The rename field in a window of the GPUI test platform: it takes the focus, sends each typed text, commits on Enter and cancels on
//! Escape ([headers](../../../docs/spec/groups.md#headers)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{App, IntoElement, SharedString, TestAppContext, Window, px};
use soksak_workbench_gpuikit::{binder::Press, components_cards::TabRenameField};
use window::{draw, frame_look, named};

#[gpui_kit::test]
fn a_rename_field_sends_its_text_and_commits_or_cancels(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
    let record = {
        let seen = seen.clone();
        move |text: &'static str| -> Press {
            let seen = seen.clone();
            Rc::new(move |_, _| seen.borrow_mut().push(text.to_string()))
        }
    };
    let (commit, cancel) = (record("commit"), record("cancel"));
    let change = {
        let seen = seen.clone();
        Rc::new(move |text: SharedString, _: &mut Window, _: &mut App| {
            seen.borrow_mut().push(format!("set {text}"))
        })
    };
    let look = frame_look(2.);
    let (binder, inputs, cx) = draw(app, (1, 400.), move |binder, inputs| {
        vec![
            TabRenameField::new(
                binder,
                "core.rename.input",
                &inputs[0],
                (px(180.), px(12.)),
                false,
                look,
            )
            .on_change(change.clone())
            .on_commit(commit.clone())
            .on_cancel(cancel.clone())
            .into_any_element(),
        ]
    });
    let fields = named(&binder, "core.rename.input");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].role, Some("textbox"));
    assert_eq!(fields[0].facts.disabled, Some(false));
    let bounds = fields[0].bounds.unwrap();
    assert_eq!(
        (bounds.size.width, bounds.size.height),
        (px(180.), look.length("bar-tab-root-h")),
        "the field is as high as a tab root at the frame factor"
    );
    assert_eq!(look.length("bar-tab-root-h"), px(52.));
    // The field has the focus when it appears, so typing reaches it.
    cx.simulate_input("ab");
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("escape");
    assert_eq!(*seen.borrow(), ["set a", "set ab", "commit", "cancel"]);
    let value = fields[0].value.clone().unwrap();
    cx.update(|window, cx| value("home", window, cx));
    assert_eq!(
        cx.update(|_, cx| inputs[0].read(cx).value().to_string()),
        "home"
    );
    assert_eq!(seen.borrow().last().unwrap(), "set home");
}
