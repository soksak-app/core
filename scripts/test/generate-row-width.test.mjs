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

test("the render of a row of no element name is one line while its chain fits the chain width of rustfmt", () => {
  const rust = readFileSync(new URL("../../packages/workbench-gpuikit/src/components_settings.rs", import.meta.url), "utf8");
  assert.match(rust, /impl RenderOnce for SettingsPluginList \{\n {4}fn render\(self, _: &mut Window, _: &mut App\) -> impl IntoElement \{\n {8}div\(\)\.flex\(\)\.flex_col\(\)\.w_full\(\)\.children\(self\.children\)\n/);
  assert.match(rust, /impl RenderOnce for SettingsSetNew \{\n {4}fn render\(self, _: &mut Window, _: &mut App\) -> impl IntoElement \{\n {8}div\(\)\.flex\(\)\.items_center\(\)\.children\(self\.children\)\n/);
});
