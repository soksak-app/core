//! The dialog of a window ([dialogs](../../../docs/spec/plugins.md#dialogs)): a view opens a page that its plugin declares in
//! `dialogs` with `runtime.dialog.open {name, params}` as the dialog surface `dialog/<window>/<plugin>/<name>`, whose seat is the
//! content of the window below the title bar ([dialog seat](../../../docs/spec/native-surfaces.md#dialog-seat)), and the dialog view
//! closes it with `runtime.dialog.close {result}`, which answers the open call. A window holds one dialog at a time, and every end of
//! the open call other than its reply removes the dialog: its cancel, the end of the opener view, the close of the opener surface and
//! the stop of the dialog view. The shown modal is a dialog surface for the host as well ([modals](crate::modals)). The placement
//! places the dialog surface that the window shows ([Model::shown_dialog]) in the layer 30 ([placement](crate::placement)).

use serde_json::{Map, Value};

use crate::{shell::Model, view_calls::Call};

/// Dialog is the open dialog of a window: its surface id, its plugin and name, its params, the surface of the view that opened it, the
/// composition of its declaration, and the open call, which the close answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub surface: String,
    pub plugin: String,
    pub name: String,
    pub params: Value,
    pub opener: String,
    pub composition: Value,
    pub call: Call,
}

/// Shown is the dialog surface that the window shows: the open dialog, or else the shown modal, the first modal of the window, which
/// is a dialog surface for the host with the composition of a tab of its plugin and the dialog name `@modal`
/// ([presentations](../../../docs/spec/plugins.md#presentations)).
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub surface: String,
    pub plugin: String,
    pub name: String,
    pub params: Value,
    pub opener: String,
    pub composition: Value,
}

/// fields returns the params of the dialog call command as an object, and refuses another value or a member other than allowed, with
/// the texts of the page router.
fn fields<'a>(
    command: &str,
    params: &'a Value,
    allowed: &[&str],
    only: &str,
) -> Result<&'a Map<String, Value>, String> {
    let fields = params
        .as_object()
        .ok_or_else(|| format!("view call {command} requires an object"))?;
    if fields.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("view call {command} takes only {only}"));
    }
    Ok(fields)
}

/// error_place returns the place of the error display of the dialog name of plugin.
pub fn error_place(plugin: &str, name: &str) -> String {
    format!("dialog {plugin} {name}")
}

impl Model {
    /// dialog_refusal returns the refusal of a dialog while the window shows one, the open dialog or the shown modal, which is the
    /// dialog `@modal` of its plugin ([presentations](../../../docs/spec/plugins.md#presentations)), or None.
    pub fn dialog_refusal(&self) -> Option<String> {
        match (&self.dialog, self.modals.first()) {
            (Some(dialog), _) => Some(format!(
                "the window shows the dialog {} of {}",
                dialog.name, dialog.plugin
            )),
            (None, Some(modal)) => Some(format!(
                "the window shows the dialog @modal of {}",
                modal.plugin
            )),
            (None, None) => None,
        }
    }

    /// refuse_modal refuses a modal of the workbench, the picker, the debug view or the settings tab, while the window shows a dialog
    /// or a modal, with the text of [Model::dialog_refusal], because a dialog surface and a modal of the workbench are never open
    /// together ([native modals](../../../docs/spec/native-modals.md)).
    pub fn refuse_modal(&self) -> Result<(), String> {
        self.dialog_refusal().map_or(Ok(()), Err)
    }

    /// shown_dialog returns the dialog surface that the window shows, the open dialog or else the shown modal, or None. A modal of a
    /// plugin whose surface has no view composition is refused with the text of the placement of a tab of that plugin.
    pub fn shown_dialog(&self) -> Result<Option<Shown>, String> {
        if let Some(dialog) = &self.dialog {
            return Ok(Some(Shown {
                surface: dialog.surface.clone(),
                plugin: dialog.plugin.clone(),
                name: dialog.name.clone(),
                params: dialog.params.clone(),
                opener: dialog.opener.clone(),
                composition: dialog.composition.clone(),
            }));
        }
        let Some(modal) = self.modals.first() else {
            return Ok(None);
        };
        let plugin = self.surface_plugin(&modal.plugin)?;
        let composition = plugin
            .composition
            .as_ref()
            .filter(|composition| composition["kind"] == "view")
            .ok_or_else(|| {
                format!(
                    "plugin {}: surface.composition is {}, not a view composition",
                    modal.plugin,
                    // default: the error names a missing composition as null.
                    plugin.composition.clone().unwrap_or(Value::Null)
                )
            })?;
        Ok(Some(Shown {
            surface: modal.tab.clone(),
            plugin: modal.plugin.clone(),
            name: crate::modals::MODAL_NAME.to_string(),
            params: modal.params.clone(),
            opener: modal.opener.clone(),
            composition: composition.clone(),
        }))
    }

    /// open_dialog runs `runtime.dialog.open {name, params}` of call: the dialog name that the plugin of the view declares becomes the
    /// open dialog with params, null without them, and the open call waits for its close. A name that the plugin does not declare, an
    /// open while the window shows a dialog and an open while it shows a modal of the workbench, the picker or the debug view, are
    /// refused with the texts of the page.
    pub fn open_dialog(&mut self, call: &Call) -> Result<(), String> {
        let command = call.command.as_str();
        let fields = fields(
            command,
            &call.params,
            &["name", "params"],
            "name and params",
        )?;
        let name = fields
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("view call {command} requires a non-empty name"))?;
        let plugin = &call.plugin;
        let composition = self
            .plugins
            .iter()
            .find(|loaded| loaded.id == *plugin)
            .and_then(|loaded| loaded.dialogs.get(name))
            .ok_or_else(|| format!("view call {command} {name} is not a dialog of {plugin}"))?
            .clone();
        if let Some(refusal) = self.dialog_refusal() {
            return Err(format!("view call {command}: {refusal}"));
        }
        let modal = match (self.debug.open, self.picker.is_some()) {
            (true, _) => Some("debug"),
            (false, true) => Some("picker"),
            (false, false) => None,
        };
        if let Some(modal) = modal {
            return Err(format!(
                "view call {command}: the window shows the modal {modal}"
            ));
        }
        let place = error_place(plugin, name);
        self.failures.retain(|failure| failure.place != place);
        self.dialog = Some(Dialog {
            // The id names the window, because two windows may show the same dialog and the host keys a surface across the windows.
            surface: format!("dialog/{}/{plugin}/{name}", self.window),
            plugin: plugin.clone(),
            name: name.to_string(),
            // default: an open without params opens the dialog with the params null.
            params: fields.get("params").cloned().unwrap_or(Value::Null),
            opener: call.surface.clone(),
            composition,
            call: call.clone(),
        });
        Ok(())
    }

    /// close_dialog runs `runtime.dialog.close {result}` of call, which only the view of the open dialog or of the shown modal makes:
    /// the dialog ends, and the answer is its open call with result, null without it, which the open call replies with. The close of
    /// a modal ends the modal and answers None, because the open of a modal has no caller that waits, so its result is ignored
    /// ([presentations](../../../docs/spec/plugins.md#presentations)).
    pub fn close_dialog(&mut self, call: &Call) -> Result<Option<(Call, Value)>, String> {
        let fields = fields(&call.command, &call.params, &["result"], "result")?;
        if let Some(dialog) = self.end_dialog(|dialog| dialog.surface == call.surface) {
            // default: a close without result answers the open call with null.
            let result = fields.get("result").cloned().unwrap_or(Value::Null);
            return Ok(Some((dialog.call, result)));
        }
        if self.end_shown_modal(&call.surface) {
            return Ok(None);
        }
        Err("view call runtime.dialog.close is served only to a dialog".to_string())
    }

    /// end_dialog ends the open dialog when ends holds for it, and returns it: the next placement leaves its surface out, which closes
    /// its view, and a waiting modal shows.
    pub fn end_dialog(&mut self, ends: impl Fn(&Dialog) -> bool) -> Option<Dialog> {
        if self.dialog.as_ref().is_some_and(ends) {
            self.dialog.take()
        } else {
            None
        }
    }

    /// stop_dialog ends the open dialog or the shown modal whose view stopped its restarts, the surface of the event `view-stopped`
    /// payload, shows the reason at `dialog <plugin> <name>` and returns the open call of a dialog, which the call fails with, or None
    /// for a modal, whose open has no caller that waits. Another surface ends nothing and returns None.
    pub fn stop_dialog(&mut self, payload: &Value) -> Option<(Option<Call>, String)> {
        let surface = payload["surface"].as_str()?;
        let reason = payload["reason"]
            .as_str()
            .filter(|reason| !reason.is_empty())?;
        let (plugin, name, call) = match self.end_dialog(|dialog| dialog.surface == surface) {
            Some(dialog) => (dialog.plugin, dialog.name, Some(dialog.call)),
            None => {
                let plugin = self.modals.first()?.plugin.clone();
                if !self.end_shown_modal(surface) {
                    return None;
                }
                (plugin, crate::modals::MODAL_NAME.to_string(), None)
            }
        };
        let place = error_place(&plugin, &name);
        self.failures.retain(|failure| failure.place != place);
        self.fail(&place, reason.to_string());
        Some((call, reason.to_string()))
    }
}
