// A flag that names the state it sets (F1987, docs/spec/host-parity.md#components-from-one-spec): the kit names the flag of the state
// checked of a toggle now, so a flag parameter may name its state in the field state. Each writer reads the flag by its own name.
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

/** A radio whose flag now sets its state checked, as the kit names the state of a toggle. */
const radio = (change = {}) => ({
  name: "sampleRadio",
  family: "controls",
  summary: "a sample radio",
  element: "name",
  role: "radio",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "now", kind: "flag", state: "checked" }],
  parts: { kind: "button", text: "label" },
  look: { size: "size-caption", wrap: "none", color: "muted" },
  states: [{ state: "checked", look: { color: "fg", weight: "weight-strong" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-radio" } },
  ...change,
});

test("the reader takes a flag that names a state that a flag sets, once for each state", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.doesNotThrow(() => read(radio()));
  const flags = (...extra) => [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, ...extra];
  for (const [component, refusal] of [
    [radio({ params: flags({ name: "now", kind: "flag", state: "pressed" }) }), /the flag parameter now names the state pressed, which no flag sets/],
    [radio({ params: flags({ name: "now", kind: "flag", state: "checked" }, { name: "checked", kind: "flag" }) }), /the state checked has the two flag parameters now and checked/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});

test("the page draws the state of a flag by the name of the flag", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("export function sampleRadioElement(doc, { name, label, now = false } = {}) {\n"), factory);
  assert.ok(factory.includes('  el.setAttribute("aria-checked", String(now));\n'), factory);
  const [kit] = readSpec({ components: [radio({ targets: { page: { class: "sample-radio", kit: "formSample" } } })] }, DECLARATION);
  assert.ok(writerOf("page")(kit).includes("export function formSample(doc, { label, now = false }) {\n"), writerOf("page")(kit));
});

test("mygo and gpuikit draw the state of a flag by the name of the flag", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("label string, params any, now bool) ui.Element {"), go);
  assert.ok(go.includes("\tif now {\n"), go);
  assert.ok(go.includes(".Checked(now)"), go);
  assert.ok(!/\bchecked\b/.test(go.replace(/\.Checked\(/g, "")), go);
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes(".when(self.now, |"), rust);
  assert.ok(rust.includes(".checked(self.now)"), rust);
  assert.ok(!rust.includes("self.checked"), rust);
});

test("the element of the plugin binding takes the flag by its name", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const element = generator.TARGETS.filter((entry) => entry.target === "plugin")[0].write(component);
  assert.ok(element.includes('  get now() { return this.hasAttribute("now"); }\n'), element);
  assert.ok(element.includes("shapes.sampleRadioElement(doc, { name: this.name, label: this.label, now: this.now })"), element);
});

// A state of a flag of a button of children may strike its text through, as a tab of a set whose plugin is missing is dimmed and
// struck through (docs/design/settings-projects-plugins.html .sb-tab.miss, F1987-35.02); the text children inherit the line.
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const tab = (strike = true) => ({
  name: "sampleTab", family: "sidebar", summary: "a sample tab", element: "name", role: "tab",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "missing", kind: "flag" }],
  parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { wrap: "none" } }] },
  look: { padding: ["u-1"], color: "fg2" },
  states: [{ state: "missing", look: { opacity: "sidebar-tab-miss-opacity", strike } }],
  behaviors: ["press"], targets: { page: { class: "sample-tab" } },
});

test("a state of a button of children strikes its text through on every host", () => {
  const drawn = readOne(tab());
  assert.match(writerOf("page", 1)(drawn), /\.sample-tab\[data-missing\]\{opacity:var\(--sidebar-tab-miss-opacity\);text-decoration:line-through\}/);
  assert.match(writerOf("mygo")(drawn), /if missing \{\n\t\tbutton\.Opacity\([^\n]*\)\.Strikethrough\(\)\n\t\}/);
  // An opacity that is no step of the scale is a declared number, which gpuikit reads from the declarations (F1987-35.15).
  assert.match(writerOf("gpuikit")(drawn).replace(/\s+/g, ""), /\.when\(self\.missing,\|button\|\{?button\.opacity\(declarations\(\)\.number\("sidebar-tab-miss-opacity"\)\)\.line_through\(\)\}?\)/);
});

test("the strike of a state is true or absent", () => {
  assert.throws(() => readOne(tab(1)), /the state missing strike is not true/);
});

test("a state of a button of children draws an inset ring of the width bw on every host", () => {
  const drawn = readOne({ ...tab(), states: [{ state: "missing", look: { ring: { alpha: "set-tab-ring-mix", of: "rail" } } }] });
  assert.match(writerOf("page", 1)(drawn), /\.sample-tab\[data-missing\]\{box-shadow:inset 0 0 0 var\(--bw\) color-mix\(in srgb, var\(--rail\) var\(--set-tab-ring-mix\), transparent\)\}/);
  assert.match(writerOf("mygo")(drawn), /button\.InsetShadow\(0, 0, 0, s\.palette\.BorderWidth, [^\n]+\)/);
  assert.match(writerOf("gpuikit")(drawn).replace(/\s+/g, ""), /spread_radius:self\.look\.palette\.bw,inset:true/);
});

// A progress bar may take the free width of its row beside a text, as the progress of a save of the debug view (F1987-35.07).
test("a progress bar of grow takes the free width of its row on every host", () => {
  const bar = (grow) => readOne({ name: "sampleBar", family: "debug", summary: "a sample bar", element: null, role: "progressbar",
    params: [{ name: "fraction", kind: "fraction" }], parts: { kind: "progress", fraction: "fraction" },
    look: { height: "u-2", track: "line2", fill: "rail", grow }, states: [], behaviors: [], targets: { page: { class: "sample-bar" } } });
  assert.match(writerOf("page", 1)(bar(true)), /^\.sample-bar\{display:flex;flex:1 1 0;min-width:0;/m);
  assert.match(writerOf("mygo")(bar(true)), /ui\.Row\(c\)\.FillWidth\(\)\.Grow\(1\)\.MinWidth\(0\)/);
  assert.match(writerOf("gpuikit")(bar(true)), /\.w_full\(\)\n\s*\.flex_1\(\)\n\s*\.min_w_0\(\)/);
  assert.throws(() => bar(1), /the look grow of a progress bar is not true/);
});

// The head of a column of scroll draws before its items: the page and mygo scroll it with them, and gpuikit, which has no sticky
// position, holds it above the scrolling box in the top and side padding of the column (F1987-35.10).
test("a column of scroll draws its head before its items, above the scrolling box in gpuikit", () => {
  const pane = (head) => readOne({ name: "samplePane", family: "debug", summary: "a sample pane", element: null, role: null,
    params: [{ name: "head", kind: "children" }, { name: "children", kind: "children" }, { name: "position", kind: "scroll" }],
    parts: { kind: "row", children: "children", head }, look: { direction: "column", grow: true, scroll: true, padding: ["u-8", "u-4"] },
    states: [], behaviors: [], targets: { page: { class: "sample-pane" } } });
  assert.match(writerOf("mygo")(pane("head")), /\.Children\(func\(\) \{\n\t\thead\(\)\n\t\tchildren\(\)\n\t\}\)/);
  const rust = writerOf("gpuikit")(pane("head")).replace(/\s+/g, "");
  assert.match(rust, /\.when\(!empty,\|pane\|\{pane\.child\(div\(\)\.flex\(\)\.flex_col\(\)\.pt\([^)]*\)\)\.pr\([^)]*\)\)\.pl\([^)]*\)\)\.children\(self\.head\),?\)\}\)/);
  assert.match(rust, /\.when\(empty,\|items\|\{?items\.pt\(/);
  assert.throws(() => pane("children"), /its head children is no other children parameter/);
});

// An opacity that is no step of the scale is a declared number: gpuikit reads it from the declarations, as the scale holds no such
// step and panics by name (F1987-35.15).
test("gpuikit reads an opacity outside the scale as a declared number", () => {
  const rust = writerOf("gpuikit")(readOne(tab()));
  assert.match(rust, /\.opacity\(declarations\(\)\.number\("sidebar-tab-miss-opacity"\)\)/);
  assert.doesNotMatch(rust, /self\.look\.opacity\("sidebar-tab-miss-opacity"\)/);
});

// A line box of the page takes the whole points of its line height (docs/spec/settings.md): a text of a button of children at a fixed
// size and a chrome line, as the label of a tab of a tabs set (10.5 at 1.5, 15.75), draws its line rounded down on mygo and gpuikit,
// 15, while a chrome line at a scale step stays the loose line rounded up, as the caption of a section (F1987-58.06).
test("a chrome line of a text at a fixed size is the line box of the page on mygo and gpuikit", () => {
  const drawn = readOne({ ...tab(), parts: { ...tab().parts, children: [{ kind: "text", text: "label",
    look: { wrap: "none", size: "sidebar-tab-text", line: "sidebar-section-line" } }] } });
  assert.match(writerOf("mygo")(drawn), /\.FixedLineHeight\(lineBox\([^\n]*s\.metrics\.sidebarSectionLine\)\)/);
  assert.match(writerOf("gpuikit")(drawn).replace(/\s+/g, ""), /\.line_height\(self\.look\.line_of\(declarations\(\)\.length\("sidebar-tab-text"\),"sidebar-section-line",?\)\)/);
});
