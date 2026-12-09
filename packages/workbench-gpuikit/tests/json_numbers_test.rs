//! The numbers of the window that the workbench builds into JSON: a number that JSON cannot carry is refused with its path, never
//! written as null ([rules](../../../docs/spec/hosts.md#rules)).

use gpui_kit::{Bounds, point, px, size};
use serde_json::json;
use soksak_workbench_gpuikit::{
    cards::layout_tree, registry::rect_reply, window_sidebars::plane_inputs,
};

#[test]
fn a_layout_tree_refuses_a_plane_json_cannot_carry_with_its_path() {
    let layout = json!({"root": {"card": "a", "tabs": []}});
    let refused = |gap: f32, width: f32| match layout_tree(&layout, gap, size(px(width), px(600.)))
    {
        Err(error) => error,
        Ok(_) => panic!("a plane that JSON cannot carry is refused"),
    };
    assert_eq!(
        refused(8., f32::NAN),
        "width is NaN, which JSON cannot carry"
    );
    assert_eq!(
        refused(f32::INFINITY, 800.),
        "gap is Infinity, which JSON cannot carry"
    );
}

#[test]
fn an_element_rect_refuses_a_box_json_cannot_carry_with_its_member() {
    assert_eq!(
        rect_reply(
            Bounds::new(point(px(1.), px(2.)), size(px(30.), px(10.))),
            Some("tab")
        ),
        Ok(
            json!({"x": 1.0, "y": 2.0, "width": 30.0, "height": 10.0, "zoom": 1, "role": "tab", "document": {"x": 0, "y": 0}})
        )
    );
    assert_eq!(
        rect_reply(
            Bounds::new(point(px(1.), px(f32::NAN)), size(px(30.), px(10.))),
            None
        ),
        Err("y is NaN, which JSON cannot carry".to_string())
    );
}

#[test]
fn a_sidebar_plane_refuses_a_size_json_cannot_carry_with_its_path() {
    assert_eq!(
        plane_inputs(size(px(1200.), px(800.))),
        Ok(json!([1200.0, 800.0]))
    );
    assert_eq!(
        plane_inputs(size(px(1200.), px(f32::NEG_INFINITY))),
        Err("plane[1] is -Infinity, which JSON cannot carry".to_string())
    );
}
