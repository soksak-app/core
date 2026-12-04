//! The binder holds the element tree of the last frame that its window drew ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).

use gpui_kit::{Bounds, point, px, size};
use soksak_workbench_gpuikit::binder::Binder;

#[test]
fn each_element_takes_the_next_index_of_its_name_in_the_order_of_the_records() {
    let binder = Binder::default();
    binder.begin();
    binder.record("core.tab".into(), None, Some("button"), None, None);
    binder.record("core.save".into(), None, Some("button"), None, None);
    binder.record(
        "core.tab".into(),
        Some(Bounds::new(point(px(1.), px(2.)), size(px(3.), px(4.)))),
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
            ("core.tab".into(), 0, Some("button")),
            ("core.save".into(), 0, Some("button")),
            ("core.tab".into(), 1, None)
        ]
    );
}

#[test]
fn the_tree_of_the_last_frame_stays_until_the_next_commit() {
    let binder = Binder::default();
    binder.begin();
    binder.record("core.tab".into(), None, None, None, None);
    binder.commit();
    binder.begin();
    binder.record("core.save".into(), None, None, None, None);
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.tab"]
    );
    binder.commit();
    assert_eq!(
        binder
            .tree()
            .iter()
            .map(|element| element.name.to_string())
            .collect::<Vec<_>>(),
        ["core.save"]
    );
}
