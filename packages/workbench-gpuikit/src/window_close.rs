//! The close of a window of the gpuikit workbench ([gpuikit framework](../../../docs/spec/hosts.md#gpui-framework)): the host asks
//! the ready window with the event `project-close-request`, for a close or a quit, and the shell runs the steps that
//! `core.window.close` reports, `registry`, `tabs`, `save` and `close`, and answers `windowClose`, or `windowCloseKept` when a tab
//! was kept ([process lifecycle](../../../docs/spec/hosts.md#process-lifecycle)).

use serde_json::{Value, json};

use crate::shell::Model;

impl Model {
    /// window_close_status returns the value of `core.window.close`: `{step, commands}`, with the step that the close of the window
    /// waits for or null, and no command: the save waits for every host call of the window, so the step `commands` of the mygo
    /// workbench does not occur ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)).
    pub fn window_close_status(&self) -> Value {
        json!({"step": self.closing, "commands": []})
    }
}
