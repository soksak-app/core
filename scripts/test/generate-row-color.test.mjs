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
