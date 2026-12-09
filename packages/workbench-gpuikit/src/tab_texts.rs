//! The titles and the footers of the tabs of a window ([tab reports](../../../docs/spec/plugins.md#tab-reports)): the title that
//! the view of a tab reports with the view call `tab.title`, which the tab shows in place of its name, and the text that it reports
//! with `tab.footer`, which the content footer of its card shows while the tab is the active tab of the card. `core.grid` reports
//! them as `label` and `footer` of the tab, and the layout does not keep them.

use serde_json::Value;

use crate::shell::Model;

/// TITLE_MAX is the most characters of the title of a tab.
pub const TITLE_MAX: usize = 256;

/// FOOTER_MAX is the most characters of the footer text of a tab.
pub const FOOTER_MAX: usize = 1024;

/// reported reads the params of the view call command, `tab.title` or `tab.footer`: a text of 1 to [TITLE_MAX] or [FOOTER_MAX]
/// characters without a control character (U+0000 to U+001F and U+007F to U+009F), or null, which removes the text, and refuses
/// another value.
pub fn reported(command: &str, params: &Value) -> Result<Option<String>, String> {
    let max = match command {
        "tab.title" => TITLE_MAX,
        _ => FOOTER_MAX,
    };
    match params {
        Value::Null => Ok(None),
        Value::String(text)
            if (1..=max).contains(&text.chars().count()) && !text.chars().any(char::is_control) =>
        {
            Ok(Some(text.clone()))
        }
        _ => Err(format!(
            "view call {command} requires a text of 1 to {max} characters without control characters or null, not {params}"
        )),
    }
}

impl Model {
    /// set_tab_label makes title the title that the tab tab shows in place of its name, and None removes it.
    pub fn set_tab_label(&mut self, tab: &str, title: Option<String>) {
        match title {
            Some(title) => self.tab_labels.insert(tab.to_string(), title),
            None => self.tab_labels.remove(tab),
        };
    }

    /// report_tab_title takes title, the title that the view of the tab tab of plugin reported with `tab.title`, or None for null:
    /// the tab shows it in place of its name and, for a plugin that declares `surface.unload`, the open tab state store keeps it as
    /// the `label` of the entry of the tab, which a tab that is not mounted shows ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    /// A write to a store that is not open is refused.
    pub fn report_tab_title(
        &mut self,
        tab: &str,
        plugin: &str,
        title: Option<String>,
    ) -> Result<Value, String> {
        if self.keeps_label(plugin) {
            self.tab_states.set_label(tab, title.as_deref())?;
        }
        self.set_tab_label(tab, title);
        Ok(Value::Null)
    }

    /// keeps_label returns whether the tab state store keeps the titles of the tabs of plugin, which declares `surface.unload`.
    pub fn keeps_label(&self, plugin: &str) -> bool {
        self.plugins
            .iter()
            .any(|loaded| loaded.id == plugin && loaded.unload.is_some())
    }

    /// tab_label returns the title that the tab tab shows in place of its name: the title that its view reported, else the `label`
    /// that the tab state store kept for it, or None.
    pub fn tab_label(&self, tab: &str) -> Option<&str> {
        self.tab_labels
            .get(tab)
            .map(String::as_str)
            // A tab whose view reported no title since it was mounted shows the title that the tab state store kept.
            .or_else(|| self.tab_states.label(tab))
    }

    /// set_tab_footer makes text the footer text of the tab tab, and None removes it.
    pub fn set_tab_footer(&mut self, tab: &str, text: Option<String>) {
        match text {
            Some(text) => self.tab_footers.insert(tab.to_string(), text),
            None => self.tab_footers.remove(tab),
        };
    }

    /// tab_footer returns the footer text of the tab tab, which the content footer of its card shows while the tab is active, or
    /// None.
    pub fn tab_footer(&self, tab: &str) -> Option<&str> {
        self.tab_footers.get(tab).map(String::as_str)
    }

    /// forget_tab_texts removes the title and the footer of the tab tab, which left the window.
    pub(crate) fn forget_tab_texts(&mut self, tab: &str) {
        self.tab_labels.remove(tab);
        self.tab_footers.remove(tab);
    }
}
