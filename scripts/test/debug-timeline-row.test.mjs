// The timeline row of the debug view from the spec (F1987-7.19, docs/spec/debug.md): debugTimelineRow of docs/spec/components/debug.json
// is a row of the look align start, so a row text of several lines stands beside its buttons from their top; every workbench draws it in
// its generated block, and the hand row box is gone. The grow, bold and muted rules of the row text belong to debugLine.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const spec = () => JSON.parse(read("docs/spec/components/debug.json")).components;
const inventory = () => JSON.parse(read("docs/spec/component-inventory.json")).parts;
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("the spec names the timeline row a row aligned at its start", () => {
  const row = spec().find((each) => each.name === "debugTimelineRow");
  assert.equal(row.parts.kind, "row");
  assert.equal(row.look.align, "start");
  assert.equal(row.look.gap, "u-4");
  assert.equal(inventory().find((part) => part.name === "debugTimelineRow").spec, "debugTimelineRow");
});

test("the generator refuses a row align that is neither center nor start", () => {
  const row = structuredClone(spec().find((each) => each.name === "debugTimelineRow"));
  row.look.align = "middle";
  assert.throws(() => readSpec({ components: [row] }, DECLARATION), /align middle is not center, start, end or stretch/);
});

test("the page draws the timeline row from the spec", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /generated:begin debugTimelineRow[^\n]*\n\.dbg-card__pick\{display:flex;align-items:flex-start;gap:var\(--u-4\)/);
  assert.doesNotMatch(read("packages/workbench/components-debug.js"), /export function debugPick\(/);
  assert.match(read("packages/workbench/debug-ui.js"), /const pick = debugTimelineRowElement\(document\.createElement\("div"\)\);/);
});

test("mygo draws debugTimelineRow aligned at its start", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /func \(s \*Shell\) debugTimelineRow\(c \*ui\.Context, items func\(\)\) \{\n\tui\.Row\(c\)[^\n]*\.AlignItems\(ui\.Start\)/);
  assert.match(go, /func \(s \*Shell\) drawDebugTimelineRow\([^\n]*\n\ts\.debugTimelineRow\(c, func\(\) \{/);
});

test("gpuikit draws DebugTimelineRow with no hand row box", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugTimelineRow \{/);
  assert.match(rust, /\) -> impl IntoElement \{\n    let color = if row\.context \{ style\.muted \} else \{ style\.fg \};\n    DebugTimelineRow::new\(style\.look\.unframed\(\)\)/);
});
