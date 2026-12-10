// The box of a toast (F1987-7.50, docs/spec/host-parity.md#components-from-one-spec): a row may grow to the room that its siblings leave,
// cast a declared shadow, clip the absolute part that it holds, take the height of a chrome metric and return its element to the caller
// that places it. The box of a toast in the card and the deck forms, the line of the line form in inverted colors, the body of a toast and
// the row of its actions are components of docs/spec/components/toast.json that the page, mygo and gpuikit draw
// (docs/spec/notifications.md#toasts).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** A placed row of the family toast that grows, casts the shadow toast-shadow and clips what it holds. */
const sampleBox = (look = {}, parts = {}) => ({
  name: "sampleBox",
  family: "toast",
  summary: "a sample box",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", placed: true, ...parts },
  look: { gap: "toast-gap", align: "start", height: "toast-line-h", radius: "toast-line-h", grow: true, shadow: "toast-shadow", clip: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-box" } },
});

/** The components that the reader gives for component, or the message of its error, so a refusal fails by assertion. */
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
/** The text that a writer gives for component, or the message of its error, so a writer that cannot draw it fails by assertion. */
const written = (target, component, index = 0) => {
  try {
    return writerOf(target, index)(component);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};
const refused = (component, pattern) => {
  const out = readOne(component);
  assert.equal(typeof out, "string", `the reader took ${JSON.stringify(component.look)}`);
  assert.match(out, pattern);
};

test("the reader takes a row that grows, casts a declared shadow, clips and is placed, and refuses the rest", () => {
  const out = readOne(sampleBox());
  assert.ok(Array.isArray(out), out);
  refused(sampleBox({ grow: 1 }), /the look grow is not true/);
  refused(sampleBox({ grow: true, fixed: true }), /the look has both grow and fixed/);
  refused(sampleBox({ clip: "yes" }), /the look clip is not true/);
  refused(sampleBox({ shadow: "toast-gap" }), /the look shadow toast-gap names no declared shadow/);
  refused(sampleBox({}, { placed: false }), /the part placed is not true/);
});

test("the page grows the row, casts the shadow, clips and takes the height of its chrome metric", () => {
  const rules = written("page", sampleBox(), 1);
  for (const declaration of ["flex:1 1 0", "min-width:0", "position:relative", "overflow:hidden", "height:var(--toast-line-h)",
    "border-radius:var(--toast-line-h)", "box-shadow:0 var(--toast-shadow-y) var(--toast-shadow-blur) rgb(0 0 0 / var(--toast-shadow-opacity))"]) {
    assert.ok(rules.includes(declaration), `the rules lack ${declaration}:\n${rules}`);
  }
});

// A row whose page target names a tag creates its element from the document it is given, so a page caller draws no element of its own
// (F1987 notice view): the factory takes doc, not the element to fill. Apply gives the class of the row to an element that the caller
// holds (F1987-36.08).
test("a row with a page tag creates its element from the document, and the reader takes the tag", () => {
  const tagged = { ...sampleBox(), targets: { page: { class: "sample-box", tag: "div" } } };
  assert.ok(Array.isArray(readOne(tagged)), readOne(tagged));
  const factory = written("page", tagged, 0);
  assert.ok(factory.includes("export function sampleBoxElement(doc) {"), factory);
  assert.ok(factory.includes('  return sampleBoxApply(doc.createElement("div"));'), factory);
  assert.ok(factory.includes("export function sampleBoxApply(root) {"), factory);
  assert.ok(factory.includes('  root.className = "sample-box";'), factory);
  assert.ok(factory.includes("  return root;"), factory);
});

test("mygo returns the placed row, which grows, casts the shadow, clips and takes its height", () => {
  const method = written("mygo", sampleBox());
  assert.ok(method.includes("func (s *Shell) sampleBox(c *ui.Context, children func()) ui.Element {"), method);
  assert.ok(method.includes("\treturn ui.Row(c).Height(s.metrics.toastLineH).Grow(1).Basis(0).MinWidth(0).MinHeight(0)"), method);
  assert.ok(method.includes('.Radius(s.metrics.toastLineH).Shadow(0, s.metrics.toastShadowY, s.metrics.toastShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("toast-shadow-opacity", "")))).Clip().Children(children)'), method);
  // A row that its caller does not place draws its items and returns nothing, as before.
  const unplaced = written("mygo", sampleBox({}, { placed: undefined }));
  assert.ok(unplaced.includes("func (s *Shell) sampleBox(c *ui.Context, children func()) {"), unplaced);
});

test("gpuikit grows the row, clips it, takes its height and its chrome radius and casts the shadow", () => {
  const component = written("gpuikit", sampleBox());
  for (const call of [".flex_grow(1.)", ".flex_basis(gpui_kit::px(0.))", ".min_w_0()", ".min_h_0()", ".relative()", ".overflow_hidden()", '.h(self.look.length("toast-line-h"))', '.rounded(self.look.length("toast-line-h"))',
    ".shadow(vec![gpui_kit::BoxShadow {", 'color: gpui_kit::black().opacity(d.number("toast-shadow-opacity")),',
    'offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("toast-shadow-y")),', 'blur_radius: self.look.length("toast-shadow-blur"),']) {
    assert.ok(component.includes(call), `the component lacks ${call}:\n${component}`);
  }
});

const toastSpec = () => Object.fromEntries(JSON.parse(read("docs/spec/components/toast.json")).components.map((component) => [component.name, component]));

test("the box, the line, the body and the action row of a toast are components of toast.json, and the line is inverted", () => {
  const spec = toastSpec();
  for (const name of ["toastBox", "toastLine", "toastBody", "toastActionRow"]) assert.equal(spec[name]?.parts.kind, "row", `toast.json lacks the row ${name}`);
  const box = spec.toastBox.look;
  assert.deepEqual([box.background, box.text?.color, box.border?.color, box.radius, box.shadow, box.clip], ["card", "fg", "edge", "r-1", "toast-shadow", true]);
  assert.deepEqual(box.padding, ["toast-pad-top", "toast-pad-right", "toast-pad-bottom", "toast-pad-x"]);
  const line = spec.toastLine.look;
  // The line form is one line of inverted colors (docs/spec/notifications.md#toasts): fg fills it, and its text is bg.
  assert.deepEqual([line.background, line.text?.color, line.border?.color, line.height, line.radius, line.align], ["fg", "bg", "fg", "toast-line-h", "toast-line-h", "center"]);
  assert.equal(spec.toastBody.look.direction, "column");
  assert.equal(spec.toastBody.look.grow, true);
  assert.deepEqual(spec.toastActionRow.look.padding, ["toast-gap", "u-0", "u-0", "u-0"]);
  assert.ok(Object.hasOwn(DECLARATION.chrome, "toast-shadow-y") && !Object.hasOwn(DECLARATION.chrome, "toast-shadow"), "toast-shadow is no declared shadow");
});

test("the page, mygo and gpuikit draw the box, the line, the body and the action row of a toast by the spec", () => {
  const view = read("packages/workbench/notice-view.js");
  for (const factory of ["toastBoxElement", "toastLineElement", "toastBodyElement", "toastActionRowElement"]) assert.ok(view.includes(`${factory}(`), `notice-view.js does not call ${factory}`);
  const notice = read("packages/workbench/components-notice.js");
  for (const gone of ["export function noticeToast(", "export function noticeToastBody(", "export function noticeToastActions("]) assert.ok(!notice.includes(gone), `components-notice.js keeps ${gone}`);
  const css = read("packages/workbench/app.css");
  assert.ok(!/^\.toast \{/m.test(css), "app.css keeps the hand rule .toast");
  assert.ok(!css.includes(".toast__actions {"), "app.css keeps the hand rule .toast__actions");
  assert.ok(!css.includes('#toasts[data-style="line"] .toast { background'), "app.css keeps the hand inversion of the line");
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  for (const call of ["s.toastBox(c,", "s.toastLine(c,", "s.toastBody(c,", "s.toastActionRow(c,"]) assert.ok(go.includes(call), `errors_screen.go does not call ${call}`);
  const goParts = read("packages/workbench-mygo/src/components_errors.go");
  for (const gone of ["func drawToastBox(", "func drawToastBody(", "func drawToastActionRow("]) assert.ok(!goParts.includes(gone), `components_errors.go keeps ${gone}`);
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  for (const call of ["ToastBox::new(", "ToastLine::new(", "ToastBody::new(", "ToastActionRow::new("]) assert.ok(screens.includes(call), `screens.rs does not call ${call}`);
  // The title of the line is bg, the color of the inverted line, in each host.
  assert.ok(go.includes("s.palette.Bg"), "mygo draws no title of the line in bg");
  assert.ok(screens.includes("p.bg"), "gpuikit draws no title of the line in bg");
  const rustParts = read("packages/workbench-gpuikit/src/components_errors.rs");
  for (const gone of ["pub fn toast_box(", "pub fn toast_body(", "pub fn toast_action_row(", "pub fn toast_line("]) assert.ok(!rustParts.includes(gone), `components_errors.rs keeps ${gone}`);
});

// mygo lays out border boxes (ui/layout.go of the mygo fork: sizes include the padding and the border, as CSS box-sizing:border-box), so
// the box of toastBox, a line of bw on each side, leaves its text the width of the row less its padding and its two borders, and its
// least height holds the close control, the padding and the two borders (F1987-9.04).
test("mygo measures the text of a toast inside the padding and the border of its box", () => {
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  assert.ok(go.includes("textWidth := max(1, maxWidth-m.toastPadX-m.toastPadRight-2*s.palette.BorderWidth-closeWidth-m.toastGap)"), "the text width leaves out the border");
  assert.ok(go.includes("height: max(height, closeHeight+m.toastPadTop+m.toastPadBottom+2*s.palette.BorderWidth)"), "the least height leaves out the border");
});
