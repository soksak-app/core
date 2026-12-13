// The layout engine built for wasm32 (packages/layout, docs/spec/spec-layout.md, F2183) against the shared solver and drawn cases: the page runs
// the module through its plain ABI and gets the rects of each case exactly, the same numbers that the native crate gives
// (packages/layout/tests/solver_cases_test.rs). The test builds the module with cargo (scripts/layout-wasm.mjs), which builds nothing when
// it is current, so a clean checkout passes. This test spawns cargo.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";
import { layoutEngine } from "../layout-engine.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-layout-solver.json", import.meta.url), "utf8"));
const DRAWN = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-layout-drawn.json", import.meta.url), "utf8"));
const MODULE = layoutWasm();

/** The failures of an answer against the rects of a case: each value of the case after f32 is the expected bits. */
const failuresOf = (name, answer, rects) => {
  if (answer.error !== undefined) return [`${name}: ${answer.error}`];
  const failures = [];
  for (const [id, want] of Object.entries(rects)) {
    const rect = answer.rects[id];
    if (rect === undefined) failures.push(`${name}: ${id} is not placed`);
    else for (const [key, value] of Object.entries(want)) if (rect[key] !== Math.fround(value)) failures.push(`${name}: ${id} ${key} = ${rect[key]}, want ${value}`);
  }
  return failures;
};

/** The measure of a case as the engine reads it: [w, h] by the id of each leaf. */
const measureOf = (each) => Object.fromEntries(Object.entries(each.measure).map(([id, size]) => [id, [size.w, size.h]]));

test("the wasm layout engine gives the rects of each solver case exactly", async () => {
  const engine = await layoutEngine(readFileSync(MODULE));
  const failures = CASES.cases.flatMap((each) => failuresOf(each.name, engine.solve({ tree: each.tree, seat: each.seat, measure: measureOf(each) }), each.rects));
  assert.deepEqual(failures, []);
});

/** The answer of the engine on a drawn case; a case of no heights gives none. */
const solveDrawn = (engine, { drawn, seat, measure, heights = {} }) => engine.solve({ drawn, seat, lengths: DRAWN.lengths, measure, heights });

test("the wasm layout engine places the drawn tree of each drawn case exactly", async () => {
  const engine = await layoutEngine(readFileSync(MODULE));
  const failures = DRAWN.cases.flatMap((each) =>
    failuresOf(each.name, solveDrawn(engine, each), each.rects),
  );
  assert.deepEqual(failures, []);
  for (const each of DRAWN.cases) {
    // default: an answer that asks for nothing holds no ask.
    if (each.ask !== undefined) assert.deepEqual(solveDrawn(engine, each).ask ?? {}, each.ask, each.name);
  }
});

test("the wasm layout engine refuses a node that is no layout with its id", async () => {
  const engine = await layoutEngine(readFileSync(MODULE));
  const answer = engine.solve({ tree: { id: "root", axis: "diagonal", width: "content", height: "content" }, seat: { w: 10, h: 10 }, measure: {} });
  assert.match(answer.error, /root: axis diagonal is not row or column/);
});
