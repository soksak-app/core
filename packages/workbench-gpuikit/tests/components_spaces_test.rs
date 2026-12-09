//! The row of the spaces in a window of the GPUI test platform: its height follows the space tab, its padding and its line, and its
//! children stand at its padding with its gap between them.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use gpui_kit::{IntoElement, ParentElement, TestAppContext, px};
use soksak_workbench_gpuikit::{
    components_chrome::ChromeBarAdd,
    components_spaces::{SpaceRow, space_row_height},
    components_tabs::{BarTab, TabKind},
};
use window::{draw, frame_look, named};

#[test]
fn the_row_is_as_high_as_its_tab_its_padding_and_its_line() {
    // space-tab-h 22, space-tabs-pad-y 4 and bw 1: 31 at the frame factor 1, round(33 + 12 + 1) at 1.5.
    assert_eq!(space_row_height(&frame_look(1.)), px(31.));
    assert_eq!(space_row_height(&frame_look(1.5)), px(46.));
}

#[gpui_kit::test]
fn the_row_holds_the_tabs_and_the_add_button(app: &mut TestAppContext) {
    let look = frame_look(1.);
    let (binder, _, _) = draw(app, (0, 600.), move |binder, _| {
        vec![
            SpaceRow::new(px(600.), look)
                .child(BarTab::new(
                    binder,
                    "core.space-tab",
                    "a",
                    "main",
                    TabKind::Space,
                    look,
                ))
                .child(BarTab::new(
                    binder,
                    "core.space-tab",
                    "b",
                    "docs",
                    TabKind::Space,
                    look,
                ))
                .child(ChromeBarAdd::new(
                    binder,
                    "core.space-tab.add",
                    "+",
                    "space",
                    look,
                ))
                .into_any_element(),
        ]
    });
    let tabs = named(&binder, "core.space-tab");
    let first = tabs[0].bounds.unwrap();
    let second = tabs[1].bounds.unwrap();
    assert_eq!(first.origin.x, look.length("space-tabs-pad-x"));
    assert_eq!(first.origin.y, look.length("space-tabs-pad-y"));
    assert_eq!(
        second.origin.x - first.right(),
        look.length("space-tabs-gap")
    );
    let add = named(&binder, "core.space-tab.add");
    assert_eq!(add[0].role, Some("button"));
    assert_eq!(
        add[0].bounds.unwrap().size.height,
        look.length("space-tab-h")
    );
}
