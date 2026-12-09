// The width of a row of the spec is fill, a width step w- of the scale or a chrome metric of workbench.json, as the action column of a
// plugin row is set-control-w wide (F1987-8.04). This test spawns nothing: it reads the spec through readSpec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readSpec } from "../generate-components.mjs";

const declaration = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
const row = (width, kind = "row") => [{ name: "probeRow", family: "settings", summary: "a probe row", element: null, role: null,
  params: [{ name: "items", kind: "children" }], parts: { kind, children: "items" }, look: { width }, states: [], behaviors: [],
  targets: { page: { class: "probe-row" } } }];

test("a row takes a chrome metric as its width", () => {
  assert.equal(readSpec({ components: row("set-control-w") }, declaration)[0].look.width, "set-control-w");
});

test("a row refuses a width that is no step, no chrome metric and not fill", () => {
  assert.throws(() => readSpec({ components: row("probe-width") }, declaration), /the look width probe-width is no width step w- of the scale/);
});
