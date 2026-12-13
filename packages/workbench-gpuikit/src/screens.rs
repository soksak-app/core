//! The screens over the work of a window: the error toasts ([toasts](../../../docs/spec/notifications.md#toasts)), the notice center
//! ([notice center](../../../docs/spec/notifications.md#notice-center)) and the debug view ([debug view](../../../docs/spec/debug.md)).
//! The shell draws each of them only while it has something to show.

use std::{collections::HashMap, rc::Rc};

use std::time::Instant;

use gpui_kit::{App, FocusHandle, IntoElement, Pixels, SharedString, Window};
use jiff::ZonedDateTime;
use serde_json::json;

use crate::{
    binder::{Press, Text},
    components::{FrameLook, Hold, Parts as _},
    components_cards::CardButton,
    components_controls::{Choice, ControlsSelect, ControlsToggle, SelectOption, choosing},
    components_debug::{
        debug_file_row, debug_filter_field, debug_head, debug_pane, debug_progress, debug_rows,
        debug_timeline_row, debug_view, DebugActions, DebugBar, DebugCaption, DebugChoiceRow,
        DebugFileText, DebugFilterRow, DebugImage, DebugLine, DebugNote, DebugPath, DebugRow,
        DebugRows, DebugSaveRow, DebugStyle,
    },
    components_errors::{
        ToastAction, ToastActionRow, ToastBar, ToastBody, ToastBox, ToastClose, ToastHead,
        ToastLine, ToastLineClose, ToastMark, ToastMore, ToastStack, ToastText, ToastTitle,
    },
    components_notice::{
        NoticeClearAllButton, NoticeClearButton, NoticeEmpty, NoticeEmptyBell, NoticeEmptyText,
        NoticeEntry, NoticeEntryActions, NoticeEntryBody, NoticeEntryMark, NoticeEntryText,
        NoticeEntryTitle, NoticeFilter, NoticeFilters, NoticeFoot, NoticeFootText,
        NoticeGroupLabel, NoticeGroupName, NoticeHead, NoticeHeadButton, NoticeHeadGear,
        NoticeHeading, NoticeMeta, NoticePanel, NoticeProgressBar, NoticeQuietLabel, NoticeSide,
        NoticeSource, NoticeSpacer, NoticeTime, NoticeUnreadDot,
    },
    debug::{megabytes, size_text, Content},
    debug_timeline::{Timeline, CHOICES, FIELDS, WARNING},
    declarations::declarations,
    notices::{counted_title, Filter, Notice},
    shell::Draw,
    toasts::{Toast, CARD_SHOWN},
};

/// error_toasts draws the toasts of the window in the form of the setting `toastStyle`
/// ([toasts](../../../docs/spec/notifications.md#toasts)) in the stack ToastStack of the spec, above the status bar at bottom of a
/// window width wide and height high, the newest lowest. The card form shows the three newest toasts toast-right from the right edge and toast-bottom above the
/// status bar, under the line +`<n>` more that counts the rest; the deck form shows every toast there, each behind the toast below it;
/// and the line form shows the newest toast as a line at the centre, toast-line-bottom above the status bar, with the count of the
/// others in the error color, which shows them as the card column above the line while `core.toasts.list` holds the list open. Each
/// count runs `core.toasts.list` with the opposite of the list state. A toast holds the title of its notice in the color of its kind
/// with its count, its text, the action Go to card of a card notice, which runs `core.card.focus {card}`, and its close control.
pub fn error_toasts(
    draw: &Draw,
    focus: &HashMap<String, FocusHandle>,
    width: Pixels,
    bottom: Pixels,
    height: Pixels,
) -> impl IntoElement {
    let p = draw.palette();
    let model = draw.model;
    let toasts = model.toasts();
    // Each toast and the count are objects of the top layer of the window, which record their boxes with the radius of their looks
    // ([top layer](crate::top_layer)).
    let top = Some(draw.surfaces);
    // The close control is ToastClose of the spec, keyed by the notice of its toast (docs/spec/components/toast.json).
    let close = |toast: &Toast, look: FrameLook| {
        ToastClose::new(
            draw.binder,
            "core.notices.close",
            "닫기",
            "settings-close",
            toast.id.clone(),
            look,
        )
        .on_press(draw.press("core.notices.close", json!({"id": toast.id})))
        .into_any_element()
    };
    // The close control of the line is ToastLineClose of the spec, the close control in the inverted foregrounds of the line.
    let line_close = |toast: &Toast| {
        ToastLineClose::new(
            draw.binder,
            "core.notices.close",
            "닫기",
            "settings-close",
            toast.id.clone(),
            draw.look.unframed(),
        )
        .on_press(draw.press("core.notices.close", json!({"id": toast.id})))
        .into_any_element()
    };
    // The head of a toast, the mark of its kind and its title in the color of the toast, its text, which the line form and a notice
    // without a text do not show, and the action of a card notice: ToastMark, ToastTitle, ToastText and ToastAction of the spec.
    let parts = |toast: &Toast, line: bool, look: FrameLook| {
        let title = counted_title(&toast.title, toast.count);
        let mark = ToastMark::new(
            format!("notice-{}", toast.kind),
            toast.kind.clone(),
            toast.kind == "progress",
            look,
        );
        // The head is ToastHead of the spec, the row of the mark and the title.
        let mut parts = vec![ToastHead::new(look)
            .part(mark)
            // The title is in the color of the text of its box: fg on the card, bg on the inverted line.
            .part(ToastTitle::new(title, if line { p.bg } else { p.fg }, look))
            .into_any_element()];
        if !line && !toast.text.is_empty() {
            parts.push(ToastText::new(toast.text.clone(), look).into_any_element());
        }
        // The card and the deck forms hold the action in ToastActionRow of the spec, below the text; the line holds it on its line.
        parts.extend(toast.card.as_ref().map(|card| {
            let action = ToastAction::new(
                draw.binder,
                "core.notices.action",
                "카드로 가기",
                format!("{}:카드로 가기", toast.id),
                look,
            )
            .on_press(draw.press("core.card.focus", json!({"card": card})));
            match line {
                true => action.into_any_element(),
                false => ToastActionRow::new(look).part(action).into_any_element(),
            }
        }));
        parts
    };
    // The bar of the remaining time is ToastBar of the spec, which stands while the toast is held; the pointer on a toast holds its
    // deadline ([toasts](../../../docs/spec/notifications.md#toasts)).
    let now = Instant::now();
    let bar = |toast: &Toast, color, look: FrameLook| {
        let (left, time) = match model.toast_bar(&toast.id, now) {
            Some((left, time)) => (Some(left), time),
            None => (None, 0.),
        };
        ToastBar::new(left, time, model.toast_held(&toast.id), color, look).into_any_element()
    };
    // The hold of a toast reports the pointer on it to the shell and keeps the focus handle of the toast, so the focus of its close
    // control or of its action is in it: the shell holds a toast while the pointer is on it or the focus is in it (the look hold of
    // ToastBox and ToastLine).
    let hold = |toast: &Toast| {
        let (shell, id) = (draw.shell.clone(), toast.id.clone());
        Hold::new(
            SharedString::from(format!("toast/{}", toast.id)),
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                shell
                    .update(cx, |shell, cx| shell.point_toast(&id, *hovered, cx))
                    // default: an update fails only for a shell that ended, whose window closed with its toasts.
                    .unwrap_or_default();
            },
            focus.get(&toast.id),
        )
    };
    // A toast of the card and the deck forms is ToastBox of the spec, toast-width wide by its look: the body of its head, its text and
    // its actions (ToastBody), its close control and its bar.
    let card = |toast: &Toast, look: FrameLook| {
        let body = parts(toast, false, look)
            .into_iter()
            .fold(ToastBody::new(look), |body, part| body.part(part));
        ToastBox::new(look)
            .top(top, format!("toast {}", toast.id))
            .hold(hold(toast))
            .part(body)
            .part(close(toast, look))
            .part(bar(toast, p.fg, look))
            .into_any_element()
    };
    let style = model.applied("toastStyle").0;
    let shown = match style.as_str() {
        Some("card") => toasts.len().min(CARD_SHOWN),
        Some("line") => toasts.len().min(1),
        _ => toasts.len(),
    };
    let rest = toasts.len() - shown;
    // The count is ToastMore of the spec, in the tone error in the line form (docs/spec/notifications.md#toasts).
    let more = |text: String, tone: &str| {
        ToastMore::new(
            draw.binder,
            "core.toasts.more",
            text,
            tone.to_string(),
            draw.look.unframed(),
        )
        .on_press(draw.press("core.toasts.list", json!({"open": !model.toast_list})))
        .top(top, "toasts.more")
        .into_any_element()
    };
    // The pointer or the focus on a toast spreads the deck form.
    let spread = toasts.iter().any(|toast| model.toast_held(&toast.id));
    let look = draw.look.unframed();
    // The stack lists the oldest shown toast first, so the newest is the lowest.
    let mut column = Vec::new();
    let line = style.as_str() == Some("line");
    if line {
        if model.toast_list {
            column.extend(toasts.iter().skip(1).rev().map(|toast| card(toast, look)));
        }
        // default: no toast draws no parts.
        let mut parts = toasts
            .first()
            .map(|toast| parts(toast, true, look))
            // default: no toast draws no parts.
            .unwrap_or_default();
        if rest > 0 {
            parts.push(more(rest.to_string(), "error"));
        }
        parts.extend(toasts.first().map(line_close));
        parts.extend(toasts.first().map(|toast| bar(toast, p.bg, look)));
        // The line form is ToastLine of the spec, one line of inverted colors at most toast-width wide.
        let line = toasts
            .first()
            .map_or(ToastLine::new(draw.look.unframed()), |toast| {
                ToastLine::new(draw.look.unframed())
                    .top(top, format!("toast {}", toast.id))
                    .hold(hold(toast))
            });
        let line = parts.into_iter().fold(line, |line, part| line.part(part));
        column.push(line.into_any_element());
    } else {
        if rest > 0 && style.as_str() == Some("card") {
            column.push(more(format!("+{rest}개 더"), ""));
        }
        // The stack lifts each toast of the deck form behind its front one, the newest, and draws it by the look of
        // ToastStack::behind at the scale toast-deck-scale, as gpui gives no element a transform (docs/spec/components/toast.json).
        let deck = style.as_str() == Some("deck");
        column.extend(toasts[..shown].iter().enumerate().rev().map(|(at, toast)| {
            card(
                toast,
                match deck && at > 0 {
                    true => ToastStack::behind(look, spread),
                    false => look,
                },
            )
        }));
    }
    // default: a setting that holds no text is the card form, the default of toastStyle.
    let form = style.as_str().unwrap_or("card").to_string();
    let stack = ToastStack::new(
        form,
        spread,
        width,
        bottom,
        height,
        draw.fields.toast_scroll.clone(),
        look,
    );
    column
        .into_iter()
        .fold(stack, |stack, item| stack.part(item))
}

/// notice_center draws the notice center below the title bar of height top, in the body of height body, as the popover or the drawer
/// of the setting `noticeCenterStyle` ([notice center](../../../docs/spec/notifications.md#notice-center)): the head with the title Notices,
/// read all, the settings button and the close control; the filter segment with the switch Quiet; the groups of the entries of the
/// filter, each with its button Clear, or the empty state; and the foot with the rule of the lifetime and Clear all.
pub fn notice_center(draw: &Draw, top: Pixels, body: Pixels) -> impl IntoElement {
    let model = draw.model;
    let center = &model.notices;
    let head = NoticeHead::new(draw.frame).parts([
        NoticeHeading::new("알림", draw.frame).into_any_element(),
        NoticeSpacer.into_any_element(),
        NoticeHeadButton::new(
            draw.binder,
            "core.notices.read-all",
            "모두 읽음으로",
            "notice-read",
            center.unread() == 0,
            draw.frame,
        )
        .on_press(draw.press("core.notices.read-all", json!({})))
        .into_any_element(),
        NoticeHeadGear::new(
            draw.binder,
            "core.notices.settings",
            "알림 설정",
            "settings",
            draw.frame,
        )
        .on_press(draw.press(
            "core.settings-tab.nav",
            json!({"page": "behavior", "group": "notices"}),
        ))
        .into_any_element(),
        NoticeHeadButton::new(
            draw.binder,
            "core.notices.toggle",
            "알림 센터 닫기",
            "close",
            false,
            draw.frame,
        )
        .on_press(draw.press("core.notices.toggle", json!({})))
        .into_any_element(),
    ]);
    let counted = |filter: Filter| {
        center
            .entries
            .iter()
            .filter(|entry| filter.holds(entry))
            .count()
    };
    let choices = Filter::FILTERS
        .into_iter()
        .map(|filter| {
            let label = match filter {
                Filter::All => "전체",
                Filter::Problems => "오류·경고",
                Filter::Progress => "진행 중",
            };
            Choice {
                value: filter.name().into(),
                text: format!("{label} {}", counted(filter)).into(),
                icon: None,
                count: None,
                disabled: false,
            }
        })
        .collect();
    let quiet = model.applied("quietToasts").0.as_bool() == Some(true);
    let quiet_press = draw.press(
        "core.settings.set",
        json!({"patch": {"quietToasts": !quiet}}),
    );
    let presses: HashMap<SharedString, Press> = Filter::FILTERS
        .into_iter()
        .map(|filter| {
            (
                filter.name().into(),
                draw.press("core.notices.filter", json!({"filter": filter.name()})),
            )
        })
        .collect();
    let bar = NoticeFilters::new(draw.frame)
        .part(
            NoticeFilter::new(
                draw.binder,
                "core.notices.filters",
                "core.notices.filter",
                choices,
                draw.frame,
            )
            .label("거르기")
            .item("filter")
            .now(center.filter.name())
            .on_choose(move |value| presses[value].clone()),
        )
        .part(NoticeSpacer)
        .part(NoticeQuietLabel::new("조용히", draw.frame))
        .part(
            ControlsToggle::new(
                draw.binder,
                "core.notices.quiet",
                "조용히",
                quiet,
                draw.look.unframed(),
            )
            .on_change(Rc::new(move |_, window, cx| quiet_press(window, cx))),
        );
    let now = model.now();
    let mut parts = vec![head.into_any_element(), bar.into_any_element()];
    let shown: Vec<&Notice> = center
        .ordered()
        .into_iter()
        .filter(|entry| center.filter.holds(entry))
        .collect();
    let mut group = None;
    for entry in &shown {
        let named = entry.group(&now);
        if group.as_ref() != Some(&named) {
            let label = match named.as_str() {
                "progress" => "진행 중",
                "today" => "오늘",
                "yesterday" => "어제",
                day => day,
            };
            let mut label_parts = vec![
                NoticeGroupName::new(label.to_string(), draw.frame).into_any_element(),
                NoticeSpacer.into_any_element(),
            ];
            // The group of the progress entries has no clear button, because they end with their work
            // (docs/spec/notifications.md#notice-center).
            if named != "progress" {
                label_parts.push(
                    NoticeClearButton::new(
                        draw.binder,
                        "core.notices.clear",
                        "지우기",
                        named.clone(),
                        draw.frame,
                    )
                    .on_press(draw.press("core.notices.clear", json!({"group": named})))
                    .into_any_element(),
                );
            }
            parts.push(
                NoticeGroupLabel::new(draw.frame)
                    .parts(label_parts)
                    .into_any_element(),
            );
            group = Some(named);
        }
        parts.push(center_entry(draw, entry, &now).into_any_element());
    }
    if shown.is_empty() {
        let text = match center.filter {
            Filter::All => "알림이 없다",
            _ => "해당하는 알림이 없다",
        };
        parts.push(
            NoticeEmpty::new(draw.frame)
                .part(NoticeEmptyBell::new(draw.frame))
                .part(NoticeEmptyText::new(text, draw.frame))
                .into_any_element(),
        );
    }
    parts.push(
        NoticeFoot::new(draw.frame)
            .parts([
                NoticeFootText::new("오류는 지울 때까지, 나머지는 7일 동안 남는다", draw.frame)
                    .into_any_element(),
                NoticeSpacer.into_any_element(),
                NoticeClearAllButton::new(
                    draw.binder,
                    "core.notices.clear-all",
                    "모두 지우기",
                    draw.frame,
                )
                .on_press(draw.press("core.notices.clear-all", json!({})))
                .into_any_element(),
            ])
            .into_any_element(),
    );
    // The panel scrolls its parts as the popover or the drawer of the setting, the object notices of the top layer of the window.
    let style = if model.applied("noticeCenterStyle").0 == "drawer" {
        "drawer"
    } else {
        "popover"
    };
    NoticePanel::new(
        draw.binder,
        "core.notices.panel",
        "알림",
        top,
        body,
        style,
        draw.frame,
    )
    .scrolled_by(&draw.fields.notice_scroll)
    .top(Some(draw.surfaces), "notices")
    .parts(parts)
}

/// center_entry draws the entry entry of the center at the time now: the turning ring of a progress entry or the icon of its kind,
/// its title with its count, its text, the bar of a progress entry, its source chip and the actions of an entry whose card exists,
/// and the side column with its time and the close control while the window shows the notice. A press on the entry focuses the card
/// of a card entry whose card exists and else marks the entry read; an unread entry has its dot, in the error color for an error.
fn center_entry(draw: &Draw, entry: &Notice, now: &ZonedDateTime) -> impl IntoElement {
    // The mark of a progress entry is the turning ring core.notices.ring, which the ring check samples.
    let progress = entry.kind == "progress";
    let mark = NoticeEntryMark::new(
        entry.id.clone(),
        format!("notice-{}", entry.kind),
        entry.kind.clone(),
        progress,
        draw.frame,
    );
    let mark = if progress {
        mark.named(draw.binder, "core.notices.ring")
            .into_any_element()
    } else {
        mark.into_any_element()
    };
    let title = counted_title(&entry.title, entry.count);
    let mut body = vec![NoticeEntryTitle::new(title, draw.frame).into_any_element()];
    if !entry.text.is_empty() {
        body.push(NoticeEntryText::new(entry.text.clone(), draw.frame).into_any_element());
    }
    if entry.kind == "progress" {
        let share = entry.progress.map(|progress| progress as f32);
        body.push(NoticeProgressBar::new(share, draw.frame).into_any_element());
    }
    let card = draw.model.notice_card(entry);
    body.push(
        NoticeMeta::new(draw.frame)
            .part(NoticeSource::new(draw.model.notice_chip(entry), draw.frame))
            .into_any_element(),
    );
    let mut actions = Vec::new();
    // An entry of a card that no longer exists has no action ([notice center](../../../docs/spec/notifications.md#notice-center)).
    let acting = entry.source["kind"] != "card" || card.is_some();
    for action in entry.actions.iter().filter(|_| acting) {
        actions.push(
            ToastAction::new(
                draw.binder,
                "core.notices.action",
                // default: a notice action without a label shows an empty button text, as on the other hosts.
                action["label"].as_str().unwrap_or_default().to_string(),
                entry.id.clone(),
                draw.frame,
            )
            .on_press(draw.press(
                // default: as the label above; an action without params runs its command with an empty object.
                action["command"].as_str().unwrap_or_default(),
                // default: an action without params runs its command with an empty object.
                action.get("params").cloned().unwrap_or_else(|| json!({})),
            ))
            .into_any_element(),
        );
    }
    body.push(
        NoticeEntryActions::new(draw.frame)
            .parts(actions)
            .into_any_element(),
    );
    let mut side = vec![NoticeTime::new(entry.time(now), draw.frame).into_any_element()];
    // core.notices.close closes a shown notice only, so the close control shows while the window shows the notice.
    if entry.kind != "progress" && draw.model.notice_shown(&entry.id) {
        side.push(
            ToastClose::new(
                draw.binder,
                "core.notices.close",
                format!("{} 지우기", entry.title),
                "settings-close",
                entry.id.clone(),
                draw.frame,
            )
            .on_press(draw.press("core.notices.close", json!({"id": entry.id})))
            .into_any_element(),
        );
    }
    // A press reads the entry, and then focuses the card of a card entry whose card exists, as the page and mygo press it.
    let read = draw.press("core.notices.read", json!({"id": entry.id}));
    let focus = card.map(|card| draw.press("core.card.focus", json!({"card": card})));
    let press: Press = Rc::new(move |window: &mut Window, cx: &mut App| {
        read(window, cx);
        if let Some(focus) = &focus {
            focus(window, cx);
        }
    });
    draw.binder
        .command_press(&press, "core.notices.read", json!({"id": entry.id}));
    let shown = draw.model.notices.shown.as_deref() == Some(entry.id.as_str());
    let mut entry_node = NoticeEntry::new(
        draw.binder,
        "core.notices.entry",
        entry.id.clone(),
        entry.title.clone(),
        shown,
        shown,
        draw.frame,
    )
    .on_press(press)
    .scrolled_by(&draw.fields.notice_scroll)
    .part(mark)
    .part(NoticeEntryBody::new(draw.frame).parts(body))
    .part(NoticeSide::new(draw.frame).parts(side));
    if !entry.read {
        entry_node = entry_node.part(NoticeUnreadDot::new(entry.kind.clone(), draw.frame));
    }
    entry_node
}

/// debug draws the debug view over the window with its head and its close control, and a pane that shows the file that the view
/// shows, under the bar with the list button, its path and size and the note of a cut start; or the state file that the view shows,
/// under the bar with the list button and its path, with the choice of the state file to compare with, the differences and the tree;
/// or the shown timeline under the bar with the list button and the older button, with its filter, the save button of the selected
/// rows and its rows; or else the files of `logs/` newest first, each with its size, its modification time, its view and save buttons
/// and the state button of a state file ([debug view](../../../docs/spec/debug.md)).
pub fn debug(draw: &Draw, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let style = DebugStyle::declared(&draw.applied.theme, &draw.applied.scheme, draw.look.size)
        // default: draw_error reports the refused theme once, and the view draws the default look.
        .unwrap_or_else(|error| {
            crate::components::draw_error(format!("the debug view: {error}"));
            let d = crate::shell::default_look();
            // invariant: the built-in default theme, whose debug view a test draws.
            DebugStyle::declared(&d.theme, &d.scheme, draw.look.size)
                .expect("the default debug view")
        });
    let binder = draw.binder;
    let shown = &draw.model.debug;
    let close = draw.press("core.debug.close", json!({}));
    let head = debug_head(
        &style,
        "디버그",
        crate::components_debug::DebugClose::new(
            binder,
            "core.debug.close",
            "닫는다",
            "close",
            "close",
            style.look.unframed(),
        )
        .on_press(close.clone()),
    );
    let state_files = draw.model.debug_state_files();
    let (bar, body) = match (&shown.viewing, &shown.state) {
        (None, None) if shown.timeline.is_some() => {
            let Some(timeline) = shown.timeline.as_ref() else {
                // invariant: the arm matched only with a shown timeline.
                unreachable!("the arm holds a shown timeline");
            };
            let (bar, body) = timeline_pane(draw, &style, timeline, window, cx);
            (Some(bar.into_any_element()), body.into_any_element())
        }
        (None, Some(state)) => {
            let list = CardButton::new(
                binder,
                "core.debug.state.list",
                "목록",
                "",
                "",
                "",
                false,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.list", json!({})));
            let bar = DebugBar::new(style.look.unframed())
                .part(list)
                .part(DebugPath::new(state.path.clone(), style.look.unframed()));
            // The choice of the compared state file is the select of the component set; No comparison is the empty value, which ends
            // the comparison.
            let options = std::iter::once(SelectOption {
                value: SharedString::default(),
                text: "비교 안 함".into(),
                hint: None,
            })
            .chain(
                state_files
                    .into_iter()
                    .filter(|file| *file != state.path)
                    .map(|file| SelectOption {
                        value: file.clone().into(),
                        text: file.into(),
                        hint: None,
                    }),
            )
            .collect();
            let select = ControlsSelect::new(
                binder,
                "core.debug.state.with",
                "core.debug.option",
                "core.settings-tab.select-value",
                options,
                style.look.unframed(),
            )
            // default: no compared file chooses the empty value of the no-comparison choice.
            .now(state.with.clone().unwrap_or_default())
            .label("비교할 상태 파일")
            .on_choose(choosing(draw.input("core.debug.state.compare", "with")));
            let compare = DebugChoiceRow::new(style.look.unframed()).part(select);
            let differences =
                DebugRows::new(
                    binder,
                    "core.debug.state.differences",
                    "차이",
                    style.look.unframed(),
                )
                .parts(state.differences.iter().enumerate().map(
                    |(index, difference)| {
                        DebugLine::new(
                            binder,
                            "core.debug.state.difference",
                            index.to_string(),
                            difference.line(),
                            false,
                            false,
                            style.look.unframed(),
                        )
                    },
                ));
            let tree = DebugRows::new(
                binder,
                "core.debug.state.tree",
                "상태",
                style.look.unframed(),
            )
            .parts(state.lines.iter().enumerate().map(|(index, line)| {
                DebugLine::new(
                    binder,
                    "core.debug.state.line",
                    index.to_string(),
                    line.clone(),
                    false,
                    false,
                    style.look.unframed(),
                )
            }));
            let body = debug_rows([
                compare.into_any_element(),
                differences.into_any_element(),
                tree.into_any_element(),
            ]);
            (Some(bar.into_any_element()), body.into_any_element())
        }
        (Some(viewing), _) => {
            let list = CardButton::new(
                binder,
                "core.debug.list",
                "목록",
                "",
                "",
                "",
                false,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.list", json!({})));
            let cut = viewing
                .truncated
                .then(|| DebugNote::new("앞부분 생략", style.look.unframed()));
            let path = format!("{} · {}", viewing.path, size_text(viewing.size));
            let bar = DebugBar::new(style.look.unframed())
                .part(list)
                .part(DebugPath::new(path, style.look.unframed()))
                .parts(cut);
            let body = match &viewing.content {
                Content::Text(text) => DebugFileText::new(
                    binder,
                    "core.debug.text",
                    text.clone(),
                    shown.tail,
                    style.look.unframed(),
                )
                .scrolled_by(&draw.fields.debug_scroll)
                .into_any_element(),
                Content::Image(image) => DebugImage::new(
                    binder,
                    "core.debug.image",
                    viewing.path.clone(),
                    image.image(),
                    style.look.unframed(),
                )
                .into_any_element(),
            };
            (Some(bar.into_any_element()), body)
        }
        (None, None) => {
            let rows =
                shown
                    .listed
                    .entries
                    .iter()
                    .zip(&shown.listed.facts)
                    .map(|(entry, facts)| {
                        let file = json!({"path": entry.path});
                        debug_file_row(
                            binder,
                            &style,
                            entry.path.clone(),
                            facts.clone(),
                            state_files.contains(&entry.path).then(|| {
                                CardButton::new(
                                    binder,
                                    "core.debug.state",
                                    "상태",
                                    entry.path.clone(),
                                    "",
                                    "",
                                    false,
                                    true,
                                    false,
                                    style.look.unframed(),
                                )
                                .on_press(draw.press("core.debug.state", file.clone()))
                            }),
                            CardButton::new(
                                binder,
                                "core.debug.view",
                                "보기",
                                entry.path.clone(),
                                "",
                                "",
                                false,
                                true,
                                false,
                                style.look.unframed(),
                            )
                            .on_press(draw.press("core.debug.view", file.clone())),
                            CardButton::new(
                                binder,
                                "core.debug.save",
                                "저장",
                                entry.path.clone(),
                                "",
                                "",
                                false,
                                true,
                                false,
                                style.look.unframed(),
                            )
                            .on_press(draw.press("core.debug.save", file)),
                        )
                    });
            // Save all stands above the list under its caption, disabled while a save of the logs folder runs, whose progress
            // shows below it while the host writes.
            let writing = draw.model.debug_writing();
            let saving = shown.operation.as_ref().is_some_and(|operation| {
                operation.action == "save-all" && operation.state == "running"
            });
            let save_all = CardButton::new(
                binder,
                "core.debug.save-all",
                "모두 저장",
                "",
                "",
                "",
                saving,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.save-all", json!({})));
            let timeline = CardButton::new(
                binder,
                "core.debug.timeline",
                "타임라인",
                "",
                "",
                "",
                false,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.timeline", json!({})));
            let head = [
                DebugCaption::new(
                    "애플리케이션의 모든 진단 파일이다. 결함을 알릴 때 모두 저장한 파일을 함께 보낸다.",
                    style.look.unframed(),
                )
                .into_any_element(),
                DebugActions::new(style.look.unframed())
                    .parts([save_all, timeline])
                    .into_any_element(),
            ];
            let progress = writing.map(|(written, total)| {
                let done = written as f32 / total.max(1) as f32;
                let text = format!("{} / {} MB", megabytes(written), megabytes(total));
                debug_progress(binder, &style, done, text).into_any_element()
            });
            let rows = head
                .into_iter()
                .chain(progress)
                .chain(rows.map(|row| row.into_any_element()));
            (None, debug_rows(rows).into_any_element())
        }
    };
    let pane = debug_pane(&style, &draw.fields.debug_scroll, bar, body);
    debug_view(
        window,
        cx,
        binder,
        &style,
        "디버그",
        close,
        head,
        pane,
        Some(draw.surfaces),
    )
    .into_any_element()
}

/// timeline_pane returns the bar and the body of the shown timeline: the bar with the list button, the button that stops or resumes
/// following, while an older row exists the older button, and while following left rows out the note that counts them; the body with the selection boxes and the text fields of the filter, the save button of the selected rows with its
/// warning, and the rows, each after its selection and context buttons ([timeline](../../../docs/spec/debug.md#timeline)).
fn timeline_pane(
    draw: &Draw,
    style: &DebugStyle,
    timeline: &Timeline,
    window: &mut Window,
    cx: &mut App,
) -> (impl IntoElement, impl IntoElement) {
    let binder = draw.binder;
    let follow = match timeline.following {
        true => "따라가기 멈춤",
        false => "따라가기 다시 시작",
    };
    let mut buttons = vec![
        CardButton::new(
            binder,
            "core.debug.timeline.list",
            "목록",
            "",
            "",
            "",
            false,
            false,
            false,
            style.look.unframed(),
        )
        .on_press(draw.press("core.debug.list", json!({}))),
        CardButton::new(
            binder,
            "core.debug.timeline.follow",
            follow,
            "",
            "",
            "",
            false,
            false,
            false,
            style.look.unframed(),
        )
        .on_press(draw.press(
            "core.debug.timeline.follow",
            json!({"on": !timeline.following}),
        )),
    ];
    if timeline.older {
        buttons.push(
            CardButton::new(
                binder,
                "core.debug.timeline.older",
                "이전 행",
                "",
                "",
                "",
                false,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.timeline.older", json!({}))),
        );
    }
    let omitted = (timeline.omitted > 0).then(|| {
        DebugNote::new(
            format!("앞쪽 {}행은 보관하지 않음", timeline.omitted),
            style.look.unframed(),
        )
        .named(binder, "core.debug.timeline.omitted")
    });
    // Each select of the filter is the select of the component set, as wide as the row, and sets its member of the filter.
    let selects = CHOICES.iter().map(|(member, name, label, values)| {
        let options = values
            .iter()
            .map(|value| SelectOption {
                value: value.to_string().into(),
                text: value.to_string().into(),
                hint: None,
            })
            .collect();
        ControlsSelect::new(
            binder,
            *name,
            "core.debug.option",
            "core.settings-tab.select-value",
            options,
            style.look.unframed(),
        )
        .item(*name)
        .now(timeline.filter.value(member).to_string())
        .label(*label)
        .on_choose(choosing(draw.input("core.debug.timeline.filter", member)))
        .into_any_element()
    });
    let mut fields = FIELDS
        .iter()
        .zip(&draw.fields.debug_filter)
        .map(|((member, name, _), field)| {
            // A field that leaves the focus without a change asks for no page.
            let (run, now) = (
                draw.input("core.debug.timeline.filter", member),
                timeline.filter.value(member).to_string(),
            );
            let submit: Text = Rc::new(
                move |text: SharedString, window: &mut Window, cx: &mut App| {
                    if text.as_ref() != now {
                        run(text, window, cx);
                    }
                },
            );
            debug_filter_field(binder, style, name, field, submit, window, cx).into_any_element()
        })
        .collect::<Vec<_>>();
    // The text field of the rows, the first of FIELDS, sits in the bar after its buttons and fills the rest of the bar; the other fields
    // and the selects share the lines of DebugFilterRow (docs/spec/debug.md).
    let text = fields.remove(0);
    let bar = DebugBar::new(style.look.unframed())
        .parts(buttons)
        .parts(omitted)
        .part(text);
    let filter = selects
        .chain(fields)
        .fold(DebugFilterRow::new(style.look.unframed()), |row, item| {
            row.part(item)
        });
    let save = DebugSaveRow::new(style.look.unframed())
        .part(
            CardButton::new(
                binder,
                "core.debug.timeline.save",
                "선택한 행 저장",
                "",
                "",
                "",
                false,
                false,
                false,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.timeline.save", json!({}))),
        )
        .part(
            DebugNote::new(WARNING, style.look.unframed())
                .named(binder, "core.debug.timeline.warning"),
        );
    let rows = timeline.rows.iter().enumerate().map(|(index, row)| {
        let selected = timeline.is_selected(row);
        let (mark, label) = match selected {
            true => ("●", "행 선택 해제"),
            false => ("○", "행 선택"),
        };
        debug_timeline_row(
            binder,
            style,
            CardButton::new(
                binder,
                "core.debug.timeline.select",
                mark,
                index.to_string(),
                "",
                label,
                false,
                false,
                true,
                style.look.unframed(),
            )
            .on_press(draw.press(
                "core.debug.timeline.select",
                json!({"row": index, "selected": !selected}),
            )),
            CardButton::new(
                binder,
                "core.debug.timeline.context",
                "주변",
                index.to_string(),
                "",
                "행 주변 보기",
                false,
                false,
                true,
                style.look.unframed(),
            )
            .on_press(draw.press("core.debug.timeline.context", json!({"row": index}))),
            DebugRow {
                item: index.to_string().into(),
                line: timeline.shown_line(row).into(),
                context: timeline.is_context(row),
                selected,
            },
        )
    });
    let body = debug_rows([
        filter.into_any_element(),
        save.into_any_element(),
        DebugRows::new(
            binder,
            "core.debug.timeline.rows",
            "타임라인",
            style.look.unframed(),
        )
        .parts(rows)
        .into_any_element(),
    ]);
    (bar, body)
}
