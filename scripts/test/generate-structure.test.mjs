// The structure fields of a look of the components spec (docs/spec/host-parity.md#components-from-one-spec): the padding of four sides,
// the column direction, the grid columns, the border of chosen sides, the widths of a role and the role of a heading or a paragraph. Each
// writer draws a field from the steps of the scale and the theme tokens only: the page by var(), mygo by the steps of the shell and its
// palette, gpuikit by the steps of the frame look and its palette, and the plugin kit by the page rules it copies (F1987).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { outsideScale } from "../component-coverage.mjs";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const page = (component) => write("page", "js")(component);
const css = (component) => write("page", "css")(component);
const go = (component) => write("mygo", "go")(component);
const rust = (component) => write("gpuikit", "rust")(component);
/** The one component of a spec that holds component, as the reader gives it. */
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A row of the family settings whose look is look. */
const row = (look) => ({
  name: "sampleRow",
  family: "settings",
  summary: "a sample row",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
});

/** A text of the family settings whose look is look. */
const text = (look, extra = {}) => ({
  name: "sampleText",
  family: "settings",
  summary: "a sample text",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-text" } },
  ...extra,
});

// ---- padding of four sides -----------------------------------------------------------------------------------------------------------

// padding is the CSS shorthand of one to four space steps, top, right, bottom and left, where u-0 is no space. A row and a text without
// a box take it; the box of a text keeps pad, and a row keeps padX for its two sides only.
test("padding takes one to four space steps or u-0, and refuses another kind, five sides and a second padding", () => {
  assert.deepEqual(read(row({ padding: ["u-6", "u-6", "u-2", "u-6"] })).look.padding, ["u-6", "u-6", "u-2", "u-6"]);
  assert.deepEqual(read(text({ padding: ["u-0", "u-4"], color: "fg" })).look.padding, ["u-0", "u-4"]);
  refused(row({ padding: ["r-1"] }), /the look padding r-1 is no step u- of the scale/);
  refused(row({ padding: ["set-row-pad-y"] }), /the look padding set-row-pad-y is no step u- of the scale/);
  refused(row({ padding: [] }), /the look padding holds one to four sides/);
  refused(row({ padding: ["u-1", "u-1", "u-1", "u-1", "u-1"] }), /the look padding holds one to four sides/);
  refused(row({ padding: ["u-2"], padX: "u-4" }), /the look has both padding and padX/);
  refused(text({ padding: ["u-2"], fill: "bg4", pad: "u-2", radius: "r-1" }), /the look has both padding and the pad of a box/);
});

test("the writers draw the padding of four sides from the space steps", () => {
  const sides = row({ padding: ["u-6", "u-4", "u-0", "u-6"] });
  assert.match(css(sides), /^\.sample-row\{display:flex;padding:var\(--u-6\) var\(--u-4\) 0 var\(--u-6\)\}$/);
  assert.match(go(sides), /\.Padding\(s\.step\("u-6"\), s\.step\("u-4"\), 0, s\.step\("u-6"\)\)/);
  assert.match(rust(sides), /\.pt\(self\.look\.step\("u-6"\)\)\s*\.pr\(self\.look\.step\("u-4"\)\)\s*\.pl\(self\.look\.step\("u-6"\)\)/);
  assert.doesNotMatch(rust(sides), /\.pb\(/, "a side of u-0 draws no padding call");
  // One step is every side, two are the top and bottom then the sides, three the top, the sides and the bottom, as CSS reads them.
  const label = text({ padding: ["u-6", "u-6", "u-2"], color: "muted" });
  assert.match(css(label), /padding:var\(--u-6\) var\(--u-6\) var\(--u-2\)/);
  assert.match(go(label), /ui\.Text\(at, text\)\.Padding\(s\.step\("u-6"\), s\.step\("u-6"\), s\.step\("u-2"\), s\.step\("u-6"\)\)/);
  assert.match(rust(label), /\.pt\(self\.look\.step\("u-6"\)\)\s*\.pr\(self\.look\.step\("u-6"\)\)\s*\.pb\(self\.look\.step\("u-2"\)\)\s*\.pl\(self\.look\.step\("u-6"\)\)/);
});

test("a padding that is no space step is outside the scale", () => {
  assert.deepEqual(outsideScale([{ ...row({ padding: ["u-6", "set-row-pad-x"] }), family: "settings" }]),
    ["settings sampleRow: the look padding set-row-pad-x"]);
  assert.deepEqual(outsideScale([text({ padding: ["u-0", "u-4"] })]), []);
});

// ---- column stack --------------------------------------------------------------------------------------------------------------------

// direction column stacks the items of a row from the top, as a section stacks its title, its description and its box.
test("direction column stacks the items of a row, and the reader refuses another direction", () => {
  const stack = row({ direction: "column", gap: "u-2" });
  assert.equal(read(stack).look.direction, "column");
  refused(row({ direction: "row" }), /the look direction row is not column/);
  assert.match(css(stack), /^\.sample-row\{display:flex;flex-direction:column;gap:var\(--u-2\)\}$/);
  assert.match(go(stack), /ui\.Column\(s\.binder\.Name\(c, name, ""\)\)\.Gap\(s\.step\("u-2"\)\)/);
  assert.doesNotMatch(go(stack), /ui\.Row\(/);
  assert.match(rust(stack), /div\(\)\s*\.flex\(\)\s*\.flex_col\(\)\s*\.gap\(self\.look\.step\("u-2"\)\)/);
});

// ---- grid columns --------------------------------------------------------------------------------------------------------------------

// columns lays the items of a row in one track each: fr takes the rest of the room and may shrink below its content (minmax(0,1fr)),
// auto fits its content, and w-<role> is the width of a role of the scale. A settings row is a label of fr and a control of w-control.
test("columns takes the tracks fr, auto and the widths of the scale, and refuses another track and a column stack", () => {
  assert.deepEqual(read(row({ columns: ["fr", "w-control"] })).look.columns, ["fr", "w-control"]);
  refused(row({ columns: ["u-4"] }), /the look columns track u-4 is not fr, auto or a width w- of the scale/);
  refused(row({ columns: ["w-nothing"] }), /the look columns track w-nothing is not fr, auto or a width w- of the scale/);
  refused(row({ columns: [] }), /the look columns holds no track/);
  refused(row({ columns: ["fr"], direction: "column" }), /the look has both columns and direction column/);
});

test("the writers lay the items of a row in the tracks of its columns", () => {
  const grid = row({ columns: ["fr", "w-control", "auto"], align: "center", gap: "u-8" });
  assert.match(css(grid), /^\.sample-row\{display:grid;grid-template-columns:minmax\(0,1fr\) var\(--w-control\) auto;align-items:center;gap:var\(--u-8\)\}$/);
  assert.match(go(grid), /ui\.Grid\(s\.binder\.Name\(c, name, ""\)\)\.ColumnTracks\(ui\.Fr\(1\), ui\.Fixed\(s\.step\("w-control"\)\), ui\.FitContent\(\)\)/);
  // gpuikit lays one item in each track of a flex row: fr grows and shrinks to no width, a width is fixed and auto fits its content.
  const drawn = rust(grid);
  assert.match(drawn, /0 => div\(\)\.flex_1\(\)\.min_w_0\(\),/);
  assert.match(drawn, /1 => div\(\)\.flex_none\(\)\.w\(self\.look\.step\("w-control"\)\),/);
  assert.match(drawn, /_ => div\(\)\.flex_none\(\),/);
  assert.match(drawn, /\.children\(self\.children\.into_iter\(\)\.enumerate\(\)\.map\(/);
});

test("a track that is no width of the scale is outside the scale", () => {
  assert.deepEqual(outsideScale([row({ columns: ["fr", "set-control-w", "auto", "w-control"] })]),
    ["settings sampleRow: the look columns set-control-w"]);
});
