// The text color of a row and the shrink of a part (docs/spec/host-parity.md#components-from-one-spec, F1987-13). A row may name the
// color of the texts inside it as a theme token, which each host gives its items by inheritance: the page by color, mygo by TextColor of
// the row, gpuikit by text_color of the div. A row or a text may shrink below its content in width, height or both, as min-width:0 and
// min-height:0 do on the page; mygo and gpuikit draw the same least sizes of zero.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const css = (component) => write("page", "css")(component);
const go = (component) => write("mygo", "go")(component);
const rust = (component) => write("gpuikit", "rust")(component);
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A row of the family settings whose look is look. */
const row = (look, extra = {}) => ({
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
  ...extra,
});

/** A text of the family settings whose look is look. */
const text = (look) => ({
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
});

// ---- the color of a row --------------------------------------------------------------------------------------------------------------

test("a row takes a theme token as the color of its texts and refuses another value", () => {
  assert.equal(read(row({ color: "muted" })).look.color, "muted");
  refused(row({ color: "#888" }), /the look color #888 of a row is no theme token/);
  refused(row({ color: { alpha: "alpha-50", of: "fg" } }), /the look color of a row is no theme token/);
  refused(row({ color: "tone" }, { params: [{ name: "name", kind: "element" }, { name: "children", kind: "children" }, { name: "tone", kind: "color" }] }),
    /the look color tone of a row is no theme token/);
  refused(row({ color: "muted", text: { color: "fg" } }), /the look has both color and text color/);
});

test("each host gives the items of a row the color of the row", () => {
  const muted = read(row({ color: "muted" }));
  assert.match(css(muted), /^\.sample-row\{display:flex;color:var\(--muted\)\}$/m);
  assert.match(go(muted), /ui\.Row\(s\.binder\.Name\(c, name, ""\)\)[^\n]*\.TextColor\(s\.palette\.Muted\)/);
  assert.match(rust(muted), /\.text_color\(p\.muted\)/);
  assert.match(rust(muted), /let p = self\.look\.palette;/);
});

// ---- the shrink of a part ------------------------------------------------------------------------------------------------------------

test("a row and a text take shrink width, height or both and refuse another value and a least width", () => {
  assert.equal(read(row({ shrink: "both" })).look.shrink, "both");
  assert.equal(read(text({ color: "fg", shrink: "width" })).look.shrink, "width");
  refused(row({ shrink: true }), /the look shrink true is not width, height or both/);
  refused(row({ shrink: "width", minWidth: "w-label" }), /the look has both shrink width and minWidth/);
  refused(row({ shrink: "both", grow: true }), /a row of grow shrinks already/);
});

test("each host draws the least size zero of a part that shrinks", () => {
  const both = read(row({ shrink: "both" }));
  assert.match(css(both), /^\.sample-row\{display:flex;min-width:0;min-height:0\}$/m);
  assert.match(go(both), /\.MinWidth\(0\)\.MinHeight\(0\)/);
  assert.match(rust(both), /\.min_w_0\(\)\s*\.min_h_0\(\)/);
  const height = read(row({ shrink: "height", direction: "column" }));
  assert.match(css(height), /min-height:0/);
  assert.doesNotMatch(css(height), /min-width/);
  assert.match(go(height), /\.MinHeight\(0\)/);
  assert.doesNotMatch(go(height), /\.MinWidth\(/);
  assert.match(rust(height), /\.min_h_0\(\)/);
  assert.doesNotMatch(rust(height), /\.min_w_0\(\)/);
  const label = read(text({ color: "fg", shrink: "width" }));
  assert.match(css(label), /\.sample-text\{[^}]*min-width:0/);
  assert.match(go(label), /\.MinWidth\(0\)/);
  assert.match(rust(label), /\.min_w_0\(\)/);
});
