//! The icon of an activity in a window of the GPUI test platform: its color, its share of the text size, its element and the name of
//! its activity as its accessible name and its tooltip ([drawing](../../../docs/spec/activity.md#drawing)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use gpui_kit::{IntoElement, Role, TestAppContext, base::test_support, point, px};
use soksak_workbench_gpuikit::{
    components::Look,
    components_activity::{ActivityIcon, activity_color, activity_mark},
    declarations::declarations,
};
use window::{draw, frame_look, named};

/// look returns the look of the content of the theme midnight in the dark mode at the text size 13.
fn look() -> Look {
    Look {
        palette: frame_look(1.).palette,
        size: 13.,
    }
}

#[test]
fn each_activity_has_its_color() {
    let p = frame_look(1.).palette;
    assert_eq!(activity_color(&p, "attention"), p.focus);
    assert_eq!(activity_color(&p, "failed"), p.fail);
    assert_eq!(activity_color(&p, "running"), p.rail);
    assert_eq!(activity_color(&p, "idle"), p.muted);
}

/// An undeclared activity, as a plugin may report, draws muted and queues its error once.
#[test]
fn an_undeclared_activity_draws_muted() {
    let palette = frame_look(1.).palette;
    assert_eq!(activity_color(&palette, "busy"), palette.muted);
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
                ("core.activity.space", "s1"),
                "running",
                px(14.),
                look(),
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

/// Each icon carries the declared name of its activity, `activities` of `workbench.json`, as its accessible name and shows it as its
/// tooltip at the pointer after the delay, as the page gives the icon its `aria-label` and its `title`.
#[gpui_kit::test]
fn an_activity_icon_carries_the_name_of_its_activity(app: &mut TestAppContext) {
    let activities = ["attention", "failed", "running", "idle"];
    let (binder, _, cx) = draw(app, (0, 200.), move |binder, _| {
        activities
            .iter()
            .map(|activity| {
                ActivityIcon::new(
                    binder,
                    ("core.activity.tab", *activity),
                    *activity,
                    px(14.),
                    look(),
                )
                .into_any_element()
            })
            .collect()
    });
    let names = ["응답 대기", "실패", "실행 중", "유휴"];
    let images = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Image))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect::<Vec<_>>()
    });
    for name in names {
        assert!(
            images.contains(&Some(name.to_string())),
            "no image labelled {name:?} in {images:?}"
        );
    }
    let icons = named(&binder, "core.activity.tab");
    assert_eq!(icons.len(), names.len());
    for (icon, name) in icons.iter().zip(names) {
        let center = icon.bounds.expect("the icon is drawn").center();
        // The pointer stands on whole points, which the device pixels of the tooltip place keep.
        let at = point(
            px(f32::from(center.x).round()),
            px(f32::from(center.y).round()),
        );
        cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
        let shown: Vec<String> = cx.update(|window, cx| {
            test_support::begin_frame(window);
            window.refresh();
            window.draw(cx).clear(cx);
            test_support::texts(window)
                .into_iter()
                .filter(|text| text.visible() && text.bounds().origin == at + point(px(1.), px(1.)))
                .map(|text| text.text().to_string())
                .collect()
        });
        assert_eq!(
            shown,
            [name],
            "the icon of {name} shows its name at the pointer"
        );
    }
}
