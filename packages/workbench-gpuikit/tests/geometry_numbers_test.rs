//! The numbers that the geometry of the grid writes into JSON: a number that JSON cannot carry is refused with its path, never
//! written as null ([rules](../../../docs/spec/hosts.md#rules)).

use std::collections::HashMap;

use soksak_workbench_gpuikit::layout::geometry::{Cell, Plane, dividers, rule_list, rules};

/// card returns the card id between the columns c0 and c1 of the one row.
fn card(id: &str, c0: usize, c1: usize) -> Cell {
    Cell {
        id: id.to_string(),
        c0,
        c1,
        r0: 0,
        r1: 1,
        fixed: false,
        data: None,
        width: None,
        height: None,
    }
}

#[test]
fn a_divider_refuses_a_number_json_cannot_carry_with_its_path() {
    let cards = [card("a", 0, 1), card("b", 1, 2)];
    let frames = HashMap::new();
    let plane = |width: f64| Plane {
        xs: &[0., 0.5, 1.],
        ys: &[0., 1.],
        cards: &cards,
        width,
        height: 600.,
        gap: 8.,
        min_width: 100.,
        min_height: 100.,
        frames: &frames,
        unit: None,
        at: None,
    };
    let drawn = dividers(&plane(800.), 8.).expect("the dividers of a finite plane");
    assert_eq!(drawn.len(), 1, "two cards side by side break on one line");
    assert_eq!(
        dividers(&plane(f64::NAN), 8.),
        Err("dividers[0].x is NaN, which JSON cannot carry".to_string()),
        "a divider whose position JSON cannot carry is refused, not written as null"
    );
}

#[test]
fn a_rule_refuses_a_number_json_cannot_carry_with_its_path_and_the_drawing_keeps_its_rects() {
    let cards = [card("a", 0, 1), card("b", 1, 2)];
    let frames = HashMap::new();
    let plane = |width: f64| Plane {
        xs: &[0., 0.5, 1.],
        ys: &[0., 1.],
        cards: &cards,
        width,
        height: 600.,
        gap: 8.,
        min_width: 100.,
        min_height: 100.,
        frames: &frames,
        unit: None,
        at: None,
    };
    let written = rules(&plane(800.)).expect("the rules of a finite plane");
    let drawn = rule_list(&plane(800.));
    assert_eq!(
        written.len(),
        drawn.len(),
        "one JSON rule for each drawn rule"
    );
    assert_eq!(
        written[0]["y"],
        serde_json::json!(0),
        "a virtual rule starts at the integer 0"
    );
    assert_eq!(
        written[0]["w"],
        serde_json::json!(1),
        "a rule of the axis x is the integer 1 wide"
    );
    let refused = rules(&plane(f64::NAN)).expect_err("a plane of width NaN");
    assert!(
        refused.starts_with("rules[") && refused.ends_with("is NaN, which JSON cannot carry"),
        "a rule whose position JSON cannot carry is refused with its path, not written as null: {refused}"
    );
}

#[test]
fn a_card_size_json_cannot_carry_is_refused_and_a_finite_one_is_written_as_it_is() {
    use serde_json::json;
    use soksak_workbench_gpuikit::layout::{grid::Grid, state::Axis};

    let mut grid = Grid::new(
        Some(&json!({"root": {"card": "a"}})),
        &json!({"width": 800, "height": 600}),
    )
    .expect("a grid of one card");
    for refused in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            !grid.set_size("a", Some(Axis::X), Some(refused)),
            "the size {refused} is refused"
        );
        assert_eq!(
            grid.cards()[0].size(Axis::X),
            None,
            "a refused size {refused} is not kept"
        );
    }
    assert!(grid.set_size("a", Some(Axis::X), Some(120.0)));
    assert_eq!(grid.cards()[0].size(Axis::X), Some(120.0));
    let stored = grid.to_json().expect("a finite tree").to_string();
    assert!(
        stored.contains(r#""width":120.0"#),
        "the stored tree writes the size: {stored}"
    );
}

#[test]
fn a_cut_share_json_cannot_carry_is_refused_with_its_path() {
    use soksak_workbench_gpuikit::layout::state::{Axis, Card, Node};

    let card = |id: &str| {
        Node::Card(Card {
            id: id.into(),
            data: None,
            fixed: false,
            width: None,
            height: None,
        })
    };
    let refused = Node::Cut {
        axis: Axis::X,
        kids: vec![(0.5, card("a")), (f64::NAN, card("b"))],
    }
    .to_json()
    .expect_err("a share of NaN");
    assert_eq!(refused, "kids[1].share is NaN, which JSON cannot carry");
    let written = Node::Cut {
        axis: Axis::X,
        kids: vec![(0.5, card("a")), (0.5, card("b"))],
    }
    .to_json()
    .expect("finite shares");
    assert_eq!(written["kids"][1]["share"], serde_json::json!(0.5));
}
