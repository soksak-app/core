//! The requests of the exposure for the entries that the views of a window registered: the choice of the view that answers a request
//! and the answer of a forward ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface),
//! [relay](../../../docs/spec/exposure.md#relay)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    registry::{FAILED, Refusal, UNREGISTERED},
    shell::{Model, Project},
    view_calls::Registration,
    view_exposure::{forward, forwarded, kind_of},
};

/// model returns a window that shows the project p, whose active space holds the card a with the tabs a1 and a2, a1 active, and
/// the card b with the tab b1, the focused card focused, and whose views registered entries; the plugin notes declares the
/// status notes.state and the element notes.editor.
fn model(focused: Option<&str>, entries: &[(&str, &str, &str)]) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [{"name": "notes.state"}], "element": [{"name": "notes.editor"}]},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let card = |card: &str, tabs: &[&str]| {
        json!({"card": card, "data": {"activeId": tabs[0], "tabs": tabs.iter()
            .map(|tab| json!({"id": tab, "plugin": "notes", "title": tab, "role": null}))
            .collect::<Vec<Value>>()}})
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", &["a1", "a2"])},
        {"share": 0.5, "node": card("b", &["b1"])},
    ]}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 1, "focusedId": focused}}],
        }),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    model.registrations = entries
        .iter()
        .map(|(surface, kind, name)| Registration {
            surface: surface.to_string(),
            generation: 1,
            kind: kind.to_string(),
            name: name.to_string(),
        })
        .collect();
    model
}

fn unregistered(message: &str) -> Result<Option<String>, Refusal> {
    Err(Refusal {
        code: UNREGISTERED,
        message: message.to_string(),
    })
}

#[test]
fn a_request_names_the_kind_of_its_entry() {
    assert_eq!(kind_of("status.watch"), Some("status"));
    assert_eq!(kind_of("command.run"), Some("command"));
    assert_eq!(kind_of("element.act"), Some("element"));
    assert_eq!(kind_of("exposure.list"), None);
}

/// A request without surface goes to the active tab of the focused card, then to the first visible surface, then to the latest
/// registration of the name.
#[test]
fn a_request_without_surface_goes_to_the_focused_tab_then_a_visible_surface_then_the_latest_registration()
 {
    let entries = [
        ("b1", "status", "notes.state"),
        ("a1", "status", "notes.state"),
        ("a2", "status", "notes.state"),
    ];
    let get = json!({"name": "notes.state"});
    let visible = ["b1".to_string(), "a1".to_string()];
    assert_eq!(
        model(Some("a"), &entries).forward_target("status.get", &get, &visible),
        Ok(Some("a1".to_string()))
    );
    assert_eq!(
        model(Some("b"), &entries).forward_target("status.watch", &get, &[]),
        Ok(Some("b1".to_string()))
    );
    assert_eq!(
        model(None, &entries).forward_target("status.get", &get, &visible),
        Ok(Some("b1".to_string()))
    );
    assert_eq!(
        model(None, &entries).forward_target("status.get", &get, &[]),
        Ok(Some("a2".to_string()))
    );
    assert_eq!(
        model(Some("a"), &entries[2..]).forward_target("status.unwatch", &get, &[]),
        Ok(Some("a2".to_string())),
        "the focused tab did not register the name"
    );
}

/// A request with surface goes to that surface when it registered the name, and is refused with 1002 otherwise; a name of the views
/// that no view registered is refused with 1002, and a name that no view declares is left to the window.
#[test]
fn a_request_with_surface_goes_to_that_surface_and_an_unregistered_name_is_refused() {
    let entries = [
        ("a1", "status", "notes.state"),
        ("a2", "command", "core.surface.hit"),
    ];
    let window = model(Some("a"), &entries);
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": "a1"}),
            &[]
        ),
        Ok(Some("a1".to_string()))
    );
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": "b1"}),
            &[]
        ),
        unregistered("surface b1 has not registered status notes.state")
    );
    assert_eq!(
        window.forward_target(
            "command.run",
            &json!({"name": "core.surface.hit", "params": {"x": 1, "y": 1}}),
            &[]
        ),
        Ok(Some("a2".to_string()))
    );
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": 1}),
            &[]
        ),
        Ok(None),
        "the window refuses a surface of another type"
    );
    assert_eq!(
        model(Some("a"), &[]).forward_target("status.get", &json!({"name": "notes.state"}), &[]),
        unregistered("status notes.state is not registered")
    );
    assert_eq!(
        model(Some("a"), &[]).forward_target(
            "status.get",
            &json!({"name": "core.surface.document"}),
            &[]
        ),
        unregistered("status core.surface.document is not registered")
    );
    assert_eq!(
        window.forward_target("status.get", &json!({"name": "core.grid"}), &[]),
        Ok(None)
    );
    assert_eq!(
        window.forward_target("exposure.list", &json!({"name": "notes.state"}), &[]),
        Ok(None)
    );
}

#[test]
fn an_element_request_of_a_view_is_refused_as_not_implemented() {
    let window = model(Some("a"), &[("a1", "element", "notes.editor")]);
    assert_eq!(
        window.forward_target("element.rect", &json!({"name": "notes.editor"}), &[]),
        Err(Refusal {
            code: FAILED,
            message: "element.rect of the element notes.editor of the view a1 is not implemented in the gpuikit workbench"
                .to_string()
        })
    );
}

/// The forward of a request is the origin of the forward, and its answer is the result or the refusal of the view.
#[test]
fn a_forward_answers_the_result_or_the_refusal_of_the_view() {
    assert_eq!(
        forward("a1", 7, "status.get", &json!({"name": "notes.state"})),
        json!({"surface": "a1", "method": "status.get", "params": {"name": "notes.state"}, "origin": 7})
    );
    assert_eq!(
        forwarded(Ok(json!({"result": {"a": 1}}))),
        Ok(json!({"a": 1}))
    );
    assert_eq!(
        forwarded(Ok(
            json!({"error": {"code": 1003, "message": "surface a1 closed"}})
        )),
        Err(Refusal {
            code: 1003,
            message: "surface a1 closed".to_string()
        })
    );
    assert_eq!(
        forwarded(Ok(json!({"x": 1}))),
        Err(Refusal {
            code: FAILED,
            message: "exposureForward answered {\"x\":1}, not {result} or {error}".to_string()
        })
    );
    assert_eq!(
        forwarded(Err("the window closed".to_string())),
        Err(Refusal {
            code: FAILED,
            message: "the window closed".to_string()
        })
    );
}
