// The look properties of the frames of a view (F1987-71.41): the head of a layer and the frame of a modal, which the plugin kit draws in the
// document of a view (docs/spec/components/frames.json), take a radius of each corner, the cursor of a gesture that their caller binds, a
// pointer that does not pick text and does not scroll, and the shown or contents display of a slot. Each is a row of LOOK_PROPERTIES, so a
// field drawn on the page is drawn on mygo and gpuikit by the same row. The test runs only the writers of scripts/generate-components.mjs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
// A row of the family controls, which every host draws, so the writers of mygo and gpuikit write it too.
const row = (look) => ({ name: "probeRow", family: "controls", summary: "a probe row", element: null, role: null,
  params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look, states: [], behaviors: [],
  targets: { page: { class: "probe-row" } } });
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const css = (look) => write("page", "css")(read(row(look)));

test("a row takes a radius of each corner, which every host draws", () => {
  const look = { corners: ["set-box-r", "set-box-r", "u-0", "u-0"] };
  assert.match(css(look), /border-radius:var\(--set-box-r\) var\(--set-box-r\) 0 0/);
  assert.match(write("mygo", "go")(read(row(look))), /\.Radius\(s\.metrics\.setBoxR, s\.metrics\.setBoxR, 0, 0\)/);
  const rust = write("gpuikit", "rust")(read(row(look)));
  assert.match(rust, /\.rounded_tl\(self\.look\.length\("set-box-r"\)\)\s*\.rounded_tr\(self\.look\.length\("set-box-r"\)\)/);
  assert.doesNotMatch(rust, /rounded_br|rounded_bl/);
  assert.throws(() => read(row({ corners: ["set-box-r"] })), /the look corners holds four corners/);
  assert.throws(() => read(row({ corners: ["fg", "u-0", "u-0", "u-0"] })), /the look corners fg is no step r- or u-0 of the scale and no chrome metric/);
  assert.throws(() => read(row({ corners: ["u-0", "u-0", "u-0", "u-0"], radius: "set-r" })), /the look has both radius and corners/);
});

test("a row takes the cursor of the gesture that its caller binds, the grab of a drag, a move and each resize", () => {
  for (const cursor of ["grab", "move", "ns-resize", "ew-resize", "nesw-resize", "nwse-resize"]) {
    assert.match(css({ gesture: cursor }), new RegExp(`cursor:${cursor}`));
  }
  assert.throws(() => read(row({ gesture: "wait" })), /the look gesture wait is not one of grab, move, ns-resize, ew-resize, nesw-resize, nwse-resize/);
});

test("a row of the look drag takes no text selection and no touch scroll, so its caller follows the pointer", () => {
  assert.match(css({ drag: true }), /user-select:none;touch-action:none/);
  assert.throws(() => read(row({ drag: "yes" })), /the look drag is not true/);
});

test("a row of the look contents draws no box of its own, so its items stand in the row of its holder", () => {
  assert.match(css({ contents: true }), /^\.probe-row\{display:contents\}/);
  assert.throws(() => read(row({ contents: true, gap: "u-2" })), /a row of the look contents draws no box and takes no gap/);
});

// A placed row of a choice gives each value its place and its gesture, as each edge of a layer stands at its side and shows the cursor of
// the resize that it drags (F1987-71.42).
test("a modifier of a row gives its value the cursor of its gesture on every host", () => {
  const edge = { ...row({}), params: [{ name: "children", kind: "children" }, { name: "edge", kind: "choice", values: ["n", "e"], default: "n" }],
    modifiers: [{ modifier: "edge", value: "n", look: { gesture: "ns-resize" } }, { modifier: "edge", value: "e", look: { gesture: "ew-resize" } }] };
  const component = read(edge);
  const page = write("page", "css")(component);
  assert.match(page, /\.probe-row\[data-edge="n"\]\{cursor:ns-resize\}/);
  assert.match(page, /\.probe-row\[data-edge="e"\]\{cursor:ew-resize\}/);
  assert.match(write("mygo", "go")(component), /if edge == "n" \{\s*row\.Cursor\(ui\.CursorResizeNS\)/);
  assert.match(write("gpuikit", "rust")(component), /\.when\(&\*self\.edge == "e", \|row\| row\.cursor_ew_resize\(\)\)/);
  assert.throws(() => read({ ...edge, modifiers: [{ modifier: "edge", value: "n", look: { gesture: "wait" } }] }), /the look gesture wait is not one of/);
});

// A view frame is the document of a view that a frame of the kit takes over (F1987-71.45): its host element over the window at the level
// modal, the body inset from the window by the lengths of its place below the head, and for a modal the dim of the window behind it.
// No workbench draws it, so it is of the family frames, whose page files only the kit copies; a frame of another family is refused.
const viewFrame = (look) => ({ name: "probeFrame", family: "frames", summary: "a probe frame", element: null, role: null, params: [],
  parts: { kind: "viewFrame", host: "sok-probe-frame" }, look, states: [], behaviors: [], targets: { page: { class: "sok-probe" } } });

test("a view frame writes its host over the window, the body inset below the head and the dim of a modal", () => {
  const css = write("page", "css")(read(viewFrame({ top: "layer-head-h", side: "u-0", bottom: "u-0", order: "modal" })));
  assert.match(css, /^sok-probe-frame\{position:fixed;display:block;z-index:200;top:0;left:0;right:0\}$/m);
  assert.match(css, /^:root\.sok-probe body\{position:fixed;box-sizing:border-box;margin:0;width:auto;height:auto;top:var\(--layer-head-h\);left:0;right:0;bottom:0;overflow:hidden\}$/m);
  assert.doesNotMatch(css, /^:root\.sok-probe\{background/m);
  const modal = write("page", "css")(read(viewFrame({ top: "set-card-top", side: "u-8", bottom: "u-8", order: "modal", dim: "scrim-alpha",
    card: { fill: "bg", border: "edge", corners: ["u-0", "u-0", "set-box-r", "set-box-r"] } })));
  assert.match(modal, /^:root\.sok-probe\{background:rgb\(0 0 0 \/ var\(--scrim-alpha\)\)\}$/m);
  // The card of a modal is the containing block of a fixed element of the page of the view, so the page stays inside the card.
  assert.match(modal, /left:var\(--u-8\);right:var\(--u-8\);bottom:var\(--u-8\);overflow:hidden;background:var\(--bg\);border:var\(--bw\) solid var\(--edge\);border-top:0;border-radius:0 0 var\(--set-box-r\) var\(--set-box-r\);transform:translateZ\(0\)\}$/m);
  // Apply marks the root of the document of the view, and unmarks it when the frame leaves, so the body of a tab is the body again.
  const js = write("page", "js")(read(viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "modal" })));
  assert.match(js, /export function probeFrameElement\(doc\) \{\n {2}return doc\.createElement\("sok-probe-frame"\);/);
  assert.match(js, /export function probeFrameApply\(root, on = true\) \{\n {2}root\.classList\.toggle\("sok-probe", on\);/);
  assert.throws(() => read({ ...viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "modal" }), family: "menu" }), /a view frame is of the family frames/);
  assert.throws(() => read(viewFrame({ top: "fg", side: "u-0", bottom: "u-0", order: "modal" })), /the look top fg is no step u- of the scale and no chrome length/);
});
