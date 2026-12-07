//! The bar tab and the drop box in a window of the GPUI test platform: the colors of a tab, its height in each bar at the frame
//! factor, its activity before its name, its close control and its double press.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{IntoElement, TestAppContext, px};
use soksak_workbench_gpuikit::{
    binder::{Element as Recorded, Press},
    components::{mix, transparent},
    components_activity::activity_mark,
    components_tabs::{BarTab, DropZone, TabClose, TabKind, tab_colors},
    declarations::declarations,
};
use window::{draw, frame_look, named, press};

#[test]
fn a_tab_takes_its_colors_from_its_state() {
    let look = frame_look(1.);
    let p = look.palette;
    let d = declarations();
    assert_eq!(
        tab_colors(&look, TabKind::Space, true, None, false),
        (p.fg, p.acc_soft)
    );
    assert_eq!(
        tab_colors(&look, TabKind::Project, true, None, false),
        (p.fg, p.chip_on())
    );
    assert_eq!(
        tab_colors(&look, TabKind::Project, true, Some(p.ok), false),
        (p.fg, mix(p.ok, d.share("project-tab-mix"), transparent()))
    );
    assert_eq!(
        tab_colors(&look, TabKind::Space, false, None, true),
        (p.fg3, mix(p.fg, d.share("chip-hover-mix"), transparent()))
    );
    assert_eq!(
        tab_colors(&look, TabKind::Space, false, None, false),
        (p.fg3, transparent())
    );
}

#[gpui_kit::test]
fn a_tab_holds_its_activity_its_name_and_its_close_control(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::<&str>::new()));
    let record = {
        let seen = seen.clone();
        move |text: &'static str| -> Press {
            let seen = seen.clone();
            Rc::new(move |_, _| seen.borrow_mut().push(text))
        }
    };
    let (show, close) = (record("show"), record("close"));
    let look = frame_look(1.5);
    let (binder, _, cx) = draw(app, (0, 600.), move |binder, _| {
        vec![
            BarTab::new(binder, "core.space-tab", "s1", "main", TabKind::Space, look)
                .on(true)
                .activity("core.activity.space", Some("running"))
                .on_press(show.clone())
                .close(TabClose {
                    name: "core.space-tab.close".into(),
                    label: "닫기".into(),
                    press: close.clone(),
                })
                .into_any_element(),
            BarTab::new(
                binder,
                "core.project-tab",
                "p1",
                "core",
                TabKind::Project,
                look,
            )
            .into_any_element(),
        ]
    });
    let spaces = named(&binder, "core.space-tab");
    assert_eq!(spaces[0].role, Some("button"));
    let facts = |element: &Recorded| (element.facts.text.clone(), element.facts.disabled);
    assert_eq!(facts(&spaces[0]), (Some("main".into()), Some(false)));
    let tab = spaces[0].bounds.unwrap();
    assert_eq!(tab.size.height, look.length("space-tab-h"));
    assert_eq!(look.length("space-tab-h"), px(33.));
    let projects = named(&binder, "core.project-tab");
    assert_eq!(
        projects[0].bounds.unwrap().size.height,
        look.length("project-chip-h")
    );
    assert!(
        projects[0].press.is_none(),
        "a tab without a press takes none"
    );
    assert_eq!(
        facts(&projects[0]),
        (Some("core".into()), Some(true)),
        "a tab without a press does not act"
    );
    let icon = named(&binder, "core.activity.space")[0].bounds.unwrap();
    let (side, _) = activity_mark(look.text("text-control-at-base"));
    // The layout rounds an edge to the pixel grid of the window.
    assert!((f32::from(icon.size.width) - f32::from(side)).abs() <= 0.5);
    assert_eq!(
        icon.origin.x - tab.origin.x,
        look.length("space-tab-pad"),
        "the activity stands at the padding of the tab"
    );
    let closing = named(&binder, "core.space-tab.close");
    assert_eq!(closing[0].role, Some("button"));
    assert_eq!(facts(&closing[0]), (Some("✕".into()), Some(false)));
    assert_eq!(
        tab.right() - closing[0].bounds.unwrap().right(),
        look.length("space-tab-pad")
    );
    press(cx, &spaces[0]);
    press(cx, &closing[0]);
    assert_eq!(*seen.borrow(), ["show", "close"]);
}

#[gpui_kit::test]
fn a_drop_box_stands_where_the_drop_lands(app: &mut TestAppContext) {
    let look = frame_look(1.);
    let (binder, _, _) = draw(app, (0, 600.), move |binder, _| {
        vec![
            DropZone::new(
                binder,
                "core.drop",
                ((px(20.), px(30.)), (px(200.), px(100.))),
                (px(10.), px(2.)),
                look,
            )
            .into_any_element(),
        ]
    });
    let zones = named(&binder, "core.drop");
    assert_eq!(zones[0].role, Some("group"));
    let zone = zones[0].bounds.unwrap();
    assert_eq!(
        (
            zone.origin.x,
            zone.origin.y,
            zone.size.width,
            zone.size.height
        ),
        (px(20.), px(30.), px(200.), px(100.))
    );
}
