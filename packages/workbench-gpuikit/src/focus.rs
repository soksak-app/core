//! The keyboard focus of a window of the gpuikit workbench ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)): the
//! status `core.focus` combines the first responder of the window, which the host sends as the event `window-responder`, with the
//! focused exposed element of the workbench, which the binder records, and the element that the view of each surface reports with
//! the view call `tab.focus`.

use serde_json::{Value, json};

use crate::{binder::Binder, shell::Model};

/// reported reads the params of the view call `tab.focus`, `{name, index}` with a string name and an index of zero or more, or null,
/// and refuses any other value.
pub fn reported(params: &Value) -> Result<Value, String> {
    let valid = params.is_null()
        || params.as_object().is_some_and(|members| {
            members.len() == 2
                && members.get("name").is_some_and(Value::is_string)
                && members.get("index").is_some_and(Value::is_u64)
        });
    match valid {
        true => Ok(params.clone()),
        false => Err(format!(
            "view call tab.focus requires {{name, index}} or null, not {params}"
        )),
    }
}

impl Model {
    /// take_view_focus keeps focus, the value that the view of generation generation of surface reported with `tab.focus`.
    pub fn take_view_focus(&mut self, surface: &str, generation: u64, focus: Value) {
        self.view_focus
            .insert(surface.to_string(), (generation, focus));
    }

    /// forget_view_focus forgets the value that the view of surface reported, when its document of generation or an earlier one
    /// ended.
    pub fn forget_view_focus(&mut self, surface: &str, generation: u64) {
        self.view_focus
            .retain(|reported, (held, _)| reported != surface || *held > generation);
    }

    /// keep_view_focus keeps the values of the surfaces for which placed is true and forgets those of the closed surfaces.
    pub fn keep_view_focus(&mut self, placed: impl Fn(&str) -> bool) {
        self.view_focus.retain(|surface, _| placed(surface));
    }

    /// focus_status returns the value of `core.focus` from the first responder of the window: the element of binder that holds the
    /// focus while the workbench holds the first responder, and before the first `window-responder` event; the value that the view
    /// of the surface of the first responder last reported, with that surface; and null for another owner.
    pub fn focus_status(&self, binder: &Binder) -> Value {
        let owner = self.responder.as_ref().map(|responder| &responder["owner"]);
        match owner.and_then(Value::as_str) {
            None | Some("workbench") => binder.focused().map_or(
                Value::Null,
                |element| json!({"name": element.name, "index": element.index, "surface": null}),
            ),
            Some("surface") => {
                let surface = self
                    .responder
                    .as_ref()
                    .map(|responder| &responder["surface"]);
                surface
                    .and_then(Value::as_str)
                    .and_then(|surface| {
                        let (_, reported) = self.view_focus.get(surface)?;
                        let mut focus = reported.as_object()?.clone();
                        focus.insert("surface".into(), json!(surface));
                        Some(Value::Object(focus))
                    })
                    // default: a responder without a surface or without a reported focus has no focus.
                    .unwrap_or(Value::Null)
            }
            Some(_) => Value::Null,
        }
    }
}
