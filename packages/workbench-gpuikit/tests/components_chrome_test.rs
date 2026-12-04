//! The title bar in a window of the GPUI test platform: the height of the bar at the frame factor, the brand, the tabs, the chip of
//! the settings tab, the acts and the bell with its count.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{IntoElement, TestAppContext, px};
use soksak_workbench_gpuikit::{
    binder::Press,
    components::logo_shape,
    components_chrome::{
        Act, BarAdd, Bell, Brand, ChromeBar, SettingsChip, TextAct, ToolSeparator, act_color,
        chrome_height,
    },
    components_tabs::{BarTab, TabKind},
    declarations::declarations,
};
use window::{draw, frame_look, named, press};

#[test]
fn the_bar_grows_with_the_frame_factor_from_its_least_height() {
    // chrome-h 38 and chrome-row-h 36: round(max(38, 36 × factor)).
    assert_eq!(chrome_height(&frame_look(1.)), px(38.));
    assert_eq!(chrome_height(&frame_look(1.25)), px(45.));
    let look = frame_look(1.);
    assert_eq!(act_color(&look, false), look.palette.fg2);
    assert_eq!(act_color(&look, true), look.palette.fg);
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
            ChromeBar::new(binder, "core.chrome.bar", (px(900.), px(70.)), look)
                .brand(
                    Brand::new(binder, "core.chrome.projects", "dark", look)
                        .on_press(presses[0].clone()),
                )
                .tab(
                    BarTab::new(
                        binder,
                        "core.project-tab",
                        "p1",
                        "core",
                        TabKind::Project,
                        look,
                    )
                    .on(true),
                )
                .tab(
                    BarAdd::new(binder, "core.project-tab.add", TabKind::Project, look)
                        .on_press(presses[5].clone()),
                )
                .chip(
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
                .tool(
                    Act::new(binder, "core.chrome.left", "panel-left", look)
                        .on_press(presses[3].clone()),
                )
                .tool(ToolSeparator::new(look))
                .tool(TextAct::new(binder, "core.chrome.settings", "설정", look))
                .tool(
                    Bell::new(binder, "core.chrome.notices", (3, true), look)
                        .on_press(presses[4].clone()),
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
        declarations().length("space-3") + px(70.),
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
        declarations().length("title-bar-pad-r"),
        "the bell is the last element of the bar"
    );
    let chip = named(&binder, "core.settings-tab.chip")[0].bounds.unwrap();
    assert_eq!(chip.size.height, look.length("title-bar-chip-h"));
    let closing = named(&binder, "core.settings-tab.close")[0].bounds.unwrap();
    assert_eq!(closing.size.width, look.length("title-bar-chip-x"));
    assert!(
        named(&binder, "core.chrome.settings")[0].press.is_none(),
        "an act without a press takes none"
    );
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
