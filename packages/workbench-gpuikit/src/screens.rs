//! The screens over the work of a window: the error toasts ([toasts](../../../docs/spec/notifications.md#toasts)), the notice center
//! ([notice center](../../../docs/spec/notifications.md#notice-center)) and the debug view ([debug view](../../../docs/spec/debug.md)).
//! The shell draws each of them only while it has something to show.

use gpui_kit::{App, Bounds, IntoElement, Pixels, Point, Size, Window, px};
use serde_json::json;

use crate::{
    components_controls::Caption,
    components_debug::{
        DebugButton, DebugStyle, debug_actions, debug_caption, debug_head, debug_pane, debug_view,
    },
    components_errors::{
        Align, toast_body, toast_box, toast_close, toast_popup, toast_stack, toast_text,
        toast_title,
    },
    components_notice::{
        HeadButton, Section, notice_bar, notice_column, notice_empty, notice_head_button,
        notice_heading, notice_panel, notice_scroll, notice_spacer,
    },
    declarations::declarations,
    shell::Draw,
};

/// error_toasts draws the errors of the window as toasts of the card form in a stack toast-right from the right edge of the window,
/// width wide, in the room from top to toast-bottom above the status bar at bottom. Each toast holds the place and the text of its
/// error and its close control.
pub fn error_toasts(draw: &Draw, width: Pixels, top: Pixels, bottom: Pixels) -> impl IntoElement {
    let d = declarations();
    let p = draw.palette();
    let toast_width = d.length("toast-width");
    let toasts = draw.model.failures.iter().map(move |failure| {
        toast_box(
            &draw.look,
            p.r,
            toast_width,
            vec![
                toast_body(notice_column([
                    toast_title(&draw.look, failure.place.clone()).into_any_element(),
                    toast_text(&draw.look, failure.text.clone()).into_any_element(),
                ]))
                .into_any_element(),
                toast_close(
                    draw.binder,
                    &draw.look,
                    failure.id.to_string(),
                    "닫기",
                    draw.press("core.notices.close", json!({"id": failure.id.to_string()})),
                )
                .into_any_element(),
            ],
        )
    });
    let rect = Bounds {
        origin: Point {
            x: (width - d.length("toast-right") - toast_width).max(px(0.)),
            y: top,
        },
        size: Size {
            width: toast_width,
            height: (bottom - d.length("toast-bottom") - top).max(px(0.)),
        },
    };
    toast_popup(rect, toast_stack(Align::End, notice_column(toasts)))
}

/// notice_center draws the notice center as the popover below the title bar of height top, in the body of height body: its head with
/// the title and the close control, and the empty state, since the gpuikit workbench keeps no notices yet.
pub fn notice_center(draw: &Draw, top: Pixels, body: Pixels) -> impl IntoElement {
    let head = notice_bar(
        Section::Head,
        [
            notice_heading(&draw.look, "알림").into_any_element(),
            notice_spacer().into_any_element(),
            notice_head_button(
                draw.binder,
                &draw.look,
                HeadButton {
                    name: "core.notices.toggle".into(),
                    label: "닫기".into(),
                    icon: "close".into(),
                    disabled: false,
                },
                draw.press("core.notices.toggle", json!({})),
            )
            .into_any_element(),
        ],
    );
    notice_panel(
        draw.binder,
        &draw.look,
        false,
        top,
        body,
        notice_scroll([
            head.into_any_element(),
            notice_empty(&draw.look, "알림 없음").into_any_element(),
        ]),
    )
}

/// debug draws the debug view over the window with its head and its close control, and a pane that names the diagnostic files that
/// the gpuikit workbench does not read yet.
pub fn debug(draw: &Draw, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let style = DebugStyle::declared(&draw.applied.theme, &draw.applied.scheme, draw.look.size)
        .unwrap_or_else(|error| panic!("the debug view: {error}"));
    let close = draw.press("core.debug.close", json!({}));
    let head = debug_head(
        &style,
        "디버그",
        debug_actions(
            draw.binder,
            &style,
            vec![DebugButton::new("core.debug.close", "닫기", close.clone())],
        ),
    );
    let pane = debug_pane(
        &style,
        &draw.fields.debug_scroll,
        false,
        None::<Caption>,
        debug_caption(&style, "진단 파일 없음"),
    );
    debug_view(window, cx, draw.binder, &style, "디버그", close, head, pane).into_any_element()
}
