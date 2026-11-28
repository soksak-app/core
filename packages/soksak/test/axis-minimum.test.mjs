// The minimum of a card is per axis (docs/spec/groups.md#minimum-size): a split that halves a card below its minimum height is refused,
// while a split of the same card along x, which keeps its height, is taken.
import assert from "node:assert/strict";
import test from "node:test";
import { Soksak } from "../dist/index.js";

test("a split is refused by the minimum of its own axis", () => {
  const grid = new Soksak(undefined, { width: 1200, height: 300, gap: 24, minWidth: 100, minHeight: 200 });
  assert.equal(grid.minWidth, 100);
  assert.equal(grid.minHeight, 200);
  assert.throws(() => grid.split("card", "y"), /below its minimum 100x200$/, "two halves of 138 high are below the minimum height 200");
  assert.ok(grid.split("card", "x"), "two halves of 588 wide keep the minimum width 100 and the height");
});

test("the minimum of each axis is set separately", () => {
  const grid = new Soksak(undefined, { width: 1200, height: 900 });
  grid.minWidth = 700;
  assert.equal(grid.minHeight, 96, "setting the width minimum leaves the height minimum");
  grid.minHeight = 40;
  assert.equal(grid.minWidth, 700);
  assert.equal(grid.minHeight, 40);
});
