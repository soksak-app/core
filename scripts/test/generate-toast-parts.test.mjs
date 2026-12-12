// The parts of a toast (F1987-6.33, docs/spec/host-parity.md#components-from-one-spec): the mark of its kind, a new part kind mark that
// draws a declared icon in a color or a tone and turns while a flag is set; its title and its text; its action; and its close control, a
// button of an icon that an item keys apart from the close controls of the other toasts. Each is a component of
// docs/spec/components/toast.json that the page, mygo and gpuikit draw (docs/spec/notifications.md#toasts).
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

/** A mark of the family toast: the declared icon of icon in the tone of kind, which turns while turning is set. */
const sampleMark = (change = {}) => ({
  name: "sampleMark",
  family: "toast",
  summary: "a sample mark",
  element: null,
  role: null,
  params: [
    { name: "icon", kind: "icon" },
    { name: "kind", kind: "tone", tones: { error: "no" }, default: "focus" },
    { name: "turning", kind: "flag" },
  ],
  parts: { kind: "mark", icon: "icon", turn: "turning" },
  look: { size: "notice-glyph", stroke: "icon", color: "kind" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
  ...change,
});

/** A close control of the family toast: a button of an icon keyed by its item. */
const sampleClose = (change = {}) => ({
  name: "sampleClose",
  family: "toast",
  summary: "a sample close",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "icon", kind: "icon", default: "settings-close" }, { name: "item", kind: "item" }],
  parts: { kind: "button", text: "text", icon: "icon" },
  look: { icon: { size: "notice-glyph", stroke: "design", width: "notice-icon-box", height: "notice-icon-box" }, radius: "notice-radius-sm", color: "fg2" },
  states: [{ state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-close" } },
  ...change,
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
const readMark = () => {
  const read = readOne(sampleMark());
  assert.ok(Array.isArray(read), read);
  return read[0];
};

test("the reader takes a mark of a declared icon in a token or a tone that turns by a flag, and refuses the rest", () => {
  assert.ok(Array.isArray(readOne(sampleMark())), readOne(sampleMark()));
  assert.ok(Array.isArray(readOne(sampleMark({ params: [{ name: "icon", kind: "icon" }], parts: { kind: "mark", icon: "icon" }, look: { size: "notice-glyph", stroke: "icon", color: "focus" } }))));
  const refused = (component, refusal) => assert.match(String(readOne(component)), refusal);
  refused(sampleMark({ element: "icon" }), /its element icon is no parameter of the kind element/);
  refused(sampleMark({ role: "image" }), /a mark has no role|the role image needs a dot part/);
  refused(sampleMark({ parts: { kind: "mark", icon: "kind", turn: "turning" } }), /its mark draws kind, which is no icon parameter/);
  refused(sampleMark({ parts: { kind: "mark", icon: "icon", turn: "kind" } }), /its mark turns by kind, which is no flag parameter/);
  refused(sampleMark({ look: { size: "notice-glyph", stroke: "bold", color: "kind" } }), /the look stroke bold is no named stroke of iconStrokes/);
  refused(sampleMark({ look: { size: "notice-glyph", stroke: "icon", color: "kind", diameter: "u-3" } }), /the look has the unknown field diameter/);
  refused(sampleMark({ states: [{ state: "hover", look: { color: "fg" } }] }), /a mark has no state/);
  refused(sampleMark({ parts: { kind: "mark", icon: "icon" } }), /the flag parameter turning is read by no state, no modifier and no reveal/);
});

// The page draws the declared icon in a span of its class, the tone as data-kind, and the turn as data-turning, which no rule turns while the
// motion is reduced.
test("a mark of the page is a span of the declared icon, a rule per value of its tone and a turn that reduced motion stops", () => {
  const component = readMark();
  assert.equal(written("page", component), [
    "/** Creates a sample mark in the document doc, drawing the declared icon icon in the tone of kind, which turns while turning is set. */",
    "export function sampleMarkElement(doc, { icon, kind = null, turning = false } = {}) {",
    '  const el = doc.createElement("span");',
    '  el.className = "sample-mark";',
    "  if (kind !== null) el.dataset.kind = kind;",
    '  if (turning) el.dataset.turning = "";',
    '  el.innerHTML = designIcon(icon, "icon");',
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(written("page", component, 1), [
    ".sample-mark{display:inline-grid;place-items:center;flex:none;width:var(--notice-glyph);height:var(--notice-glyph);color:var(--focus)}",
    ".sample-mark > svg{width:var(--notice-glyph);height:var(--notice-glyph)}",
    '.sample-mark[data-kind="error"]{color:var(--no)}',
    ".sample-mark[data-turning] > svg{animation:surface-status-spin var(--spinner-turn) linear infinite}",
    "@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) .sample-mark[data-turning] > svg{animation:none}}",
    ':root[data-reduce-motion="true"] .sample-mark[data-turning] > svg{animation:none}',
  ].join("\n"));
});

test("a mark of mygo is the icon of the color of its tone, which turns with the Loop of its element unless the motion is reduced", () => {
  const component = readMark();
  assert.equal(written("mygo", component), [
    "// sampleMark draws a sample mark, drawing the declared icon icon in the tone of kind, which turns while turning is set and the motion is",
    "// not reduced, and returns it.",
    "func (s *Shell) sampleMark(c *ui.Context, icon, kind string, turning bool) ui.Element {",
    "\tcolor := s.palette.Focus",
    "\tswitch kind {",
    '\tcase "error":',
    "\t\tcolor = s.palette.No",
    "\t}",
    "\tsize := s.metrics.noticeGlyph",
    '\tmark := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)',
    "\tif turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {",
    '\t\tmark.Rotate(mark.Loop("sampleMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)',
    "\t}",
    "\treturn mark",
    "}",
  ].join("\n"));
});

test("a mark of gpuikit is the Icon of the color of its tone, and the svg of its path turns in spinner-turn while its flag is set", () => {
  const component = readMark();
  const out = written("gpuikit", component);
  for (const lines of [
    ["pub struct SampleMark {", "    icon: SharedString,", "    kind: SharedString,", "    turning: bool,", "    look: FrameLook,", "}"],
    ["        let color = match self.kind.as_ref() {", '            "error" => self.look.palette.no,', "            _ => self.look.palette.focus,", "        };"],
    ['        let size = declarations().length("notice-glyph");',
      "        let icon = crate::components::Icon::new(self.icon.clone(), size)", "            .text_color(color)", '            .drawn("icon");',
      "        if !self.turning || crate::components::reduce_motion(window, cx) {", "            return div().flex_none().child(icon).into_any_element();", "        }",
      '        let turn = Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));'],
    ["                Animation::new(turn).repeat(),", "                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),"],
  ]) {
    assert.ok(out.includes(lines.join("\n")), `gpuikit lacks:\n${lines.join("\n")}\n--- in ---\n${out}`);
  }
});

// The close control of each toast is core.notices.close, so an item keys it apart from the others: mygo binds it with the item, gpuikit keys
// its id and its hover by it, and the page tells them apart by their params.
test("a button of an icon takes an item: mygo binds it, gpuikit keys the element and its hover by it, and the page keys it while it is not empty", () => {
  const read = readOne(sampleClose());
  assert.ok(Array.isArray(read), read);
  const [component] = read;
  assert.match(written("mygo", component), /func \(s \*Shell\) sampleClose\(c \*ui\.Context, name, command, text, icon, item string, params any\) ui\.Element \{/);
  assert.match(written("mygo", component), /button := s\.binder\.Press\(c, name, command, item, params\)/);
  const rust = written("gpuikit", component);
  assert.match(rust, /let id = ElementId::Name\(format!\("\{\}\/\{\}", self\.name, self\.item\)\.into\(\)\);/);
  assert.match(rust, /ElementId::Name\(format!\("\{\}\/\{\}\/hover", self\.name, self\.item\)\.into\(\)\),/);
  assert.match(rust, /    item: SharedString,/);
  assert.match(written("page", component), /export function sampleCloseElement\(doc, \{ name, text, icon = "settings-close", item = "" \} = \{\}\) \{/);
  assert.match(written("page", component), /  if \(item !== ""\) el\.dataset\.key = item;/);
});

/** The components of toast.json by name. */
const toastSpec = () => Object.fromEntries(JSON.parse(read("docs/spec/components/toast.json")).components.map((component) => [component.name, component]));

test("the mark, the title, the text, the action and the close control of a toast are components of toast.json", () => {
  const spec = toastSpec();
  assert.deepEqual(spec.toastMark?.parts, { kind: "mark", icon: "icon", turn: "turning" });
  assert.deepEqual(spec.toastMark?.look, { size: "notice-glyph", stroke: "icon", color: "kind" });
  assert.deepEqual(spec.toastMark?.params?.[1], { name: "kind", kind: "tone", tones: { success: "ok", warning: "warn", error: "no" }, default: "rail" });
  assert.deepEqual(spec.toastTitle?.params, [{ name: "text", kind: "text" }, { name: "color", kind: "color" }]);
  assert.deepEqual(spec.toastTitle?.look, { scale: "text-small-at-base", weight: "weight-strong", wrap: "anywhere", color: "color" });
  assert.deepEqual(spec.toastText?.look, { scale: "text-small-at-base", wrap: "anywhere", color: "fg2" });
  assert.deepEqual(spec.toastAction?.params, [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "item", kind: "item" }]);
  assert.deepEqual(spec.toastAction?.look, { scale: "text-small-at-base", weight: "weight-strong", wrap: "none", color: "focus" });
  assert.deepEqual(spec.toastClose?.look, { icon: { size: "notice-glyph", stroke: "design", width: "notice-icon-box", height: "notice-icon-box" }, radius: "notice-radius-sm", color: "fg2" });
  assert.deepEqual(spec.toastClose?.states?.map((state) => state.look), [{ color: "fg", background: "inset" }]);
  for (const [name, page] of [["toastMark", "toast__mark"], ["toastTitle", "toast__title"], ["toastText", "toast__text"], ["toastAction", "toast__action"], ["toastClose", "toast__close"]]) {
    assert.equal(spec[name]?.targets?.page?.class, page, `${name} has no page class ${page}`);
  }
});

test("the page, mygo and gpuikit draw the parts of a toast by the components of the spec and keep no hand part", () => {
  const view = read("packages/workbench/notice-view.js");
  for (const factory of ["toastMarkElement", "toastTitleElement", "toastTextElement", "toastActionElement", "toastCloseElement"]) {
    assert.match(view, new RegExp(`${factory}\\(document, `), `notice-view.js does not call ${factory}`);
  }
  assert.doesNotMatch(view, /noticeButton\(document, "toast__close"/);
  assert.doesNotMatch(view, /noticeButton\(document, "toast__action", action\.label, "core\.notices\.action", action\.command, action\.params \?\? \{\}\);\n\s+button\.dataset\.id/);
  const notice = read("packages/workbench/components-notice.js");
  for (const hand of ["noticeToastMark", "noticeToastTitle", "noticeToastText"]) assert.doesNotMatch(notice, new RegExp(`export function ${hand}\\(`), `${hand} stays by hand`);
  const css = read("packages/workbench/app.css");
  for (const rule of [/\.toast__mark \{/, /\.toast__title \{/, /\.toast__text \{/, /\.toast__action \{/, /\.toast__close \{/, /\.toast\[data-kind="error"\] \.toast__mark/]) {
    assert.doesNotMatch(css, rule, `app.css keeps the hand rule ${rule}`);
  }
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  for (const call of [/s\.toastMark\(c, /, /s\.toastTitle\(c, /, /s\.toastText\(c, /, /s\.toastAction\(c, "core\.notices\.action", /, /s\.toastClose\(c, "core\.notices\.close", "core\.notices\.close", /]) {
    assert.match(go, call, `errors_screen.go lacks ${call}`);
  }
  const goParts = read("packages/workbench-mygo/src/components_errors.go");
  for (const hand of ["func drawErrorText(", "func drawToastText(", "func drawToastCloseMark(", "func toastCloseButton("]) assert.ok(!goParts.includes(hand), `components_errors.go keeps ${hand}`);
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  for (const type of ["ToastMark", "ToastTitle", "ToastText", "ToastAction", "ToastClose"]) assert.match(screens, new RegExp(`${type}::new\\(`), `screens.rs does not draw ${type}`);
  const rustParts = read("packages/workbench-gpuikit/src/components_errors.rs");
  for (const hand of ["pub fn toast_title(", "pub fn toast_text("]) assert.ok(!rustParts.includes(hand), `components_errors.rs keeps ${hand}`);
});
