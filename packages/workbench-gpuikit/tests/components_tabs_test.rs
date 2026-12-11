//! The bar tabs, the generated chips SpaceTab and ProjectTab, and the drop preview PlaneDropPreview of the spec in a window of the GPUI
//! test platform: the height of a tab in each bar at the frame factor, its activity before its name and its close control.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{Bounds, IntoElement, TestAppContext, point, px, size};
use soksak_workbench_gpuikit::{
    binder::{Element as Recorded, Press},
    components_activity::activity_mark,
    components_cards::{PlaneDropPreview, SpaceTab, SpaceTabClose},
    components_home::ProjectTab,
    surfaces::SurfaceSlots,
};
use window::{draw, frame_look, named, press};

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
            SpaceTab::new(binder, "core.space-tab", "s1", "main", look)
                .on(true)
                .activity("core.activity.space", Some("running"))
                .on_press(show.clone())
                .close(SpaceTabClose::new(
                    binder,
                    "core.space-tab.close",
                    close.clone(),
                    look,
                ))
                .into_any_element(),
            ProjectTab::new(binder, "core.project-tab", "p1", "core", look).into_any_element(),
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

/// The drop box over the cards of the stage is PlaneDropPreview of the spec, the group of its name at the rectangle of the drop
/// (F1987-70.09): the hand DropZone that drew the same box outside the spec is gone.
#[gpui_kit::test]
fn a_drop_box_stands_where_the_drop_lands(app: &mut TestAppContext) {
    let look = frame_look(1.);
    let slots = Rc::new(SurfaceSlots::default());
    let (binder, _, _) = draw(app, (0, 600.), move |binder, _| {
        vec![
            PlaneDropPreview::new(
                binder,
                &slots,
                Bounds::new(point(px(20.), px(30.)), size(px(200.), px(100.))),
                "core.drop",
                "놓을 자리",
                false,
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
