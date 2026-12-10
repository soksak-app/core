// A row of the look titleBar is the title bar of the window (docs/spec/native-surfaces.md#title-bar-height): it moves the window, its items
// take their presses above it, and it keeps the width of the window controls, a length parameter, beyond the start of its padding. The
// page draws a drag layer under the items at the title bar row --chrome-row, mygo drags the window by the row and gpuikit makes the row
// the drag area of the window. chromeBar of menu.json is such a row on every host.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const bar = (look = {}) => ({
  name: "sampleBar",
  family: "menu",
  summary: "a sample title bar",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "height", kind: "length" }, { name: "controls", kind: "length" }, { name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { titleBar: "controls", height: "height", align: "center", padding: ["u-0", "u-4", "u-0", "u-6"], ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-bar", tag: "header" } },
});

const written = (target, index = 0) => {
  const [component] = readSpec({ components: [bar()] }, DECLARATION);
  return writerOf(target, index)(component);
};

test("a title bar drags the window and keeps the window controls beyond its start on every host", () => {
  const factory = written("page");
  assert.match(factory, /dragEl\.className = "sample-bar__drag";/);
  assert.match(factory, /root\.append\(dragEl[,)]/);
  const rules = written("page", 1);
  assert.ok(rules.includes(".sample-bar{position:relative;height:var(--chrome-row);user-select:none;padding-left:calc(var(--u-6) + var(--controls-w))}"), rules);
  assert.ok(rules.includes(".sample-bar__drag{position:absolute;inset:0;z-index:0}"), rules);
  assert.ok(rules.includes(".sample-bar > :not(.sample-bar__drag){position:relative;z-index:1}"), rules);
  const go = written("mygo");
  assert.match(go, /\.DragWindow\(\)/);
  assert.match(go, /\.Padding\(0, [^)]*\), 0, [^)]*\)\+controls\)/);
  assert.match(go, /\.Height\(height\)/);
  const rust = written("gpuikit");
  assert.match(rust, /\.window_control_area\(gpui_kit::WindowControlArea::Drag\)/);
  assert.match(rust, /\.pl\([^\n]*\+ self\.controls\)/);
});

test("a title bar refuses a width of the controls that is no length parameter", () => {
  assert.throws(() => readSpec({ components: [bar({ titleBar: "items" })] }, DECLARATION), /titleBar/);
});

test("every host draws the window title bar from the generated chromeBar", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "chromeBar");
  assert.equal(menu?.look.titleBar, "controls", "menu.json declares no title bar chromeBar");
  assert.ok(read("packages/workbench/components-shell.js").includes("chromeBarElement(doc, {"), "the page draws its bar by hand");
  assert.ok(read("packages/workbench-mygo/src/components_chrome.go").includes("s.chromeBar(c, "), "mygo draws its bar by hand");
  assert.ok(!read("packages/workbench-gpuikit/src/components_chrome.rs").includes("(width, controls_width): (Pixels, Pixels),"), "gpuikit keeps its hand bar");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const parts = inventory.parts ?? inventory.components ?? Object.values(inventory).find(Array.isArray);
  assert.equal(parts.find((part) => part.name === "chromeBar")?.spec, "chromeBar");
});
