// The selects of the debug view are the select of the component set (F1987-7.06, docs/spec/debug.md#state): the choice of the compared state
// file and the channel, level and layer of the timeline filter are controlsSelect of docs/spec/components/controls.json in every workbench,
// so no workbench draws the plain select of the browser any more and the plain controls of workbench.json declare no select.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const INVENTORY = JSON.parse(read("docs/spec/component-inventory.json"));
const part = (name) => INVENTORY.parts.find((entry) => entry.name === name);
const places = (entry, host) => (entry[host] ?? []).map(({ file, symbol }) => `${file} ${symbol}`);

test("the compare and filter selects of the debug view are controlsSelect of the spec in the inventory, and the plain select is gone", () => {
  for (const name of ["debugCompare", "debugFilterSelect"]) {
    const entry = part(name);
    assert.equal(entry.spec, "controlsSelect", name);
    assert.deepEqual(places(entry, "page"), ["packages/workbench/components-form.js formSelect"], name);
    assert.deepEqual(places(entry, "mygo"), ["packages/workbench-mygo/src/components_controls.go controlsSelect"], name);
    assert.deepEqual(places(entry, "gpuikit"), ["packages/workbench-gpuikit/src/components_controls.rs ControlsSelect"], name);
  }
  assert.equal(part("controlsPlainSelect"), undefined);
});

test("the page draws the debug selects with formSelect, and a press in the card copy presses the same element of the page card", () => {
  const components = read("packages/workbench/components-debug.js");
  assert.doesNotMatch(components, /export function debugSelect\(|export function debugOption\(|<select/);
  const view = read("packages/workbench/debug-ui.js");
  assert.match(view, /formSelect\(document,/);
  assert.doesNotMatch(view, /debugSelect|debugOption|tagName === "SELECT"/);
  // The options are the elements core.debug.option and carry the key of their box, so a press in the copy finds them in the page card.
  assert.match(view, /item\.dataset\.expose = "core\.debug\.option"/);
  // The copy that the host draws runs no listener: answer presses the element of the key in the page card, which opens the list or chooses.
  assert.match(view, /pressed\.click\(\);/);
});

test("mygo draws the debug selects with controlsSelect, and PlainControls holds no select", () => {
  const screen = read("packages/workbench-mygo/src/debug_screen.go");
  assert.equal(screen.match(/s\.controlsSelect\(c, /g)?.length, 2);
  assert.match(screen, /"core\.debug\.option"/);
  const debug = read("packages/workbench-mygo/src/components_debug.go");
  assert.doesNotMatch(debug, /func \(s \*Shell\) drawDebugCompare\(|func \(s \*Shell\) drawDebugFilterSelect\(|debugWithout/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_settings.go"), /func \(p PlainControls\) drawSelect\(/);
  const controls = read("packages/workbench-mygo/src/components_controls.go");
  const plain = controls.slice(controls.indexOf("type PlainControls struct {"), controls.indexOf("// plainControls reads the look"));
  assert.doesNotMatch(plain, /Select|Arrows|Panel|Halo|Muted/);
});

test("gpuikit draws the debug selects with ControlsSelect, their options under core.debug.option", () => {
  const debug = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.doesNotMatch(debug, /pub fn debug_compare\(|pub fn debug_filter_select\(/);
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.equal(screens.match(/ControlsSelect::new\(/g)?.length, 2);
  assert.equal(screens.match(/"core\.debug\.option"/g)?.length, 2);
});

test("the plain controls declare no select, and the exposure declares the options of the debug selects", () => {
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  assert.deepEqual(Object.keys(declaration.plainControls).filter((name) => name.startsWith("select-")), []);
  const exposure = JSON.parse(read("packages/workbench/exposure.json"));
  const option = exposure.exposes.element.find((entry) => entry.name === "core.debug.option");
  assert.equal(option?.many, true);
});
