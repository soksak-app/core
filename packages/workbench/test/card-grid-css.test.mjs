// Verifies the flex styles that state the sizes of the card grid (packages/card-grid/css/grid-css.mjs) by numbers counted by hand.
import test from "node:test";
import assert from "node:assert/strict";
import { gridStyles } from "../../card-grid/css/grid-css.mjs";

const least = { width: 126, height: 96 };
const card = (id, given = {}) => ({ card: id, ...given });
const row = (...kids) => ({ cut: "x", id: "row", kids: kids.map(([share, node]) => ({ share, node })) });
const styles = (tree, heads = {}) => gridStyles(tree, { u: 12, heads, least }).children.map(({ style }) => [style["flex-grow"], style["flex-shrink"], style["flex-basis"], style["min-width"]]);

test("shares alone grow from nothing with no least size", () => {
  assert.deepEqual(styles(row([0.25, card("a")], [0.75, card("b")])), [[25, 0, 0, 0], [75, 0, 0, 0]]);
});

test("beside a px size the kids of a share hold one least card together", () => {
  assert.deepEqual(styles(row([0.25, card("a")], [0.25, card("b")], [0.5, card("c", { width: 200 })])), [[25, 0, 0, 63], [25, 0, 0, 63], [0, 1e6, 200, 0]]);
});

test("px sizes alone grow in their proportion, and a fixed card shrinks last", () => {
  assert.deepEqual(styles(row([0.5, card("a", { width: 200 })], [0.5, card("b", { width: 300 })])), [[200, 1e6, 200, 0], [300, 1e6, 300, 0]]);
  assert.deepEqual(styles(row([0.5, card("a", { width: 200 })], [0.5, card("b", { width: 300, fixed: true })])), [[200, 1e6, 200, 126], [0, 1, 300, 0]]);
});

test("a group card starts from its frames and is at least the costs inside it", () => {
  const group = { box: "g", inner: row([0.5, card("a")], [0.5, card("b")]) };
  // Two frames of 12 and one gap of 12 inside.
  assert.deepEqual(styles(row([0.5, group], [0.5, card("c")]), { g: 40 }), [[50, 0, 24, 36], [50, 0, 0, 0]]);
});
