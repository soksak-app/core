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

// A view frame is the document of a view that a frame of the kit takes over (F1987-71.45): its host element over the window, the body inset
// from the window by the lengths of its place below the head, and for a modal the dim of the window behind it. No workbench draws it, so it
// is of the family frames, whose page files only the kit copies; a frame of another family is refused. The page of a plugin is no part of
// the spec and may style its body and its root, so the rules of the frame are important; its host stands at the order top, the highest
// z-index of the page, over any layer of that page, or at a level of LAYERS. A top that the head measures is set by Place.
const viewFrame = (look) => ({ name: "probeFrame", family: "frames", summary: "a probe frame", element: null, role: null, params: [],
  parts: { kind: "viewFrame", host: "sok-probe-frame" }, look, states: [], behaviors: [], targets: { page: { class: "sok-probe" } } });
const important = (list) => list.map((each) => `${each} !important`).join(";").replace(/[()/]/g, (ch) => `\\${ch}`);

test("a view frame writes its host over the window, the body inset below the head and the dim of a modal", () => {
  const css = write("page", "css")(read(viewFrame({ top: "layer-head-h", side: "u-0", bottom: "u-0", order: "top" })));
  assert.match(css, /^\.sok-probe__host\{position:fixed;display:block;z-index:2147483647;top:0;left:0;right:0\}$/m);
  // The host takes no style that it inherits from the page of the view, so the head draws only the rules of the kit inside it.
  assert.match(css, /^:host\(\.sok-probe__host\)\{all:initial;display:block\}$/m);
  assert.match(css, new RegExp(`^:root\\.sok-probe body\\{${important(["position:fixed", "box-sizing:border-box", "margin:0", "width:auto", "height:auto",
    "top:var(--layer-head-h)", "left:0", "right:0", "bottom:0", "overflow:hidden"])}\\}$`, "m"));
  assert.doesNotMatch(css, /^:root\.sok-probe\{background/m);
  assert.match(write("page", "css")(read(viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "modal" }))), /z-index:200;/);
  const modal = write("page", "css")(read(viewFrame({ top: { measured: "set-card-top" }, side: "set-card-pad-x", bottom: "set-card-pad-x", order: "top",
    head: { top: "set-card-pad-x", side: "set-card-pad-x" }, dim: "scrim-alpha", card: { fill: "bg", border: "edge", corners: ["u-0", "u-0", "set-box-r", "set-box-r"] } })));
  assert.match(modal, /^\.sok-probe__host\{position:fixed;display:block;z-index:2147483647;top:var\(--set-card-pad-x\);left:var\(--set-card-pad-x\);right:var\(--set-card-pad-x\)\}$/m);
  assert.match(modal, /^:root\.sok-probe\{background:rgb\(0 0 0 \/ var\(--scrim-alpha\)\) !important\}$/m);
  assert.match(modal, /top:var\(--sok-probe-top, var\(--set-card-top\)\) !important;/);
  // The card of a modal is the containing block of a fixed element of the page of the view, so the page stays inside the card.
  assert.match(modal, new RegExp(`overflow:hidden !important;${important(["background:var(--bg)", "border:var(--bw) solid var(--edge)", "border-top:0",
    "border-radius:0 0 var(--set-box-r) var(--set-box-r)", "transform:translateZ(0)"])}\\}$`, "m"));
  // Element creates the host of its class; Apply marks the root of the document of the view, and unmarks it when the frame leaves; Place
  // sets the top that the head measures, and clears it for null.
  const js = write("page", "js")(read(viewFrame({ top: { measured: "set-card-top" }, side: "u-0", bottom: "u-0", order: "top" })));
  assert.match(js, /export function probeFrameElement\(doc\) \{\n {2}const el = doc\.createElement\("sok-probe-frame"\);\n {2}el\.className = "sok-probe__host";/);
  assert.match(js, /export function probeFrameApply\(root, on = true\) \{\n {2}root\.classList\.toggle\("sok-probe", on\);/);
  assert.match(js, /export function probeFramePlace\(root, \{ top = null \} = \{\}\) \{\n {2}if \(top === null\) root\.style\.removeProperty\("--sok-probe-top"\);\n {2}else root\.style\.setProperty\("--sok-probe-top", `\$\{top\}px`\);/);
  assert.doesNotMatch(write("page", "js")(read(viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "top" }))), /probeFramePlace/);
  assert.throws(() => read({ ...viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "top" }), family: "menu" }), /a view frame is of the family frames/);
  assert.throws(() => read(viewFrame({ top: "fg", side: "u-0", bottom: "u-0", order: "top" })), /the look top fg is no step u- of the scale and no chrome length/);
  assert.throws(() => read(viewFrame({ top: "u-0", side: "u-0", bottom: "u-0", order: "front" })), /the look order front is not top or one of base, raised/);
});

// The frame of a dialog dims the window and leaves the body to the page of the dialog, which draws its own card (docs/spec/plugins.md#dialogs),
// so a view frame of no top, sides and bottom writes the dim of the marked root and no rule of the body (F1987-71.46).
test("a view frame of no body lengths writes only the dim of its root and its host", () => {
  const css = write("page", "css")(read(viewFrame({ order: "top", dim: "scrim-alpha" })));
  assert.match(css, /^:root\.sok-probe\{background:rgb\(0 0 0 \/ var\(--scrim-alpha\)\) !important\}$/m);
  assert.doesNotMatch(css, / body\{/);
  assert.throws(() => read(viewFrame({ top: "u-0", order: "top", dim: "scrim-alpha" })), /the look of a view frame needs top, side and bottom together/);
  assert.throws(() => read(viewFrame({ order: "top", dim: "scrim-alpha", card: { fill: "bg", border: "edge", corners: ["u-0", "u-0", "u-0", "u-0"] } })),
    /a view frame of no body has no card/);
});

// The theme of a view is the scheme and the theme tokens that the host sends, which a view sets on the root of its document because it
// does not inherit the stylesheet of the main page (F1987-71.47). A part of the kind theme writes the Apply that sets them, so no hand code of
// the kit sets a style of the root; it has no rule and no native writer, and it is of the family frames.
test("a theme part writes the Apply that sets the scheme and the theme tokens on a root", () => {
  const theme = { name: "probeTheme", family: "frames", summary: "the theme of a probe view", element: null, role: null, params: [],
    parts: { kind: "theme" }, look: {}, states: [], behaviors: [], targets: { page: { class: "sok-probe-theme" } } };
  const js = write("page", "js")(read(theme));
  assert.match(js, /export function probeThemeApply\(root, \{ scheme, tokens \}\) \{\n {2}root\.style\.colorScheme = scheme;\n {2}for \(const \[token, value\] of Object\.entries\(tokens\)\) root\.style\.setProperty\(token, value\);\n {2}return root;\n\}/);
  assert.equal(write("page", "css")(read(theme)), "");
  assert.throws(() => read({ ...theme, family: "menu" }), /a theme part is of the family frames/);
  assert.throws(() => read({ ...theme, look: { fill: "bg" } }), /a theme part has no look/);
});
