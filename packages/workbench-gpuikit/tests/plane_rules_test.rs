//! The boundary lines that the plane of gpuikit draws at the seam: the solid stretches where cards meet and the virtual stretch of a
//! line across the plane, placed by the setting fullRule under the cards, over them or not at all, as page and mygo place them
//! ([drawing](../../../docs/spec/groups.md#drawing)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    cards::{plane_rules, rule_drawn},
    layout::groups::{GroupOptions, GroupTree},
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

/// The line between a and b is solid where they meet and virtual across the whole plane, where c crosses it.
#[test]
fn the_plane_draws_the_solid_and_the_virtual_stretches_of_a_line() {
    let stretches = plane_rules(&tree());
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
