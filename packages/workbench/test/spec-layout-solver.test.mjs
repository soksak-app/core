// The JavaScript solver of the places of a spec surface against its shared cases (docs/spec/cases/spec-layout-solver.json, F2183): each
// case gives its rects exactly. mygo and gpuikit run the same cases with their solvers. This test spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { solve } from "../spec-layout.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-layout-solver.json", import.meta.url), "utf8"));

for (const each of CASES.cases) {
  test(`page solver: ${each.name}`, () => {
    const rects = solve(each.tree, each.seat, (node) => each.measure[node.id]);
    for (const [id, want] of Object.entries(each.rects)) {
      assert.ok(rects[id] !== undefined, `${id} is not placed`);
      for (const [key, value] of Object.entries(want)) assert.equal(rects[id][key], value, `${id} ${key}`);
    }
  });
}
