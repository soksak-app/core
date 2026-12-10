// The stack of the toasts (F1987-7.53, docs/spec/notifications.md#toasts, docs/spec/host-parity.md#components-from-one-spec): a new part
// kind stack, the placement of the toasts above the status bar in the form card, line or deck. It is toast-width wide, at most
// toast-stack-share of the height of the window high and scrolls when it is taller; the deck form lifts each toast behind its front one by
// toast-deck-lift at the scale toast-deck-scale until the pointer or the focus spreads it; the count of the card form is the item of the
// stack above its toasts, the count of the line form is a part of the line, and the open list of the line form is toasts of the same
// stack above the line. The page, mygo and gpuikit draw it from the component toastStack of docs/spec/components/toast.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

/** A stack of the family toast in the forms card, line and deck, the line centered and the deck stacked. */
const sampleStack = (change = {}) => ({
  name: "sampleStack",
  family: "toast",
  summary: "a sample stack",
  element: null,
  role: null,
  params: [
    { name: "form", kind: "choice", values: ["card", "line", "deck"], default: "card" },
    { name: "spread", kind: "flag" },
    { name: "children", kind: "children" },
  ],
  parts: { kind: "stack", form: "form", center: "line", deck: "deck", spread: "spread", children: "children" },
  look: {
    width: "toast-width", side: "toast-right", bottom: "toast-bottom", centerBottom: "toast-line-bottom", gap: "toast-gap",
    lift: "toast-deck-lift", scale: "toast-deck-scale", share: "toast-stack-share", bleed: "toast-shadow-blur",
  },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-stack", stretch: "toast" } },
  ...change,
});

const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const readFirst = (component) => {
  const out = readOne(component);
  assert.ok(Array.isArray(out), out);
  return out[0];
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const written = (target, component, index = 0) => {
  try {
    return writerOf(target, index)(component);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};
const holds = (out, lines, where) => assert.ok(out.includes(lines.join("\n")), `${where} lacks:\n${lines.join("\n")}\n--- in ---\n${out}`);

test("the reader takes a stack of a form, a spread and children, and refuses the rest", () => {
  readFirst(sampleStack());
  const refused = (component, refusal) => assert.match(String(readOne(component)), refusal);
  refused(sampleStack({ element: "form" }), /a stack has no element name/);
  refused(sampleStack({ parts: { ...sampleStack().parts, form: "spread" } }), /its stack takes its form from spread, which is no choice parameter/);
  refused(sampleStack({ parts: { ...sampleStack().parts, center: "middle" } }), /its stack centers the form middle, which is no value of form/);
  refused(sampleStack({ parts: { ...sampleStack().parts, spread: "form" } }), /its stack spreads by form, which is no flag parameter/);
  refused(sampleStack({ look: { ...sampleStack().look, share: "toast-gap" } }), /the look share toast-gap is no chrome number below one/);
  refused(sampleStack({ look: { ...sampleStack().look, lift: undefined } }), /the look of a stack needs/);
  refused(sampleStack({ states: [{ state: "hover", look: { color: "fg" } }] }), /a stack has no state/);
});

test("a stack of the page is a fixed reversed column above the status bar that scrolls inside its share of the window", () => {
  const component = readFirst(sampleStack());
  holds(written("page", component), [
    "export function sampleStackElement(doc, { form = \"card\", spread = false } = {}) {",
    "  if (![\"card\",\"line\",\"deck\"].includes(form)) throw new Error(`sampleStack form ${form} is not one of card, line, deck`);",
    '  return sampleStackUpdate(doc.createElement("div"), { form, spread });',
    "}",
  ], "the page factory");
  holds(written("page", component), [
    "export function sampleStackUpdate(el, { form = \"card\", spread = false } = {}) {",
    '  el.className = "sample-stack";',
    "  el.dataset.form = form;",
    '  if (spread) el.dataset.spread = "";',
    "  else delete el.dataset.spread;",
    "  return el;",
    "}",
  ], "the page factory");
  assert.equal(written("page", component, 1), [
    ".sample-stack{position:fixed;bottom:calc(var(--statusbar-h) + var(--toast-bottom) - var(--toast-shadow-blur));right:calc(var(--toast-right) - var(--toast-shadow-blur));z-index:190;box-sizing:border-box;display:flex;flex-direction:column-reverse;align-items:flex-end;gap:var(--toast-gap);width:calc(var(--toast-width) + var(--toast-shadow-blur) + var(--toast-shadow-blur));max-width:calc(var(--fill) - var(--toast-right) - var(--toast-right) + var(--toast-shadow-blur) + var(--toast-shadow-blur));max-height:calc(var(--viewport-h) * var(--toast-stack-share) + var(--toast-shadow-blur) + var(--toast-shadow-blur));padding:var(--toast-shadow-blur);overflow-y:auto;pointer-events:none}",
    '.sample-stack[data-form="line"]{bottom:calc(var(--statusbar-h) + var(--toast-line-bottom) - var(--toast-shadow-blur));right:auto;left:var(--center);transform:translateX(calc(0% - var(--center)));align-items:center}',
    ".sample-stack > *{flex:none;pointer-events:auto}",
    ".sample-stack > .toast{align-self:stretch}",
    '.sample-stack[data-form="deck"] > :first-child{z-index:1}',
    '.sample-stack[data-form="deck"] > :not(:first-child){margin-bottom:var(--toast-deck-lift);transform:scale(var(--toast-deck-scale))}',
    '.sample-stack[data-form="deck"]:is(:hover,:focus-within,[data-spread]) > :not(:first-child){margin-bottom:var(--toast-gap);transform:none}',
    '[data-native-modal="dialog"] > .sample-stack{position:absolute}',
  ].join("\n"));
});

test("a stack of mygo is an absolute column of its share of the window that scrolls when taller, and lifts a toast behind", () => {
  const out = written("mygo", readFirst(sampleStack()));
  holds(out, [
    "func (s *Shell) sampleStack(c *ui.Context, form string, content float32, scroll *ui.ScrollState, children func()) {",
    "\tform = s.choiceOr(\"sampleStack\", \"form\", form, \"card\", \"card\", \"line\", \"deck\")",
    "\twidth, height := c.Size()",
    "\twide := min(s.metrics.toastWidth, width-2*s.metrics.toastRight)",
    "\tbottom := s.statusBarHeight() + s.metrics.toastBottom",
    "\tleft := width - s.metrics.toastRight - wide",
    "\talign := ui.End",
    '\tif form == "line" {',
    "\t\tbottom = s.statusBarHeight() + s.metrics.toastLineBottom",
    "\t\tleft = (width - wide) / 2",
    "\t\talign = ui.Center",
    "\t}",
    '\tvisible := min(content, height*float32(s.options.Declared.ChromeNumber("toast-stack-share", "")))',
    "\tvar stack ui.Element",
    "\tif content > visible {",
    "\t\tif scroll.Y >= scroll.MaxY {",
    "\t\t\tscroll.Y = content",
    "\t\t}",
    "\t\tstack = ui.Scroll(c).TrackScroll(scroll)",
    "\t} else {",
    "\t\tstack = ui.Box(c)",
    "\t}",
    "\tstack.Absolute().Top(height-bottom-visible).Left(left).Size(wide, visible).PassThrough().Column().AlignItems(align).Gap(s.metrics.toastGap).Children(children)",
    "}",
  ], "mygo stack");
  holds(out, [
    "func (s *Shell) sampleStackBehind(item ui.Element, spread bool) {",
    "\tif spread {",
    "\t\titem.Margin(0, 0, s.metrics.toastGap, 0)",
    "\t\treturn",
    "\t}",
    '\tscale := float32(s.options.Declared.ChromeNumber("toast-deck-scale", ""))',
    "\titem.Margin(0, 0, s.metrics.toastDeckLift, 0).Scale(scale, scale)",
    "}",
  ], "mygo behind");
});

test("a stack of gpuikit is an absolute scrolled column of its share of the window whose items behind the front one rise", () => {
  const out = written("gpuikit", readFirst(sampleStack()));
  holds(out, [
    "pub struct SampleStack {",
    "    form: SharedString,",
    "    spread: bool,",
    "    width: Pixels,",
    "    bottom: Pixels,",
    "    height: Pixels,",
    "    items: Vec<AnyElement>,",
    "    scroll: ScrollHandle,",
    "    look: FrameLook,",
    "}",
  ], "gpuikit struct");
  for (const line of [
    '        let center = self.form.as_ref() == "line";',
    '        let deck = self.form.as_ref() == "deck";',
    '        let bleed = self.look.length("toast-shadow-blur");',
    '        let side = self.look.length("toast-right");',
    '        let wide = self.look.length("toast-width").min(self.width - side * 2.);',
    '            .id("sample-stack")',
    "            .overflow_y_scroll()",
    '            .max_h(self.height * declarations().number("toast-stack-share") + bleed * 2.)',
    "            .bottom(self.height - self.bottom + above - bleed)",
  ]) assert.ok(out.includes(line), `gpuikit lacks ${line}\n--- in ---\n${out}`);
});

test("toastStack of the spec places the toasts in every host, and no host draws the stack, the list or the count by hand", () => {
  const spec = Object.fromEntries(JSON.parse(read("docs/spec/components/toast.json")).components.map((component) => [component.name, component]));
  assert.equal(spec.toastStack?.parts.kind, "stack", "toast.json lacks the stack toastStack");
  assert.equal(DECLARATION.chrome["toast-stack-share"], "0.5");
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes("generated:begin toastStack"), "app.css lacks the generated block toastStack");
  assert.ok(!/^#toasts|^\[data-native-modal="dialog"\] > #toasts|\.toast__list/m.test(css), "app.css still draws the stack by hand");
  const notice = read("packages/workbench/components-notice.js");
  assert.ok(!notice.includes("export function noticeToasts(") && !notice.includes("export function noticeToastList("), "components-notice.js still makes the stack by hand");
  const view = read("packages/workbench/notice-view.js");
  assert.ok(view.includes("toastStackElement(document)"), "notice-view.js does not create toastStack once");
  assert.ok(view.includes("toastStackUpdate(holder, { form: style })"), "notice-view.js does not update the kept toastStack");
  assert.ok(!view.includes("toastStackElement(document.createElement("), "notice-view.js creates the holder of toastStack by hand");
  assert.ok(/node\.replaceChildren\(head, \.\.\.actions\.children, \.\.\.counted, lineClose, bar\)/.test(view), "the page line does not hold the count before its close control");
  const mygo = read("packages/workbench-mygo/src/errors_screen.go");
  assert.ok(mygo.includes("s.toastStack(c, style, stackHeight, &s.toastScroll, drawRows)"), "mygo does not draw toastStack");
  assert.ok(mygo.includes("s.toastStackBehind(box, s.toastStackHovered)"), "mygo does not lift the deck by toastStackBehind");
  const goErrors = read("packages/workbench-mygo/src/components_errors.go");
  for (const hand of ["func drawToastPopup(", "func drawToastScroll(", "func toastStack("]) assert.ok(!goErrors.includes(hand), `mygo still has ${hand}`);
  assert.ok(!mygo.includes("ui.Box(c).Absolute()"), "mygo still places the count absolutely");
  const rustErrors = read("packages/workbench-gpuikit/src/components_errors.rs");
  for (const hand of ["pub fn toast_popup(", "pub fn toast_stack(", "pub fn toast_scroll(", "pub fn toast_deck_behind(", "pub enum Align {"]) {
    assert.ok(!rustErrors.includes(hand), `gpuikit still has ${hand}`);
  }
  assert.ok(read("packages/workbench-gpuikit/src/screens.rs").includes("ToastStack::new("), "gpuikit does not draw ToastStack");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json")).parts;
  assert.equal(inventory.find((part) => part.name === "toastStack")?.spec, "toastStack");
  assert.equal(inventory.find((part) => part.name === "toastList"), undefined, "the list of the line form is no part of its own");
});

// F1987-7.54: a stack that scrolls starts at its newest toast, the lowest, and keeps it in view while the person does not scroll away
// from it, in every host; gpuikit, whose gpui gives no element a transform, draws each toast behind the front one of the deck at the
// scale toast-deck-scale by scaling its lengths, paddings, texts and radii: the frame factor of its look times the scale.
test("a stack of mygo tracks its scroll and starts it at its end, the newest item", () => {
  const out = written("mygo", readFirst(sampleStack()));
  holds(out, [
    "func (s *Shell) sampleStack(c *ui.Context, form string, content float32, scroll *ui.ScrollState, children func()) {",
  ], "mygo stack signature");
  holds(out, [
    "\tif content > visible {",
    "\t\tif scroll.Y >= scroll.MaxY {",
    "\t\t\tscroll.Y = content",
    "\t\t}",
    "\t\tstack = ui.Scroll(c).TrackScroll(scroll)",
    "\t} else {",
  ], "mygo stack scroll");
});

test("a stack of gpuikit follows its end and draws each item behind the front one by a look scaled by the deck scale", () => {
  const out = written("gpuikit", readFirst(sampleStack()));
  for (const line of [
    "    scroll: ScrollHandle,",
    "        if self.scroll.offset().y <= -self.scroll.max_offset().y {",
    "            self.scroll.scroll_to_bottom();",
    "            .track_scroll(&self.scroll)",
    "    pub fn behind(look: FrameLook, spread: bool) -> FrameLook {",
    '            false => declarations().number("toast-deck-scale"),',
    "            frame: look.frame * scale,",
    "                    .w_full()\n                    .flex()\n                    .justify_center()\n                    .child(item)",
  ]) assert.ok(out.includes(line), `gpuikit lacks ${line}\n--- in ---\n${out}`);
  assert.ok(!out.includes("without the scale"), "gpuikit still draws the deck without the scale");
});

test("every host starts the toast stack at the newest toast and gpuikit draws the deck at its scale", () => {
  const mygo = read("packages/workbench-mygo/src/errors_screen.go");
  assert.ok(mygo.includes("s.toastStack(c, style, stackHeight, &s.toastScroll, drawRows)"), "mygo does not track the scroll of toastStack");
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(screens.includes("draw.fields.toast_scroll.clone()"), "gpuikit does not track the scroll of ToastStack");
  assert.ok(screens.includes("ToastStack::behind(look, spread)"), "gpuikit does not scale the toasts behind the front one");
  for (const path of ["docs/spec/host-parity.md", "docs/spec/host-parity.ko.md"]) {
    assert.ok(!/without the scale|배율 없이 올려/.test(read(path)), `${path} still states the deck without the scale`);
  }
  assert.ok(read("docs/spec/notifications.md").includes("starts at its newest toast"), "notifications.md does not state the start of the scroll");
  assert.ok(read("docs/spec/notifications.ko.md").includes("가장 새 toast에서 시작"), "notifications.ko.md does not state the start of the scroll");
});
