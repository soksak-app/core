//! The toasts of a window ([toasts](../../../docs/spec/notifications.md#toasts)): `core.toasts` reports the shown error notices newest
//! first with the title of their error line, the card form shows three toasts and counts the rest, the deck shows every toast, and the
//! line form shows one toast whose count opens the list of the others through `core.toasts.list`; a toast that holds the keyboard
//! focus is held, as a toast under the pointer is.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
    toasts::notice_line,
};

/// open opens a window of 1200 by 800 that shows the project home with the toast form style and the errors errors, and draws a frame.
fn open<'a>(
    app: &'a mut TestAppContext,
    style: &str,
    errors: &[&str],
) -> (Entity<Shell>, Rc<Binder>, &'a mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[]).expect("the declared model");
    model.common.insert("toastStyle".into(), json!(style));
    for error in errors {
        model.fail("workbench", error.to_string());
    }
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let drawn = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(drawn, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, binder, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// status reads the status core.toasts of the window.
fn toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.toasts"}), &changed)
        })
    })
    .expect("the status core.toasts")
}

/// count returns the number of the elements of name of the last frame.
fn count(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name)
        .count()
}

const ERRORS: [&str; 5] = [
    "core.home.pin: the write failed",
    "second",
    "third error",
    "fourth: one\ntwo",
    "fifth",
];

#[gpui_kit::test]
fn the_card_form_shows_three_toasts_and_counts_the_rest(app: &mut TestAppContext) {
    let (shell, binder, cx) = open(app, "card", &ERRORS);
    // The id of a toast is the id of the error notice of its error in the notice center.
    let ids: Vec<String> = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        model
            .failures
            .iter()
            .map(|failure| failure.notice.clone())
            .collect()
    });
    assert_eq!(
        toasts(&shell, cx),
        json!({"toasts": [
            {"id": ids[4], "kind": "error", "title": "fifth", "count": 1, "remaining": null},
            {"id": ids[3], "kind": "error", "title": "fourth", "count": 1, "remaining": null},
            {"id": ids[2], "kind": "error", "title": "third error", "count": 1, "remaining": null},
            {"id": ids[1], "kind": "error", "title": "second", "count": 1, "remaining": null},
            {"id": ids[0], "kind": "error", "title": "core.home.pin", "count": 1, "remaining": null},
        ], "listOpen": false})
    );
    assert_eq!(count(&binder, "core.notices.close"), 3);
    assert_eq!(count(&binder, "core.toasts.more"), 1);
}

#[gpui_kit::test]
fn the_deck_form_shows_every_toast(app: &mut TestAppContext) {
    let (_, binder, cx) = open(app, "deck", &ERRORS);
    redraw(cx);
    assert_eq!(count(&binder, "core.notices.close"), 5);
    assert_eq!(count(&binder, "core.toasts.more"), 0);
}

#[gpui_kit::test]
fn the_count_of_the_line_form_opens_and_closes_the_list_of_the_other_toasts(
    app: &mut TestAppContext,
) {
    let (shell, binder, cx) = open(app, "line", &ERRORS);
    assert_eq!(count(&binder, "core.notices.close"), 1);
    let more = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.toasts.more")
        .expect("the count of the line form");
    let press = more.press.expect("the count has a press");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    assert_eq!(toasts(&shell, cx)["listOpen"], true);
    assert_eq!(
        count(&binder, "core.notices.close"),
        5,
        "the list shows the other toasts"
    );
    let answered = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.toasts.list", &json!({"open": false}), cx)
        })
    });
    assert_eq!(answered, Ok(Value::Null));
    redraw(cx);
    assert_eq!(toasts(&shell, cx)["listOpen"], false);
    assert_eq!(count(&binder, "core.notices.close"), 1);
}

#[gpui_kit::test]
fn a_toast_that_holds_the_keyboard_focus_is_held(app: &mut TestAppContext) {
    let (shell, _, cx) = open(app, "card", &ERRORS[..1]);
    let id: String = cx.update(|_, cx| shell.read(cx).model().failures[0].notice.clone());
    let held =
        |cx: &mut VisualTestContext| cx.update(|_, cx| shell.read(cx).model().toast_held(&id));
    assert!(
        !held(cx),
        "a toast without the pointer and the focus is not held"
    );
    // The focus in the toast holds it at the next frame, as the pointer on it does
    // ([toasts](../../../docs/spec/notifications.md#toasts)).
    cx.update(|window, cx| {
        let handle = shell
            .read(cx)
            .toast_focus(&id)
            .expect("the focus handle of the shown toast")
            .clone();
        window.focus(&handle, cx);
    });
    redraw(cx);
    assert!(
        held(cx),
        "the toast that holds the keyboard focus is not held"
    );
}

#[test]
fn an_error_line_gives_the_title_and_the_text_of_its_notice() {
    let pair = |title: &str, text: &str| (title.to_string(), text.to_string());
    assert_eq!(
        notice_line("place: reason: more"),
        pair("place", "reason: more")
    );
    assert_eq!(notice_line("a\nb"), pair("a · b", ""));
    assert_eq!(notice_line(""), pair("error", ""));
    let words = format!("{} {}", "w".repeat(100), "x".repeat(30));
    assert_eq!(notice_line(&words), pair(&"w".repeat(100), &"x".repeat(30)));
    let long = "y".repeat(130);
    assert_eq!(notice_line(&long), pair(&"y".repeat(120), &"y".repeat(10)));
}
