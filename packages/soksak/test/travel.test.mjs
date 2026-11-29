import assert from "node:assert/strict";
import test from "node:test";

import { Soksak } from "../dist/index.js";
import { assertTiling, H, W } from "./helpers.mjs";

/**
 * A rail is a card that reaches across the plane. It can only stand where no
 * card spans over the boundary, and travelling is a column leaving and a column
 * arriving — never a close and a split, because those rearrange everything else.
 */
const railed = () =>
  new Soksak(
    { root: { cut: "x", kids: [{ share: 0.2, node: { card: "left", fixed: true, width: 180 } }, { share: 0.14999999999999997, node: { card: "rail", fixed: true, width: 190 } }, { share: 0.65, node: { cut: "y", kids: [{ share: 0.5, node: { card: "upper" } }, { share: 0.5, node: { card: "lower" } }] } }] } },
    { width: W, height: H },
  );

test("a rail reaches across the plane, whatever is beside it", () => {
  const grid = railed();
  assert.equal(grid.rect("rail").h, H);
  assertTiling(grid, "a rail standing");
});

test("it can only stand where nothing spans the boundary", () => {
  const grid = railed();
  grid.split("upper", "x");        // a line only the top row breaks on
  const blocked = grid.lines("x").length - 2;
  assert.equal(grid.canInsertAt("x", blocked), false, "lower spans it");
  assert.ok(grid.standings("x").length > 0, "and the full-height ones remain");
  assert.ok(!grid.standings("x").includes(blocked));
});

test("travelling changes no other card's spans and no row boundary", () => {
  const grid = railed();
  const rowsBefore = grid.lines("y");
  const spansBefore = Object.fromEntries(
    grid.cards.filter((c) => c.id !== "rail").map((c) => [c.id, [c.r0, c.r1]]),
  );
  const heightsBefore = Object.fromEntries(
    grid.cards.filter((c) => c.id !== "rail").map((c) => [c.id, grid.rect(c.id).h]),
  );

  assert.equal(grid.moveTo("rail", "x", 3), true, "to the far boundary");

  assert.deepEqual(grid.lines("y"), rowsBefore, "no horizontal line moved");
  for (const [id, span] of Object.entries(spansBefore)) {
    assert.deepEqual([grid.card(id).r0, grid.card(id).r1], span, `${id} kept its rows`);
    assert.equal(grid.rect(id).h, heightsBefore[id], `${id} kept its height`);
  }
  assert.equal(grid.card("rail").width, 190, "and the rail kept its width");
  assert.equal(grid.rect("rail").h, H, "and still reaches across");
  assertTiling(grid, "after travelling");
});

test("travelling between interior boundaries changes no other card's width", () => {
  const grid = railed();
  grid.split("upper", "x");
  grid.split("lower", "x");
  const before = Object.fromEntries(
    grid.cards.filter((c) => c.id !== "rail").map((c) => [c.id, grid.rect(c.id).w]),
  );

  const last = grid.lines("x").length - 1;
  const interior = grid.standings("x").filter((l) => l > 0 && l < last);
  assert.ok(interior.length > 1, "there is more than one boundary to travel between");
  for (const line of [...interior].reverse()) {
    assert.equal(grid.moveTo("rail", "x", line), true, `to ${line}`);
    for (const [id, w] of Object.entries(before)) {
      assert.equal(grid.rect(id).w, w, `${id} after the rail moved to ${line}`);
    }
    assert.equal(grid.rect("rail").w, 190, "and the rail kept its width");
    assertTiling(grid, `rail at ${line}`);
  }
});

test("standing on the plane's border keeps every share and every drawn size", () => {
  const grid = railed();
  grid.split("upper", "x");
  grid.split("lower", "x");
  const xs = () => grid.lines("x");
  // The fraction of the card in the cut that holds it, from the stored tree.
  const share = (id) => {
    const find = (node) => {
      for (const kid of node.kids ?? []) {
        if (kid.node.card === id) return kid.share;
        const found = find(kid.node);
        if (found !== undefined) return found;
      }
      return undefined;
    };
    return find(grid.toJSON().root);
  };
  const before = Object.fromEntries(
    grid.cards.filter((c) => c.id !== "rail").map((c) => [c.id, share(c.id)]),
  );
  const drawn = grid.rect("upper").w + grid.rect("card-1").w;
  // The corridors are costs of the cut, so equal fractions draw equal sizes, at the border as well.
  assert.ok(Math.abs(grid.rect("upper").w - grid.rect("card-1").w) < 1e-9, "equal shares draw equal");

  assert.equal(grid.moveTo("rail", "x", xs().length - 1), true);

  // Every column keeps the share it had, and the cut keeps its corridors, so every column keeps its drawn size.
  for (const [id, span] of Object.entries(before)) {
    assert.ok(Math.abs(share(id) - span) < 1e-9, `${id} kept its share`);
  }
  assert.equal(grid.rect("rail").w, 190);
  assert.ok(Math.abs(grid.rect("upper").w - grid.rect("card-1").w) < 1e-9, "equal shares still draw equal");
  assert.ok(Math.abs(grid.rect("upper").w + grid.rect("card-1").w - drawn) < 1e-9);
  assertTiling(grid, "rail on the border");
});

test("it lands on the boundary it was sent to", () => {
  // to the near boundary: only the left sidebar stands before it
  const near = railed();
  assert.equal(near.moveTo("rail", "x", 1), true);
  const nearRail = near.rect("rail");
  assert.ok(near.rect("left").x + near.rect("left").w < nearRail.x, "left is before it");
  assert.ok(near.rect("upper").x > nearRail.x, "the panes are after it");

  // to the far boundary: everything else stands before it
  const far = railed();
  assert.equal(far.moveTo("rail", "x", 3), true);
  const farRail = far.rect("rail");
  for (const id of ["left", "upper", "lower"]) {
    assert.ok(far.rect(id).x + far.rect(id).w <= farRail.x + 0.01, `${id} is before it`);
  }
  assertTiling(far, "landed at the far boundary");
});

test("a refused travel leaves the arrangement untouched", () => {
  const grid = railed();
  grid.split("upper", "x");
  const blocked = grid.lines("x").length - 2;
  const before = JSON.stringify(grid.toJSON());
  assert.equal(grid.moveTo("rail", "x", blocked), false, "a card spans it");
  assert.equal(JSON.stringify(grid.toJSON()), before);
});

test("a card that does not reach across cannot travel this way", () => {
  const grid = railed();
  assert.equal(grid.moveTo("upper", "x", 1), false, "it stands in one row only");
});

test("standing still is success and changes nothing", () => {
  const grid = railed();
  const before = JSON.stringify(grid.toJSON());
  assert.equal(grid.moveTo("rail", "x", 1), true);
  assert.equal(JSON.stringify(grid.toJSON()), before);
});

test("standings includes the plane's borders", () => {
  // insertAt accepts index 0 and the last index, so standings must list them.
  const grid = new Soksak(undefined, { width: 1200, height: 600 });
  assert.deepEqual(grid.standings("x"), [0, 1], "a single card leaves both borders free");

  const left = new Soksak(undefined, { width: 1200, height: 600 });
  assert.equal(left.insertAt("x", 0, { id: "rail", size: 190 }), "rail");
  assert.equal(left.rect("rail").x, 0, "index 0 places it at the near border");

  const right = new Soksak(undefined, { width: 1200, height: 600 });
  assert.equal(right.insertAt("x", 1, { id: "rail", size: 190 }), "rail");
  assert.ok(
    Math.abs(right.rect("rail").x + right.rect("rail").w - 1200) < 0.01,
    "the last index places it at the far border",
  );
});

test("a travel keeps every card its area and its drawn size", () => {
  // The slot leaves one boundary and arrives at another of the same cut. The kids
  // of the cut keep their fractions and the cut its corridors, so no card gives
  // room to another, the state of a fuzzed case that once left a card no area.
  const state = { root: { cut: "x", kids: [{ share: 0.04997858047175793, node: { card: "rail", fixed: false } }, { share: 0.17328244274809163, node: { card: "left", fixed: true, width: 804.2623836009122 } }, { share: 0.29127711629255637, node: { card: "middle", fixed: false, width: 233 } }, { share: 0.4854618604875941, node: { card: "right", fixed: false } }] } };
  const grid = new Soksak(state, { width: 1117, height: 340, gap: 7, minWidth: 47, minHeight: 47 });
  const widths = () => Object.fromEntries([...grid.rects()].map(([id, r]) => [id, r.w]));
  const before = widths();

  assert.equal(grid.moveTo("rail", "x", 2), true, "the travel goes");
  for (const [id, w] of Object.entries(widths())) assert.ok(Math.abs(w - before[id]) < 1e-9, `${id} is drawn ${w}, was ${before[id]}`);
  for (const [id, r] of grid.rects()) assert.ok(r.w > 0 && r.h > 0, `${id} still has area`);
});

test("canInsertAt refuses a line the axis does not have, and insertAt agrees", () => {
  // `standings` names the lines a rail could stand on and `insertAt` is what
  // takes one. A `canInsertAt` that answers for a line past the end reports a
  // boundary the plane does not have, and `insertAt` then refuses what it
  // promised.
  const grid = new Soksak(undefined, { width: W, height: H });
  grid.split("card", "x");
  const last = grid.lines("x").length - 1;
  assert.equal(grid.canInsertAt("x", last), true, "the far border is one of them");
  for (const line of [-1, last + 1, last + 2, 99]) {
    assert.equal(grid.canInsertAt("x", line), false, `${line} is not a line`);
    assert.equal(grid.insertAt("x", line, { size: 100 }), null, `${line} takes no card`);
  }
  assert.deepEqual(grid.standings("x"), [0, 1, 2], "and standings names only the lines there are");
});

test("a card inserted at a boundary of an even level takes its size from every kid in proportion", () => {
  // ADD(M, kid i, the side toward i + 1): an even level keeps every ratio.
  const grid = new Soksak({ root: { cut: "x", kids: [{ share: 0.5, node: { card: "a" } }, { share: 0.5, node: { card: "b" } }] } }, { width: 1000, height: 600, gap: 0, minWidth: 20, minHeight: 20 });
  assert.equal(grid.insertAt("x", 1, { id: "rail", size: 200 }), "rail");
  assert.deepEqual(["a", "rail", "b"].map((id) => Number(grid.rect(id).w.toFixed(6))), [400, 200, 400]);
});

test("a card inserted at a boundary of an uneven level takes its size from the kid before the boundary", () => {
  // ADD(M, kid i, the side toward i + 1): an uneven level was sized by the person, so only kid i pays.
  const grid = new Soksak({ root: { cut: "x", kids: [{ share: 0.3, node: { card: "a" } }, { share: 0.7, node: { card: "b" } }] } }, { width: 1000, height: 600, gap: 0, minWidth: 20, minHeight: 20 });
  assert.equal(grid.insertAt("x", 1, { id: "rail", size: 200 }), "rail");
  assert.deepEqual(["a", "rail", "b"].map((id) => Number(grid.rect(id).w.toFixed(6))), [100, 200, 700]);
});

test("a card inserted at an edge of the plane takes its size from every kid in proportion", () => {
  // ADD(M, root, side): the root level as a whole pays, so its kids keep their ratios.
  const grid = new Soksak({ root: { cut: "x", kids: [{ share: 0.3, node: { card: "a" } }, { share: 0.7, node: { card: "b" } }] } }, { width: 1000, height: 600, gap: 0, minWidth: 20, minHeight: 20 });
  assert.equal(grid.insertAt("x", 0, { id: "rail", size: 200 }), "rail");
  assert.deepEqual(["rail", "a", "b"].map((id) => Number(grid.rect(id).w.toFixed(6))), [200, 240, 560]);
});

test("a plane whose cards stand at zero width inside the gaps still takes an insert", () => {
  // Cards made in a plane narrower than the gap and widened later stand inside the gaps at zero width. They have no area to
  // lose, so they refuse no insert; the insert gives the new card a width.
  const grid = new Soksak(undefined, { width: 103, height: 45, gap: 40, minWidth: 0, minHeight: 1, snap: "off" });
  grid.splitToward("card", "right");
  grid.resize(1789, 359);
  grid.splitToward("card-1", "left");
  grid.splitToward("card-2", "right");
  assert.equal(grid.setSize("card-3", "x", 902), true);
  grid.splitToward("card-3", "bottom");
  grid.splitToward("card", "right");
  assert.equal(grid.move("card-4", "card-5", "right"), true);
  const flat = [...grid.rects()].filter(([, r]) => r.w === 0).map(([id]) => id);
  assert.deepEqual(flat, ["card", "card-5", "card-2", "card-1"], "four cards stand inside the gaps");
  const rail = grid.insertAt("x", 1, { size: 136 });
  assert.equal(rail, "card-6", "the insert is taken");
  assert.ok(grid.rect(rail).w > 0, `the inserted card has a width, not ${grid.rect(rail).w}`);
});
