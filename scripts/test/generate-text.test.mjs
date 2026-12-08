// The text fields of the components spec (F1987-6.4, docs/spec/host-parity.md#components-from-one-spec): the size and the weight of a
// button on the element that it presses, and the checked state of a radio. Each field is written by the page, mygo and gpuikit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A text button of the family notice: its label at the caption size and the strong weight in fg3. */
const textButton = (change = {}) => ({
  name: "sampleButton",
  family: "notice",
  summary: "a sample text button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }],
  parts: { kind: "button", text: "label" },
  look: { size: "size-caption", line: "line-caption", weight: "weight-strong", wrap: "none", color: "fg3" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
  ...change,
});

/** A radio of a filter row: muted at the regular weight, and fg at the strong weight while it is checked. */
const radio = (change = {}) => textButton({
  name: "sampleRadio",
  role: "radio",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "checked", kind: "flag" }],
  look: { size: "size-caption", line: "line-caption", wrap: "none", color: "muted" },
  states: [{ state: "checked", look: { color: "fg", weight: "weight-strong" } }],
  targets: { page: { class: "sample-radio" } },
  ...change,
});

// The element tree of mygo folds the label of a press into the pressed element and reads the size and the weight of that element, so a
// button states them on it as the hand-written noticeTextButton did.
test("a button of mygo states the size and the weight of its look on the element that it presses", () => {
  const [button] = readSpec({ components: [textButton()] }, DECLARATION);
  const go = writerOf("mygo")(button);
  assert.ok(go.includes('button := s.binder.Press(c, name, command, "", nil).Role(ui.RoleButton).Label(label).FontSize(s.step("size-caption")).FontWeight(s.weight("weight-strong"))'), go);
  assert.ok(go.includes('ui.Text(c, label).SingleLine().FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Fg3)'), go);
  const [plain] = readSpec({ components: [textButton({ look: { wrap: "none", color: "fg3" } })] }, DECLARATION);
  assert.ok(writerOf("mygo")(plain).includes('.Role(ui.RoleButton).Label(label)\n'), "a button without a size or a weight states none");
});

test("a radio draws its checked state from its flag parameter on the page", async () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const factory = writerOf("page", 0)(component);
  assert.ok(factory.includes("export function sampleRadioElement(doc, label, name, checked) {"), factory);
  assert.ok(factory.includes('el.setAttribute("role", "radio");'), factory);
  assert.ok(factory.includes('el.setAttribute("aria-checked", String(checked));'), factory);
  const rules = writerOf("page", 1)(component).split("\n");
  assert.equal(rules[0], "button.sample-radio{font-size:var(--size-caption);line-height:var(--line-caption);flex:none;white-space:nowrap;border:0;background:none;padding:0;color:var(--muted);cursor:pointer}");
  assert.equal(rules[1], 'button.sample-radio[aria-checked="true"]{color:var(--fg);font-weight:var(--weight-strong)}');
});

test("a radio of mygo is a radio element checked by its flag, and its label takes the checked look", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("func (s *Shell) sampleRadio(c *ui.Context, name, command, label string, checked bool) {"), go);
  for (const line of [
    '\tcolor, weight := s.palette.Muted, s.weight("weight-regular")',
    "\tif checked {",
    '\t\tcolor, weight = s.palette.Fg, s.weight("weight-strong")',
    '\tbutton := s.binder.Press(c, name, command, "", nil).Role(ui.RoleRadio).Label(label).FontSize(s.step("size-caption")).FontWeight(weight).Checked(checked)',
    '\t\tui.Text(c, label).SingleLine().FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(weight).TextColor(color)',
  ]) {
    assert.ok(go.includes(line), `${JSON.stringify(line)} in\n${go}`);
  }
});

test("a radio of gpuikit keeps its flag, draws the checked look while it is set and records the role radio", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const rust = writerOf("gpuikit")(component);
  for (const part of ["    checked: bool,", "        checked: bool,", "            checked,", '.role("radio")', ".checked(self.checked)"]) {
    assert.ok(rust.includes(part), `${JSON.stringify(part)} in\n${rust}`);
  }
  // The formatter breaks the chain of the checked look over lines, so it is compared without its white space.
  const tokens = rust.replace(/\s+/g, "");
  assert.ok(tokens.includes('.when(self.checked,|button|{button.text_color(self.look.palette.fg).font_weight(self.look.weight("weight-strong"))})'), rust);
});

test("the reader takes a checked state only on a radio with the flag checked, and a flag only with that state", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(radio()).length, 1);
  for (const [component, refusal] of [
    [radio({ states: [] }), /a radio needs the state checked/],
    [radio({ params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }] }), /the state checked needs the flag parameter checked/],
    [textButton({ params: [...textButton().params, { name: "checked", kind: "flag" }], states: [{ state: "checked", look: { color: "fg" } }] }), /the state checked needs the role radio/],
    [textButton({ params: [...textButton().params, { name: "open", kind: "flag" }] }), /the flag parameter open is read by no state/],
    [radio({ role: "radio", parts: { kind: "text", text: "label" }, behaviors: [] }), /a radio part needs the part button/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});
