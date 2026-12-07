//! The start of a window of the gpuikit workbench as the start of a main page ([workbench](../../../docs/spec/hosts.md#workbench)):
//! what the window reads and stores once it reported ready with `windowReady`, the first responder of the window that the host sends
//! as the event `window-responder` ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)), and the save of the geometry of
//! the shown project that `core.projects.flush` and the close of the window run.

use serde_json::{Value, json};

use crate::{host_calls::Calls, shell::Model};

impl Model {
    /// take_responder keeps the first responder of the window that the event `window-responder` gave, `{owner, surface, document}`
    /// with string or null members, and refuses a value of another form with `invalid window-responder event <value>`.
    pub fn take_responder(&mut self, payload: &Value) -> Result<(), String> {
        let valid = payload.as_object().is_some_and(|members| {
            members.len() == 3
                && ["owner", "surface", "document"].iter().all(|key| {
                    members
                        .get(*key)
                        .is_some_and(|value| value.is_string() || value.is_null())
                })
        });
        if !valid {
            return Err(format!("invalid window-responder event {payload}"));
        }
        self.responder = Some(payload.clone());
        Ok(())
    }

    /// shown_geometry returns the shown project and the geometry that its record stores, null when it stores none, or None while
    /// the window shows no project.
    pub fn shown_geometry(&self) -> Option<(String, Value)> {
        self.opened().map(|project| {
            (
                project.id.clone(),
                project
                    .record
                    .get("geometry")
                    .cloned()
                    // default: a window that stores no geometry has the geometry null.
                    .unwrap_or(Value::Null),
            )
        })
    }

    /// take_geometry keeps geometry as the stored geometry of the project id, which the host stored for it.
    pub fn take_geometry(&mut self, id: &str, geometry: Value) {
        if let Some(project) = self.projects.iter_mut().find(|project| project.id == id) {
            project.record["geometry"] = geometry;
        }
    }
}

/// store_geometry_through reads the normal geometry of the window through `windowState` and stores it as the geometry of the project
/// id through `workspace patch`, and returns the stored geometry. A window that is maximized, full screen or minimized has no normal
/// geometry, and a geometry equal to stored is no change, so neither stores anything and the answer is None.
pub fn store_geometry_through(
    calls: &Calls,
    id: &str,
    stored: &Value,
) -> Result<Option<Value>, String> {
    let geometry = calls("windowState", Value::Null)?;
    if geometry.is_null() || geometry == *stored {
        return Ok(None);
    }
    calls(
        "workspace",
        json!({"kind": "patch", "id": id, "patch": {"geometry": geometry}}),
    )?;
    Ok(Some(geometry))
}
