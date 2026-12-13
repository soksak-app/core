import assert from "node:assert/strict";
import test from "node:test";

import { boxDifferences, comparePlacements, differencesOf, parseArguments, reportOf, surfaceNames } from "../compare-spec-layout.mjs";

const placement = ({ measure = [10, 16], w = 100, drawnW = w } = {}) => ({
  input: { drawn: [{ kind: "Text", path: "0", props: { text: "a" } }], seat: { w: 100, h: 50 }, lengths: { "--bw": 1 }, measure: { 0: measure }, heights: {} },
  answer: { rects: { "": { x: 0, y: 0, w: 100, h: 50 }, 0: { x: 0, y: 0, w, h: 16 } } },
  drawn: { 0: [0, 0, drawnW, 16] },
});

test("numbers are equal as f32 and a key that one side lacks is a difference", () => {
  assert.deepEqual(differencesOf({ a: 0.1 }, { a: Math.fround(0.1) }), []);
  assert.deepEqual(differencesOf({ a: [1, 2] }, { a: [1, 2.5], b: 1 }), [{ path: "a 1", want: 2, got: 2.5 }, { path: "b", want: undefined, got: 1 }]);
});

test("equal placements have no difference", () => {
  assert.deepEqual(comparePlacements({ tauriv2: { s: placement() }, mygo: { s: placement() } }, "tauriv2"), []);
});

test("the first level that differs is the cause that the report names", () => {
  const found = comparePlacements({ tauriv2: { s: placement() }, mygo: { s: placement({ measure: [11, 16], w: 101 }) } }, "tauriv2");
  assert.deepEqual(found.map(({ level, host, path }) => [level, host, path]), [["measure", "mygo", "0 0"], ["answer", "mygo", "rects 0 w"]]);
  assert.equal(reportOf(found), "mygo s: measure differs (1)\n  0 0: want 10, got 11");
});

test("a drawn box is compared with the answer of its own host, the reference too", () => {
  const found = comparePlacements({ tauriv2: { s: placement({ drawnW: 99 }) }, mygo: { s: placement() } }, "tauriv2");
  assert.deepEqual(found, [{ level: "boxes", surface: "s", host: "tauriv2", path: "0 2", want: 100, got: 99 }]);
});

test("a placed path without a drawn box is a difference", () => {
  assert.deepEqual(boxDifferences({ ...placement(), drawn: {} }, "mygo"), [{ path: "0", want: [0, 0, 100, 16], got: undefined }]);
});

test("the box of a page host is the rect of the engine on the 1/64 grid of the web view, and the box of another host the rect itself", () => {
  const placed = (w) => ({ ...placement({ w: 10.01 }), drawn: { 0: [0, 0, w, 16] } });
  assert.deepEqual(boxDifferences(placed(10), "tauriv2"), []);
  assert.equal(boxDifferences(placed(10), "gpuikit").length, 1);
  assert.deepEqual(boxDifferences(placed(Math.fround(10.01)), "gpuikit"), []);
});

test("a surface that one host does not place and a refusal of the engine are differences", () => {
  const refused = { ...placement(), answer: { error: "0: the leaf has no measure" }, drawn: {} };
  const found = comparePlacements({ tauriv2: { s: placement(), t: placement() }, mygo: { s: refused } }, "tauriv2");
  assert.equal(found[0].level, "surfaces");
  assert.equal(found[0].surface, "t");
  assert.ok(found.some(({ level, path, got }) => level === "answer" && path === "error" && got === "0: the leaf has no measure"));
});

test("a tab is named by its plugin and a section by its id, since a tab id differs between applications", () => {
  const names = surfaceNames({ cards: [{ tabs: [{ tab: "tab-x", plugin: "room" }, { tab: "tab-y", plugin: "room" }] }] },
    [{ surface: "tab-x", sections: [{ id: "room.members", surfaceId: "tab-x:members" }] }]);
  assert.deepEqual([...names], [["tab-x", "tab room #1"], ["tab-y", "tab room #2"], ["tab-x:members", "section room.members of tab room #1"]]);
});

test("the command line takes three arguments per host and refuses an unknown one", () => {
  assert.equal(parseArguments(["mygo", "c", "a"]).reference, "mygo");
  assert.throws(() => parseArguments(["mygo", "c"]), /three arguments/);
  assert.throws(() => parseArguments(["other", "c", "a"]), /unknown host other/);
  assert.throws(() => parseArguments(["--reference", "gpuikit", "mygo", "c", "a"]), /not compared/);
});
