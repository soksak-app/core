// The parts of a theme swatch (F1987-40, docs/spec/settings.md#theme): a row takes the colors of a color parameter for its background and
// its border, which the caller gives per instance, as a swatch draws the colors of its theme; a border may be a chrome metric wide; a
// radius of a chrome share rounds the row by that share of its side; and a button of children may stack them in a column, its slot
// before its text, as the preview of a swatch stands over its name.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A row of the family settings in the colors of its color parameters fill and edge. */
const sampleRow = (look = {}) => ({
  name: "sampleCell",
  family: "settings",
  summary: "a sample cell",
  element: null,
  role: null,
  params: [{ name: "fill", kind: "color" }, { name: "edge", kind: "color" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { background: "fill", border: { sides: ["top", "right", "bottom", "left"], color: "edge" }, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-cell" } },
});

/** A radio of the family settings that stacks the parts of its slot over its label. */
const sampleSwatch = (look = {}) => ({
  name: "sampleSwatch",
  family: "settings",
  summary: "a sample swatch",
  element: "name",
  role: "radio",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "item", kind: "item" }, { name: "checked", kind: "flag" },
    { name: "children", kind: "children" }],
  parts: { kind: "button", text: "label", children: [{ kind: "slot", children: "children" }, { kind: "text", text: "label", look: { size: "set-text-xs" } }] },
  look: { direction: "column", gap: "theme-swatch-gap", color: "fg2", ...look },
  states: [{ state: "checked", look: { background: "acc-soft" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-swatch" } },
});

test("a row draws the colors of its color parameters, which its caller gives, on every host", () => {
  const component = readOne(sampleRow());
  const factory = writerOf("page")(component);
  assert.match(factory, /export function sampleCellApply\(root, \{ fill = "", edge = "" \} = \{\}\)/, factory);
  assert.match(factory, /root\.style\.setProperty\("--sample-cell-fill", fill\)/, factory);
  const rules = writerOf("page", 1)(component);
  assert.match(rules, /background:var\(--sample-cell-fill\)/, rules);
  assert.match(rules, /border:var\(--bw\) solid var\(--sample-cell-edge\)/, rules);
  const go = writerOf("mygo")(component);
  assert.match(go, /func \(s \*Shell\) sampleCell\(c \*ui\.Context, fill, edge ui\.Color, children func\(\)\)/, go);
  assert.match(go, /\.Background\(fill\)/, go);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /fill: gpui_kit::Rgba,/, rust);
  assert.match(rust, /pub fn new\(fill: gpui_kit::Rgba, edge: gpui_kit::Rgba, look: FrameLook\)/, rust);
  assert.match(rust, /\.bg\(self\.fill\)/, rust);
});

test("a border of a row may be a chrome metric wide", () => {
  const component = readOne(sampleRow({ border: { sides: ["top", "right", "bottom", "left"], color: "edge", width: "theme-box-border" } }));
  assert.match(writerOf("page", 1)(component), /border:var\(--theme-box-border\) solid var\(--sample-cell-edge\)/);
  assert.match(writerOf("mygo")(component), /BorderWidth\(float32\(s\.options\.Declared\.ChromeNumber\("theme-box-border", "px"\)\)/);
  assert.match(writerOf("gpuikit")(component), /\.border_t\(self\.look\.length\("theme-box-border"\)\)/);
  assert.throws(() => readOne(sampleRow({ border: { sides: ["top"], color: "edge", width: "nothing" } })), /the look border width nothing is no chrome metric/);
});

test("a radius of a chrome share rounds a row of one width and height by that share of its side", () => {
  const component = readOne(sampleRow({ width: "theme-dot", height: "theme-dot", radius: "circle" }));
  assert.match(writerOf("page", 1)(component), /border-radius:var\(--circle\)/);
  assert.match(writerOf("mygo")(component), /\.Radius\(float32\(s\.options\.Declared\.ChromeNumber\("theme-dot", "px"\)\) \* 50 \/ 100\)/);
  assert.match(writerOf("gpuikit")(component), /\.rounded\(self\.look\.length\("theme-dot"\) \* 0\.5\)/);
  assert.throws(() => readOne(sampleRow({ radius: "circle" })), /the look radius circle is a share, which needs one chrome width and height/);
});

test("a button of children may stack them in a column, its slot first across its width", () => {
  const component = readOne(sampleSwatch());
  const rules = writerOf("page", 1)(component);
  assert.match(rules, /button\.sample-swatch\{[^}]*flex-direction:column/, rules);
  assert.match(rules, /\.sample-swatch__children\{display:flex;flex-direction:column;align-self:stretch\}/, rules);
  const factory = writerOf("page")(component);
  assert.ok(factory.indexOf("childrenEl") < factory.indexOf("labelEl"), factory);
  const go = writerOf("mygo")(component);
  assert.match(go, /\.Column\(\)/, go);
  assert.match(go, /ui\.Column\(c\)\.FillWidth\(\)\.Children\(children\)/, go);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /\.flex_col\(\)/, rust);
  assert.match(rust, /\.gap\(self\.look\.length\("theme-swatch-gap"\)\)/, rust);
  assert.match(rust, /\.child\(div\(\)\.w_full\(\)\.flex\(\)\.flex_col\(\)\.children\(self\.children\)\)/, rust);
  // A row button keeps its slot last.
  assert.throws(() => readOne(sampleSwatch({ direction: undefined })), /the slot child is the last child/);
  assert.throws(() => readOne(sampleSwatch({ direction: "row" })), /the look direction row is not column/);
});
