//! The title bar in a window of the GPUI test platform: the height of the bar at the frame factor, the brand, the tabs, the chip of
//! the settings tab, the acts and the bell with its count.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Bounds, IntoElement, ParentElement, Pixels, Role, Styled, TestAppContext, base::test_support,
    div, px,
};
use soksak_workbench_gpuikit::{
    binder::Press,
    components::logo_shape,
    components_chrome::{
        ChromeAct, ChromeBar, ChromeBarAdd, ChromeBell, ChromeBellCount, ChromeBrand, ChromeSwitch,
        ChromeToolSeparator, ChromeTools, SettingsChip, chrome_height,
    },
    components_home::ProjectTab,
    declarations::declarations,
};
use window::{draw, frame_look, named, press};

#[test]
fn the_bar_grows_with_the_frame_factor_from_its_least_height() {
    // chrome-h 38 and chrome-row-h 36: round(max(38, 36 × factor)).
    assert_eq!(chrome_height(&frame_look(1.)), px(38.));
    assert_eq!(chrome_height(&frame_look(1.25)), px(45.));
}

#[gpui_kit::test]
fn the_title_bar_holds_its_parts(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::<&str>::new()));
    let record = {
        let seen = seen.clone();
        move |text: &'static str| -> Press {
            let seen = seen.clone();
            Rc::new(move |_, _| seen.borrow_mut().push(text))
        }
    };
    let presses = [
        record("browse"),
        record("open"),
        record("close"),
        record("left"),
        record("notices"),
        record("add"),
    ];
    let look = frame_look(1.);
    let (binder, _, cx) = draw(app, (0, 900.), move |binder, _| {
        vec![
            ChromeBar::new(
                binder,
                "core.chrome.bar",
                chrome_height(&look),
                px(70.),
                look,
            )
            .brand(
                ChromeBrand::new(binder, "core.chrome.projects", "soksak", "brand-logo", look)
                    .on_press(presses[0].clone()),
            )
            .part(
                ProjectTab::new(binder, "core.project-tab", "p1", "core", look).on(true),
            )
            .part(
                ChromeBarAdd::new(binder, "core.project-tab.add", "+", "project", look)
                    .on_press(presses[5].clone()),
            )
            // The holder of the project tabs takes the room of the bar that is left, as chrome_bar composes it.
            .part(div().flex_1())
            .part(
                SettingsChip::new(
                    binder,
                    (
                        "core.settings-tab.chip".into(),
                        "core.settings-tab.close".into(),
                    ),
                    ("설정".into(), "설정 탭 닫기".into()),
                    true,
                    look,
                )
                .on_open(presses[1].clone())
                .on_close(presses[2].clone()),
            )
            .part(
                ChromeSwitch::new(
                    binder,
                    "core.chrome.left",
                    "왼쪽 사이드바 보이기",
                    "panel-left",
                    true,
                    look,
                )
                .on_press(presses[3].clone()),
            )
            .part(ChromeToolSeparator::new(look))
            .part(ChromeAct::new(
                binder,
                "core.chrome.settings",
                "설정",
                "settings",
                look,
            ))
            .part(
                ChromeBell::new(
                    binder,
                    "core.chrome.notices",
                    "알림 센터, 읽지 않음 3개",
                    "bell",
                    false,
                    look,
                )
                .on_press(presses[4].clone())
                .count(ChromeBellCount::new("problem", "3", look)),
            )
            .into_any_element(),
        ]
    });
    let bars = named(&binder, "core.chrome.bar");
    assert_eq!(bars[0].role, Some("group"));
    let bar = bars[0].bounds.unwrap();
    assert_eq!((bar.size.width, bar.size.height), (px(900.), px(38.)));
    let brand = named(&binder, "core.chrome.projects")[0].bounds.unwrap();
    assert_eq!(
        brand.origin.x - bar.origin.x,
        declarations().length("u-6") + px(70.),
        "the brand stands after the controls of the window"
    );
    let high = look.text("brand-logo-at-base");
    assert_eq!(brand.size.height, high);
    // The layout rounds an edge to the pixel grid of the window.
    assert!((f32::from(brand.size.width) - f32::from(high) * logo_shape()).abs() <= 0.5);
    let left = named(&binder, "core.chrome.left")[0].bounds.unwrap();
    assert_eq!(
        (left.size.width, left.size.height),
        (look.length("act-w"), look.length("act-h"))
    );
    let bell = named(&binder, "core.chrome.notices")[0].bounds.unwrap();
    assert_eq!(
        bar.right() - bell.right(),
        declarations().length("u-4"),
        "the bell is the last element of the bar"
    );
    let chip = named(&binder, "core.settings-tab.chip")[0].bounds.unwrap();
    assert_eq!(
        chip.size.height,
        look.step("line-base") + look.step("u-1") * 2.
    );
    let closing = named(&binder, "core.settings-tab.close")[0].bounds.unwrap();
    assert_eq!(
        closing.size.width,
        (look.step("size-control") + look.step("u-2") * 2.).round()
    );
    assert!(
        named(&binder, "core.chrome.settings")[0].press.is_none(),
        "an act without a press takes none"
    );
    // Each part states the text that it draws, none for an icon, and an act without a press does not act.
    for (name, text, disabled) in [
        ("core.chrome.projects", "soksak", false),
        ("core.project-tab.add", "+", false),
        ("core.settings-tab.chip", "설정", false),
        ("core.settings-tab.close", "설정 탭 닫기", false),
        ("core.chrome.left", "왼쪽 사이드바 보이기", false),
        ("core.chrome.settings", "설정", true),
        ("core.chrome.notices", "알림 센터, 읽지 않음 3개", false),
    ] {
        let facts = &named(&binder, name)[0].facts;
        assert_eq!(
            (facts.text.as_deref(), facts.disabled),
            (Some(text), Some(disabled)),
            "{name}"
        );
    }
    for name in [
        "core.chrome.projects",
        "core.settings-tab.chip",
        "core.settings-tab.close",
        "core.chrome.left",
        "core.chrome.notices",
        "core.project-tab.add",
    ] {
        let element = named(&binder, name).remove(0);
        assert_eq!(element.role, Some("button"), "{name}");
        press(cx, &element);
    }
    assert_eq!(
        *seen.borrow(),
        ["browse", "open", "close", "left", "notices", "add"]
    );
}

/// An act carries its label for the accessibility tree, and a switch its on state, as the page workbench gives the `.act` its title
/// and its `data-on`: a window sidebar switch is on while its sidebar shows, and the bell while the notice center is open
/// ([window tools](../../../docs/spec/external-sidebars.md#window-tools), [bell](../../../docs/spec/notifications.md#bell)).
#[gpui_kit::test]
fn an_act_reports_its_label_and_the_on_state_of_a_switch(app: &mut TestAppContext) {
    let look = frame_look(1.);
    let (_, _, cx) = draw(app, (0, 900.), move |binder, _| {
        vec![
            ChromeBar::new(
                binder,
                "core.chrome.bar",
                chrome_height(&look),
                px(70.),
                look,
            )
            .part(ChromeSwitch::new(
                binder,
                "core.chrome.left",
                "왼쪽 사이드바 보이기",
                "panel-left",
                true,
                look,
            ))
            .part(ChromeSwitch::new(
                binder,
                "core.chrome.right",
                "오른쪽 사이드바 보이기",
                "panel-right",
                false,
                look,
            ))
            .part(ChromeAct::new(
                binder,
                "core.chrome.settings",
                "설정",
                "settings",
                look,
            ))
            .part(
                ChromeBell::new(
                    binder,
                    "core.chrome.notices",
                    "알림 센터, 읽지 않음 2개",
                    "bell",
                    true,
                    look,
                )
                .count(ChromeBellCount::new("", "2", look)),
            )
            .into_any_element(),
        ]
    });
    let buttons = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .map(|snapshot| (snapshot.label().map(str::to_string), snapshot.checked()))
            .collect::<Vec<_>>()
    });
    for (label, on) in [
        ("왼쪽 사이드바 보이기", Some(true)),
        ("오른쪽 사이드바 보이기", Some(false)),
        ("설정", None),
        ("알림 센터, 읽지 않음 2개", Some(true)),
    ] {
        assert!(
            buttons.contains(&(Some(label.to_string()), on)),
            "no button {label:?} with the on state {on:?} in {buttons:?}"
        );
    }
}

/// The tools of the title bar stand at the end of the bar on the project home, as the page pushes body[data-screen=home]
/// .chrome-bar__acts by margin-left auto, and right after the parts before them elsewhere (F1987-51.03).
#[gpui_kit::test]
fn the_tools_stand_at_the_end_of_the_bar_on_the_project_home(app: &mut TestAppContext) {
    let (brand, settings) = tools_after_brand(app, true);
    assert_eq!(
        settings.right(),
        brand.origin.x + px(900.),
        "the tools end at the end of the bar on the home"
    );
}

#[gpui_kit::test]
fn the_tools_follow_the_parts_before_them_off_the_project_home(app: &mut TestAppContext) {
    let (brand, settings) = tools_after_brand(app, false);
    assert_eq!(
        settings.origin.x,
        brand.right(),
        "the tools follow the brand off the home"
    );
}

/// tools_after_brand draws the brand and the tools of one act in a row of 900 and returns the bounds of the brand and of the act.
fn tools_after_brand(
    app: &mut TestAppContext,
    home: bool,
) -> (Bounds<Pixels>, Bounds<Pixels>) {
    let look = frame_look(1.);
    let (binder, _, _) = draw(app, (0, 900.), move |binder, _| {
        vec![
            div()
                .flex()
                .w(px(900.))
                .child(ChromeBrand::new(
                    binder,
                    "core.chrome.projects",
                    "soksak",
                    "brand-logo",
                    look,
                ))
                .child(ChromeTools::new(home, look).child(ChromeAct::new(
                    binder,
                    "core.chrome.settings",
                    "설정",
                    "settings",
                    look,
                )))
                .into_any_element(),
        ]
    });
    (
        named(&binder, "core.chrome.projects")[0].bounds.unwrap(),
        named(&binder, "core.chrome.settings")[0].bounds.unwrap(),
    )
}
