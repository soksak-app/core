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
  assert.doesNotThrow(() => one(row({ breakpoints: [{ below: "bp-row-stack", look: { gap: "u-2" } }] }, null)), "a row of no element name measures its own box");
  assert.throws(() => one(row({ columns: ["fr", "auto"], breakpoints: [{ below: "bp-row-stack", look: { gap: "u-2" } }] })), /a row of columns has no breakpoints/);
});

// A row that shrinks to fit has the width of its items, which a breakpoint changes, so it would ask its own width (F1987-6.89).
test("the reader refuses a row of breakpoints that shrinks to fit", () => {
  const stack = STACK.breakpoints;
  assert.throws(() => one(row({ fixed: true, breakpoints: stack })), /a row of breakpoints fills its holder and is not fixed/);
  assert.throws(() => one(row({ alignSelf: "center", breakpoints: stack })), /a row of breakpoints fills its holder and takes no alignSelf center/);
  assert.doesNotThrow(() => one(row({ alignSelf: "stretch", breakpoints: stack })));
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
  // The narrowest range draws first and takes the looks of every wider breakpoint too, so one range draws at a time.
  assert.match(go, /if width > 0 && width < s\.step\("bp-row-stack"\) \{\n\t\trow\.Column\(\)\.Gap\(s\.step\("u-2"\)\)\n\t\} else if width > 0 && width < s\.step\("bp-row-narrow"\) \{\n\t\trow\.Gap\(s\.step\("u-2"\)\)\n\t\}/);
  assert.ok(go.indexOf("row.Children(children)") > go.indexOf("bp-row-stack"));
});

// The build reads the box of the previous frame, so a crossing must ask for the next frame on the event (F1987-6.89).
test("mygo asks the context for a frame when the drawn width crosses a breakpoint, and for none on the same side", () => {
  const go = write("mygo", "go")(one(row(STACK)));
  assert.match(go, /row\.Draw\(func\(_ \*ui\.Painter, box ui\.Rect\) \{\n\t\tfor _, step := range \[\]float32\{s\.step\("bp-row-narrow"\), s\.step\("bp-row-stack"\)\} \{/);
  assert.match(go, /\t\t\tif \(width > 0 && width < step\) != \(box\.W > 0 && box\.W < step\) \{\n\t\t\t\tc\.Invalidate\(\)\n\t\t\t\treturn\n\t\t\t\}/);
  assert.ok(go.indexOf("row.Draw(") < go.indexOf("row.Children(children)"));
});

// gpuikit keeps how many breakpoints the width is below and notifies only when that count changes, so no width renders the view in a
// loop (F1987-6.89).
test("gpuikit counts the breakpoints below the measured width and renders again only on a crossing", () => {
  const rust = write("gpuikit", "rust")(one(row(STACK)));
  assert.match(rust, /fn render\(self, window: &mut Window, cx: &mut App\)/);
  assert.match(rust, /let steps = \[\n\s+self\.look\.step\("bp-row-narrow"\),\n\s+self\.look\.step\("bp-row-stack"\),\n\s+\];/);
  assert.match(rust, /let measured = window\.use_keyed_state\(\n\s+ElementId::Name\(format!\("\{\}\.below", self\.name\)\.into\(\)\),\n\s+cx,\n\s+\|_, _\| 0,\n\s+\);/);
  assert.match(rust, /let below = \*measured\.read\(cx\);/);
  assert.match(rust, /\.when\(below == 2, \|row\| row\.flex_col\(\)\)\n\s+\.when\(below == 2, \|row\| row\.gap\(self\.look\.step\("u-2"\)\)\)/);
  assert.match(rust, /\.when\(below == 1, \|row\| row\.gap\(self\.look\.step\("u-2"\)\)\)/);
  assert.match(rust, /\.relative\(\)\n\s+\.child\(\n\s+gpui_kit::canvas\(\n/);
  assert.match(rust, /let next = steps\n\s+\.iter\(\)\n\s+\.filter\(\|step\| width > gpui_kit::px\(0\.\) && width < \*\*step\)\n\s+\.count\(\);/);
  assert.match(rust, /measured\.update\(cx, \|below, cx\| \{\n\s+if \*below != next \{\n\s+\*below = next;\n\s+cx\.notify\(\);/);
  assert.match(rust, /\.absolute\(\)\n\s+\.size_full\(\),\n\s+\)\n\s+\.children\(self\.children\);/);
  assert.doesNotMatch(rust, /let d = declarations\(\);/, "no call reads the declarations");
  const one_ = write("gpuikit", "rust")(one(row({ breakpoints: [STACK.breakpoints[1]] })));
  assert.match(one_, /let steps = \[self\.look\.step\("bp-row-stack"\)\];/);
});
