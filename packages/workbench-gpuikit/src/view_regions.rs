//! The composition and region calls of the views of a window
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions): `composition.declaration` answers the declared
//! composition of the surface of the view, `composition.place` places one complete snapshot through `compositionPlace` with the next
//! composition revision of the window, and `composition.report` records a failure of the composition, as the page and the mygo
//! workbench answer them (packages/plugin-api/view-answer.js, packages/workbench-mygo/src/view_calls.go).

use serde_json::{Map, Value, json};

use crate::{placement::Held, view_calls::Call};

/// ViewRegions holds what the window keeps of the compositions of its views: revision, the last composition revision that a place
/// of the window took, 0 before the first. The host keeps the last revision of a surface while the surface lives, so a view created
/// again after its process ended places above the revisions of the view before it: the window numbers every place with one
/// increasing number, as the main page numbers them for its document
/// ([revisions and atomicity](../../../docs/spec/surface-composition.md#revisions-and-atomicity)).
#[derive(Debug, Default)]
pub struct ViewRegions {
    revision: u64,
}

/// object returns the params of call as an object, and refuses another value with the text of the page.
fn object(call: &Call) -> Result<&Map<String, Value>, String> {
    call.params
        .as_object()
        .ok_or_else(|| format!("view call {} requires an object", call.command))
}

/// declaration returns the answer of `composition.declaration` of the view of surface, `{kind, regions, overlays}` of the composition
/// that the placement held declared for the surface, with empty arrays for absent `regions` and `overlays`. A surface that the
/// placement does not hold is refused.
pub fn declaration(held: &Held, surface: &str) -> Result<Value, String> {
    let composition = held
        .surfaces
        .iter()
        .find(|placed| placed["id"] == surface)
        .map(|placed| &placed["composition"])
        .ok_or_else(|| {
            format!("view call composition.declaration: surface {surface} is not placed")
        })?;
    // default: a view without regions or overlays declares none of them.
    let list = |member: &str| match &composition[member] {
        Value::Null => json!([]),
        declared => declared.clone(),
    };
    Ok(
        json!({"kind": composition["kind"], "regions": list("regions"), "overlays": list("overlays")}),
    )
}

/// report reads the params of `composition.report`, a non-empty text, and returns the place and the text of its record: the line
/// splits at its first `": "` after a place without a line break, as the page records a line, and else is a text of the place
/// `workbench` (packages/workbench/report-record.js).
pub fn report(params: &Value) -> Result<(String, String), String> {
    let line = params
        .as_str()
        .filter(|line| !line.is_empty())
        .ok_or_else(|| "view call composition.report requires a non-empty text".to_string())?;
    Ok(match line.split_once(": ") {
        Some((place, text)) if !place.is_empty() && !place.contains('\n') => {
            (place.to_string(), text.to_string())
        }
        _ => ("workbench".to_string(), line.to_string()),
    })
}

impl ViewRegions {
    /// place reads the params `{regions, overlays}` of `composition.place` of call and returns the argument of `compositionPlace`,
    /// `{surface, revision, regions, overlays}` with the surface of the view and the next revision of the window. Params that are
    /// no object or lack one of the two arrays are refused with the text of the page and take no revision.
    pub fn place(&mut self, call: &Call) -> Result<Value, String> {
        let fields = object(call)?;
        let (Some(regions), Some(overlays)) = (
            fields.get("regions").filter(|regions| regions.is_array()),
            fields
                .get("overlays")
                .filter(|overlays| overlays.is_array()),
        ) else {
            return Err(format!(
                "view call {} requires the arrays regions and overlays",
                call.command
            ));
        };
        self.revision += 1;
        Ok(
            json!({"surface": call.surface, "revision": self.revision, "regions": regions, "overlays": overlays}),
        )
    }
}
