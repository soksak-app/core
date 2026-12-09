//! The composition and region calls of the views of a window ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
//! regions): `composition.declaration` answers the declared composition of the surface of the view, `composition.place` places one complete
//! snapshot through `compositionPlace` with the next composition revision of the window, `composition.report` records a failure of the
//! composition, the `document.*` calls run the document operations of the surface, `document.attach` through the region record, the
//! `image.*` calls run the image operations of the surface, and the window passes each region event of the host to the view of its surface
//! that subscribed to it through `runtime.native.on`, as the specification states them. The first attach of a document region after a
//! restore passes the session that the file of its tab stores ([tab sessions](crate::tab_sessions)).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::{placement::Held, view_calls::Call};

/// ViewRegions holds what the window keeps of the compositions of its views: revision, the last composition revision that a place
/// of the window took, 0 before the first. The host keeps the last revision of a surface while the surface lives, so a view created
/// again after its process ended places above the revisions of the view before it: the window numbers every place with one
/// increasing number, as the main page numbers them for its document
/// ([revisions and atomicity](../../../docs/spec/surface-composition.md#revisions-and-atomicity)).
/// documents is the region record: by surface, the document regions whose attach answered, each with the generation of the view
/// document that attached it. events holds `(surface, generation, event)` for each region event that a view document subscribed to,
/// and ended the last ended generation of the view of each surface, so an attach that answers after the end of its view records
/// nothing. leaving holds the surfaces that the running placement leaves out, and released the surfaces that a placement that the
/// host took left out and that no later placement holds again
/// ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
#[derive(Debug, Default)]
pub struct ViewRegions {
    revision: u64,
    documents: BTreeMap<String, BTreeMap<String, u64>>,
    events: BTreeSet<(String, u64, String)>,
    ended: BTreeMap<String, u64>,
    leaving: BTreeSet<String>,
    released: BTreeSet<String>,
}

/// REGION_EVENTS are the host events of the regions of a view and of their captures, which a view subscribes to through
/// `runtime.native.on` ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions).
pub const REGION_EVENTS: [&str; 5] = [
    "document-state",
    "document-message",
    "document-stream",
    "document-capture",
    "image-event",
];

/// CLOSERS are the host calls that close a region or a subscription of a region, which a view sends for nothing after a placement
/// that the host took left its surface out ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
pub const CLOSERS: [&str; 3] = ["documentDetach", "documentUnsubscribe", "imageDetach"];

/// Request is the host call of a region call: its name, its argument with the surface of the view and the named fields of the call
/// only, and the name of the region.
#[derive(Debug, PartialEq)]
pub struct Request {
    pub host: &'static str,
    pub argument: Value,
    pub region: String,
}

/// request returns the host call of the region call call: the surface of the view, the region as `document` of a document call and as
/// `name` of an image call, and each named field of the call that its params hold, as the page passes them; a field such as surface in the
/// params reaches no host call. Params that are no object or name no region are refused with the text of the page.
pub fn request(call: &Call) -> Result<Request, String> {
    let fields = object(call)?;
    let region = fields
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            format!(
                "view call {} requires a non-empty region name",
                call.command
            )
        })?;
    let (host, member, named): (&str, &str, &[&str]) = match call.command.as_str() {
        "document.attach" => ("documentAttach", "document", &[] as &[&str]),
        "document.load" => ("documentLoad", "document", &["url"] as &[&str]),
        "document.zoom" => ("documentZoom", "document", &["zoom"] as &[&str]),
        "document.go" => ("documentGo", "document", &["action", "offset"] as &[&str]),
        "document.capture" => ("documentCapture", "document", &["options"] as &[&str]),
        "document.boxes" => (
            "documentBoxes",
            "document",
            &["selector", "properties"] as &[&str],
        ),
        "document.post" => ("documentPost", "document", &["message"] as &[&str]),
        "document.subscribe" => ("documentSubscribe", "document", &["stream"] as &[&str]),
        "document.unsubscribe" => ("documentUnsubscribe", "document", &["handle"] as &[&str]),
        "document.detach" => ("documentDetach", "document", &[] as &[&str]),
        "image.attach" => ("imageAttach", "name", &["sidecar"] as &[&str]),
        "image.focus" => ("imageFocus", "name", &[] as &[&str]),
        "image.caret" => (
            "imageCaret",
            "name",
            &["x", "y", "width", "height"] as &[&str],
        ),
        "image.text" => ("imageText", "name", &["text"] as &[&str]),
        "image.detach" => ("imageDetach", "name", &[] as &[&str]),
        command => return Err(format!("view call {command} is no region call")),
    };
    let mut argument = Map::new();
    argument.insert("surface".into(), json!(call.surface));
    argument.insert(member.into(), json!(region));
    for field in named {
        if let Some(value) = fields.get(*field) {
            argument.insert((*field).into(), value.clone());
        }
    }
    Ok(Request {
        host,
        argument: Value::Object(argument),
        region: region.to_string(),
    })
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

    /// answered returns the answer of the region call call of the region region from reply, the reply of its host call: an attach
    /// enters the region record and answers `{history: false}`, which the window replaces with whether a session restored, a detach leaves it, a subscription answers the handle of the reply,
    /// and every other call answers the reply.
    pub fn answered(&mut self, call: &Call, region: &str, reply: Value) -> Result<Value, String> {
        match call.command.as_str() {
            "document.attach" => {
                let ended = self
                    .ended
                    .get(&call.surface)
                    .is_some_and(|ended| *ended >= call.generation);
                if !ended {
                    self.documents
                        .entry(call.surface.clone())
                        .or_default()
                        .insert(region.to_string(), call.generation);
                }
                Ok(json!({"history": false}))
            }
            "document.detach" => {
                if let Some(documents) = self.documents.get_mut(&call.surface) {
                    documents.remove(region);
                }
                Ok(reply)
            }
            "document.subscribe" => reply["handle"].as_u64().map(Value::from).ok_or_else(|| {
                let stream = &call.params["stream"];
                let stream = stream
                    .as_str()
                    .map_or_else(|| stream.to_string(), str::to_string);
                format!(
                    "document.subscribe {region} {stream}: the host reply has no handle: {reply}"
                )
            }),
            _ => Ok(reply),
        }
    }

    /// documents returns the names of the document regions that the region record holds for surface, in order.
    pub fn documents(&self, surface: &str) -> Vec<String> {
        self.documents
            .get(surface)
            .map(|documents| documents.keys().cloned().collect())
            // default: a surface with no document regions has none.
            .unwrap_or_default()
    }

    /// surfaces returns the surfaces for which the region record holds a document region, in order.
    pub fn surfaces(&self) -> Vec<String> {
        self.documents
            .iter()
            .filter(|(_, documents)| !documents.is_empty())
            .map(|(surface, _)| surface.clone())
            .collect()
    }

    /// subscribe subscribes the view document of call to the region event event.
    pub fn subscribe(&mut self, call: &Call, event: &str) {
        self.events
            .insert((call.surface.clone(), call.generation, event.to_string()));
    }

    /// subscriber returns the generation of the last view document of surface that subscribed to the region event event, None when
    /// no view document of surface subscribed to it.
    pub fn subscriber(&self, surface: &str, event: &str) -> Option<u64> {
        self.events
            .iter()
            .filter(|(held, _, name)| held == surface && name == event)
            .map(|(_, generation, _)| *generation)
            .max()
    }

    /// view_ended forgets the regions and the subscriptions of the view documents of surface up to generation, whose process ended.
    pub fn view_ended(&mut self, surface: &str, generation: u64) {
        if let Some(documents) = self.documents.get_mut(surface) {
            documents.retain(|_, attached| *attached > generation);
        }
        self.events
            .retain(|(held, at, _)| held != surface || *at > generation);
        let ended = self.ended.entry(surface.to_string()).or_default();
        *ended = (*ended).max(generation);
    }

    /// placing starts a placement that leaves out the surfaces leaving: the host removes their compositions during the place, so
    /// their views place nothing until it ends ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
    pub fn placing(&mut self, leaving: impl IntoIterator<Item = String>) {
        self.leaving = leaving.into_iter().collect();
    }

    /// placed ends the placement that placing started: succeeded tells whether the host took it, and held whether it holds a surface.
    /// A placement that the host took releases the surfaces that it left out, because the host closed their regions; a failed one
    /// releases nothing, so their compositions resume; a surface that the placement holds again is no longer released.
    pub fn placed(&mut self, succeeded: bool, held: impl Fn(&str) -> bool) {
        let leaving = std::mem::take(&mut self.leaving);
        if succeeded {
            self.released.extend(leaving);
            self.released.retain(|surface| !held(surface));
        }
    }

    /// composition_paused tells whether the composition of the view of surface sends no placement: a running placement leaves
    /// surface out or one that the host took released it.
    pub fn composition_paused(&self, surface: &str) -> bool {
        self.leaving.contains(surface) || self.released.contains(surface)
    }

    /// released tells whether a placement that the host took left surface out, so the host closed its regions and a detach or an
    /// unsubscribe of its view has nothing to close.
    pub fn released(&self, surface: &str) -> bool {
        self.released.contains(surface)
    }

    /// keep forgets the regions and the subscriptions of each surface that placed does not hold: the host closed its regions.
    pub fn keep(&mut self, placed: impl Fn(&str) -> bool) {
        self.documents.retain(|surface, _| placed(surface));
        self.events.retain(|(surface, _, _)| placed(surface));
        self.ended.retain(|surface, _| placed(surface));
    }
}
