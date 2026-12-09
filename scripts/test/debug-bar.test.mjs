// The bar and the choice row of the debug view from the spec (F1987-7.16, docs/spec/debug.md): the bar of a shown file, a state file and
// the timeline is debugBar of docs/spec/components/debug.json, a row of the looks sticky and minHeight, and the choice of the compared
// state file stands in debugChoiceRow; every workbench draws them in their generated blocks, and the hand bar and choice row are gone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const spec = () => JSON.parse(read("docs/spec/components/debug.json")).components;
const inventory = () => JSON.parse(read("docs/spec/component-inventory.json")).parts;

test("the spec names the sticky bar and the choice row", () => {
  const bar = spec().find((each) => each.name === "debugBar");
  assert.equal(bar.parts.kind, "row");
  assert.equal(bar.look.sticky, true);
  assert.equal(bar.look.minHeight, "dbg-row-h");
  assert.equal(bar.look.gap, "dbg-bar-gap");
  assert.deepEqual(bar.look.padding, ["u-2", "u-0", "u-8", "u-0"]);
  const choice = spec().find((each) => each.name === "debugChoiceRow");
  assert.equal(choice.parts.kind, "row");
  for (const name of ["debugBar", "debugChoiceRow"]) assert.equal(inventory().find((part) => part.name === name).spec, name);
});

test("the page draws the bar and the choice row from the spec", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /generated:begin debugBar[^\n]*\n\.dbg-card__bar\{[^}]*position:sticky;top:0;z-index:1;min-height:var\(--dbg-row-h\)/);
  assert.match(css, /generated:begin debugChoiceRow[^\n]*\n\.dbg-card__choice\{/);
  const js = read("packages/workbench/components-debug.js");
  assert.match(js, /debugBarElement\(bar\)/);
  assert.match(js, /debugChoiceRowElement\(el\.querySelector\("\.dbg-card__choice"\)\)/);
});

test("mygo draws debugBar and debugChoiceRow", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  const bar = /func \(s \*Shell\) debugBar\(c \*ui\.Context, items func\(\)\) \{\n\tui\.Row\(c\)([^\n]*)/.exec(go)?.[1] ?? "";
  for (const call of [".Sticky().Top(0)", ".MinHeight(s.metrics.dbgRowH)"]) assert.ok(bar.includes(call), `${call} in ${bar}`);
  assert.match(go, /func \(s \*Shell\) debugChoiceRow\(c \*ui\.Context, items func\(\)\) \{/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawDebug(Bar|ChoiceRow)\(/);
  assert.match(read("packages/workbench-mygo/src/shell.go"), /read\("dbg-row-h", &m\.dbgRowH\)/);
  const screen = read("packages/workbench-mygo/src/debug_screen.go");
  assert.equal(screen.match(/s\.debugBar\(c, func\(\) \{/g)?.length, 3);
  assert.match(screen, /s\.debugChoiceRow\(c, func\(\) \{/);
});

test("gpuikit draws DebugBar and DebugChoiceRow with no hand wrapper", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugBar \{/);
  assert.match(rust, /\.min_h\(self\.look\.length\("dbg-row-h"\)\)/);
  assert.match(rust, /pub struct DebugChoiceRow \{/);
  assert.doesNotMatch(rust, /pub fn debug_(bar|choice_row)\(/);
  assert.doesNotMatch(rust, /flex_1\(\)\.min_w_0\(\)\.child\(field\)/);
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.equal(screens.match(/DebugBar::new\(/g)?.length, 3);
  assert.match(screens, /DebugChoiceRow::new\(/);
});
