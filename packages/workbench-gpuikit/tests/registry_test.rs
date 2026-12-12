//! The registry answers the element requests of the exposure from the element tree of the last frame, and refuses each request
//! that the page refuses with the same code and message ([exposure](../../../docs/spec/exposure.md#errors),
//! [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), K1).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use gpui_kit::{IntoElement, ParentElement, Styled, TestAppContext, VisualTestContext, div, px};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press, Value as Input},
    components_binder::Bound,
    registry::{
        FAILED, INERT, INVALID_PARAMS, Refusal, UNKNOWN_METHOD, UNKNOWN_NAME, UNREGISTERED, answer,
    },
};
use window::draw;

/// Done holds what the handlers of a scene received, in their order.
type Done = Rc<RefCell<Vec<String>>>;

/// scene draws, in a column at the top left of the window: a card tab at 0, 0 that 30 by 40 points take, a card tab that its head
/// keeps out of the layout, a card tab at 0, 40 that 30 by 40 points take and that a press reaches, the search field of the project
/// home, which takes a value, two add buttons of the project home, a name that the declaration does not mark many, and the close
/// button of the debug view, which takes a press. When dialog holds, the close button lies in the card of the debug view, which is
/// a dialog, and the first card tab lies outside it.
fn scene(app: &mut TestAppContext, dialog: bool) -> (Rc<Binder>, Done, &mut VisualTestContext) {
    let done: Done = Rc::new(RefCell::new(Vec::new()));
    let (binder, _, cx) = draw(app, (0, 400.), {
        let done = done.clone();
        move |binder, _| {
            let press = |text: &'static str| -> Press {
                let done = done.clone();
                Rc::new(move |_, _| done.borrow_mut().push(text.into()))
            };
            let value: Input = {
                let done = done.clone();
                Rc::new(move |text, _, _| done.borrow_mut().push(format!("search {text}")))
            };
            let tab = |index: usize| {
                Bound::new(binder.clone(), "core.card.tab", div().w(px(30.)).h(px(40.)))
                    .on_press(press(["tab 0", "tab 1", "tab 2"][index]))
            };
            let close = Bound::new(
                binder.clone(),
                "core.debug.close",
                div().w(px(20.)).h(px(20.)),
            )
            .role("button")
            .on_press(press("close"));
            let close = if dialog {
                Bound::new(binder.clone(), "core.debug.card", div().child(close))
                    .role("dialog")
                    .into_any_element()
            } else {
                close.into_any_element()
            };
            vec![
                tab(0).into_any_element(),
                Bound::absent(binder.clone(), "core.card.tab")
                    .on_press(press("tab 1"))
                    .into_any_element(),
                tab(2).into_any_element(),
                Bound::new(
                    binder.clone(),
                    "core.home.search",
                    div().w(px(80.)).h(px(24.)),
                )
                .role("textbox")
                .on_value(value)
                .into_any_element(),
                Bound::new(binder.clone(), "core.home.add", div().w(px(10.)).h(px(10.)))
                    .into_any_element(),
                Bound::new(binder.clone(), "core.home.add", div().w(px(10.)).h(px(10.)))
                    .into_any_element(),
                close,
            ]
        }
    });
    (binder, done, cx)
}

/// ask answers the request method with params from the tree of the last frame of the window.
fn ask(
    binder: &Binder,
    cx: &mut VisualTestContext,
    method: &str,
    params: Value,
) -> Result<Value, Refusal> {
    cx.update(|window, cx| answer(binder, method, &params, window, cx))
}

/// numbers turns each number of value into a float, so a reply compares with a case by the values of its numbers.
fn numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => json!(number.as_f64().expect("a finite number")),
        Value::Array(items) => Value::Array(items.into_iter().map(numbers).collect()),
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(key, value)| (key, numbers(value)))
                .collect(),
        ),
        other => other,
    }
}

/// case_reply returns the reply of the step of the endpoint case name that answers the request id.
fn case_reply(name: &str, id: u64) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../docs/spec/cases/endpoint/{name}.json"));
    let text = std::fs::read_to_string(&path).expect("the endpoint case");
    let case: Value = serde_json::from_str(&text).expect("the endpoint case is JSON");
    case["steps"]
        .as_array()
        .expect("the steps of the case")
        .iter()
        .find_map(|step| (step["reply"]["id"] == id).then(|| step["reply"]["result"].clone()))
        .expect("the reply of the request")
}

/// A rectangle answers the bounds of the element in the wire form of the endpoint case element-rect-and-act, and an element that its
/// component keeps out of the layout answers zeros with its index kept.
#[test]
fn an_element_request_answers_from_the_element_tree() {
    let mut app = TestAppContext::single();
    let (binder, _, cx) = scene(&mut app, false);
    let shape = numbers(case_reply("element-rect-and-act", 1));
    let rect = ask(
        &binder,
        cx,
        "element.rect",
        json!({"name": "core.card.tab", "index": 2}),
    )
    .unwrap();
    assert_eq!(
        numbers(rect),
        numbers(
            json!({"x": 0, "y": 40, "width": 30, "height": 40, "zoom": 1, "role": null, "document": {"x": 0, "y": 0}})
        )
    );
    assert_eq!(
        shape.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["x", "y", "width", "height", "zoom", "role", "document"],
        "the wire form of the case changed"
    );
    assert_eq!(
        numbers(
            ask(
                &binder,
                cx,
                "element.rect",
                json!({"name": "core.card.tab", "index": 1})
            )
            .unwrap()
        ),
        numbers(
            json!({"x": 0, "y": 0, "width": 0, "height": 0, "zoom": 1, "role": null, "document": {"x": 0, "y": 0}})
        )
    );
    assert_eq!(
        ask(
            &binder,
            cx,
            "element.rect",
            json!({"name": "core.home.search"})
        )
        .unwrap()["role"],
        "textbox"
    );
}

/// A click runs the press handler of the element and an input runs its value handler, each answering null as the endpoint case
/// element-rect-and-act answers; the element that its component keeps out of the layout takes the press of a request.
#[test]
fn an_element_action_reaches_the_element() {
    let mut app = TestAppContext::single();
    let (binder, done, cx) = scene(&mut app, false);
    let null = case_reply("element-rect-and-act", 2);
    for (params, text) in [
        (
            json!({"name": "core.card.tab", "index": 2, "action": "click"}),
            "tab 2",
        ),
        (
            json!({"name": "core.card.tab", "index": 1, "action": "click"}),
            "tab 1",
        ),
        (json!({"name": "core.card.tab", "action": "click"}), "tab 0"),
        (
            json!({"name": "core.home.search", "action": "input", "value": "after"}),
            "search after",
        ),
    ] {
        assert_eq!(
            ask(&binder, cx, "element.act", params.clone()),
            Ok(null.clone()),
            "{params}"
        );
        assert_eq!(
            done.borrow().last().map(String::as_str),
            Some(text),
            "{params}"
        );
    }
}

/// An element behind an open dialog answers its place, and an action on it is refused in words that say why; an element in the
/// dialog takes its action.
#[test]
fn an_element_behind_a_dialog_answers_its_place_and_refuses_an_action() {
    let mut app = TestAppContext::single();
    let (binder, done, cx) = scene(&mut app, true);
    let rect = ask(
        &binder,
        cx,
        "element.rect",
        json!({"name": "core.card.tab"}),
    )
    .unwrap();
    assert_eq!(numbers(rect["height"].clone()), json!(40.0));
    assert_eq!(
        ask(
            &binder,
            cx,
            "element.act",
            json!({"name": "core.card.tab", "action": "hover"})
        ),
        Err(Refusal {
            code: INERT,
            message: "element core.card.tab is behind the open dialog and takes no action".into()
        })
    );
    assert_eq!(
        ask(
            &binder,
            cx,
            "element.act",
            json!({"name": "core.debug.close", "action": "click"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(*done.borrow(), ["close"]);
}

/// Without an open dialog no element is inert.
#[test]
fn without_a_dialog_no_element_is_inert() {
    let mut app = TestAppContext::single();
    let (binder, _, _) = scene(&mut app, false);
    assert!(binder.tree().iter().all(|element| !element.inert));
}

/// Each request that the page refuses is refused with the code and the message of the page.
#[test]
fn an_element_request_is_refused_as_the_page_refuses_it() {
    let mut app = TestAppContext::single();
    let (binder, done, cx) = scene(&mut app, false);
    for (method, params, code, message) in [
        (
            "element.query",
            json!({"name": "core.card.tab"}),
            UNKNOWN_METHOD,
            "unknown method element.query",
        ),
        (
            "element.rect",
            json!({}),
            INVALID_PARAMS,
            "element.rect requires name",
        ),
        (
            "element.rect",
            json!({"name": 3}),
            INVALID_PARAMS,
            "element.rect requires name",
        ),
        (
            "element.act",
            json!([]),
            INVALID_PARAMS,
            "element.act requires name",
        ),
        (
            "element.rect",
            json!({"name": "core.absent"}),
            UNKNOWN_NAME,
            "unknown element core.absent",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": 0, "address": {}}),
            INVALID_PARAMS,
            "a request gives index or address, not both",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "address": {}}),
            INVALID_PARAMS,
            "element core.card.tab takes no address",
        ),
        (
            "element.rect",
            json!({"name": "core.home.remove-ask"}),
            UNREGISTERED,
            "element core.home.remove-ask has no element",
        ),
        (
            "element.rect",
            json!({"name": "core.home.add"}),
            UNREGISTERED,
            "element core.home.add has 2 elements",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": 3}),
            UNREGISTERED,
            "element core.card.tab has no element at index 3",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": -1}),
            INVALID_PARAMS,
            "index must be a non-negative integer",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": 1.5}),
            INVALID_PARAMS,
            "index must be a non-negative integer",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": null}),
            INVALID_PARAMS,
            "index must be a non-negative integer",
        ),
        (
            "element.rect",
            json!({"name": "core.card.tab", "index": "1"}),
            INVALID_PARAMS,
            "index must be a non-negative integer",
        ),
        (
            "element.act",
            json!({"name": "core.home.search", "action": "input"}),
            INVALID_PARAMS,
            "input requires a string value",
        ),
        (
            "element.act",
            json!({"name": "core.home.search", "action": "input", "value": 3}),
            INVALID_PARAMS,
            "input requires a string value",
        ),
        (
            "element.act",
            json!({"name": "core.card.tab", "action": "dispatch", "event": {"type": "click"}}),
            FAILED,
            "the gpuikit workbench has no DOM events",
        ),
        (
            "element.act",
            json!({"name": "core.card.tab", "action": "hover"}),
            INVALID_PARAMS,
            "unknown action hover",
        ),
        (
            "element.act",
            json!({"name": "core.card.tab", "action": 3}),
            INVALID_PARAMS,
            "unknown action 3",
        ),
        (
            "element.act",
            json!({"name": "core.card.tab"}),
            INVALID_PARAMS,
            "unknown action undefined",
        ),
        (
            "element.act",
            json!({"name": "core.card.tab", "action": "input", "value": "x"}),
            FAILED,
            "element core.card.tab takes no input",
        ),
        (
            "element.act",
            json!({"name": "core.home.search", "action": "click"}),
            FAILED,
            "element core.home.search takes no click",
        ),
    ] {
        assert_eq!(
            ask(&binder, cx, method, params.clone()),
            Err(Refusal {
                code,
                message: message.into()
            }),
            "{method} {params}"
        );
    }
    assert!(
        done.borrow().is_empty(),
        "a refused request ran a handler: {:?}",
        done.borrow()
    );
}

/// An element name that the declaration does not hold, as a spec of a plugin may give, keeps its name and queues its error once.
#[test]
fn an_undeclared_element_name_queues_its_error_when_the_element_is_built() {
    soksak_workbench_gpuikit::components::take_draw_errors();
    let _ = Bound::absent(Rc::new(Binder::default()), "core.absent");
    assert_eq!(
        soksak_workbench_gpuikit::components::take_draw_errors(),
        ["element name core.absent is not declared"]
    );
}

/// An element name that a mounted spec surface of the window declares is a name of the binder, as the binder of the mygo workbench takes
/// it (specElement): the generated kinds draw the names of the spec tree, which no core declaration holds
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface), F2175). A core name stays strict, and a name that
/// no spec surface declares still queues its error.
#[test]
fn an_element_name_that_a_spec_surface_declares_is_a_name_of_the_binder() {
    soksak_workbench_gpuikit::components::take_draw_errors();
    let binder = Rc::new(Binder::default());
    binder.set_spec_elements(["room.input".to_string(), "core.absent".to_string()].into_iter().collect());
    let _ = Bound::absent(binder.clone(), "room.input");
    assert_eq!(soksak_workbench_gpuikit::components::take_draw_errors(), Vec::<String>::new());
    let _ = Bound::absent(binder.clone(), "core.absent");
    let _ = Bound::absent(binder, "room.other");
    assert_eq!(
        soksak_workbench_gpuikit::components::take_draw_errors(),
        ["element name core.absent is not declared", "element name room.other is not declared"]
    );
}

/// A command that the declaration does not hold leaves the element without a command and queues its error once.
#[test]
fn an_undeclared_command_queues_its_error_when_the_element_is_built() {
    soksak_workbench_gpuikit::components::take_draw_errors();
    let _ = Bound::absent(Rc::new(Binder::default()), "core.card.tab").command("core.absent");
    assert_eq!(
        soksak_workbench_gpuikit::components::take_draw_errors(),
        ["command core.absent is not declared"]
    );
}

/// The element tree holds the declared command of each element that names one.
#[test]
fn the_tree_holds_the_command_of_an_element() {
    let mut app = TestAppContext::single();
    let (binder, _, _) = draw(&mut app, (0, 100.), |binder, _| {
        vec![
            Bound::new(
                binder.clone(),
                "core.debug.close",
                div().w(px(10.)).h(px(10.)),
            )
            .command("core.debug.close")
            .into_any_element(),
        ]
    });
    assert_eq!(
        binder.tree()[0]
            .command
            .as_ref()
            .map(|command| command.to_string()),
        Some("core.debug.close".to_string())
    );
}
