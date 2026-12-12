//! The verification of the drawn plane, the value of `core.verify`
//! ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)): each row judges by numbers what the frame drew and
//! what the host answered, and a check with nothing to measure is skipped, not passed.

use std::{collections::HashMap, time::Duration};

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    layout::{
        groups::{GroupOptions, GroupTree},
        outline::Rect,
    },
    verify::{self, DrawnSurface, LATE_PLACEMENT, Row, VerifyInput, VerifyRecord, VerifySurface},
};

/// card returns the stored card id with the one tab `<id>1`, or no tab when empty.
fn card(id: &str, empty: bool) -> Value {
    let (active, tabs) = match empty {
        true => (Value::Null, json!([])),
        false => (
            json!(format!("{id}1")),
            json!([{"id": format!("{id}1"), "plugin": "notes", "title": id}]),
        ),
    };
    json!({"card": id, "data": {"activeId": active, "tabs": tabs}})
}

/// tree returns the layout of the cards a and b side by side on a plane of 800 by 600 with the gap 8, b without a tab when empty.
fn tree(empty: bool) -> GroupTree {
    let layout = json!({"state": {"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", false)},
        {"share": 0.5, "node": card("b", empty)},
    ]}}, "leader": "a", "lastCard": 2});
    GroupTree::read(
        &layout,
        &json!({"gap": 8, "minWidth": 100, "width": 800, "height": 600}),
        GroupOptions {
            head: 28.,
            seam: false,
        },
    )
    .expect("the layout of two cards")
}

/// rects returns the rectangle of each card of tree.
fn rects(tree: &GroupTree) -> HashMap<String, Rect> {
    tree.grid().rects().into_iter().collect()
}

/// record returns the placement seq of the tabs a1 and b1 at the rectangles of their cards, applied there on the device pixels of
/// the scale 2.
fn record(tree: &GroupTree, seq: u64) -> VerifyRecord {
    let boxes = rects(tree);
    VerifyRecord {
        seq,
        surfaces: ["a", "b"]
            .iter()
            .map(|id| VerifySurface {
                id: format!("{id}1"),
                declared: boxes[*id],
                applied: boxes[*id],
                visible: true,
                dim: false,
                scale: 2.,
            })
            .collect(),
        deferred: Vec::new(),
        settled: true,
    }
}

/// one_tab counts one tab for each card.
fn one_tab(_: &str) -> usize {
    1
}

/// input returns the input of a plane of tree that drew the slots of a1 and b1 in their cards, with latest and seated as its
/// placements, at the scale 2.
fn input<'a>(
    tree: &'a GroupTree,
    tabs: &'a dyn Fn(&str) -> usize,
    latest: Option<&'a VerifyRecord>,
    seated: Option<&'a VerifyRecord>,
) -> VerifyInput<'a> {
    let boxes = rects(tree);
    let drawn = ["a", "b"]
        .iter()
        .map(|id| {
            (
                format!("{id}1"),
                DrawnSurface {
                    frame: boxes[*id],
                    dim: false,
                    card: id.to_string(),
                },
            )
        })
        .collect();
    let trip = GroupTree::read(
        &tree.stored(),
        &json!({"gap": 8, "minWidth": 100, "width": 800, "height": 600}),
        GroupOptions {
            head: 28.,
            seam: false,
        },
    );
    VerifyInput {
        tree,
        trip,
        order: vec!["left".into(), "right".into(), "top".into(), "bottom".into()],
        tabs,
        scale: 2.,
        card_radius: 8.,
        outline: None,
        rail_groups: Vec::new(),
        latest,
        seated,
        pending: false,
        pending_for: Duration::ZERO,
        drawn,
        cards: boxes,
        plane: Rect {
            x: 0.,
            y: 0.,
            w: 800.,
            h: 600.,
        },
        pad: 8.,
        rules: Vec::new(),
        band: None,
        head: 28.,
        foot: 22.,
        chrome: Vec::new(),
        controls: None,
        bar: Rect {
            x: 0.,
            y: 0.,
            w: 1000.,
            h: 38.,
        },
    }
}

/// row returns the row whose name starts with name, measured or skipped.
fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|row| row.name.starts_with(name))
        .unwrap_or_else(|| panic!("no row {name} in {rows:?}"))
}

#[test]
fn a_drawn_plane_that_its_placement_holds_passes_every_measured_row() {
    let tree = tree(false);
    let placed = record(&tree, 1);
    let rows =
        verify::verify(&input(&tree, &one_tab, Some(&placed), Some(&placed))).expect("the rows");
    for name in ["V2 ", "V3 ", "V4 ", "V6 ", "V7a ", "V7b ", "V10 ", "T5 "] {
        let found = row(&rows, name);
        assert!(found.ok && !found.skipped, "{found:?}");
    }
    // The window has no rail, no rule, no tab drop zone, no window sidebar and no window buttons, and it publishes no place ahead
    // and draws no transform: those checks have nothing to measure.
    for name in ["V0 ", "V7c ", "V8 ", "V9 ", "R ", "D ", "P ", "W "] {
        assert!(row(&rows, name).skipped, "{:?}", row(&rows, name));
    }
}

#[test]
fn the_slot_check_names_a_moved_a_missing_and_a_differently_dimmed_surface() {
    let tree = tree(false);
    let mut placed = record(&tree, 4);
    placed.surfaces[0].declared.x += 3.;
    placed.surfaces[0].dim = true;
    placed.surfaces.truncate(1);
    let rows =
        verify::verify(&input(&tree, &one_tab, Some(&placed), Some(&placed))).expect("the rows");
    let found = row(&rows, "V7a ");
    assert!(!found.ok, "{found:?}");
    for part in [
        "최대 3.00px",
        "커밋에 없는 표면 1 [b1]",
        "흐림이 다른 표면 1",
        "seq 4",
    ] {
        assert!(found.note.contains(part), "{part} in {found:?}");
    }
}

#[test]
fn a_pending_placement_is_skipped_until_it_waits_too_long() {
    let tree = tree(false);
    let (placed, seated) = (record(&tree, 2), record(&tree, 1));
    let mut waiting = input(&tree, &one_tab, Some(&placed), Some(&seated));
    waiting.pending = true;
    waiting.pending_for = Duration::from_secs(1);
    let rows = verify::verify(&waiting).expect("the rows");
    for name in ["V7a ", "V10 ", "R "] {
        let found = row(&rows, name);
        assert!(
            found.skipped && found.note == "host placement pending",
            "{found:?}"
        );
    }
    waiting.pending_for = LATE_PLACEMENT;
    let rows = verify::verify(&waiting).expect("the rows");
    let found = row(&rows, "V7a ");
    assert!(
        !found.skipped
            && !found.ok
            && found.note == "host placement unanswered for 3000 ms (seq 2)",
        "{found:?}"
    );
}

#[test]
fn the_applied_check_names_a_seat_of_another_scale_and_an_unseated_surface() {
    let tree = tree(false);
    let mut seated = record(&tree, 1);
    seated.surfaces[0].scale = 1.;
    seated.surfaces[1].scale = 0.;
    let rows =
        verify::verify(&input(&tree, &one_tab, Some(&seated), Some(&seated))).expect("the rows");
    let found = row(&rows, "V7b ");
    assert!(!found.ok, "{found:?}");
    for part in ["a1 seated at 1", "답 없는 표면 1 [b1]"] {
        assert!(found.note.contains(part), "{part} in {found:?}");
    }
}

#[test]
fn the_card_check_measures_where_the_host_seated_each_surface() {
    let tree = tree(false);
    // The record of a placement carries no applied rectangle until the answer of the host seats it (`Verifying::placing`).
    let mut placed = record(&tree, 3);
    for surface in &mut placed.surfaces {
        surface.applied = Rect::default();
        surface.scale = 0.;
    }
    let seated = record(&tree, 3);
    let rows =
        verify::verify(&input(&tree, &one_tab, Some(&placed), Some(&seated))).expect("the rows");
    let found = row(&rows, "V10 ");
    assert!(found.ok && !found.skipped, "{found:?}");
    // A surface that the host seated wider than its card escapes it by the difference.
    let mut wide = seated.clone();
    wide.surfaces[0].applied.w += 5.;
    let rows =
        verify::verify(&input(&tree, &one_tab, Some(&placed), Some(&wide))).expect("the rows");
    let found = row(&rows, "V10 ");
    assert!(!found.ok && found.note.contains("최대 5.00px"), "{found:?}");
}

#[test]
fn the_window_buttons_stand_at_the_middle_of_the_first_row() {
    let tree = tree(false);
    let mut plane = input(&tree, &one_tab, None, None);
    plane.controls = Some(Rect {
        x: 12.,
        y: 12.,
        w: 52.,
        h: 14.,
    });
    let rows = verify::verify(&plane).expect("the rows");
    assert!(row(&rows, "W ").ok, "{:?}", row(&rows, "W "));
    plane.controls = Some(Rect {
        x: 12.,
        y: 15.,
        w: 52.,
        h: 14.,
    });
    let rows = verify::verify(&plane).expect("the rows");
    let found = row(&rows, "W ");
    assert!(!found.ok && !found.skipped, "{found:?}");
}

#[test]
fn an_empty_card_that_the_layout_can_close_fails_the_empty_card_check() {
    let tree = tree(true);
    let tabs = |id: &str| usize::from(id == "a");
    let rows = verify::verify(&input(&tree, &tabs, None, None)).expect("the rows");
    let found = row(&rows, "T5 ");
    assert!(
        !found.ok && found.note == "1/2 카드가 내용을 가짐",
        "{found:?}"
    );
}

#[test]
fn a_scale_that_is_not_positive_is_an_error() {
    let tree = tree(false);
    let mut plane = input(&tree, &one_tab, None, None);
    plane.scale = 0.;
    assert_eq!(
        verify::verify(&plane),
        Err("verify: the device pixel ratio 0 is not a positive number".to_string())
    );
}

#[test]
fn the_status_lists_the_rows_the_failures_and_the_skipped_checks_apart() {
    let rows = || {
        Ok(vec![
            Row {
                name: "V2".into(),
                note: "n".into(),
                ok: true,
                skipped: false,
            },
            Row {
                name: "V8".into(),
                note: "none".into(),
                ok: false,
                skipped: true,
            },
        ])
    };
    let (value, error) = verify::status(true, rows, Some("the host refused"));
    assert_eq!(
        (value, error),
        (
            json!({"failed": 1, "rows": [
                {"name": "V2", "note": "n", "ok": true},
                {"name": "Surface presentation", "note": "the host refused", "ok": false},
            ], "skipped": [{"name": "V8", "note": "none"}]}),
            None
        )
    );
    // Without a drawn plane no row runs, and a verification that cannot run is a failed row with its error.
    let (value, _) = verify::status(false, || Err("never".to_string()), None);
    assert_eq!(value, json!({"failed": 0, "rows": [], "skipped": []}));
    let (value, error) = verify::status(true, || Err("broken".to_string()), None);
    assert_eq!(
        (value, error),
        (
            json!({"failed": 1, "rows": [{"name": "Verification", "note": "broken", "ok": false}], "skipped": []}),
            Some("broken".to_string())
        )
    );
}

/// read_tree returns the group tree of the stored root on a plane of 800 by 600 with the gap 8.
fn read_tree(root: Value, leader: &str, last: u64) -> GroupTree {
    GroupTree::read(
        &json!({"state": {"root": root}, "leader": leader, "lastCard": last}),
        &json!({"gap": 8, "minWidth": 100, "width": 800, "height": 600}),
        GroupOptions {
            head: 28.,
            seam: false,
        },
    )
    .expect("the layout")
}

/// A group card g of a and b stands beside c above d: the bottoms of a and b end on the line above d inside the frame of g, and the
/// bottom of c ends on it outside any frame, one gap lower. V1 compares the edges only within the cards of the same frames on that
/// side ([drawn rectangles](../../../docs/spec/groups.md#drawn-rectangles)), so the plane passes.
// contract: verify.shared-boundary-parts-by-frames-and-heads
#[test]
fn the_shared_boundary_check_parts_the_edges_of_a_line_by_the_frames() {
    let tree = read_tree(
        json!({"cut": "y", "kids": [
            {"share": 0.5, "node": {"cut": "x", "kids": [
                {"share": 0.5, "node": {"box": "g", "data": {"name": "그룹 1", "leader": "a"}, "inner": {"cut": "x", "kids": [
                    {"share": 0.5, "node": card("a", false)},
                    {"share": 0.5, "node": card("b", false)},
                ]}}},
                {"share": 0.5, "node": card("c", false)},
            ]}},
            {"share": 0.5, "node": card("d", false)},
        ]}),
        "g",
        4,
    );
    let rows = verify::verify(&input(&tree, &one_tab, None, None)).expect("the rows");
    let found = row(&rows, "V1 ");
    assert!(found.ok && !found.skipped, "{found:?}");
}

/// The host fits the rectangle that the request carried inward to the device pixels of the scale that seated it, so V7b compares the
/// applied rectangle with that fit and not with the nearest device pixels
/// ([native surfaces](../../../docs/spec/native-surfaces.md)).
// contract: verify.applied-is-the-request-fitted-inward
#[test]
fn the_applied_check_compares_the_request_fitted_inward() {
    let tree = tree(false);
    let mut seated = record(&tree, 1);
    seated.surfaces.truncate(1);
    seated.surfaces[0].declared = Rect {
        x: 10.25,
        y: 45.25,
        w: 380.,
        h: 200.,
    };
    seated.surfaces[0].applied = Rect {
        x: 10.5,
        y: 45.5,
        w: 379.5,
        h: 199.5,
    };
    let rows = verify::verify(&input(&tree, &one_tab, None, Some(&seated))).expect("the rows");
    let found = row(&rows, "V7b ");
    assert!(found.ok, "{found:?}");
    seated.surfaces[0].applied = Rect {
        x: 10.5,
        y: 45.5,
        w: 380.,
        h: 200.,
    };
    let rows = verify::verify(&input(&tree, &one_tab, None, Some(&seated))).expect("the rows");
    let found = row(&rows, "V7b ");
    assert!(!found.ok, "{found:?}");
}

/// The one empty card of a space is the empty card that the layout cannot close, so T5 passes it
/// ([empty card](../../../docs/spec/example-model.md#empty-card)).
// contract: verify.empty-card-counts-only-a-closable-card
#[test]
fn the_empty_card_check_accepts_the_empty_card_that_the_layout_cannot_close() {
    let (pair, single) = (tree(false), read_tree(card("a", true), "a", 1));
    let none = |_: &str| 0;
    let mut plane = input(&pair, &none, None, None);
    plane.tree = &single;
    plane.cards = rects(&single);
    let rows = verify::verify(&plane).expect("the rows");
    let found = row(&rows, "T5 ");
    assert!(found.ok && !found.skipped, "{found:?}");
}
