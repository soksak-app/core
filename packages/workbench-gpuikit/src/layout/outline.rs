//! The outline of cards ([the outline](../../../../packages/soksak/docs/layout.md#the-outline)): the rectangles grow
//! by `pad`, their union falls into loops, the loops move inward by `inset`, and each corner is an arc of `radius`
//! capped at half the shorter side beside it, or a straight cut where no arc fits.

use std::collections::HashMap;

use soksak_sok::json_write::Finite;

use super::number::fixed;

/// A rectangle in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    /// x, y, w and h as numbers JSON can carry, or the refusal of NaN or Infinity with `<path>.<member>`. A writer of the
    /// rectangle into JSON takes them here; the drawing keeps the f64 fields.
    pub fn finite(&self, path: &str) -> Result<[Finite; 4], String> {
        Ok([
            Finite::at(&format!("{path}.x"), self.x)?,
            Finite::at(&format!("{path}.y"), self.y)?,
            Finite::at(&format!("{path}.w"), self.w)?,
            Finite::at(&format!("{path}.h"), self.h)?,
        ])
    }
}

/// A corner of a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The options of an outline. `radius` is `pad` when it is not given.
#[derive(Clone, Copy, Debug, Default)]
pub struct OutlineOptions {
    pub pad: f64,
    pub radius: Option<f64>,
    pub inset: f64,
}

/// An outline: the path text, its loops, the number of corners and the number of corners cut straight.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub path: String,
    pub loops: Vec<Vec<Point>>,
    pub corners: usize,
    pub sharp: usize,
}

/// The coordinates of the union stand on a grid of hundredths, so the path text, which writes two places, draws
/// the corners that the loops hold.
const GRID: f64 = 100.0;
/// Two edges at most one step of the grid apart are one edge, so the rounding of two edges that meet does not
/// leave a seam between them.
const JOIN: f64 = 1.0 / GRID + 1e-9;
/// A corner whose arc would be narrower than half a point is cut straight.
const SHARP_BELOW: f64 = 0.5;

/// The outline of `rects` with `options`.
pub fn outline(rects: &[Rect], options: OutlineOptions) -> Outline {
    // default: an outline without a radius rounds its corners by its pad.
    let radius = options.radius.unwrap_or(options.pad).max(0.0);
    let grown: Vec<[f64; 4]> = rects
        .iter()
        .map(|rect| {
            [
                snap(rect.x - options.pad),
                snap(rect.y - options.pad),
                snap(rect.x + rect.w + options.pad),
                snap(rect.y + rect.h + options.pad),
            ]
        })
        .filter(|[x0, y0, x1, y1]| x1 > x0 && y1 > y0)
        .collect();
    let loops = union_loops(&grown);
    let mut path = Vec::new();
    let mut corners = 0;
    let mut sharp = 0;
    let mut shown = Vec::new();
    for points in loops {
        let points = inset(&points, options.inset);
        let (text, cut) = rounded_path(&points, radius);
        corners += points.len();
        sharp += cut;
        path.push(text);
        shown.push(points);
    }
    Outline {
        path: path.join(" "),
        loops: shown,
        corners,
        sharp,
    }
}

fn snap(value: f64) -> f64 {
    (value * GRID + 0.5).floor() / GRID
}

/// The coordinates of one axis with each run of coordinates within `JOIN` of its first joined to that first.
fn axis(values: impl Iterator<Item = f64>) -> (Vec<f64>, impl Fn(f64) -> usize) {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_by(f64::total_cmp);
    let mut lines: Vec<f64> = Vec::new();
    let mut index: Vec<(f64, usize)> = Vec::new();
    for value in sorted {
        match lines.last() {
            Some(&last) if value - last <= JOIN => {}
            _ => lines.push(value),
        }
        index.push((value, lines.len() - 1));
    }
    let find = move |value: f64| {
        index
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, line)| *line)
            .expect("a coordinate of the union")
    };
    (lines, find)
}

/// The loops of the union of `rects`, each with the region on its right in window coordinates, starting at its
/// top left corner, in the order of those corners.
fn union_loops(rects: &[[f64; 4]]) -> Vec<Vec<Point>> {
    if rects.is_empty() {
        return Vec::new();
    }
    let (xs, column) = axis(rects.iter().flat_map(|rect| [rect[0], rect[2]]));
    let (ys, row) = axis(rects.iter().flat_map(|rect| [rect[1], rect[3]]));
    let columns = xs.len().saturating_sub(1);
    let rows = ys.len().saturating_sub(1);
    let mut filled = vec![false; columns * rows];
    for rect in rects {
        for j in row(rect[1])..row(rect[3]) {
            for i in column(rect[0])..column(rect[2]) {
                filled[j * columns + i] = true;
            }
        }
    }
    let cell = |i: isize, j: isize| -> bool {
        i >= 0
            && j >= 0
            && (i as usize) < columns
            && (j as usize) < rows
            && filled[j as usize * columns + i as usize]
    };
    // Each edge between a filled and an empty cell, directed so that the filled cell is on its right.
    let mut edges: HashMap<(isize, isize), Vec<(isize, isize)>> = HashMap::new();
    for j in 0..rows as isize {
        for i in 0..columns as isize {
            if !cell(i, j) {
                continue;
            }
            if !cell(i, j - 1) {
                edges.entry((i, j)).or_default().push((i + 1, j));
            }
            if !cell(i + 1, j) {
                edges.entry((i + 1, j)).or_default().push((i + 1, j + 1));
            }
            if !cell(i, j + 1) {
                edges.entry((i + 1, j + 1)).or_default().push((i, j + 1));
            }
            if !cell(i - 1, j) {
                edges.entry((i, j + 1)).or_default().push((i, j));
            }
        }
    }
    let mut loops = Vec::new();
    while let Some(&start) = edges
        .iter()
        .filter(|(_, ends)| !ends.is_empty())
        .map(|(from, _)| from)
        .min_by_key(|(i, j)| (*j, *i))
    {
        let mut vertices = vec![start];
        let mut at = start;
        let mut heading: Option<(isize, isize)> = None;
        loop {
            let ends = edges
                .get_mut(&at)
                .expect("an edge leaves each vertex of a loop");
            // Where two loops touch at one vertex, the loop turns right, so each region keeps its own loop.
            let choice = match heading {
                Some(direction) if ends.len() > 1 => ends
                    .iter()
                    .position(|end| {
                        let out = (end.0 - at.0, end.1 - at.1);
                        direction.0 * out.1 - direction.1 * out.0 > 0
                    })
                    // default: where no end turns right the loop takes the first end.
                    .unwrap_or(0),
                _ => 0,
            };
            let next = ends.remove(choice);
            heading = Some(((next.0 - at.0).signum(), (next.1 - at.1).signum()));
            at = next;
            if at == start {
                break;
            }
            vertices.push(at);
        }
        let corners = turning(&vertices);
        let first = corners
            .iter()
            .enumerate()
            .min_by_key(|(_, (i, j))| (*j, *i))
            .map(|(index, _)| index)
            // default: a loop without corners starts its order at the first corner.
            .unwrap_or(0);
        let mut ordered = corners[first..].to_vec();
        ordered.extend_from_slice(&corners[..first]);
        loops.push(
            ordered
                .into_iter()
                .map(|(i, j)| Point {
                    x: xs[i as usize],
                    y: ys[j as usize],
                })
                .collect(),
        );
    }
    loops
}

/// The vertices of a loop where its direction changes.
fn turning(vertices: &[(isize, isize)]) -> Vec<(isize, isize)> {
    let count = vertices.len();
    (0..count)
        .filter(|&k| {
            let before = vertices[(k + count - 1) % count];
            let at = vertices[k];
            let after = vertices[(k + 1) % count];
            let incoming = ((at.0 - before.0).signum(), (at.1 - before.1).signum());
            let outgoing = ((after.0 - at.0).signum(), (after.1 - at.1).signum());
            incoming != outgoing
        })
        .map(|k| vertices[k])
        .collect()
}

fn direction(from: Point, to: Point) -> Point {
    let length = (to.x - from.x).hypot(to.y - from.y);
    if length == 0.0 {
        return Point { x: 0.0, y: 0.0 };
    }
    Point {
        x: (to.x - from.x) / length,
        y: (to.y - from.y) / length,
    }
}

/// The loop with each edge moved by `amount` toward the region on its right.
fn inset(points: &[Point], amount: f64) -> Vec<Point> {
    if amount == 0.0 {
        return points.to_vec();
    }
    let count = points.len();
    (0..count)
        .map(|k| {
            let before = points[(k + count - 1) % count];
            let at = points[k];
            let after = points[(k + 1) % count];
            let incoming = direction(before, at);
            let outgoing = direction(at, after);
            // The right of a direction (dx, dy) in window coordinates, whose y grows downward, is (-dy, dx).
            Point {
                x: at.x + amount * (-incoming.y - outgoing.y),
                y: at.y + amount * (incoming.x + outgoing.x),
            }
        })
        .collect()
}

/// The path text of one loop and the number of its corners cut straight.
fn rounded_path(points: &[Point], radius: f64) -> (String, usize) {
    let count = points.len();
    let mut text = String::new();
    let mut sharp = 0;
    let point = |p: Point| format!("{} {}", fixed(p.x, 2), fixed(p.y, 2));
    for k in 0..count {
        let before = points[(k + count - 1) % count];
        let at = points[k];
        let after = points[(k + 1) % count];
        let incoming = direction(before, at);
        let outgoing = direction(at, after);
        let side_in = (at.x - before.x).hypot(at.y - before.y);
        let side_out = (after.x - at.x).hypot(after.y - at.y);
        let r = radius.min(side_in / 2.0).min(side_out / 2.0);
        let start = Point {
            x: at.x - incoming.x * r,
            y: at.y - incoming.y * r,
        };
        text.push_str(if k == 0 { "M" } else { "L" });
        text.push_str(&point(start));
        if r < SHARP_BELOW {
            // A straight cut: the line runs from here to the start of the next corner.
            sharp += 1;
            continue;
        }
        let end = Point {
            x: at.x + outgoing.x * r,
            y: at.y + outgoing.y * r,
        };
        let sweep = if incoming.x * outgoing.y - incoming.y * outgoing.x > 0.0 {
            1
        } else {
            0
        };
        text.push_str(&format!(
            "A{} {} 0 0 {} {}",
            fixed(r, 2),
            fixed(r, 2),
            sweep,
            point(end)
        ));
    }
    text.push('Z');
    (text, sharp)
}
