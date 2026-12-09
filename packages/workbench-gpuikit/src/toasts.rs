//! The toasts of a window ([toasts](../../../docs/spec/notifications.md#toasts)): each error that the window shows is an error notice
//! whose title and text come from its error line, each `warning` and `error` notice of a card that does not have the focus shows as a
//! toast with the action Go to card, `core.toasts` reports the shown toasts newest first, and `core.toasts.list` shows or hides the
//! list of the other toasts of the line form. A toast of a warning or an error waits for the person, unless the settings
//! `autoDismissProblemToasts` and `problemToastDismissSeconds` close it after a delay: then it keeps a deadline, which stands while the
//! pointer is on the toast, and its bar shows the share of the remaining time ([toasts](../../../docs/spec/notifications.md#toasts)).

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{settings_undo, shell::Model};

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

/// Deadline is the timer of a toast that closes by itself: full is the delay in milliseconds that the timer last started with, which
/// the bar shows as full and a hold does not change, span the milliseconds left when the timer last started or stood, and started the
/// instant it last started, None while the toast is held.
#[derive(Clone, Debug, PartialEq)]
pub struct Deadline {
    pub full: u64,
    pub span: u64,
    pub started: Option<Instant>,
}

impl Deadline {
    /// remaining returns the milliseconds left at now: the span while the toast is held, else the span less the time that the running
    /// timer has taken.
    pub fn remaining(&self, now: Instant) -> u64 {
        match self.started {
            Some(at) => self.span.saturating_sub(
                u64::try_from(now.duration_since(at).as_millis()).unwrap_or(u64::MAX),
            ),
            None => self.span,
        }
    }
}

/// Deadlines holds the deadline of each shown toast that closes by itself, by the id of its notice, and the toasts that the pointer
/// holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deadlines {
    timers: HashMap<String, Deadline>,
    held: Vec<String>,
}

impl Model {
    /// toast_delay returns the delay in milliseconds after which a toast of a warning or an error closes by itself, or None while the
    /// setting `autoDismissProblemToasts` is off ([places](../../../docs/spec/notifications.md#places)).
    fn toast_delay(&self) -> Option<u64> {
        if self.applied("autoDismissProblemToasts").0.as_bool() != Some(true) {
            return None;
        }
        // default: a delay that is not a number of seconds closes no toast by itself; the settings check refuses such a value.
        let seconds = self.applied("problemToastDismissSeconds").0.as_f64()?;
        Some((seconds.max(0.) * 1000.) as u64)
    }

    /// sync_toast_deadlines gives each shown toast without a deadline the delay of the settings from now, held when the pointer is on it,
    /// drops the deadline of each toast that no longer shows, and starts every deadline again when the delay of the settings changed,
    /// as a change of the settings gives the open toasts the new delay.
    /// The undo toast of the settings tab keeps its deadline here too, of [DELAY](settings_undo::DELAY) whatever the settings say, so
    /// one timer closes every toast and the pointer and the focus hold each one
    /// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
    pub fn sync_toast_deadlines(&mut self, now: Instant) {
        let shown_ids = self.shown_toast_ids();
        let mut timed: Vec<(String, u64)> = match self.toast_delay() {
            Some(delay) => self
                .toasts()
                .into_iter()
                .map(|toast| (toast.id, delay))
                .collect(),
            None => Vec::new(),
        };
        if let Some(id) = self.undo_toast() {
            let delay = u64::try_from(settings_undo::DELAY.as_millis()).unwrap_or(u64::MAX);
            timed.push((id, delay));
        }
        let deadlines = &mut self.toast_deadlines;
        deadlines.timers.retain(|id, deadline| {
            timed
                .iter()
                .any(|(item, delay)| item == id && deadline.full == *delay)
        });
        deadlines.held.retain(|id| shown_ids.contains(id));
        for (id, delay) in timed {
            let held = deadlines.held.contains(&id);
            deadlines.timers.entry(id).or_insert(Deadline {
                full: delay,
                span: delay,
                started: (!held).then_some(now),
            });
        }
    }

    /// shown_toast_ids returns the ids of the shown toasts and of the shown undo toast of the settings tab, which the pointer and the
    /// focus hold.
    pub fn shown_toast_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.toasts().into_iter().map(|toast| toast.id).collect();
        ids.extend(self.undo_toast());
        ids
    }

    /// hold_toast stands the deadline of the toast id while held is true and runs it on with its remaining time when held is false, as
    /// the pointer enters and leaves the toast, so a person who reads it keeps it open.
    pub fn hold_toast(&mut self, id: &str, held: bool, now: Instant) {
        let deadlines = &mut self.toast_deadlines;
        if deadlines.held.iter().any(|item| item == id) == held {
            return;
        }
        if held {
            deadlines.held.push(id.to_string());
        } else {
            deadlines.held.retain(|item| item != id);
        }
        if let Some(deadline) = deadlines.timers.get_mut(id) {
            deadline.span = deadline.remaining(now);
            deadline.started = (!held).then_some(now);
        }
    }

    /// toast_held returns whether the pointer holds the toast id.
    pub fn toast_held(&self, id: &str) -> bool {
        self.toast_deadlines.held.iter().any(|item| item == id)
    }

    /// toast_bar returns the share of the remaining time of the toast id in the delay that its deadline started with and the
    /// milliseconds left, or None while the toast has no deadline.
    pub fn toast_bar(&self, id: &str, now: Instant) -> Option<(f32, f32)> {
        let deadline = self.toast_deadlines.timers.get(id)?;
        let remaining = deadline.remaining(now);
        let share = if deadline.full == 0 {
            0.
        } else {
            remaining as f32 / deadline.full as f32
        };
        Some((share, remaining as f32))
    }

    /// next_toast_expiry returns the time until the first running deadline ends, or None while no deadline runs.
    pub fn next_toast_expiry(&self, now: Instant) -> Option<Duration> {
        self.toast_deadlines
            .timers
            .values()
            .filter(|deadline| deadline.started.is_some())
            .map(|deadline| Duration::from_millis(deadline.remaining(now)))
            .min()
    }

    /// expire_toasts closes each toast whose running deadline ended at now, as `core.notices.close` closes it, removes the undo toast
    /// of the settings tab when its deadline ended, and returns whether any closed.
    pub fn expire_toasts(&mut self, now: Instant) -> bool {
        let ended: Vec<String> = self
            .toast_deadlines
            .timers
            .iter()
            .filter(|(_, deadline)| deadline.started.is_some() && deadline.remaining(now) == 0)
            .map(|(id, _)| id.clone())
            .collect();
        let undo = self.undo_toast();
        for id in &ended {
            self.toast_deadlines.timers.remove(id);
            if undo.as_ref() == Some(id) {
                self.settings.undo = None;
                continue;
            }
            // default: a toast that a withdrawal already closed has nothing left to close.
            self.close_notice(id).unwrap_or_default();
        }
        !ended.is_empty()
    }

    /// toasts_list runs `core.toasts.list {open}`: the line form shows the list of its other toasts while open is true.
    pub fn toasts_list(&mut self, params: &Value) -> Result<Value, String> {
        self.toast_list = params["open"]
            .as_bool()
            .ok_or_else(|| "core.toasts.list takes open as a boolean".to_string())?;
        Ok(Value::Null)
    }

    /// toasts returns the notices that the window shows as toasts, the newest first: the errors of the window, and the `warning` and
    /// `error` notices of the status lines of the cards that do not have the focus
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn toasts(&self) -> Vec<Toast> {
        // While the notice center is open, no toast appears ([toasts](../../../docs/spec/notifications.md#toasts)).
        if self.notices.open {
            return Vec::new();
        }
        // Each toast sorts by the number of errors shown before it: an error by its own number, and a card notice right after the
        // error that the window showed last before it arrived.
        let mut toasts: Vec<(u64, u8, Toast)> = self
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
                (failure.id, 0, toast)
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
                (line.after, 1, toast)
            })
        }));
        // The sort is stable, so the card notices after one error keep the order of their arrival.
        toasts.sort_by_key(|(after, card, _)| (*after, *card));
        toasts
            .into_iter()
            .rev()
            .map(|(_, _, toast)| toast)
            .collect()
    }

    /// toasts_status returns the value of `core.toasts`: the shown toasts newest first, each with its id, its kind, its title, its
    /// count and its remaining time in milliseconds, null while it waits for the person, and whether the line form shows the list of its other toasts.
    pub fn toasts_status(&self) -> Value {
        let now = Instant::now();
        let toasts: Vec<Value> = self
            .toasts()
            .into_iter()
            .map(|toast| {
                let remaining = self
                    .toast_deadlines
                    .timers
                    .get(&toast.id)
                    .map(|deadline| deadline.remaining(now));
                json!({
                    "id": toast.id, "kind": toast.kind, "title": toast.title, "count": toast.count, "remaining": remaining,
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
