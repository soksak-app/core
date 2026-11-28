use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::appearance;

// The application appearance maps the dark flag to the mode dark or light (docs/spec/hosts.md#application-appearance).
// contract: host.appearance.reply-names-the-system-mode
#[test]
fn the_reply_names_the_mode_of_the_flag() {
    assert_eq!(
        serde_json::to_value(appearance::reply(true)).unwrap(),
        json!({"mode": "dark"})
    );
    assert_eq!(
        serde_json::to_value(appearance::reply(false)).unwrap(),
        json!({"mode": "light"})
    );
}

// Each change of the flag is emitted once as the event appearance with {mode}, and the start keeps no value of its own.
// contract: host.appearance.change-reaches-each-listener-once
#[test]
fn each_change_is_emitted_once_as_the_event_appearance() {
    let changed: Rc<RefCell<Option<appearance::Changed>>> = Rc::new(RefCell::new(None));
    let sink = changed.clone();
    let emitted: Rc<RefCell<Vec<(String, Value)>>> = Rc::new(RefCell::new(Vec::new()));
    let log = emitted.clone();
    appearance::start(
        move |on_change| {
            *sink.borrow_mut() = Some(on_change);
            Ok(())
        },
        move |name, payload| log.borrow_mut().push((name.to_string(), payload)),
    )
    .unwrap();
    assert!(
        emitted.borrow().is_empty(),
        "the start emitted {:?} before any change",
        emitted.borrow()
    );
    let on_change = changed.borrow_mut().take().unwrap();
    on_change(false);
    assert_eq!(
        *emitted.borrow(),
        vec![("appearance".to_string(), json!({"mode": "light"}))]
    );
}

// A host whose application has not started has no application appearance to read, so the call is refused with its text.
// contract: host.appearance.refuses-before-the-platform
#[test]
fn current_refuses_a_host_whose_application_has_not_started() {
    assert_eq!(
        appearance::current(),
        Err("appearance: the application is not started".to_string())
    );
}
