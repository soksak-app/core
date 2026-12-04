//! The icon of an activity in a window of the GPUI test platform: its color, its share of the text size and its element
//! ([drawing](../../../docs/spec/activity.md#drawing)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use gpui_kit::{IntoElement, TestAppContext, px};
use soksak_workbench_gpuikit::{
    components_activity::{ActivityIcon, activity_color, activity_mark},
    declarations::declarations,
};
use window::{draw, frame_look, named};

#[test]
fn each_activity_has_its_color() {
    let p = frame_look(1.).palette;
    assert_eq!(activity_color(&p, "attention"), p.focus);
    assert_eq!(activity_color(&p, "failed"), p.fail);
    assert_eq!(activity_color(&p, "running"), p.rail);
    assert_eq!(activity_color(&p, "idle"), p.muted);
}

#[test]
#[should_panic(expected = "workbench.json declares no activity busy")]
fn an_undeclared_activity_stops_with_its_name() {
    activity_color(&frame_look(1.).palette, "busy");
}

#[test]
fn the_mark_is_a_share_of_the_text_size() {
    // activity-icon-em 1.2em and activity-gap-em 0.5em of workbench.json.
    assert_eq!(activity_mark(px(10.)), (px(12.), px(5.)));
    assert_eq!(declarations().token("activity-icon-em"), "1.2em");
}

#[gpui_kit::test]
fn an_activity_icon_is_an_image_of_its_size(app: &mut TestAppContext) {
    let (binder, _, _) = draw(app, (0, 200.), |binder, _| {
        vec![
            ActivityIcon::new(
                binder,
                "core.activity.space",
                "running",
                px(14.),
                frame_look(1.).palette,
            )
            .into_any_element(),
        ]
    });
    let icons = named(&binder, "core.activity.space");
    assert_eq!(icons.len(), 1);
    assert_eq!(icons[0].role, Some("img"));
    let bounds = icons[0].bounds.unwrap();
    assert_eq!((bounds.size.width, bounds.size.height), (px(14.), px(14.)));
}
