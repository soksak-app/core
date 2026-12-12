// The layout engine built for wasm32 (packages/layout, docs/spec/spec-layout.md, F2183) against the shared solver cases: the page runs
// the module through its plain ABI and gets the rects of each case exactly, the same numbers that the native crate gives
// (packages/layout/tests/solver_cases_test.rs). The module is built by make build-layout-wasm into build/layout; the test refuses to
// pass without it. This test spawns nothing.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { layoutEngine } from "../layout-engine.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-layout-solver.json", import.meta.url), "utf8"));
const MODULE = new URL("../../../build/layout/soksak_layout.wasm", import.meta.url);

/** The measure of a case as the engine reads it: [w, h] by the id of each leaf. */
const measureOf = (each) => Object.fromEntries(Object.entries(each.measure).map(([id, size]) => [id, [size.w, size.h]]));

test("the wasm layout engine gives the rects of each solver case exactly", async () => {
  assert.ok(existsSync(MODULE), "build/layout/soksak_layout.wasm is not built: run make build-layout-wasm");
  const engine = await layoutEngine(readFileSync(MODULE));
  const failures = [];
  for (const each of CASES.cases) {
    const answer = engine.solve({ tree: each.tree, seat: each.seat, measure: measureOf(each) });
    if (answer.error !== undefined) {
      failures.push(`${each.name}: ${answer.error}`);
      continue;
    }
    for (const [id, want] of Object.entries(each.rects)) {
      const rect = answer.rects[id];
      if (rect === undefined) {
        failures.push(`${each.name}: ${id} is not placed`);
        continue;
      }
      // The engine computes in f32; a case value is exact in f32, so the value of the case after f32 is the expected bits.
      for (const [key, value] of Object.entries(want)) if (rect[key] !== Math.fround(value)) failures.push(`${each.name}: ${id} ${key} = ${rect[key]}, want ${value}`);
    }
  }
  assert.deepEqual(failures, []);
});

test("the wasm layout engine refuses a node that is no layout with its id", async () => {
  assert.ok(existsSync(MODULE), "build/layout/soksak_layout.wasm is not built: run make build-layout-wasm");
  const engine = await layoutEngine(readFileSync(MODULE));
  const answer = engine.solve({ tree: { id: "root", axis: "diagonal", width: "content", height: "content" }, seat: { w: 10, h: 10 }, measure: {} });
  assert.match(answer.error, /root: axis diagonal is not row or column/);
});
