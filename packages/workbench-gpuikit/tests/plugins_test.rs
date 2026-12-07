//! The plugins that a window loads from their `plugin.json` ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::plugins::LoadedPlugin;

fn notes(menu: Value) -> Value {
    json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "menu": menu},
        "exposes": {"commands": [{"name": "notes.clear", "params": {}}, {"name": "notes.save", "params": {}}]}})
}

/// `surface.menu` is a non-empty list of at most 16 items `{command, title}`, each command a command that the plugin exposes and
/// different from the others, each title 1 to 40 characters; a plugin without it declares no context menu.
#[test]
fn a_surface_menu_holds_exposed_commands_with_titles() {
    let read = |manifest: Value| LoadedPlugin::read(&manifest).map(|plugin| plugin.menu);
    assert_eq!(
        read(notes(json!([{"command": "notes.save", "title": "저장"}]))),
        Ok(vec![("notes.save".to_string(), "저장".to_string())])
    );
    let mut plain = notes(Value::Null);
    plain["surface"]
        .as_object_mut()
        .expect("the surface")
        .remove("menu");
    assert_eq!(read(plain), Ok(Vec::new()));
    let item = json!({"command": "notes.save", "title": "저장"});
    let refused = [
        (
            json!([]),
            "plugin notes: surface.menu is a list of 0 items, not a list of 1 to 16 items",
        ),
        (
            json!("notes.save"),
            "plugin notes: surface.menu is \"notes.save\", not a list of 1 to 16 items",
        ),
        (
            Value::Array(vec![item.clone(); 17]),
            "plugin notes: surface.menu is a list of 17 items, not a list of 1 to 16 items",
        ),
        (
            json!([{"command": "notes.save"}]),
            "plugin notes: the surface.menu item {\"command\":\"notes.save\"} is not {command, title}",
        ),
        (
            json!([{"command": "notes.open", "title": "열기"}]),
            "plugin notes: the surface.menu item notes.open is no command that the plugin exposes",
        ),
        (
            json!([item, item]),
            "plugin notes: surface.menu names the command notes.save twice",
        ),
        (
            json!([{"command": "notes.save", "title": ""}]),
            "plugin notes: the title of the surface.menu item notes.save must be 1 to 40 characters",
        ),
    ];
    for (menu, error) in refused {
        assert_eq!(read(notes(menu)), Err(error.to_string()));
    }
}

/// `surface.drop` names a command that the plugin exposes, which takes the files dropped on its surface; a plugin without it takes
/// none ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
#[test]
fn a_surface_drop_names_an_exposed_command() {
    let read = |drop: Value| {
        let mut manifest = notes(json!([{"command": "notes.save", "title": "저장"}]));
        manifest["surface"]["drop"] = drop;
        LoadedPlugin::read(&manifest).map(|plugin| plugin.drop)
    };
    assert_eq!(
        read(json!("notes.clear")),
        Ok(Some("notes.clear".to_string()))
    );
    let mut plain = notes(json!([{"command": "notes.save", "title": "저장"}]));
    assert_eq!(
        LoadedPlugin::read(&plain).map(|plugin| plugin.drop),
        Ok(None)
    );
    plain["surface"]["drop"] = json!(3);
    assert_eq!(
        LoadedPlugin::read(&plain).map(|plugin| plugin.drop),
        Err("plugin notes: surface.drop 3 is no command that the plugin exposes".to_string())
    );
    assert_eq!(
        read(json!("notes.open")),
        Err(
            "plugin notes: surface.drop \"notes.open\" is no command that the plugin exposes"
                .to_string()
        )
    );
}
