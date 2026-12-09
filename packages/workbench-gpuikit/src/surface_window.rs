//! The answer of the window to the request `surface.window {surface}` of the host, which asks each ready window for the space whose
//! layout holds a tab surface ([methods](../../../docs/spec/exposure.md#methods)). The window keeps the layout of the shown space in the
//! record of its project at each change, so the record holds the current layout of the shown space and the stored layout of each
//! other space. The window draws no sidebar section surfaces, so no section answers the space null.

use serde_json::{Value, json};

use crate::{
    layout::state::read_state,
    registry::{FAILED, INVALID_PARAMS, Refusal},
    shell::Model,
};

impl Model {
    /// surface_window answers `{space}` of the space whose layout holds the tab `surface` among the spaces of the projects that the
    /// window opened, in a card or as a layer without a home ([layers](../../../docs/spec/plugins.md#layers)), and null for a tab that no such space holds. A missing, empty or other `surface` is refused with -32602, and a
    /// layout that does not read fails with its space and its error.
    pub fn surface_window(&self, params: &Value) -> Result<Value, Refusal> {
        let Some(surface) = params["surface"]
            .as_str()
            .filter(|surface| !surface.is_empty())
        else {
            return Err(Refusal {
                code: INVALID_PARAMS,
                message: "surface must be a non-empty string".into(),
            });
        };
        for project in self.open.iter().filter_map(|id| self.project(id)) {
            let spaces = project.record["spaces"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            for space in spaces {
                let id = space["id"].as_str().ok_or_else(|| Refusal {
                    code: FAILED,
                    message: format!("project {} has a space without an id", project.id),
                })?;
                let root = read_state(&space["layout"]["state"]).map_err(|error| Refusal {
                    code: FAILED,
                    message: format!("space {id} of project {}: {error}", project.id),
                })?;
                let held = root.cards().iter().any(|card| {
                    card.data
                        .as_ref()
                        .and_then(|data| data["tabs"].as_array())
                        .is_some_and(|tabs| {
                            tabs.iter().any(|tab| tab["id"].as_str() == Some(surface))
                        })
                }) || space["layout"]["layers"]
                    .as_array()
                    .is_some_and(|tabs| tabs.iter().any(|tab| tab["id"].as_str() == Some(surface)));
                if held {
                    return Ok(json!({"space": id}));
                }
            }
        }
        Ok(Value::Null)
    }
}
