// A part that no workbench places draws nothing by hand, so it is not a part drawn by hand (F1987-24, docs/spec/component-inventory.json):
// statusWorkItem is drawn on the canvas only. The test reads the coverage function with an inventory of one part and spawns nothing.
import assert from "node:assert/strict";
import test from "node:test";
import { coverage } from "../component-coverage.mjs";

test("a part that no workbench places is not drawn by hand", () => {
  const inventory = { parts: [{ name: "canvasOnly", family: "status", spec: null, page: [], mygo: [], gpuikit: [] }] };
  const [state] = coverage(inventory, () => "");
  assert.equal(state.fromSpec, true);
});
