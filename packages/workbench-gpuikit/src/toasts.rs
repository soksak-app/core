//! The toasts of a window ([toasts](../../../docs/spec/notifications.md#toasts)): each error that the window shows is an error notice
//! whose title and text come from its error line, each `warning` and `error` notice of a card that does not have the focus shows as a
//! toast with the action Go to card, `core.toasts` reports the shown toasts newest first, and `core.toasts.list` shows or hides the
//! list of the other toasts of the line form. A toast of a warning or an error waits for the person, so it has no remaining time.

use serde_json::{Value, json};

use crate::shell::Model;

/// TITLE_MAX is the most characters of the title of a notice.
const TITLE_MAX: usize = 120;

/// TEXT_MAX is the most characters of the text of a notice.
const TEXT_MAX: usize = 1024;

/// CARD_SHOWN is the number of toasts that the card form shows; a line above them counts the rest.
pub const CARD_SHOWN: usize = 3;

/// Toast is a notice that the window shows as a toast: the id of its entry, its kind, its title, its text, its count, and the card
/// of a card notice, which its action Go to card focuses.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub count: u64,
    pub card: Option<String>,
}

impl Model {
    /// toasts_list runs `core.toasts.list {open}`: the line form shows the list of its other toasts while open is true.
    pub fn toasts_list(&mut self, params: &Value) -> Result<Value, String> {
        self.toast_list = params["open"]
            .as_bool()
            .ok_or_else(|| "core.toasts.list takes open as a boolean".to_string())?;
        Ok(Value::Null)
    }

    /// toasts returns the notices that the window shows as toasts, the newest first: the errors of the window, and the `warning` and
    /// `error` notices of the status lines of the cards and of the card sidebars whose cards do not have the focus
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn toasts(&self) -> Vec<Toast> {
        // While the notice center is open, no toast appears ([toasts](../../../docs/spec/notifications.md#toasts)).
        if self.notices.open {
            return Vec::new();
        }
        // Each toast sorts by the number of errors shown before it: an error by its own number, and a card notice right after the
        // error that the window showed last before it arrived.
        let mut toasts: Vec<(u64, u8, u64, Toast)> = self
            .failures
            .iter()
            .map(|failure| {
                let (title, text) = notice_line(&failure.text);
                let toast = Toast {
                    id: failure.notice.clone(),
                    kind: "error".to_string(),
                    title,
                    text,
                    count: 1,
                    card: None,
                };
                (failure.id, 0, 0, toast)
            })
            .collect();
        let focused = self.focused_card();
        toasts.extend(self.notices.lines.iter().filter_map(|line| {
            let entry = self.notices.entry(&line.id)?;
            let toasted = matches!(entry.kind.as_str(), "warning" | "error")
                && focused != Some(line.card.as_str());
            toasted.then(|| {
                let toast = Toast {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.title.clone(),
                    text: entry.text.clone(),
                    count: entry.count,
                    card: Some(line.card.clone()),
                };
                (line.after, 1, line.arrival, toast)
            })
        }));
        // A card sidebar notice is a toast with its card only while that card does not have the focus; a window sidebar shows no
        // notice, so it gives no toast ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
        toasts.extend(self.notices.sidebar_lines.iter().filter_map(|line| {
            let entry = self.notices.entry(&line.id)?;
            let toasted = matches!(entry.kind.as_str(), "warning" | "error")
                && focused != Some(line.card.as_str());
            toasted.then(|| {
                let toast = Toast {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.title.clone(),
                    text: entry.text.clone(),
                    count: entry.count,
                    card: Some(line.card.clone()),
                };
                (line.after, 1, line.arrival, toast)
            })
        }));
        // The card and sidebar notices after one error keep the order of their arrival.
        toasts.sort_by_key(|(after, card, arrival, _)| (*after, *card, *arrival));
        toasts
            .into_iter()
            .rev()
            .map(|(_, _, _, toast)| toast)
            .collect()
    }

    /// toasts_status returns the value of `core.toasts`: the shown toasts newest first, each with its id, its kind, its title, its
    /// count and its remaining time, null while it waits for the person, and whether the line form shows the list of its other toasts.
    pub fn toasts_status(&self) -> Value {
        let toasts: Vec<Value> = self
            .toasts()
            .into_iter()
            .map(|toast| {
                json!({
                    "id": toast.id, "kind": toast.kind, "title": toast.title, "count": toast.count, "remaining": null,
                })
            })
            .collect();
        json!({"toasts": toasts, "listOpen": self.toast_list})
    }
}

/// notice_line returns the title and the text of the error notice of the error line error
/// ([notices](../../../docs/spec/notifications.md#notices)): the control characters, the line breaks included, become ` · `; the title
/// is the text before the first `: ` when it has 1 to [TITLE_MAX] characters, else the words of the line that fit in [TITLE_MAX]
/// characters, or its first [TITLE_MAX] characters when its first word is longer; the text is the rest after the title and its
/// separator, up to [TEXT_MAX] characters.
pub fn notice_line(error: &str) -> (String, String) {
    let mut line = String::new();
    let mut in_control = false;
    for character in error.chars() {
        let control = matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}');
        match (control, in_control) {
            (true, false) => line.push_str(" · "),
            (false, _) => line.push(character),
            (true, true) => {}
        }
        in_control = control;
    }
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return ("error".to_string(), String::new());
    }
    let text = |rest: &[char]| rest.iter().take(TEXT_MAX).collect::<String>();
    if let Some(colon) = line.find(": ") {
        let at = line[..colon].chars().count();
        if at > 0 && at <= TITLE_MAX {
            return (chars[..at].iter().collect(), text(&chars[at + 2..]));
        }
    }
    if chars.len() <= TITLE_MAX {
        return (line, String::new());
    }
    match (1..=TITLE_MAX).rev().find(|&at| chars[at] == ' ') {
        Some(space) => (chars[..space].iter().collect(), text(&chars[space + 1..])),
        None => (
            chars[..TITLE_MAX].iter().collect(),
            text(&chars[TITLE_MAX..]),
        ),
    }
}
