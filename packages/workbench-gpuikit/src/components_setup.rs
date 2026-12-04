//! The SetupStatus component of the agent page of the gpuikit workbench: the rows of the setup parts, their state badges and
//! actions, the summary and the actions of the group ([agents](../../../docs/spec/settings.md#agents)). [`setup_status`] decides
//! what the group shows from the setup parts, and [`setup_row`] draws one row of a part.

use std::rc::Rc;

use gpui_kit::{Hsla, IntoElement, ParentElement, SharedString, Styled, div, px};

use crate::{binder::Binder, components_sidebar::Named};

/// SetupPart is a setup part as the host call `setupState()` reports it: its kind (`path`, `skill`, `mcp` or `hook`), its file, its
/// state (`ok`, `missing` or `error`), the reason of a missing part, the saved preference of the path part and the error text of a
/// failed part.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupPart {
    pub part: String,
    pub file: String,
    pub state: String,
    pub reason: String,
    pub enabled: Option<bool>,
    pub error: String,
}

/// SetupAction is the action of a row: the element name of its button, its label and the parameters of its command.
#[derive(Clone, Debug, PartialEq)]
pub enum SetupAction {
    /// Change is the button `core.settings-tab.setup-change` of the path part, which runs `core.setup.change {part: "path", enabled}`.
    Change { label: &'static str, enabled: bool },
    /// Install is the button `core.settings-tab.setup-install` of a skill or mcp part, which runs `core.setup.install {parts}`.
    Install {
        label: &'static str,
        parts: Vec<String>,
    },
}

/// SetupRow is the row of one part: its element key `setup:<part>:<file>`, its name, its state label and tone, its file, its action,
/// the error text that the error display shows for a failed part, and whether the part is absent, whose record the error display
/// keeps as `<name> 없음`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupRow {
    pub key: String,
    pub name: &'static str,
    pub state: String,
    pub tone: &'static str,
    pub file: String,
    pub action: Option<SetupAction>,
    pub error: Option<String>,
    pub absent: bool,
}

/// SetupStatus is what the group shows: the row of each part in part order, the summary badge with its label, tone and icon, and
/// the kinds that the button `core.settings-tab.setup-install-all` installs, which is disabled when the list is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupStatus {
    pub rows: Vec<SetupRow>,
    pub summary: String,
    pub summary_tone: &'static str,
    pub summary_icon: Option<&'static str>,
    pub install_kinds: Vec<String>,
}

/// SETUP_EMPTY is the text of the group when no part applies on the machine.
pub const SETUP_EMPTY: &str = "이 컴퓨터에서 설정할 에이전트 항목이 없습니다.";

/// setup_name returns the name of a part kind, or an error that names the kind that the contract does not know.
fn setup_name(part: &str) -> Result<&'static str, String> {
    match part {
        "path" => Ok("명령 경로"),
        "skill" => Ok("스킬"),
        "mcp" => Ok("MCP 등록"),
        "hook" => Ok("훅"),
        other => Err(format!("setupState: unknown setup part {other:?}")),
    }
}

/// differs tells whether the reason of a missing part says that the part differs from its file: `differs` or `<kind> differs`.
fn differs(reason: &str) -> bool {
    reason == "differs" || reason.ends_with(" differs")
}

/// setup_state_tone returns the tone of the state badge of a part: neutral for a path part that is switched off, err for a failure
/// or an absent part, ok for a part in state ok and warn for a part that is missing another way.
pub fn setup_state_tone(state: &str, absent: bool, enabled: Option<bool>) -> &'static str {
    match (state, absent, enabled) {
        (_, _, Some(false)) => "neutral",
        ("error", _, _) | (_, true, _) => "err",
        ("ok", _, _) => "ok",
        ("missing", _, _) => "warn",
        _ => "",
    }
}

/// setup_status returns what the group shows for parts, in part order. A part of a kind or a state that the contract does not
/// know is refused with an error that names it.
pub fn setup_status(parts: &[SetupPart]) -> Result<SetupStatus, String> {
    let mut rows = Vec::with_capacity(parts.len());
    for part in parts {
        let name = setup_name(&part.part)?;
        let off = part.enabled == Some(false);
        // A missing part with the reason absent is an error that the person sees; a path that is switched off is not.
        let absent =
            part.state == "missing" && part.reason == "absent" && !(part.part == "path" && off);
        let state = match part.state.as_str() {
            _ if off => "사용 안 함".to_string(),
            "ok" => "설치됨".to_string(),
            "missing" if differs(&part.reason) => "다름".to_string(),
            "missing" if part.reason == "absent" => "없음".to_string(),
            "missing" => String::new(),
            "error" => "오류".to_string(),
            other => {
                return Err(format!(
                    "setupState: unknown state {other:?} of the part {}",
                    part.part
                ));
            }
        };
        let action = match (part.part.as_str(), part.enabled, part.state.as_str()) {
            ("path", Some(enabled), _) => Some(SetupAction::Change {
                label: if enabled { "끄기" } else { "켜기" },
                enabled: !enabled,
            }),
            ("skill" | "mcp", _, "missing") => Some(SetupAction::Install {
                label: if differs(&part.reason) {
                    "고치기"
                } else {
                    "설치"
                },
                parts: vec![part.part.clone()],
            }),
            _ => None,
        };
        rows.push(SetupRow {
            key: format!("setup:{}:{}", part.part, part.file),
            name,
            state,
            tone: setup_state_tone(&part.state, absent, part.enabled),
            file: part.file.clone(),
            action,
            error: (part.state == "error").then(|| part.error.clone()),
            absent,
        });
    }
    // The summary counts the parts that differ or are missing.
    let warn = parts.iter().filter(|part| part.state == "missing").count();
    let (summary, summary_tone, summary_icon) = if warn > 0 {
        (
            format!("{}개 중 {}개가 다름", parts.len(), warn),
            "warn",
            Some("badge-warn"),
        )
    } else {
        ("모두 설치됨".to_string(), "ok", Some("badge-ok"))
    };
    let mut install_kinds = Vec::new();
    for kind in ["skill", "mcp"] {
        if parts
            .iter()
            .any(|part| part.part == kind && part.state != "ok")
        {
            install_kinds.push(kind.to_string());
        }
    }
    Ok(SetupStatus {
        rows,
        summary,
        summary_tone,
        summary_icon,
        install_kinds,
    })
}

/// SetupLook holds the measures of the settings pane that a setup row reads (`form-components-sheet.json`), in points at the text size
/// of the window, and the color of its file.
#[derive(Clone)]
pub struct SetupLook {
    /// row_min_h is the minimum height of a row, row_gap the gap of its areas, control_w the width of its control area and caption_gap
    /// the gap between the state and the file.
    pub row_min_h: f32,
    pub row_gap: f32,
    pub control_w: f32,
    pub caption_gap: f32,
    /// file_text is the size of the file and muted its color.
    pub file_text: f32,
    pub muted: Hsla,
}

/// setup_row draws the row of a part (element `core.settings-tab.setup`): the label area, then the control area, which starts at the
/// same x as the controls of every row and holds the state badge over the file and the action button. The label area, the badge
/// and the button are the components of the settings pane that the caller gives.
pub fn setup_row(
    binder: &Rc<Binder>,
    file: impl Into<SharedString>,
    look: &SetupLook,
    label: impl IntoElement,
    badge: Option<impl IntoElement>,
    action: Option<impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.settings-tab.setup",
        div()
            .flex()
            .flex_row()
            .w_full()
            .min_h(px(look.row_min_h))
            .gap(px(look.row_gap))
            .items_center()
            .child(label)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w(px(look.control_w))
                    .flex_shrink_0()
                    .gap(px(look.row_gap))
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_grow_1()
                            .flex_basis(px(0.))
                            .gap(px(look.caption_gap))
                            .children(badge)
                            .child(
                                div()
                                    .text_size(px(look.file_text))
                                    .text_color(look.muted)
                                    .child(file.into()),
                            ),
                    )
                    .children(action),
            ),
    )
}
