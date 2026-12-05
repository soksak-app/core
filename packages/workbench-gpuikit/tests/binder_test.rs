//! The binder holds the element tree of the last frame that its window drew, with each element that an open dialog makes inert
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), [exposure](../../../docs/spec/exposure.md)).

use gpui_kit::{Bounds, point, px, size};
use soksak_workbench_gpuikit::binder::Binder;

#[test]
fn each_element_takes_the_next_index_of_its_name_in_the_order_of_the_records() {
    let binder = Binder::default();
    binder.begin();
    binder.record(
        "core.card.tab".into(),
        None,
        Some("button"),
        None,
        None,
        None,
    );
    binder.record(
        "core.debug.save-all".into(),
        None,
        Some("button"),
        None,
        None,
        None,
    );
    binder.record(
        "core.card.tab".into(),
        Some(Bounds::new(point(px(1.), px(2.)), size(px(3.), px(4.)))),
        None,
        None,
        None,
        None,
    );
    binder.commit();
    let tree: Vec<_> = binder
        .tree()
        .into_iter()
        .map(|element| (element.name.to_string(), element.index, element.role))
        .collect();
    assert_eq!(
        tree,
        [
            ("core.card.tab".into(), 0, Some("button")),
            ("core.debug.save-all".into(), 0, Some("button")),
            ("core.card.tab".into(), 1, None)
        ]
    );
}

#[test]
fn the_tree_of_the_last_frame_stays_until_the_next_commit() {
    let binder = Binder::default();
    binder.begin();
    binder.record("core.card.tab".into(), None, None, None, None, None);
    binder.commit();
    binder.begin();
    binder.record("core.debug.save-all".into(), None, None, None, None, None);
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.card.tab"]
    );
    binder.commit();
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.debug.save-all"]
    );
}

/// A dialog that the frame lays out makes each element outside it inert, and the dialog and the elements that the frame records
/// while it is open stay active; a dialog that its component keeps out of the layout makes no element inert.
#[test]
fn an_open_dialog_makes_each_element_outside_it_inert() {
    let laid = Some(Bounds::new(point(px(0.), px(0.)), size(px(10.), px(10.))));
    let inert = |dialog: Option<Bounds<_>>| {
        let binder = Binder::default();
        binder.begin();
        binder.record("core.card.tab".into(), laid, None, None, None, None);
        binder.record(
            "core.debug.card".into(),
            dialog,
            Some("dialog"),
            None,
            None,
            None,
        );
        binder.open_dialog();
        binder.record("core.debug.close".into(), laid, None, None, None, None);
        binder.close_dialog();
        binder.record("core.debug.scrim".into(), laid, None, None, None, None);
        binder.commit();
        binder
            .tree()
            .into_iter()
            .map(|element| (element.name.to_string(), element.inert))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        inert(laid),
        [
            ("core.card.tab".into(), true),
            ("core.debug.card".into(), false),
            ("core.debug.close".into(), false),
            ("core.debug.scrim".into(), true),
        ]
    );
    assert!(inert(None).iter().all(|(_, inert)| !inert));
}

/// A dialog that closes without an open dialog is a defect of its element and stops the frame.
#[test]
#[should_panic(expected = "close_dialog ran without an open dialog")]
fn a_dialog_that_closes_without_opening_stops_the_frame() {
    Binder::default().close_dialog();
}
