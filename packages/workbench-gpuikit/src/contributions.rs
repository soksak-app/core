//! The contributions to extension points ([extension points](../../../docs/spec/plugins.md#extension-points)): the workbench resolves
//! them from the declarations of the installed and enabled plugins when the window is built, and reports each item in the status
//! `core.contributions`. The range check and the schema match are those of the installer library (`soksak_sok`), with which the
//! installation checks the same declarations.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use soksak_sok::{install::satisfies, matches_schema};

/// resolve returns the contributed items of installed, the entries `{id, package, version, folder, manifest}` of the installed and
/// enabled plugins, sorted by plugin id, point and index, each as `{plugin, point, index, state, reason}`; a connected item also has
/// its provider, its fields without `range` and `module`, the URL of its module and the installed folder of its plugin. An item is
/// `provider-missing` when no entry has its provider, `invalid` when the provider declares no such point or the item does not match
/// the schema of the point, and `version-mismatch` when its range does not contain the version of the point. An entry or a
/// declaration of another form is refused with an error that names the plugin.
pub fn resolve(installed: &[Value]) -> Result<Vec<Value>, String> {
    let mut plugins: BTreeMap<&str, &Value> = BTreeMap::new();
    for entry in installed {
        let id = text(entry, "id", "an installed plugin")?;
        plugins.insert(id, entry);
    }
    let mut resolved = Vec::new();
    for (id, entry) in &plugins {
        let manifest = &entry["manifest"];
        let contributes = match &manifest["contributes"] {
            Value::Null => continue,
            Value::Object(contributes) => contributes,
            other => {
                return Err(format!(
                    "plugin {id}: contributes is {other}, not an object"
                ));
            }
        };
        // The crate builds serde_json with preserve_order, so an object keeps the order of its file and the points are sorted here.
        let mut points: Vec<(&String, &Value)> = contributes.iter().collect();
        points.sort_by_key(|(point, _)| *point);
        for (point, items) in points {
            let (provider_id, name) = point.split_once('.').ok_or_else(|| {
                format!("plugin {id} contributes {point}, which is not <plugin id>.<point>")
            })?;
            let items = items.as_array().ok_or_else(|| {
                format!("plugin {id} contributes {point}: the items are not an array")
            })?;
            for (index, item) in items.iter().enumerate() {
                let fields = item.as_object().ok_or_else(|| {
                    format!("plugin {id} contributes {point}: item {index} is not an object")
                })?;
                let status = |state: &str, reason: String| json!({"plugin": id, "point": point, "index": index, "state": state, "reason": reason});
                let Some(provider) = plugins.get(provider_id) else {
                    resolved.push(status(
                        "provider-missing",
                        format!("plugin {provider_id} is not installed or not enabled"),
                    ));
                    continue;
                };
                let declaration = &provider["manifest"]["extends"][name];
                if declaration.is_null() {
                    let version = text(provider, "version", provider_id)?;
                    resolved.push(status(
                        "invalid",
                        format!("{provider_id} {version} declares no extension point {name}"),
                    ));
                    continue;
                }
                let version = text(
                    declaration,
                    "version",
                    &format!("{provider_id} extends {name}"),
                )?;
                let range = text(
                    item,
                    "range",
                    &format!("plugin {id} contributes {point} {index}"),
                )?;
                if !satisfies(version, range) {
                    resolved.push(status(
                        "version-mismatch",
                        format!("range {range} does not contain {point} {version}"),
                    ));
                    continue;
                }
                let schema = declaration["schema"].as_object().ok_or_else(|| {
                    format!("plugin {provider_id} extends {name}: the schema is not an object")
                })?;
                let module = text(
                    item,
                    "module",
                    &format!("plugin {id} contributes {point} {index}"),
                )?;
                let fields: Map<String, Value> = fields
                    .iter()
                    .filter(|(key, _)| !matches!(key.as_str(), "range" | "module"))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                let fields = Value::Object(fields);
                if !matches_schema(schema, &fields) {
                    resolved.push(status(
                        "invalid",
                        format!("item does not match the schema of {point}"),
                    ));
                    continue;
                }
                let package = text(entry, "package", id)?;
                let folder = text(entry, "folder", id)?;
                resolved.push(json!({
                    "plugin": id, "point": point, "index": index, "state": "connected", "reason": null,
                    "provider": provider_id, "item": fields, "module": format!("/modules/{package}/{module}"),
                    "folder": folder,
                }));
            }
        }
    }
    Ok(resolved)
}

/// status returns the value of the status `core.contributions` of resolved: each item as `{plugin, point, index, state, reason}`.
pub fn status(resolved: &[Value]) -> Value {
    resolved
        .iter()
        .map(|item| {
            json!({"plugin": item["plugin"], "point": item["point"], "index": item["index"], "state": item["state"],
                   "reason": item["reason"]})
        })
        .collect()
}

/// line returns the line of the resolved item on the plugin page, `<point>` contribution `<n>`: `<state>` with the label of its state, or with its
/// reason in place of the state for an invalid item, where `<n>` counts the items of the point from 1
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn line(item: &Value) -> String {
    let state = match item["state"].as_str() {
        Some("connected") => "연결됨",
        Some("provider-missing") => "제공자 없음",
        Some("version-mismatch") => "version 불일치",
        // default: resolve gives each item one of the four states, and an invalid item its reason.
        _ => item["reason"].as_str().unwrap_or_default(),
    };
    format!("{} 기여 {}: {state}", point(item), number(item))
}

/// summary returns the part of the resolved item in the meta line of the row Uses of its plugin page, `<point> <n> · <state>`
/// with the label of its state, or Error for an invalid item ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn summary(item: &Value) -> String {
    let state = match item["state"].as_str() {
        Some("connected") => "연결됨",
        Some("provider-missing") => "제공자 없음",
        Some("version-mismatch") => "version 불일치",
        // default: resolve gives each item one of the four states, the last of which is invalid.
        _ => "오류",
    };
    format!("{} {} · {state}", point(item), number(item))
}

/// place returns the place `plugin <id> contribution <point> <n>` at which the error display shows an invalid item.
pub fn place(item: &Value) -> String {
    format!(
        "plugin {} contribution {} {}",
        // default: resolve gives each item its plugin as text; the empty text is not reached.
        item["plugin"].as_str().unwrap_or_default(),
        point(item),
        number(item)
    )
}

/// point returns the point of the resolved item, which resolve gives as text.
fn point(item: &Value) -> &str {
    // default: resolve gives each item its point as text; the empty text is not reached.
    item["point"].as_str().unwrap_or_default()
}

/// number returns the number of the resolved item among the items of its point, counted from 1; resolve gives its index as a count.
fn number(item: &Value) -> u64 {
    // default: resolve gives each item its index as a count; the index 0 is not reached by a missing one.
    item["index"].as_u64().unwrap_or_default() + 1
}

/// text returns the member key of value as text, and refuses another value with an error that names where.
fn text<'a>(value: &'a Value, key: &str, place: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("{place}: {key} is {}, not a text", value[key]))
}
