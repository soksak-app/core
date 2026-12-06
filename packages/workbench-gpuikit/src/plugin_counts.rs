//! The plugin counts of the status line of the project home ([status bar](../../../docs/spec/external-sidebars.md#status-bar)): the
//! installed plugins and the enabled ones among them, which the window reads through the host call `pluginsState` when it opens, when
//! the plugins change and each time the window becomes active, as the page reads the plugin state.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use soksak_sok::install::InstalledState;

/// PluginCounts holds the counts of the installed plugins of the host and of the enabled plugins among them, and whether each
/// installed plugin is enabled by its id, which the menu of the settings tab lists
/// ([menu](../../../docs/spec/settings.md#menu)).
#[derive(Clone, Debug, PartialEq)]
pub struct PluginCounts {
    pub enabled: usize,
    pub installed: usize,
    pub plugins: BTreeMap<String, bool>,
}

impl PluginCounts {
    /// read reads the counts from the answer of `pluginsState`, whose `installed` holds the installed plugins by id, and refuses an
    /// answer without the installed state.
    pub fn read(answer: &Value) -> Result<Self, String> {
        let installed: InstalledState = serde_json::from_value(answer["installed"].clone())
            .map_err(|error| format!("pluginsState answered no installed state: {error}"))?;
        Ok(Self {
            enabled: installed
                .plugins
                .values()
                .filter(|plugin| plugin.enabled)
                .count(),
            installed: installed.plugins.len(),
            plugins: installed
                .plugins
                .iter()
                .map(|(id, plugin)| (id.clone(), plugin.enabled))
                .collect(),
        })
    }

    /// line returns the text of the counts in the status line of the project home.
    pub fn line(&self) -> String {
        format!("플러그인 {}/{}", self.enabled, self.installed)
    }
}

/// plugins_status returns the member `plugins` of `core.home` for the read read: null before the first read, `{enabled, installed}`
/// for a read state and `{error}` for a read that failed.
pub fn plugins_status(read: Option<&Result<PluginCounts, String>>) -> Value {
    match read {
        None => Value::Null,
        Some(Ok(counts)) => json!({"enabled": counts.enabled, "installed": counts.installed}),
        Some(Err(error)) => json!({"error": error}),
    }
}
