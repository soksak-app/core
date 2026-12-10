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

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::{
    notices::{NoticePlace, TEXT_MAX, TITLE_MAX, Timer, counted_title},
    shell::Model,
};

/// TOAST_MS is the time in milliseconds that a `success` or `info` toast shows ([places](../../../docs/spec/notifications.md#places)).
pub const TOAST_MS: i64 = 4000;

/// LINE_MS is the time in milliseconds that a `success` or `info` notice shows on the status line of its card
/// ([places](../../../docs/spec/notifications.md#places)).
pub const LINE_MS: i64 = 6000;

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
                // default: an elapsed time too large for u64 saturates at its maximum.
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
    /// sync_toast_deadlines gives each shown toast whose kind closes by itself the span of its kind from now
    /// ([places](../../../docs/spec/notifications.md#places)), held when the pointer is on it. A `success` or `info` toast has no
    /// deadline here: its 4 seconds run on the clock of the model. A warning or an error has one only while the setting
    /// `autoDismissProblemToasts` is on. It drops the deadline of each toast that no longer shows, and starts a deadline again when
    /// its span changed.
    pub fn sync_toast_deadlines(&mut self, now: Instant) {
        // default: a toast whose kind has no span waits for the person and holds no deadline.
        let mut spans: Vec<(String, u64)> = Vec::new();
        for toast in self.toasts() {
            if matches!(toast.kind.as_str(), "success" | "info") {
                continue;
            }
            match self.toast_span(&toast.kind) {
                Ok(Some(span)) => spans.push((toast.id, span.max(0) as u64)),
                Ok(None) => {}
                Err(error) => self.fail("toasts", error),
            }
        }
        // A hold stands for each shown toast, with or without a deadline: the focus in a toast holds it too.
        let shown_ids: Vec<String> = self.toasts().into_iter().map(|toast| toast.id).collect();
        let deadlines = &mut self.toast_deadlines;
        deadlines.timers.retain(|id, deadline| {
            spans
                .iter()
                .any(|(shown, span)| shown == id && deadline.full == *span)
        });
        deadlines.held.retain(|id| shown_ids.contains(id));
        for (id, delay) in spans {
            let held = deadlines.held.contains(&id);
            deadlines.timers.entry(id).or_insert(Deadline {
                full: delay,
                span: delay,
                started: (!held).then_some(now),
            });
        }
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

    /// expire_toasts closes each toast whose running deadline ended at now, as `core.notices.close` closes it, and returns whether any
    /// closed.
    pub fn expire_toasts(&mut self, now: Instant) -> bool {
        let ended: Vec<String> = self
            .toast_deadlines
            .timers
            .iter()
            .filter(|(_, deadline)| deadline.started.is_some() && deadline.remaining(now) == 0)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &ended {
            self.toast_deadlines.timers.remove(id);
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
        toasts.extend(self.notices.lines.iter().filter_map(|line| {
            let entry = self.notices.entry(&line.id)?;
            // Whether the notice shows as a toast was decided when it appeared, by its kind and the focus then
            // ([toasts](../../../docs/spec/notifications.md#toasts)).
            let toasted = !untoasted.contains(&line.id);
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
        // A card sidebar's notice shows as a toast with its card, which gives it the action Go to card, as a card notice does
        // ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
        toasts.extend(self.notices.sidebar_lines.iter().filter_map(|line| {
            let entry = self.notices.entry(&line.id)?;
            let toasted = !untoasted.contains(&line.id);
            toasted.then(|| {
                let toast = Toast {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.title.clone(),
                    text: entry.text.clone(),
                    count: entry.count,
                    card: line.card.clone(),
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
    /// open, only an error while the quietToasts setting is on, and of a card only a warning or an error while the card does not have the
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
    /// toast shows [TOAST_MS], and a `warning` or `error` toast the delay of the auto-close setting for warnings and errors (label in workbench.json) while that setting is on
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn toast_span(&self, kind: &str) -> Result<Option<i64>, String> {
        match kind {
            "success" | "info" => Ok(Some(TOAST_MS)),
            "warning" | "error"
                if self.applied("autoDismissProblemToasts").0.as_bool() == Some(true) =>
            {
                let seconds = self
                    .applied("problemToastDismissSeconds")
                    .0
                    .as_f64()
                    .ok_or_else(|| "setting problemToastDismissSeconds is not a number".to_string())?;
                Ok(Some((seconds * 1000.0) as i64))
            }
            _ => Ok(None),
        }
    }

    /// line_span returns the milliseconds that a notice of kind shows on the status line of its card, or None while it waits for the
    /// person: a `success` or `info` line shows [LINE_MS] ([places](../../../docs/spec/notifications.md#places)).
    pub fn line_span(&self, kind: &str) -> Option<i64> {
        matches!(kind, "success" | "info").then_some(LINE_MS)
    }

    /// start_timer starts the timer of the shown notice id at the time of the window, again for a notice that occurs again; a
    /// notice that a drawn place holds keeps its timer stopped with its whole span.
    pub(crate) fn start_timer(&mut self, id: &str) {
        let now = self.now().timestamp().as_millisecond();
        // default: a notice without a timer has no place that holds it.
        let holders = self
            .notices
            .timers
            .remove(id)
            .map(|timer| timer.holders)
            // default: a toast with no timer has no holders.
            .unwrap_or_default();
        let timer = Timer {
            started: now,
            held: (!holders.is_empty()).then_some(now),
            holders,
        };
        self.notices.timers.insert(id.to_string(), timer);
    }

    /// hold_notice tells whether the drawn place of the shown notice id holds it: the pointer is over the place or the keyboard focus
    /// is in it. The timers of the notice stop while a place holds it and run on with their remaining time when none does
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn hold_notice(&mut self, id: &str, place: NoticePlace, held: bool) {
        let now = self.now().timestamp().as_millisecond();
        let Some(timer) = self.notices.timers.get_mut(id) else {
            return;
        };
        match held {
            true => timer.holders.insert(place),
            false => timer.holders.remove(&place),
        };
        match (timer.held, timer.holders.is_empty()) {
            (None, false) => timer.held = Some(now),
            (Some(at), true) => {
                timer.started += now - at;
                timer.held = None;
            }
            _ => {}
        }
    }

    /// elapsed returns the milliseconds that the timer of the notice id ran: none for a notice whose timer did not start.
    fn elapsed(&self, id: &str) -> i64 {
        let now = self.now().timestamp().as_millisecond();
        self.notices
            .timers
            .get(id)
            // default: a timer that is not held runs until now.
            .map_or(0, |timer| timer.held.unwrap_or(now) - timer.started)
    }

    /// toast_remaining returns the milliseconds left before the toast of the notice id of kind closes, or None while it waits for
    /// the person; `core.toasts` reports it, so each expiry is a change of that status.
    pub fn toast_remaining(&self, id: &str, kind: &str) -> Option<i64> {
        // silent: a span that does not read is reported by sync_toast_deadlines, which runs over the same toasts.
        let span = self.toast_span(kind).ok()??;
        Some((span - self.elapsed(id)).max(0))
    }

    /// line_remaining returns the milliseconds left before the status line notice id of kind ends, or None while it waits for the
    /// person.
    fn line_remaining(&self, id: &str, kind: &str) -> Option<i64> {
        let span = self.line_span(kind)?;
        Some((span - self.elapsed(id)).max(0))
    }

    /// running returns the remaining time of each toast and each status line notice whose timer runs, with its id and whether it is
    /// a status line; a held timer does not run.
    fn running(&self) -> Vec<(String, bool, i64)> {
        let running = |id: &String| {
            self.notices
                .timers
                .get(id)
                .is_some_and(|timer| timer.held.is_none())
        };
        let toasts = self.timed_toasts().into_iter().filter_map(|toast| {
            let remaining = self.toast_remaining(&toast.id, &toast.kind)?;
            running(&toast.id).then_some((toast.id, false, remaining))
        });
        // The status lines of the cards and of the sidebars run one timer rule.
        let shown_lines = self
            .notices
            .lines
            .iter()
            .map(|line| &line.id)
            .chain(self.notices.sidebar_lines.iter().map(|line| &line.id));
        let lines = shown_lines.filter_map(|id| {
            let entry = self.notices.entry(id)?;
            let remaining = self.line_remaining(id, &entry.kind)?;
            running(id).then(|| (id.clone(), true, remaining))
        });
        toasts.chain(lines.collect::<Vec<_>>()).collect()
    }

    /// next_timer_end returns the milliseconds until the first toast or status line notice whose timer runs, or the undo toast of
    /// the settings tab, ends, or None while no timer runs; the window runs a timer for it.
    pub fn next_timer_end(&self) -> Option<i64> {
        self.running()
            .into_iter()
            .map(|(_, _, remaining)| remaining)
            .chain(self.undo_remaining())
            .min()
    }

    /// end_timers ends the toasts and the status line notices whose time passed at the time of the window and answers whether one
    /// ended: a toast of no card leaves the window, an error or a card notice shows no toast while its error or its status line
    /// stays, and a status line notice leaves its line; each entry stays in the center
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub fn end_timers(&mut self) -> bool {
        // The undo toast of the settings tab leaves the tab when its time passed
        // ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
        let undone = self.end_undo();
        let ended: Vec<(String, bool)> = self
            .running()
            .into_iter()
            .filter(|(_, _, remaining)| *remaining == 0)
            .map(|(id, line, _)| (id, line))
            .collect();
        if ended.is_empty() {
            return undone;
        }
        for (id, line) in ended {
            match line {
                true => {
                    self.notices.lines.retain(|shown| shown.id != id);
                    self.notices.sidebar_lines.retain(|shown| shown.id != id);
                }
                false => {
                    self.notices.apps.retain(|toast| toast.id != id);
                    self.notices.untoasted.insert(id);
                }
            }
        }
        self.forget_timers();
        true
    }

    /// forget_timers drops the timers and the marks of the notices that no longer show, so the window keeps no state for a notice
    /// that left its places.
    pub(crate) fn forget_timers(&mut self) {
        let shown: BTreeSet<String> = self
            .failures
            .iter()
            .map(|failure| failure.notice.clone())
            .chain(self.notices.lines.iter().map(|line| line.id.clone()))
            .chain(
                self.notices
                    .sidebar_lines
                    .iter()
                    .map(|line| line.id.clone()),
            )
            .chain(self.notices.apps.iter().map(|toast| toast.id.clone()))
            .collect();
        self.notices.untoasted.retain(|id| shown.contains(id));
        self.notices.timers.retain(|id, _| shown.contains(id));
    }

    /// arrival returns the place of the entry id among the entries, which an occurrence moves to the newest place.
    fn arrival(&self, id: &str) -> usize {
        // default: a shown notice keeps its entry, so no toast takes the place after the entries.
        self.notices
            .entries
            .iter()
            .position(|entry| entry.id == id)
            // default: an id that is not listed counts as the last position.
            .unwrap_or(self.notices.entries.len())
    }

    /// toasts_status returns the value of `core.toasts`: the shown toasts newest first, each with its id, its kind, its title, its
    /// count and its remaining time in milliseconds, null while it waits for the person, and whether the line form shows the list of its other toasts.
    pub fn toasts_status(&self) -> Value {
        let now = Instant::now();
        let toasts: Vec<Value> = self
            .toasts()
            .into_iter()
            .map(|toast| {
                // A success or info toast counts on the clock of the model, as its status line does; a warning or an error counts
                // on its deadline.
                let remaining = match toast.kind.as_str() {
                    "success" | "info" => self
                        .toast_remaining(&toast.id, &toast.kind)
                        .map(|ms| ms.max(0) as u64),
                    _ => self
                        .toast_deadlines
                        .timers
                        .get(&toast.id)
                        .map(|deadline| deadline.remaining(now)),
                };
                json!({
                    "id": toast.id, "kind": toast.kind, "title": counted_title(&toast.title, toast.count), "count": toast.count, "remaining": remaining,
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
