//! The binder holds the element tree of the last frame that its window drew, with each element that an open dialog makes inert
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), [exposure](../../../docs/spec/exposure.md)).

use gpui_kit::{Bounds, point, px, size};
use soksak_workbench_gpuikit::binder::{Binder, Facts};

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
        false,
        Facts::default(),
    );
    binder.record(
        "core.debug.save-all".into(),
        None,
        Some("button"),
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.record(
        "core.card.tab".into(),
        Some(Bounds::new(point(px(1.), px(2.)), size(px(3.), px(4.)))),
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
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
    binder.record(
        "core.card.tab".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.commit();
    binder.begin();
    binder.record(
        "core.debug.save-all".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
    );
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

/// The element whose focus handle is focused in the last frame is the focused element of the binder, and no element is focused
/// when none was recorded as focused ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
#[test]
fn the_focused_element_is_the_element_recorded_as_focused_in_the_last_frame() {
    let binder = Binder::default();
    let tab = |focused: bool| {
        binder.record(
            "core.card.tab".into(),
            None,
            None,
            None,
            None,
            None,
            focused,
            Facts::default(),
        );
    };
    binder.begin();
    tab(false);
    tab(true);
    binder.commit();
    let focused = binder
        .focused()
        .map(|element| (element.name.to_string(), element.index));
    assert_eq!(focused, Some(("core.card.tab".into(), 1)));
    binder.begin();
    tab(false);
    binder.commit();
    assert!(binder.focused().is_none());
}

/// A dialog that the frame lays out makes each element outside it inert, and the dialog and the elements that the frame records
/// while it is open stay active; a dialog that its component keeps out of the layout makes no element inert.
#[test]
fn an_open_dialog_makes_each_element_outside_it_inert() {
    let laid = Some(Bounds::new(point(px(0.), px(0.)), size(px(10.), px(10.))));
    let inert = |dialog: Option<Bounds<_>>| {
        let binder = Binder::default();
        binder.begin();
        binder.record(
            "core.card.tab".into(),
            laid,
            None,
            None,
            None,
            None,
            false,
            Facts::default(),
        );
        binder.record(
            "core.debug.card".into(),
            dialog,
            Some("dialog"),
            None,
            None,
            None,
            false,
            Facts::default(),
        );
        binder.open_dialog();
        binder.record(
            "core.debug.close".into(),
            laid,
            None,
            None,
            None,
            None,
            false,
            Facts::default(),
        );
        binder.close_dialog();
        binder.record(
            "core.debug.scrim".into(),
            laid,
            None,
            None,
            None,
            None,
            false,
            Facts::default(),
        );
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

/// A component states the facts of its element: its text with each run of white space joined into one space and cut to its first
/// 120 Unicode scalar values, whether it is disabled, its font size and weight, its corner radii and the params of its command; a
/// fact that the component does not state stays unknown ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
#[test]
fn an_element_keeps_the_facts_that_its_component_states() {
    let binder = Binder::default();
    binder.begin();
    let facts = Facts {
        text: Some(format!(" 열기\n\t{}", "가".repeat(130))),
        disabled: Some(true),
        font: Some((13., 600)),
        radius: Some([6., 6., 0., 0.]),
        params: Some(serde_json::json!({"card": "a"})),
        level: None,
        checked: None,
        expanded: None,
    };
    binder.record(
        "core.card.tab".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        facts,
    );
    binder.record(
        "core.debug.save-all".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.commit();
    let tree = binder.tree();
    let text = tree[0].facts.text.clone().expect("the text");
    assert!(text.starts_with(" 열기 가"), "{text}");
    assert_eq!(text.chars().count(), 120);
    assert_eq!(
        (
            tree[0].facts.disabled,
            tree[0].facts.font,
            tree[0].facts.radius
        ),
        (Some(true), Some((13., 600)), Some([6., 6., 0., 0.]))
    );
    assert_eq!(tree[1].facts, Facts::default());
}
