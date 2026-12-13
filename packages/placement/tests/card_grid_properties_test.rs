//! What holds for every card grid, over random trees of a fixed seed: each cut covers its room, each box its frame, no length is below zero,
//! the same input gives the same bytes, and the device pixels change no size that a later run reads.

use serde_json::{Value, json};
use soksak_placement::answer_json;
use soksak_placement::grid::{Grid, Plan, Rect, sizes};

const SEED: u64 = 2190;
const TREES: usize = 4000;
/// The rounding of sums of a few hundred lengths of thousands of points.
const NEAR: f64 = 1e-6;

/// The splitmix64 generator: a stored seed gives the same trees on every machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, count: u64) -> u64 {
        self.next() % count
    }
}

/// A random tree: cuts turn at each depth, some cards keep a px size, and some nodes stand in a box with a head.
fn tree(
    random: &mut Random,
    depth: u32,
    axis: usize,
    ids: &mut u32,
    heads: &mut Value,
    px: bool,
) -> Value {
    *ids += 1;
    let id = *ids;
    if depth > 0 && random.below(5) == 0 {
        heads[format!("g{id}")] = json!(28);
        let inner = tree(random, depth - 1, axis, ids, heads, px);
        return json!({"box": format!("g{id}"), "inner": inner});
    }
    if depth == 0 || random.below(4) == 0 {
        let mut card = json!({"card": format!("c{id}")});
        if px && random.below(3) == 0 {
            card[["width", "height"][random.below(2) as usize]] = json!(random.below(700));
            card["fixed"] = json!(random.below(3) == 0);
        }
        return card;
    }
    let kids: Vec<Value> = (0..2 + random.below(3))
        .map(|_| {
            let share = (1 + random.below(100)) as f64 / 100.0;
            json!({"share": share, "node": tree(random, depth - 1, 1 - axis, ids, heads, px)})
        })
        .collect();
    let cut = ["x", "y"][axis];
    json!({"cut": cut, "kids": kids})
}

/// The random grids: planes from nothing to a large window, gaps from 0 to 32.
fn grids() -> Vec<Value> {
    let mut random = Random(SEED);
    (0..TREES)
        .map(|index| {
            let [width, height] = [[1600, 1000], [900, 600], [200, 150], [20, 5], [0, 0]][index % 5];
            let (mut ids, mut heads) = (0, json!({}));
            let axis = random.below(2) as usize;
            let tree = tree(&mut random, 3, axis, &mut ids, &mut heads, index % 2 == 0);
            json!({"tree": tree, "width": width, "height": height, "gap": random.below(33), "least": {"width": 126, "height": 96}, "heads": heads, "frames": "corridor"})
        })
        .collect()
}

fn plan(grid: &Value) -> Plan {
    sizes(&serde_json::from_value::<Grid>(grid.clone()).expect("a grid")).expect("a plan")
}

/// The rect that a node takes, and what is wrong inside it.
fn covered(node: &Value, plan: &Plan, wrong: &mut Vec<String>) -> Rect {
    if let Some(id) = node["card"].as_str() {
        return plan.cards.iter().find(|card| card.id == id).expect(id).rect;
    }
    if let Some(id) = node["box"].as_str() {
        let (outer, inner) = (plan.boxes[id], covered(&node["inner"], plan, wrong));
        let [side, bottom] = plan.corridor;
        // A box lower than its head or its frame holds an inner node of no size, so only one with room has its whole frame.
        let wanted = [
            outer.x + side,
            outer.y + 28.0,
            outer.x + outer.w - side,
            outer.y + outer.h - bottom,
        ];
        let found = [inner.x, inner.y, inner.x + inner.w, inner.y + inner.h];
        for axis in 0..2 {
            let room = wanted[axis + 2] - wanted[axis];
            if room >= 0.0
                && [axis, axis + 2]
                    .iter()
                    .any(|&i| (wanted[i] - found[i]).abs() > NEAR)
            {
                wrong.push(format!("{id} holds {found:?} and not {wanted:?}"));
            }
        }
        return outer;
    }
    let along = usize::from(node["cut"] == "y");
    let kids: Vec<Rect> = node["kids"]
        .as_array()
        .expect("kids")
        .iter()
        .map(|kid| covered(&kid["node"], plan, wrong))
        .collect();
    let span = |rect: &Rect, axis: usize| {
        if axis == 0 {
            (rect.x, rect.x + rect.w)
        } else {
            (rect.y, rect.y + rect.h)
        }
    };
    for pair in kids.windows(2) {
        let gap = span(&pair[1], along).0 - span(&pair[0], along).1;
        // Kids that end at one place hold no room for a gap; the last of them ends where the cut ends.
        if (gap - plan.corridor[along]).abs() > NEAR {
            wrong.push(format!("a gap is {gap} and not {}", plan.corridor[along]));
        }
        let (one, two) = (span(&pair[0], 1 - along), span(&pair[1], 1 - along));
        if (one.0 - two.0).abs() > NEAR || (one.1 - two.1).abs() > NEAR {
            wrong.push(format!(
                "kids of one cut stand at {one:?} and {two:?} across it"
            ));
        }
    }
    let (first, last) = (kids[0], kids[kids.len() - 1]);
    Rect {
        x: first.x,
        y: first.y,
        w: last.x + last.w - first.x,
        h: last.y + last.h - first.y,
    }
}

#[test]
fn every_card_grid_covers_its_plane() {
    let mut failed = Vec::new();
    for (index, grid) in grids().iter().enumerate() {
        let plan = plan(grid);
        let mut wrong = Vec::new();
        for (id, rect) in plan
            .cards
            .iter()
            .map(|card| (&card.id, card.rect))
            .chain(plan.boxes.iter().map(|(id, rect)| (id, *rect)))
        {
            if ![rect.x, rect.y, rect.w, rect.h]
                .iter()
                .all(|px| px.is_finite())
                || rect.w < 0.0
                || rect.h < 0.0
            {
                wrong.push(format!("{id} is {rect:?}"));
            }
        }
        let whole = covered(&grid["tree"], &plan, &mut wrong);
        let (width, height) = (
            grid["width"].as_f64().unwrap(),
            grid["height"].as_f64().unwrap(),
        );
        if whole.x.abs() > NEAR
            || whole.y.abs() > NEAR
            || (whole.w - width).abs() > NEAR
            || (whole.h - height).abs() > NEAR
        {
            wrong.push(format!("the tree covers {whole:?} of {width} x {height}"));
        }
        if !wrong.is_empty() {
            failed.push(format!("tree {index} {grid}:\n  {}", wrong.join("\n  ")));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {TREES} trees:\n{}",
        failed.len(),
        failed[..failed.len().min(3)].join("\n")
    );
}

#[test]
fn a_card_grid_gives_the_same_bytes_again() {
    for grid in grids() {
        let mut first = grid.clone();
        first["run"] = json!("sizes");
        let mut other = first.clone();
        other["width"] = json!(first["width"].as_f64().unwrap() / 2.0);
        let bytes = answer_json(first.to_string().as_bytes());
        answer_json(other.to_string().as_bytes());
        assert_eq!(answer_json(first.to_string().as_bytes()), bytes);
    }
}

/// The shares of a tree of shares alone replaced by the lengths that they gave.
fn solved(node: &mut Value, plan: &Plan) {
    let along = usize::from(node["cut"] == "y");
    for kid in node["kids"].as_array_mut().into_iter().flatten() {
        let rect = covered(&kid["node"], plan, &mut Vec::new());
        kid["share"] = json!(if along == 0 { rect.w } else { rect.h });
        solved(&mut kid["node"], plan);
    }
}

#[test]
fn the_lengths_of_a_card_grid_as_its_shares_give_the_same_grid() {
    let mut ran = 0;
    for grid in grids().iter().filter(|grid| grid["heads"] == json!({})) {
        let first = plan(grid);
        // A card of no length is no share, and a px size keeps its length whatever its share.
        if grid["tree"].to_string().contains("\"fixed\"")
            || first
                .cards
                .iter()
                .any(|card| card.rect.w <= NEAR || card.rect.h <= NEAR)
        {
            continue;
        }
        let mut again = grid.clone();
        solved(&mut again["tree"], &first);
        for (one, two) in first.cards.iter().zip(&plan(&again).cards) {
            assert!(
                [
                    one.rect.x - two.rect.x,
                    one.rect.y - two.rect.y,
                    one.rect.w - two.rect.w,
                    one.rect.h - two.rect.h
                ]
                .iter()
                .all(|px| px.abs() < NEAR),
                "{one:?} {two:?}"
            );
        }
        ran += 1;
    }
    assert!(ran > 200, "only {ran} trees");
}

#[test]
fn the_device_pixels_hold_every_edge_inside_the_plane() {
    for grid in grids() {
        for scale in [1.0, 1.25, 2.0] {
            let (width, height) = (
                grid["width"].as_f64().unwrap(),
                grid["height"].as_f64().unwrap(),
            );
            let (x, y) = (200.3, 68.7);
            let lines = json!({"rules": [], "dividers": []});
            let request = json!({"run": "on-pixels", "plan": plan(&grid), "lines": lines, "pixels": {"x": x, "y": y, "width": width, "height": height, "scale": scale}});
            let answer: Value =
                serde_json::from_slice(&answer_json(request.to_string().as_bytes())).unwrap();
            assert_eq!(answer.get("error"), None, "{answer}");
            for card in answer["plan"]["cards"].as_array().unwrap() {
                for (origin, at, size, extent) in [(x, "x", "w", width), (y, "y", "h", height)] {
                    let (from, length) = (card[at].as_f64().unwrap(), card[size].as_f64().unwrap());
                    assert!(length >= 0.0, "{card}");
                    for edge in [from, from + length] {
                        let pixel = (origin + edge) * scale;
                        assert!((pixel - pixel.round()).abs() < NEAR, "{card} at {scale}");
                        // A plane narrower than a device pixel holds no pixel line, and its cards stand at the next one.
                        assert!(
                            extent < 1.0 || (edge > -NEAR && edge < extent + NEAR),
                            "{card} at {scale} of {extent}"
                        );
                    }
                }
            }
        }
    }
}
