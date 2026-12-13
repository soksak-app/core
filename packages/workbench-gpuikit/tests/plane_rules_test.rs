//! The boundary lines that the plane of gpuikit draws at every gap: the solid stretches where cards meet and the virtual stretch of a
//! line across the plane, placed by the setting fullRule under the cards, over them or not at all, and the cut of a stretch at the
//! frames and the headers of the group cards, as page and mygo place them ([drawing](../../../docs/spec/groups.md#drawing)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    cards::{plane_rules, rule_drawn},
    layout::{
        groups::{GroupOptions, GroupTree},
        outline::Rect,
    },
};

/// card returns the stored card id with the one tab `<id>1`.
fn card(id: &str) -> Value {
    json!({"card": id, "data": {"activeId": format!("{id}1"), "tabs": [{"id": format!("{id}1"), "plugin": "notes", "title": id}]}})
}

/// tree returns a and b side by side above c across the plane of 800 by 600 at the seam.
fn tree() -> GroupTree {
    let root = json!({"cut": "y", "kids": [
        {"share": 0.5, "node": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("a")},
            {"share": 0.5, "node": card("b")},
        ]}},
        {"share": 0.5, "node": card("c")},
    ]});
    GroupTree::read(
        &json!({"state": {"root": root}, "leader": "a", "lastCard": 3}),
        &json!({"gap": 0, "minWidth": 100, "width": 800, "height": 600}),
        GroupOptions {
            head: 28.,
            seam: true,
        },
    )
    .expect("the layout of three cards")
}

/// The gap, the head and the size of the plane of the nested group cards, the values of packages/workbench/test/group-drawn.test.mjs.
const GAP: f64 = 12.;
const HEAD: f64 = 30.;
const PAD: f64 = GAP / 2.;
const WIDTH: f64 = 1200.;
const HEIGHT: f64 = 800.;

/// nested returns the plane with the gap GAP: card-6 holds the nested group card-5 of card-1 above card-3, and card-2 beside it;
/// card-4 stands outside every group card at the right.
fn nested() -> GroupTree {
    let root = json!({"cut": "x", "kids": [
        {"share": 2. / 3., "node": {"box": "card-6", "data": {"name": "그룹 1", "leader": "card-5"}, "inner": {"cut": "x", "kids": [
            {"share": 0.5, "node": {"box": "card-5", "data": {"name": "그룹 2", "leader": "card-1"}, "inner": {"cut": "y", "kids": [
                {"share": 0.5, "node": card("card-1")},
                {"share": 0.5, "node": card("card-3")},
            ]}}},
            {"share": 0.5, "node": card("card-2")},
        ]}}},
        {"share": 1. / 3., "node": card("card-4")},
    ]});
    GroupTree::read(
        &json!({"state": {"root": root}, "leader": "card-6", "lastCard": 6}),
        &json!({"gap": GAP, "minWidth": 40, "width": WIDTH, "height": HEIGHT}),
        GroupOptions {
            head: HEAD,
            seam: false,
        },
    )
    .expect("the layout of the nested group cards")
}

/// between tells whether the line of the rule rect, which runs along y, stands between the cards left and right.
fn between(rect: &Rect, left: Rect, right: Rect) -> bool {
    rect.w <= rect.h && rect.x >= left.x + left.w && rect.x + rect.w <= right.x
}

/// The plane draws its rules at a gap too: the rule between card-6 and card-4 stands outside every group card, so it goes on across the
/// padding of the stage at both ends ([values](../../../docs/spec/settings.md#values)).
#[test]
fn a_rule_outside_every_group_card_reaches_into_the_padding_of_the_stage() {
    let tree = nested();
    let (group, beside) = (tree.rect("card-6").unwrap(), tree.rect("card-4").unwrap());
    let outside: Vec<_> = plane_rules(&tree, None, PAD)
        .into_iter()
        .filter(|stretch| !stretch.r#virtual && between(&stretch.rect, group, beside))
        .collect();
    assert_eq!(outside.len(), 1, "one solid rule between card-6 and card-4");
    assert_eq!(
        (outside[0].rect.y, outside[0].rect.h),
        (-PAD, HEIGHT + 2. * PAD)
    );
}

/// A rule inside a group card keeps to the inside of its frame below its header, and reaches into no padding
/// ([drawing](../../../docs/spec/groups.md#drawing)).
#[test]
fn a_rule_inside_a_group_card_stays_in_its_frame_below_its_header() {
    let tree = nested();
    let frame = tree.rect("card-6").unwrap();
    let (inner, beside) = (tree.rect("card-5").unwrap(), tree.rect("card-2").unwrap());
    let inside: Vec<_> = plane_rules(&tree, None, PAD)
        .into_iter()
        .filter(|stretch| between(&stretch.rect, inner, beside))
        .collect();
    assert!(!inside.is_empty(), "the rule between card-5 and card-2");
    for stretch in inside {
        let rect = stretch.rect;
        assert!(
            rect.y >= frame.y + HEAD && rect.y + rect.h <= frame.y + frame.h,
            "{rect:?} leaves the frame {frame:?} of card-6 below its header"
        );
    }
}

/// No rule is drawn while a card is fullscreen.
#[test]
fn a_fullscreen_card_takes_the_rules_away() {
    assert_eq!(plane_rules(&nested(), Some("card-1"), PAD), Vec::new());
}

/// The line between a and b is solid where they meet and virtual across the whole plane, where c crosses it.
#[test]
fn the_plane_draws_the_solid_and_the_virtual_stretches_of_a_line() {
    let stretches = plane_rules(&tree(), None, 0.);
    let solid = stretches
        .iter()
        .filter(|stretch| !stretch.r#virtual)
        .count();
    let crossing: Vec<_> = stretches
        .iter()
        .filter(|stretch| stretch.r#virtual && stretch.rect.w <= stretch.rect.h)
        .collect();
    assert!(solid >= 2, "{solid} solid stretches");
    assert_eq!(crossing.len(), 1, "one virtual stretch of the line x");
    assert_eq!(crossing[0].rect.h, 600.);
}

/// A solid stretch lies under the cards; a virtual stretch lies under them for under, over them for over and nowhere for none.
#[test]
fn the_full_rule_setting_places_the_virtual_stretch() {
    assert!(rule_drawn(false, "over", false));
    assert!(!rule_drawn(false, "under", true));
    assert!(rule_drawn(true, "under", false));
    assert!(!rule_drawn(true, "under", true));
    assert!(rule_drawn(true, "over", true));
    assert!(!rule_drawn(true, "over", false));
    assert!(!rule_drawn(true, "none", false));
    assert!(!rule_drawn(true, "none", true));
}
