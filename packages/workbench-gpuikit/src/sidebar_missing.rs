//! The warnings of the missing plugins of the sidebars ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)): a section
//! of a set whose plugin is not loaded is not drawn, and each such plugin of a drawn sidebar gives one notice whose source is the
//! sidebar, which the notification path shows ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)). A refused or
//! requires plugin is an error at the place `sidebar <sidebar> plugin <id>` instead.

use std::collections::BTreeMap;

use gpui_kit::{Pixels, Size};
use serde_json::Value;

use crate::{shell::Model, sidebar_sections::DrawnSidebar};

/// MissingLine is the warning of one plugin of the missing sections of a sidebar: the plugin id, the number of its sections in the
/// set, the title, the text, whether it is an error (refused, requires) that the error path shows, and the action of its state.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingLine {
    pub plugin: String,
    pub count: usize,
    pub title: String,
    pub text: String,
    pub error: bool,
    pub action: Option<Value>,
}

/// MissingNotices holds what the window shows for the missing plugins of each sidebar: the notice id and the line of each plugin
/// of a warning, and the text of each error place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissingNotices {
    shown: BTreeMap<String, BTreeMap<String, (String, MissingLine)>>,
    errors: BTreeMap<String, BTreeMap<String, String>>,
}

/// missing_lines returns one line for each plugin of the missing sections of sidebar, in the order of its first section in the
/// set, from rows, the plugin rows of `core.plugins`. A plugin without a row is absent; a plugin in a state without a remedy
/// (loaded, reload) has no line.
pub fn missing_lines(sidebar: &DrawnSidebar, rows: &[Value]) -> Vec<MissingLine> {
    let _ = (sidebar, rows);
    Vec::new()
}

impl Model {
    /// reconcile_missing shows the warning of each missing plugin of each sidebar that the shown space draws on the plane of the size
    /// plane, updates a warning whose line changed, and withdraws each warning and error of a plugin that has no line now or of a
    /// sidebar that no longer draws its sections.
    pub fn reconcile_missing(&mut self, plane: Option<Size<Pixels>>) -> Result<(), String> {
        let _ = plane;
        Ok(())
    }
}
