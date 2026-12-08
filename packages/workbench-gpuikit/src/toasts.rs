//! The toasts of a window ([toasts](../../../docs/spec/notifications.md#toasts)): each error that the window shows is an error notice
//! whose title and text come from its error line, each `warning` and `error` notice of a card that does not have the focus shows as a
//! toast with the action Go to card, `core.toasts` reports the shown toasts newest first, and `core.toasts.list` shows or hides the
//! list of the other toasts of the line form. A toast of a warning or an error waits for the person, so it has no remaining time.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::{notices::counted_title, shell::Model};

/// TITLE_MAX is the most characters of the title of a notice.
const TITLE_MAX: usize = 120;

/// TEXT_MAX is the most characters of the text of a notice.
const TEXT_MAX: usize = 1024;

/// TOAST_MS is the time in milliseconds that a `success` or `info` toast shows ([places](../../../docs/spec/notifications.md#places)).
pub const TOAST_MS: i64 = 4000;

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

    /// toasts returns the notices that the window shows as toasts, the newest first: the errors of the window, the `warning` and
    /// `error` notices of the status lines of the cards that do not have the focus, and the notices of no card, such as the notices of
    /// the plugins ([places](../../../docs/spec/notifications.md#places)).
    pub fn toasts(&self) -> Vec<Toast> {
        // While the notice center is open, no toast appears ([toasts](../../../docs/spec/notifications.md#toasts)).
        if self.notices.open {
            return Vec::new();
        }
        self.timed_toasts()
    }

    /// timed_toasts returns the toasts whose timers run, the newest first, whether the center hides them or not.
    fn timed_toasts(&self) -> Vec<Toast> {
        let untoasted = &self.notices.untoasted;
        // Each toast sorts by the number of errors shown before it: an error by its own number, and another notice right after the
        // error that the window showed last before it arrived.
        // The errors of one notice are one toast, at the place of the newest of them, with the count of the notice
        // ([notices](../../../docs/spec/notifications.md#notices)).
        let mut toasts: Vec<(u64, u8, usize, Toast)> = self
            .failures
            .iter()
            .filter(|failure| {
                !untoasted.contains(&failure.notice)
                    && !self
                        .failures
                        .iter()
                        .any(|later| later.notice == failure.notice && later.id > failure.id)
            })
            .map(|failure| {
                let (title, text) = notice_line(&failure.text);
                let toast = Toast {
                    id: failure.notice.clone(),
                    kind: "error".to_string(),
                    title,
                    text,
                    // default: an error whose entry left the center counts its one occurrence.
                    count: self
                        .notices
                        .entry(&failure.notice)
                        .map_or(1, |entry| entry.count),
                    card: None,
                };
                (failure.id, 0, 0, toast)
            })
            .collect();
        let focused = self.focused_card();
        toasts.extend(self.notices.lines.iter().filter_map(|line| {
            let entry = self.notices.entry(&line.id)?;
            let toasted = matches!(entry.kind.as_str(), "warning" | "error")
                && focused != Some(line.card.as_str())
                && !untoasted.contains(&line.id);
            toasted.then(|| {
                let toast = Toast {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.title.clone(),
                    text: entry.text.clone(),
                    count: entry.count,
                    card: Some(line.card.clone()),
                };
                (line.after, 1, self.arrival(&line.id), toast)
            })
        }));
        // A notice of no card, such as a notice of a plugin, shows as a toast whatever its kind
        // ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
        toasts.extend(self.notices.apps.iter().filter_map(|shown| {
            let entry = self.notices.entry(&shown.id)?;
            let toast = Toast {
                id: entry.id.clone(),
                kind: entry.kind.clone(),
                title: entry.title.clone(),
                text: entry.text.clone(),
                count: entry.count,
                card: None,
            };
            Some((shown.after, 1, self.arrival(&shown.id), toast))
        }));
        // The notices after one error keep the order of their latest occurrence, which is the order of their entries.
        toasts.sort_by_key(|(after, card, arrival, _)| (*after, *card, *arrival));
        toasts
            .into_iter()
            .rev()
            .map(|(_, _, _, toast)| toast)
            .collect()
    }

    /// wants_toast returns whether a new notice of kind, of the card card or of no card, shows as a toast: none while the center is
    /// open, only an error while the setting 조용히 is on, and of a card only a warning or an error while the card does not have the
    /// focus ([toasts](../../../docs/spec/notifications.md#toasts), [places](../../../docs/spec/notifications.md#places)).
    pub(crate) fn wants_toast(&self, kind: &str, card: Option<&str>) -> bool {
        let quiet = self.applied("quietToasts").0.as_bool() == Some(true);
        if self.notices.open || (quiet && kind != "error") {
            return false;
        }
        match card {
            None => true,
            Some(card) => matches!(kind, "warning" | "error") && self.focused_card() != Some(card),
        }
    }

    /// toast_span returns the milliseconds that a toast of kind shows, or None while it waits for the person: a `success` or `info`
    /// toast shows [TOAST_MS], and a `warning` or `error` toast the delay of 오류·경고 자동 닫힘 while that setting is on
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn toast_span(&self, kind: &str) -> Option<i64> {
        match kind {
            "success" | "info" => Some(TOAST_MS),
            "warning" | "error"
                if self.applied("autoDismissProblemToasts").0.as_bool() == Some(true) =>
            {
                // default: the declaration of the setting holds its number of seconds, so no other value is applied.
                let seconds = self
                    .applied("problemToastDismissSeconds")
                    .0
                    .as_f64()
                    .unwrap_or_default();
                Some((seconds * 1000.0) as i64)
            }
            _ => None,
        }
    }

    /// start_toast starts the timer of the toast of the shown notice id at the time of the window, again for a notice that shows
    /// again; a notice that shows no toast takes none.
    pub(crate) fn start_toast(&mut self, id: &str) {
        if self.notices.untoasted.contains(id) {
            return;
        }
        let now = self.now().timestamp().as_millisecond();
        self.notices.toast_started.insert(id.to_string(), now);
    }

    /// toast_remaining returns the milliseconds left before the toast of the notice id of kind closes, or None while it waits for
    /// the person; `core.toasts` reports it, so each expiry is a change of that status.
    pub fn toast_remaining(&self, id: &str, kind: &str) -> Option<i64> {
        let span = self.toast_span(kind)?;
        let now = self.now().timestamp().as_millisecond();
        // default: a toast whose timer did not start shows its whole span.
        let started = self.notices.toast_started.get(id).copied().unwrap_or(now);
        Some((span - (now - started)).max(0))
    }

    /// next_toast_end returns the milliseconds until the first toast whose timer runs closes, or None while no timer runs; the
    /// window runs a timer for it.
    pub fn next_toast_end(&self) -> Option<i64> {
        self.timed_toasts()
            .iter()
            .filter_map(|toast| self.toast_remaining(&toast.id, &toast.kind))
            .min()
    }

    /// expire_toasts closes the toasts whose time passed at the time of the window and answers whether one closed: a toast of no
    /// card leaves the window, and an error or a card notice shows no toast while its error or its status line stays
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn expire_toasts(&mut self) -> bool {
        let ended: Vec<String> = self
            .timed_toasts()
            .into_iter()
            .filter(|toast| self.toast_remaining(&toast.id, &toast.kind) == Some(0))
            .map(|toast| toast.id)
            .collect();
        if ended.is_empty() {
            return false;
        }
        self.notices.apps.retain(|toast| !ended.contains(&toast.id));
        self.notices.untoasted.extend(ended);
        self.forget_toast_timers();
        true
    }

    /// forget_toast_timers drops the timers and the marks of the notices that no longer show, so the window keeps no state for a
    /// notice that left its places.
    pub(crate) fn forget_toast_timers(&mut self) {
        let shown: BTreeSet<String> = self
            .failures
            .iter()
            .map(|failure| failure.notice.clone())
            .chain(self.notices.lines.iter().map(|line| line.id.clone()))
            .chain(self.notices.apps.iter().map(|toast| toast.id.clone()))
            .collect();
        self.notices.untoasted.retain(|id| shown.contains(id));
        let untoasted = &self.notices.untoasted;
        self.notices
            .toast_started
            .retain(|id, _| shown.contains(id) && !untoasted.contains(id));
    }

    /// arrival returns the place of the entry id among the entries, which an occurrence moves to the newest place.
    fn arrival(&self, id: &str) -> usize {
        // default: a shown notice keeps its entry, so no toast takes the place after the entries.
        self.notices
            .entries
            .iter()
            .position(|entry| entry.id == id)
            .unwrap_or(self.notices.entries.len())
    }

    /// toasts_status returns the value of `core.toasts`: the shown toasts newest first, each with its id, its kind, its title, its
    /// count and its remaining time, null while it waits for the person, and whether the line form shows the list of its other toasts.
    pub fn toasts_status(&self) -> Value {
        let toasts: Vec<Value> = self
            .toasts()
            .into_iter()
            .map(|toast| {
                json!({
                    "id": toast.id, "kind": toast.kind, "title": counted_title(&toast.title, toast.count), "count": toast.count,
                    "remaining": self.toast_remaining(&toast.id, &toast.kind),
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
