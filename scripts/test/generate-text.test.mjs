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
  assert.ok(go.includes('button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(s.step("size-caption")).FontWeight(s.weight("weight-strong"))'), go);
  assert.ok(go.includes('ui.Text(c, label).SingleLine().Font(s.fontToken("font")).FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(s.weight("weight-strong")).LetterSpacing(s.step("size-caption") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3)'), go);
  const [plain] = readSpec({ components: [textButton({ look: { wrap: "none", color: "fg3" } })] }, DECLARATION);
  assert.ok(writerOf("mygo")(plain).includes('.Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer)\n'), "a button without a size or a weight states none");
});

test("a radio draws its checked state from its flag parameter on the page", async () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const factory = writerOf("page", 0)(component);
  assert.ok(factory.includes("export function sampleRadioElement(doc, { name, label, checked = false } = {}) {"), factory);
  assert.ok(factory.includes('el.setAttribute("role", "radio");'), factory);
  assert.ok(factory.includes('el.setAttribute("aria-checked", String(checked));'), factory);
  const rules = writerOf("page", 1)(component).split("\n");
  assert.equal(rules[0], "button.sample-radio{font-family:var(--font);font-size:var(--size-caption);line-height:var(--line-caption);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap;border:0;background:none;padding:0;color:var(--muted);cursor:pointer}");
  assert.equal(rules[1], 'button.sample-radio[aria-checked="true"]{color:var(--fg);font-weight:var(--weight-strong)}');
});

test("a radio of mygo is a radio element checked by its flag, and its label takes the checked look", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("func (s *Shell) sampleRadio(c *ui.Context, name, command, label string, params any, checked bool) ui.Element {"), go);
  for (const line of [
    '\tcolor, weight := s.palette.Muted, s.weight("weight-regular")',
    "\tif checked {",
    '\t\tcolor, weight = s.palette.Fg, s.weight("weight-strong")',
    '\tbutton := s.binder.Press(c, name, command, "", params).Role(ui.RoleRadio).Label(label).Cursor(ui.CursorPointer).FontSize(s.step("size-caption")).FontWeight(weight).Checked(checked)',
    '\t\tui.Text(c, label).SingleLine().Font(s.fontToken("font")).FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(weight).LetterSpacing(s.step("size-caption") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)',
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

/** A text of the family notice that elides its end: one line that shrinks below its width and ends in an ellipsis. */
const elided = (look = {}) => ({
  name: "sampleText",
  family: "notice",
  summary: "a sample text that elides its end",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-small", line: "line-small", wrap: "ellipsis", color: "muted", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-text" } },
});

// F1987-6.5: a text that elides its end is one line, takes no width of its own (min-width 0) and ends in … where its row cuts it, as
// the hand-written texts of a card notice line do (.notice-line__text, noticeCardTitle and the truncate of gpuikit).
// The unit px of the value box of a slider shrank beside its filling number on mygo and showed an ellipsis (F2189-1).
test("a text of one line keeps its own width in its holder in the three hosts", () => {
  const unit = (wrap) => readSpec({ components: [textButton({
    element: null, role: null, params: [{ name: "label", kind: "text" }], parts: { kind: "text", text: "label" }, behaviors: [],
    look: { size: "size-caption", color: "muted", wrap }, targets: { page: { class: "sample-unit" } },
  })] }, DECLARATION)[0];
  assert.ok(writerOf("page", 1)(unit("none")).includes("flex:none;white-space:nowrap"), writerOf("page", 1)(unit("none")));
  assert.ok(writerOf("mygo")(unit("none")).includes(".Shrink(0).SingleLine()"), writerOf("mygo")(unit("none")));
  assert.ok(/\.flex_none\(\)\s*\.whitespace_nowrap\(\)/.test(writerOf("gpuikit")(unit("none"))), writerOf("gpuikit")(unit("none")));
  assert.ok(!writerOf("mygo")(unit("ellipsis")).includes(".Shrink(0)"));
});

test("a text that elides its end shrinks to no width and ends in an ellipsis in the three hosts", () => {
  const [component] = readSpec({ components: [elided()] }, DECLARATION);
  assert.equal(writerOf("page", 1)(component),
    ".sample-text{font-family:var(--font);font-size:var(--size-small);font-weight:var(--weight-regular);line-height:var(--line-small);letter-spacing:var(--letter-spacing);min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--muted)}");
  assert.ok(writerOf("mygo")(component).includes(
    'ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)'));
  const rust = writerOf("gpuikit")(component);
  const calls = rust.slice(rust.indexOf("let text = div()"), rust.indexOf(".child(self.text.clone())")).split("\n").map((line) => line.trim()).filter(Boolean);
  assert.deepEqual(calls.slice(1, 5), [".min_w_0()", ".overflow_hidden()", ".whitespace_nowrap()", ".text_ellipsis()"], rust);
});

test("the reader takes the wrap ellipsis of a text and refuses it on a box", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(elided()).length, 1);
  assert.throws(() => read(elided({ fill: "bg4", padding: ["u-2"], radius: "r-3" })), /a text that elides draws no box/);
  assert.throws(() => read(elided({ wrap: "clip" })), /the look wrap clip is not none or wrap or anywhere or ellipsis/);
});

// F1987-6.7: a text that elides its start shows the end of its text after an ellipsis, as the Path of the settings form keeps the file
// of a path: on the page the box runs right to left with its text left aligned and the text in a run of its own left to right
// (.set-path--elide), with the whole text as its title; mygo cuts the start of the text (EllipsisStart of the fork) and gpuikit
// text_ellipsis_start.
test("a text that elides its start shows the end of its text after an ellipsis in the three hosts", () => {
  const [component] = readSpec({ components: [elided({ wrap: "elide-start" })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(component),
    ".sample-text{font-family:var(--font);font-size:var(--size-small);font-weight:var(--weight-regular);line-height:var(--line-small);letter-spacing:var(--letter-spacing);min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;direction:rtl;text-align:left;color:var(--muted)}");
  const factory = writerOf("page", 0)(component);
  for (const line of ['el.title = text;', 'const run = doc.createElement("bdi");', 'run.dir = "ltr";', "run.textContent = text;", "el.append(run);"]) {
    assert.ok(factory.includes(line), factory);
  }
  assert.ok(!factory.includes("el.textContent = text;"), factory);
  assert.ok(writerOf("mygo")(component).includes(
    'ui.Text(at, text).SingleLine().Ellipsis("…").EllipsisStart().MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)'));
  const rust = writerOf("gpuikit")(component);
  const calls = rust.slice(rust.indexOf("let text = div()"), rust.indexOf(".child(self.text.clone())")).split("\n").map((line) => line.trim()).filter(Boolean);
  assert.deepEqual(calls.slice(1, 5), [".min_w_0()", ".overflow_hidden()", ".whitespace_nowrap()", ".text_ellipsis_start()"], rust);
});

// F1987-6.7: the reader takes a text that elides its start, one line cut at its start so the end of its text stays after an
// ellipsis, and refuses it on a box as it refuses a text that elides its end.
test("the reader takes the wrap elide-start of a text and refuses it on a box", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(elided({ wrap: "elide-start" })).length, 1);
  assert.throws(() => read(elided({ wrap: "elide-start", fill: "bg4", padding: ["u-2"], radius: "r-3" })), /a text that elides draws no box/);
  assert.throws(() => read(elided({ wrap: "clip" })), /the look wrap clip is not none or wrap or anywhere or ellipsis or elide-start/);
});

// F1987-1-2: a weight of a look is a step weight- of the scale or a chrome metric of a font weight, as notice-title-weight keeps the
// weight 650 that the hand-written heading of the notice center drew; a state draws a chrome weight as the look does.
test("a weight of a chrome metric draws the declared weight in the three hosts", () => {
  const look = { size: "size-caption", line: "line-caption", weight: "notice-title-weight", wrap: "none", color: "fg3" };
  const [button] = readSpec({ components: [textButton({ look })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(button).split("\n")[0],
    "button.sample-button{font-family:var(--font);font-size:var(--size-caption);font-weight:var(--notice-title-weight);line-height:var(--line-caption);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap;border:0;background:none;padding:0;color:var(--fg3);cursor:pointer}");
  assert.ok(writerOf("mygo")(button).includes('.FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", "")))'), writerOf("mygo")(button));
  assert.ok(writerOf("gpuikit")(button).includes('.font_weight(FontWeight(declarations().number("notice-title-weight")))'), writerOf("gpuikit")(button));
  const [checked] = readSpec({ components: [radio({ states: [{ state: "checked", look: { color: "fg", weight: "notice-title-weight" } }] })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(checked).split("\n")[1], 'button.sample-radio[aria-checked="true"]{color:var(--fg);font-weight:var(--notice-title-weight)}');
  assert.ok(writerOf("mygo")(checked).includes('int(s.options.Declared.ChromeNumber("notice-title-weight", ""))'), writerOf("mygo")(checked));
  assert.ok(writerOf("gpuikit")(checked).includes('FontWeight(declarations().number("notice-title-weight"))'), writerOf("gpuikit")(checked));
});

// F1987-1-2: scale names the chrome metric of a text size at the base size, text-caption-at-base or text-small-at-base, which follows
// the size setting as the hand-written notice drew it; a keyword or another metric is refused.
test("the reader takes a scale of a text chrome metric and refuses another", () => {
  const read = (scale) => readSpec({ components: [textButton({ look: { scale, wrap: "none", color: "fg3" } })] }, DECLARATION);
  assert.equal(read("text-caption-at-base").length, 1);
  assert.equal(read("text-small-at-base").length, 1);
  for (const scale of ["caption", "set-text"]) {
    assert.throws(() => read(scale), new RegExp(`the look scale ${scale} is not text-caption-at-base or text-small-at-base`));
  }
});

// F1987-7.22: the browser gives h<level> and p a margin by default, and mygo and gpuikit draw no space around a text, so the rule of a
// heading and of a paragraph on the page sets the margin to 0; a text of another tag has no margin to reset.
test("the page rule of a heading and of a paragraph draws no margin", () => {
  const text = (change) => ({
    name: "sampleTitle",
    family: "settings",
    summary: "a sample title",
    element: "name",
    role: null,
    params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }],
    parts: { kind: "text", text: "text" },
    look: { size: "size-title", wrap: "wrap", color: "fg" },
    states: [],
    behaviors: [],
    targets: { page: { class: "sample-title" } },
    ...change,
  });
  const rule = (change) => writerOf("page", 1)(readSpec({ components: [text(change)] }, DECLARATION)[0]);
  assert.equal(rule({ role: "heading", level: 2 }), ".sample-title{font-family:var(--font);font-size:var(--size-title);font-weight:var(--weight-regular);line-height:var(--line-title);letter-spacing:var(--letter-spacing);margin:0;color:var(--fg)}");
  assert.equal(rule({ role: "paragraph" }), ".sample-title{font-family:var(--font);font-size:var(--size-title);font-weight:var(--weight-regular);line-height:var(--line-title);letter-spacing:var(--letter-spacing);margin:0;color:var(--fg)}");
  assert.equal(rule({}), ".sample-title{font-family:var(--font);font-size:var(--size-title);font-weight:var(--weight-regular);line-height:var(--line-title);letter-spacing:var(--letter-spacing);color:var(--fg)}");
});

// F1987-7.26: a text whose look keeps its breaks shows each line break of its text as a break of its lines, as the description of a
// settings page shows the lines of a manifest description in one paragraph. The text layout of mygo and gpuikit breaks a line at each
// newline of a text, so they write nothing for it; the page keeps the breaks with white-space:pre-line, which still wraps a long line.
test("a text that keeps its breaks shows each newline as a line break in the three hosts", () => {
  const text = (look) => ({
    name: "sampleAbout",
    family: "settings",
    summary: "a sample description",
    element: null,
    role: "paragraph",
    params: [{ name: "text", kind: "text" }],
    parts: { kind: "text", text: "text" },
    look: { size: "size-small", wrap: "anywhere", color: "fg2", ...look },
    states: [],
    behaviors: [],
    targets: { page: { class: "sample-about" } },
  });
  const [kept] = readSpec({ components: [text({ breaks: "keep" })] }, DECLARATION);
  const [plain] = readSpec({ components: [text({})] }, DECLARATION);
  assert.equal(writerOf("page", 1)(kept), ".sample-about{font-family:var(--font);font-size:var(--size-small);font-weight:var(--weight-regular);line-height:var(--line-small);letter-spacing:var(--letter-spacing);overflow-wrap:anywhere;white-space:pre-line;margin:0;color:var(--fg2)}");
  // mygo and gpuikit write no look for the breaks; only the text that they show differs (F1987-7.29).
  assert.equal(writerOf("mygo")(kept).replace("keptLines(text)", "text"), writerOf("mygo")(plain));
  assert.equal(writerOf("gpuikit")(kept).replace("crate::components::kept_lines(text.into())", "text.into()"), writerOf("gpuikit")(plain));
  const read = (look) => readSpec({ components: [text(look)] }, DECLARATION);
  assert.throws(() => read({ breaks: "drop" }), /the look breaks drop is not keep/);
  assert.throws(() => read({ breaks: "keep", wrap: "ellipsis" }), /a text of one line keeps no breaks/);
});

// F1987-7.29: a text that keeps its breaks is one paragraph, which holds no empty line. Each host shows the lines of the text with the
// space at their ends dropped, one space between words, and no blank line, so a run of newlines is one break: the page through the
// expression of its element, mygo through keptLines and gpuikit through kept_lines of their components files.
test("a text that keeps its breaks shows its lines without blank ones in the three hosts", () => {
  const [kept] = readSpec({ components: [{
    name: "sampleAbout",
    family: "settings",
    summary: "a sample description",
    element: null,
    role: "paragraph",
    params: [{ name: "text", kind: "text" }],
    parts: { kind: "text", text: "text" },
    look: { size: "size-small", wrap: "anywhere", color: "fg2", breaks: "keep" },
    states: [],
    behaviors: [],
    targets: { page: { class: "sample-about" } },
  }] }, DECLARATION);
  const page = writerOf("page")(kept);
  const expression = 'text.split("\\n").map((line) => line.replace(/\\s+/g, " ").trim()).filter((line) => line !== "").join("\\n")';
  assert.ok(page.includes(`  el.textContent = ${expression};\n`), page);
  const lines = new Function("text", `return ${expression};`);
  assert.equal(lines("  First line  of it.\n\n\n\tSecond\r\n  \nthird \n"), "First line of it.\nSecond\nthird");
  assert.ok(writerOf("mygo")(kept).includes("ui.Text(c, keptLines(text))"), writerOf("mygo")(kept));
  assert.ok(writerOf("gpuikit")(kept).includes("text: crate::components::kept_lines(text.into()),"), writerOf("gpuikit")(kept));
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_text.go"), "utf8");
  assert.match(go, /\nfunc keptLines\(text string\) string \{\n/);
  const rs = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components.rs"), "utf8");
  assert.match(rs, /\npub fn kept_lines\(text: SharedString\) -> SharedString \{\n/);
});
