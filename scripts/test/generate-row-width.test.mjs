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
  // The sample column is SettingsAccountList: SettingsPluginList draws the line between its rows by its look between (F1987-50.03).
  assert.match(rust, /impl RenderOnce for SettingsAccountList \{\n {4}fn render\(self, _: &mut Window, _: &mut App\) -> impl IntoElement \{\n {8}div\(\)\.flex\(\)\.flex_col\(\)\.w_full\(\)\.children\(self\.children\)\n/);
  assert.match(rust, /impl RenderOnce for SettingsSetNew \{\n {4}fn render\(self, _: &mut Window, _: &mut App\) -> impl IntoElement \{\n {8}div\(\)\.flex\(\)\.items_center\(\)\.children\(self\.children\)\n/);
});

test("a row of one auto-fill track takes as many columns of its least width as fit, in every host", () => {
  const grid = [{ ...row(undefined)[0], look: { columns: [{ fill: "theme-swatch-min-w" }], gap: "theme-grid-gap" } }];
  assert.deepEqual(readSpec({ components: grid }, declaration)[0].look.columns, [{ fill: "theme-swatch-min-w" }]);
  assert.throws(() => readSpec({ components: [{ ...grid[0], look: { columns: ["fr", { fill: "theme-swatch-min-w" }] } }] }, declaration),
    /the look columns fill is the one track of its grid/);
  assert.throws(() => readSpec({ components: [{ ...grid[0], look: { columns: [{ fill: "probe-width" }] } }] }, declaration),
    /the look columns fill probe-width is no chrome metric/);
  // The string form fill:<metric> is no track: a fill track is the object {fill}.
  assert.throws(() => readSpec({ components: [{ ...grid[0], look: { columns: ["fill:theme-swatch-min-w"] } }] }, declaration),
    /the look columns track fill:theme-swatch-min-w is not fr, auto/);
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  assert.match(read("packages/workbench/settings.css"), /\.set-themes\{display:grid;grid-template-columns:repeat\(auto-fill,minmax\(var\(--theme-swatch-min-w\),1fr\)\)/);
  assert.match(read("packages/workbench-mygo/src/components_settings.go"), /ui\.Grid\(c\)\.ColumnTracks\(ui\.Fr\(1\)\.Min\(s\.metrics\.themeSwatchMinW\)\.AutoFill\(\)\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_settings.rs"), /\.child\(crate::components::AutoFillGrid::new\(\n?\s*self\.children,\n?\s*self\.look\.length\("theme-swatch-min-w"\),\n?\s*self\.look\.length\("theme-grid-gap"\),?\n?\s*\)\)/);
  assert.ok(!read("packages/workbench-gpuikit/src/components_settings.rs").includes("struct SwatchGrid"), "gpuikit keeps SwatchGrid");
});
