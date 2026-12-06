//! The list of the declared entries of a window, the answer of the method `exposure.list` without `owner`
//! ([methods](../../../docs/spec/exposure.md#methods)): the entries of core in the order of `exposure.json` and then the entries of
//! the `exposes` of each loaded plugin in the order of the plugins, each in its declaration format with `registered`. The host adds
//! its own entries to the list ([relay](../../../docs/spec/exposure.md#relay)).

use serde_json::{Map, Value, json};

use crate::{declarations::declarations, shell::Model, view_calls::KINDS};

/// Owner is who registers a declared entry of a window: core, which registers the entries of its workbench, or the views, which
/// register the entries of a surface document and of their plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Core,
    Views,
}

/// owner_of returns the owner of the core entry name of the kind kind, a registration kind: the views for an entry of a surface
/// document, which the view bridge registers ([surface documents](../../../docs/spec/exposure.md#surface-documents)), and core for
/// every other core entry.
pub fn owner_of(kind: &str, name: &str) -> Owner {
    let member = member_of(kind);
    match declarations()
        .surface_document(member)
        .iter()
        .any(|entry| entry["name"] == name)
    {
        true => Owner::Views,
        false => Owner::Core,
    }
}

/// member_of returns the member of a list of declarations that holds the entries of the registration kind kind.
pub fn member_of(kind: &str) -> &str {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or(kind, |(_, member)| member)
}

/// list returns the declared entries of the window of model, `{status, commands, element}`, each entry with `registered`: an entry
/// that the views register is registered when a view of the window registered it, and a core entry is registered when core
/// registered asks so. A plugin whose `exposes` holds a kind that is not a list fails the list with the plugin and the kind.
pub fn list(model: &Model, core: &dyn Fn(&str, &str) -> bool) -> Result<Value, String> {
    let mut listed = Map::new();
    for (kind, member) in KINDS {
        let by_views = |name: &str| {
            model
                .registrations
                .iter()
                .any(|entry| entry.kind == kind && entry.name == name)
        };
        let mut entries = Vec::new();
        for declared in declarations().entries(member) {
            // default: exposure.json is part of the build and each entry names itself; the empty name is not reached.
            let name = declared["name"].as_str().unwrap_or_default();
            let registered = match owner_of(kind, name) {
                Owner::Views => by_views(name),
                Owner::Core => core(kind, name),
            };
            entries.push(with_registered(declared, registered));
        }
        for plugin in &model.plugins {
            match plugin.exposes.get(member) {
                // default: a plugin without entries of a kind declares none.
                None => {}
                Some(Value::Array(own)) => {
                    for declared in own {
                        // default: exposure.json is part of the build and each entry names itself; the empty name is not reached.
                        let name = declared["name"].as_str().unwrap_or_default();
                        entries.push(with_registered(declared, by_views(name)));
                    }
                }
                Some(other) => {
                    return Err(format!(
                        "plugin {}: exposes.{member} is {other}, not a list",
                        plugin.id
                    ));
                }
            }
        }
        listed.insert(member.to_string(), Value::Array(entries));
    }
    Ok(Value::Object(listed))
}

/// with_registered returns declared, an entry in its declaration format, with the member `registered`.
fn with_registered(declared: &Value, registered: bool) -> Value {
    let mut entry = declared.clone();
    entry["registered"] = json!(registered);
    entry
}
