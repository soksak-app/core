// The rows of the debug view from the spec (F1987-8.63, docs/spec/debug.md): the head of the card, the actions of the list, the action
// columns of a file row, the save row of the timeline and the groups of lines are rows of docs/spec/components/debug.json. A row of the
// look wrap may take no basis, so its items keep their own width; a row takes the look cursor grab and a height of a chrome metric in
// every host. Every workbench draws the five in their generated blocks, and the hand boxes are gone.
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
const part = (name) => structuredClone(spec().find((each) => each.name === name));
const NAMES = ["debugHead", "debugActions", "debugFileActions", "debugSaveRow", "debugRows"];

test("the spec names the five rows of the debug view", () => {
  for (const name of NAMES) {
    assert.equal(part(name)?.parts.kind, "row", name);
    assert.equal(inventory().find((each) => each.name === name).spec, name);
  }
  assert.deepEqual(part("debugActions").look.wrap, {});
  assert.equal(part("debugHead").look.cursor, "grab");
  assert.equal(part("debugHead").look.height, "set-card-head-h");
  assert.deepEqual(part("debugFileActions").look.columns, ["w-action", "w-action", "w-action"]);
  assert.equal(part("debugRows").element, "name");
  assert.equal(part("debugRows").look.direction, "column");
});

test("the generator refuses a cursor other than grab and a wrap basis that is no width step", () => {
  const head = part("debugHead");
  head.look.cursor = "pointer";
  assert.throws(() => readSpec({ components: [head] }, DECLARATION), /the look cursor pointer is not grab/);
  const actions = part("debugActions");
  actions.look.wrap = { basis: "u-4" };
  assert.throws(() => readSpec({ components: [actions] }, DECLARATION), /the look wrap basis u-4 is no width step w- of the scale/);
});

test("the page draws the five rows from the spec", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /generated:begin debugHead[^\n]*\n\.set-card__head\{display:flex;align-items:center;gap:var\(--set-card-head-gap\);flex:0 0 auto;height:var\(--set-card-head-h\);padding:0 var\(--set-card-head-pad-end\) 0 var\(--set-card-head-pad-start\);width:var\(--fill\);border-bottom:var\(--bw\) solid var\(--edge\);cursor:grab\}\n\.set-card__head:active\{cursor:grabbing\}/);
  assert.match(css, /generated:begin debugActions[^\n]*\n\.dbg-card__actions\{display:flex;flex-wrap:wrap;gap:var\(--set-actions-gap\);padding:0 0 var\(--set-actions-margin\) 0\}\n/);
  assert.match(css, /generated:begin debugFileActions[^\n]*\n\.dbg-row__acts\{display:grid;grid-template-columns:var\(--w-action\) var\(--w-action\) var\(--w-action\);gap:var\(--u-4\);flex:0 0 auto\}/);
  assert.match(css, /generated:begin debugSaveRow[^\n]*\n\.dbg-card__save\{display:flex;align-items:center;gap:var\(--u-4\);width:var\(--fill\)\}/);
  assert.match(css, /generated:begin debugRows[^\n]*\n\.dbg-card__rows\{display:flex;flex-direction:column;width:var\(--fill\);font-family:var\(--font-mono\);font-size:var\(--text-small\);line-height:var\(--line-height\);color:var\(--fg\)\}/);
  const js = read("packages/workbench/components-debug.js");
  assert.doesNotMatch(js, /export function debugRowActions\(|export function debugSpacer\(/);
  assert.match(js, /debugHeadElement\(el\.querySelector\("\.set-card__head"\)\)/);
  assert.match(read("packages/workbench/debug-ui.js"), /const acts = debugFileActionsElement\(document\.createElement\("span"\)\);/);
});

test("mygo draws the five rows from the spec", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /func \(s \*Shell\) debugHead\(c \*ui\.Context, items func\(\)\) \{\n\tui\.Row\(c\)[^\n]*\.Height\(s\.metrics\.setCardHeadH\)[^\n]*\.Cursor\(ui\.CursorGrab\)/);
  assert.match(go, /func \(s \*Shell\) debugActions\(c \*ui\.Context, items func\(\)\) \{\n\tui\.Row\(c\)[^\n]*\.Wrap\(\)[^\n]*\.Children\(items\)/);
  assert.match(go, /func \(s \*Shell\) debugFileActions\(c \*ui\.Context, items func\(\)\) \{\n\tui\.Grid\(c\)\.ColumnTracks\(ui\.Fixed\(s\.step\("w-action"\)\)/);
  assert.match(go, /func \(s \*Shell\) debugRows\(c \*ui\.Context, name string, items func\(\)\) \{\n\tui\.Column\(s\.binder\.Name\(c, name, ""\)\)/);
  for (const hand of ["drawDebugHead", "drawDebugActionRow", "drawDebugFileActions", "drawDebugSpacer", "drawDebugGroup"]) {
    assert.doesNotMatch(go, new RegExp(`func \\(s \\*Shell\\) ${hand}\\(`), hand);
  }
});

test("gpuikit draws the five rows from the spec", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  for (const type of ["DebugHead", "DebugActions", "DebugFileActions", "DebugSaveRow", "DebugRows"]) assert.match(rust, new RegExp(`pub struct ${type} \\{`), type);
  assert.match(rust, /\.cursor_grab\(\)/);
  for (const hand of ["debug_head", "debug_actions", "debug_save_row", "debug_group"]) assert.doesNotMatch(rust, new RegExp(`pub fn ${hand}\\(`), hand);
});
