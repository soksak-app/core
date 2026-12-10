//! The list of the declared entries of a window: the entries of core and of the loaded plugins, each with whether its owner
//! registered it ([methods](../../../docs/spec/exposure.md#methods)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    declarations::declarations,
    exposure_list::{Owner, list, owner_of},
    shell::Model,
    view_calls::Registration,
};

/// model returns a window that loads the plugin notes with exposes, and whose view a1 registered entries.
fn model(exposes: Value, entries: &[(&str, &str)]) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": exposes,
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.registrations = entries
        .iter()
        .map(|(kind, name)| Registration {
            surface: "a1".to_string(),
            generation: 1,
            kind: kind.to_string(),
            name: name.to_string(),
        })
        .collect();
    model
}

/// registered returns the member registered of the entry name in the list member of listed.
fn registered(listed: &Value, member: &str, name: &str) -> Value {
    listed[member]
        .as_array()
        .expect("the entries")
        .iter()
        .find(|entry| entry["name"] == name)
        .unwrap_or_else(|| panic!("no {member} {name}"))["registered"]
        .clone()
}

#[test]
fn an_entry_of_a_surface_document_belongs_to_the_views_and_another_core_entry_to_core() {
    assert_eq!(owner_of("status", "core.surface.document"), Owner::Views);
    assert_eq!(owner_of("command", "core.surface.hit"), Owner::Views);
    assert_eq!(owner_of("element", "core.modal.close"), Owner::Views);
    for name in [
        "core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.layer.hide", "core.layer.off",
        "core.tab.overlay",
    ] {
        assert_eq!(owner_of("element", name), Owner::Views, "element {name}");
    }
    for name in ["core.layer.place", "core.layer.show", "core.layer.hide", "core.layer.off", "core.layer.drag"] {
        assert_eq!(owner_of("command", name), Owner::Core, "command {name}");
    }
    assert_eq!(owner_of("status", "core.layers"), Owner::Core);
    assert_eq!(owner_of("status", "core.grid"), Owner::Core);
    assert_eq!(owner_of("command", "core.home.open"), Owner::Core);
}

/// The list holds every core entry in the order of `exposure.json` and then the entries of the plugins in their declaration format;
/// core says which of its entries it registered, and a view registers the entries of a surface document and of its plugin.
#[test]
fn the_list_holds_the_core_and_plugin_entries_with_their_registration() {
    let window = model(
        json!({"status": [{"name": "notes.state", "description": "The note."}], "commands": [{"name": "notes.save", "params": {}}]}),
        &[("status", "notes.state"), ("command", "core.surface.hit")],
    );
    let listed = list(&window, &|kind, name| {
        kind == "status" && name == "core.grid"
    })
    .expect("the list");
    for (kind, member) in [
        ("status", "status"),
        ("command", "commands"),
        ("element", "element"),
    ] {
        let core: Vec<&Value> = declarations()
            .entries(member)
            .iter()
            .map(|entry| &entry["name"])
            .collect();
        let names: Vec<&Value> = listed[member]
            .as_array()
            .expect("the entries")
            .iter()
            .map(|entry| &entry["name"])
            .collect();
        assert_eq!(names[..core.len()], core[..], "the core entries of {kind}");
    }
    assert_eq!(registered(&listed, "status", "core.grid"), json!(true));
    assert_eq!(registered(&listed, "status", "core.layout"), json!(false));
    assert_eq!(
        registered(&listed, "status", "core.surface.document"),
        json!(false)
    );
    assert_eq!(
        registered(&listed, "commands", "core.surface.hit"),
        json!(true)
    );
    assert_eq!(
        registered(&listed, "commands", "core.home.open"),
        json!(false)
    );
    let state = listed["status"]
        .as_array()
        .expect("the statuses")
        .last()
        .expect("the entry of notes");
    assert_eq!(
        state,
        &json!({"name": "notes.state", "description": "The note.", "registered": true})
    );
    assert_eq!(
        listed["commands"].as_array().expect("the commands").last(),
        Some(&json!({"name": "notes.save", "params": {}, "registered": false}))
    );
}

/// The load of a plugin refuses entries of a kind that are no list, so a loaded plugin that holds them fails the list rather than
/// leaving them out.
#[test]
fn a_plugin_whose_entries_of_a_kind_are_no_list_fails_the_list() {
    let mut window = model(json!({}), &[]);
    window.plugins[0]
        .exposes
        .insert("status".to_string(), json!({"name": "notes.state"}));
    assert_eq!(
        list(&window, &|_, _| true),
        Err("plugin notes: exposes.status is {\"name\":\"notes.state\"}, not a list".to_string())
    );
}
