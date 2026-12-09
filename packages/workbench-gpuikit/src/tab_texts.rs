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
pub fn reported(_command: &str, _params: &Value) -> Result<Option<String>, String> {
    Ok(None)
}

impl Model {
    /// set_tab_label makes title the title that the tab tab shows in place of its name, and None removes it.
    pub fn set_tab_label(&mut self, _tab: &str, _title: Option<String>) {}

    /// tab_label returns the title that the tab tab shows in place of its name, or None.
    pub fn tab_label(&self, _tab: &str) -> Option<&str> {
        None
    }

    /// set_tab_footer makes text the footer text of the tab tab, and None removes it.
    pub fn set_tab_footer(&mut self, _tab: &str, _text: Option<String>) {}

    /// tab_footer returns the footer text of the tab tab, which the content footer of its card shows while the tab is active, or
    /// None.
    pub fn tab_footer(&self, _tab: &str) -> Option<&str> {
        None
    }
}
