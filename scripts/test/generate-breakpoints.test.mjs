// The breakpoints of a row (F1987-6.88, docs/spec/host-parity.md#components-from-one-spec): below a container width bp-<role> of the
// scale, a row stacks its items or changes its gap, as the head of the room view stacks on a narrow card. The row fills its holder, so
// the width of its box is the width of the holder: the page asks the holder by a container query, mygo reads the box of the row in the
// previous frame and gpuikit measures the row with a canvas into a keyed state. This test runs only the page, mygo and gpuikit writers
// of scripts/generate-components.mjs on sample components and reads the declaration; it starts no process and does not reach the writer
// of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A row of the element name of the family room whose look is look. */
const row = (look, element = "name") => ({
  name: "sampleHead", family: "room", summary: "a sample head", element, role: element === null ? null : "group",
  params: [...(element === null ? [] : [{ name: "name", kind: "element" }]), { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" }, look, states: [], behaviors: [], targets: { page: { class: "sample-head" } },
});
const STACK = { gap: "u-4", breakpoints: [{ below: "bp-row-narrow", look: { gap: "u-2" } }, { below: "bp-row-stack", look: { direction: "column" } }] };

test("the reader takes breakpoints of a bp- step, narrower each, of direction column and a gap", () => {
  assert.doesNotThrow(() => one(row(STACK)));
  assert.throws(() => one(row({ breakpoints: [{ below: "w-menu", look: { gap: "u-2" } }] })), /the look breakpoint w-menu is no step bp- of the scale/);
  assert.throws(() => one(row({ breakpoints: [{ below: "bp-row-stack", look: { gap: "u-2" } }, { below: "bp-row-narrow", look: { gap: "u-1" } }] })),
    /the look breakpoint bp-row-narrow is not narrower than the one before it/);
  assert.throws(() => one(row({ breakpoints: [{ below: "bp-row-stack", look: { radius: "r-1" } }] })), /the look breakpoint bp-row-stack has the unknown field radius/);
  assert.throws(() => one(row({ breakpoints: [{ below: "bp-row-stack", look: { direction: "row" } }] })), /the look breakpoint bp-row-stack direction row is not column/);
  assert.throws(() => one(row({ breakpoints: [{ below: "bp-row-stack", look: { gap: "u-2" } }] }, null)), /a row of breakpoints needs an element name/);
  assert.throws(() => one(row({ columns: ["fr", "auto"], breakpoints: [{ below: "bp-row-stack", look: { gap: "u-2" } }] })), /a row of columns has no breakpoints/);
});

test("the page makes the holder a container and draws each breakpoint in a container query of its width", () => {
  const css = write("page", "css")(one(row(STACK)));
  assert.match(css, /:has\(> \.sample-head\)\{container-type:inline-size\}/);
  assert.match(css, /@container \(width < 480px\)\{\.sample-head\{gap:var\(--u-2\)\}\}/);
  assert.match(css, /@container \(width < 320px\)\{\.sample-head\{flex-direction:column\}\}/);
});

test("mygo reads the box of the row in the previous frame and changes the row before its children", () => {
  const go = write("mygo", "go")(one(row(STACK)));
  assert.match(go, /row := ui\.Row\(/);
  assert.match(go, /width := row\.LayoutBounds\(\)\.W/);
  assert.match(go, /if width > 0 && width < s\.step\("bp-row-narrow"\) \{\n\t\trow\.Gap\(s\.step\("u-2"\)\)\n\t\}/);
  assert.match(go, /if width > 0 && width < s\.step\("bp-row-stack"\) \{\n\t\trow\.Column\(\)\n\t\}/);
  assert.ok(go.indexOf("row.Children(children)") > go.indexOf("bp-row-stack"));
});

test("gpuikit measures the row with a canvas into a state keyed by its element name and draws each breakpoint while it holds", () => {
  const rust = write("gpuikit", "rust")(one(row(STACK)));
  assert.match(rust, /fn render\(self, window: &mut Window, cx: &mut App\)/);
  assert.match(rust, /let measured = window\.use_keyed_state\(\n\s+ElementId::Name\(format!\("\{\}\.width", self\.name\)\.into\(\)\),\n\s+cx,\n\s+\|_, _\| gpui_kit::px\(0\.\),\n\s+\);/);
  assert.match(rust, /let width = \*measured\.read\(cx\);/);
  assert.match(rust, /\.when\(\n\s+width > gpui_kit::px\(0\.\) && width < self\.look\.step\("bp-row-narrow"\),\n\s+\|row\| row\.gap\(self\.look\.step\("u-2"\)\),\n\s+\)/);
  assert.match(rust, /\.when\(\n\s+width > gpui_kit::px\(0\.\) && width < self\.look\.step\("bp-row-stack"\),\n\s+\|row\| row\.flex_col\(\),\n\s+\)/);
  assert.match(rust, /\.relative\(\)\n\s+\.child\(\n\s+gpui_kit::canvas\(\n/);
  assert.match(rust, /measured\.update\(cx, \|width, cx\| \{\n\s+if \*width != bounds\.size\.width \{\n\s+\*width = bounds\.size\.width;\n\s+cx\.notify\(\);/);
  assert.match(rust, /\.absolute\(\)\n\s+\.size_full\(\),\n\s+\)\n\s+\.children\(self\.children\);/);
  assert.doesNotMatch(rust, /let d = declarations\(\);/, "no call reads the declarations");
});
