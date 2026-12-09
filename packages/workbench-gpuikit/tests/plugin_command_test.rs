//! A command of a plugin that an element of the window runs, such as the Search of a plugin page: the window forwards it to the view
//! that registered it, as a request of the window itself, and refuses a command that no view registered
//! ([relay](../../../docs/spec/exposure.md#relay), [controls](../../../docs/spec/settings.md#controls)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    placement::service_id,
    shell::{Model, Project, Shell},
    view_calls::Registration,
};

/// model returns a window that shows the project p with the card a and its tab a1 of the plugin notes, focused, whose plugin declares
/// the command notes.find with the text parameter query, and whose view of a1 registered the commands of registered.
fn model(registered: &[&str]) -> Model {
    service_model(registered, false)
}

/// service_model returns the window of [model], whose plugin notes also declares a service when service holds; the service then
/// registered the commands of registered as well.
fn service_model(registered: &[&str], service: bool) -> Model {
    let mut notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"commands": [{"name": "notes.find",
            "params": {"type": "object", "properties": {"query": {"type": "string"}}}}]},
    });
    if service {
        notes["service"] = json!({"page": "service.html"});
    }
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let state = json!({"root": {"card": "a", "data": {"activeId": "a1",
        "tabs": [{"id": "a1", "plugin": "notes", "title": "a1", "role": null, "origin": {"directory": null}}]}}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 1, "focusedId": "a"}}],
        }),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    let surfaces = match service {
        true => vec!["a1".to_string(), service_id("main", "notes")],
        false => vec!["a1".to_string()],
    };
    model.registrations = surfaces
        .iter()
        .flat_map(|surface| {
            registered.iter().map(move |name| Registration {
                surface: surface.clone(),
                generation: 1,
                kind: "command".to_string(),
                name: name.to_string(),
            })
        })
        .collect();
    model
}

/// open opens a window of model whose host records each exposureForward argument in forwards and answers it with the result null.
fn open(
    app: &mut TestAppContext,
    model: Model,
    forwards: Arc<Mutex<Vec<Value>>>,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "exposureForward" => {
            forwards.lock().expect("the forwards").push(argument);
            Ok(json!({"result": null}))
        }
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        // The window reads the plugin state when it opens and places the view of a1, which this host holds without a frame.
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx)
}

/// failures returns the places and the texts of the errors that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    })
}

/// A command of a plugin that the view of a tab registered goes from an element of the window to that view through
/// `exposureForward`, as a request of the window itself.
#[test]
fn a_plugin_command_of_an_element_goes_to_the_view_that_registered_it() {
    let mut app = TestAppContext::single();
    let forwards = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = open(&mut app, model(&["notes.find"]), forwards.clone());
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("notes.find", &json!({"query": "x"}), cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        *forwards.lock().expect("the forwards"),
        [json!({"surface": "a1", "method": "command.run",
            "params": {"name": "notes.find", "params": {"query": "x"}}})]
    );
}

/// A command of a plugin that no view registered is refused as unregistered, and nothing is forwarded.
#[test]
fn a_plugin_command_that_no_view_registered_is_refused() {
    let mut app = TestAppContext::single();
    let forwards = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = open(&mut app, model(&[]), forwards.clone());
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("notes.find", &json!({"query": "x"}), cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(failures(&shell, cx).len(), 1);
    assert!(forwards.lock().expect("the forwards").is_empty());
}

/// A command of a plugin with a service goes from an element of the window to the service, which answers a request without `surface`
/// for a name of its plugin first, so the command does not depend on the layout
/// ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)).
#[test]
fn a_plugin_command_of_an_element_goes_to_the_service_of_its_plugin() {
    let mut app = TestAppContext::single();
    let forwards = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = open(
        &mut app,
        service_model(&["notes.find"], true),
        forwards.clone(),
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("notes.find", &json!({"query": "x"}), cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        *forwards.lock().expect("the forwards"),
        [
            json!({"surface": service_id("main", "notes"), "method": "command.run",
            "params": {"name": "notes.find", "params": {"query": "x"}}})
        ]
    );
}
