//! The errors of the tabs of a window ([tab reports](../../../docs/spec/plugins.md#tab-reports)): the error of an operation of a
//! surface that failed after the surface became ready, which the view reports with the view call `tab.error`, and the text of the
//! error of a refused save. `core.grid` reports it as `error` of the tab, the card notice shows it, and the layout does not keep it.

use serde_json::Value;

use crate::shell::Model;

/// LIMIT is the most characters of the text of a tab error: the error shows as the text of a notice, so its limit is the text limit
/// of a notice.
pub const LIMIT: usize = crate::notices::TEXT_MAX;

/// TabError is the error of a tab: the text that the tab shows, and the full cause of a refused save whose cause the text cuts,
/// which the log line of the error carries after the text.
#[derive(Clone, Debug, PartialEq)]
pub struct TabError {
    pub text: String,
    pub cause: Option<String>,
}

/// shown returns whether text is the text of a tab error: 1 to [LIMIT] characters without a control character (U+0000 to U+001F
/// and U+007F to U+009F).
fn shown(text: &str) -> bool {
    let length = text.chars().count();
    (1..=LIMIT).contains(&length) && !text.chars().any(char::is_control)
}

/// reported reads the params of the view call `tab.error`: a text of a tab error, or null, which removes the error, and refuses
/// another value.
pub fn reported(params: &Value) -> Result<Option<TabError>, String> {
    match params {
        Value::Null => Ok(None),
        Value::String(text) if shown(text) => Ok(Some(TabError {
            text: text.clone(),
            cause: None,
        })),
        _ => Err(format!(
            "view call tab.error requires a text of 1 to {LIMIT} characters without control characters or null, not {params}"
        )),
    }
}

/// save_failed returns the error of a refused save of the command command with the cause cause: the text Could not save · <command>:
/// <cause> in the language of the page, cut by characters to [LIMIT] with an ellipsis, with the full cause when the text cuts it. A control character of the
/// cause shows as a space, because the text of a tab error holds none.
pub fn save_failed(command: &str, cause: &str) -> TabError {
    failed(&format!("저장하지 못했습니다 · {command}: "), cause)
}

/// ROLE_FAILURE_PREFIX starts the error of a tab whose role core could not assign
/// ([failures of a role](../../../docs/spec/agent-roles.md#failures-of-a-role)).
pub const ROLE_FAILURE_PREFIX: &str = "역할을 지정하지 못했습니다 · ";

/// role_failed returns the error of a tab whose role role, the role identifier or `null`, core could not assign with the cause
/// cause: the role-assignment failure message followed by ` · <role>: <cause>`, cut as the error of a refused save is cut
/// ([failures of a role](../../../docs/spec/agent-roles.md#failures-of-a-role)).
pub fn role_failed(role: &str, cause: &str) -> TabError {
    failed(&format!("{ROLE_FAILURE_PREFIX}{role}: "), cause)
}

/// failed returns the error of a tab whose text is prefix and then cause, cut by characters to [LIMIT] with an ellipsis, with the
/// full cause when the text cuts it. A control character of the cause shows as a space, because the text of a tab error holds none.
fn failed(prefix: &str, cause: &str) -> TabError {
    let shown_cause: String = cause
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = format!("{prefix}{shown_cause}");
    match text.chars().count() > LIMIT {
        false => TabError { text, cause: None },
        true => TabError {
            text: text.chars().take(LIMIT - 1).chain(['…']).collect(),
            cause: Some(cause.to_string()),
        },
    }
}

impl Model {
    /// set_tab_error makes error the error of the tab tab, and None removes it. An error that appears or changes writes the record
    /// `tab error <tab>` with its text, and the full cause of a cut save text after it; a set with the error that the tab holds
    /// writes none, so a redraw of the errors of the tabs writes no record ([notices](../../../docs/spec/notifications.md#notices)).
    pub fn set_tab_error(&mut self, tab: &str, error: Option<TabError>) {
        let Some(error) = error else {
            self.tab_errors.remove(tab);
            return;
        };
        if self.tab_errors.get(tab) != Some(&error) {
            let detail = error
                .cause
                .as_ref()
                .map_or_else(String::new, |cause| format!("; full cause: {cause}"));
            self.record_error(
                &format!("tab error {tab}"),
                &format!("{}{detail}", error.text),
            );
        }
        self.tab_errors.insert(tab.to_string(), error);
    }

    /// tab_error returns the error of the tab tab, the input of the card notice of the card that holds the tab, or None.
    pub fn tab_error(&self, tab: &str) -> Option<&TabError> {
        self.tab_errors.get(tab)
    }
}
