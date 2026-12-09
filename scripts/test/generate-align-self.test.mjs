// The self alignment of a part (F1987-6.83, docs/spec/host-parity.md#components-from-one-spec): the look `alignSelf` places a text or a
// row on the cross axis of the row or the column that holds it, as the room centers a system line and ends the bubble of the person. This
// test runs only the page, mygo and gpuikit writers of scripts/generate-components.mjs on sample components and reads the spec files; it
// starts no process and does not reach the writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const pageCss = write("page", "css");
const mygo = write("mygo", "go");
const gpuikit = write("gpuikit", "rust");
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A text of no element name of the family room whose look is look. */
const text = (look) => ({
  name: "sampleLine",
  family: "room",
  summary: "a sample line",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
});

/** A row of no element name of the family room whose look is look. */
const row = (look) => ({
  name: "sampleRow",
  family: "room",
  summary: "a sample row",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
});

const SMALL = { scale: "text-small-at-base", color: "muted" };

test("the reader takes alignSelf start, center, end and stretch on a text and a row and refuses another value", () => {
  for (const value of ["start", "center", "end", "stretch"]) {
    assert.doesNotThrow(() => one(text({ ...SMALL, alignSelf: value })));
    assert.doesNotThrow(() => one(row({ gap: "u-1", alignSelf: value })));
  }
  assert.throws(() => one(text({ ...SMALL, alignSelf: "middle" })), /the look alignSelf middle is not start, center, end or stretch/);
  assert.throws(() => one(row({ gap: "u-1", alignSelf: "left" })), /the look alignSelf left is not start, center, end or stretch/);
});

/** The button of no children and no icon of the status family, the sample of a press part. */
const statusButton = () => {
  const status = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/status.json"), "utf8")).components;
  return status.find((component) => component.parts.kind === "button" && component.parts.children === undefined && component.look.icon === undefined);
};

/** A text of the flag own, whose modifier own draws the self alignment value (F1987-6.84). */
const owned = (value) => ({ ...text({ ...SMALL }), params: [{ name: "text", kind: "text" }, { name: "own", kind: "flag" }],
  modifiers: [{ modifier: "own", look: { alignSelf: value } }] });

// A text of a box, a button and a modifier draw the self alignment on their outer element (F1987-6.84).
test("the reader takes alignSelf on a text of a box, a button and a modifier, and refuses another value", () => {
  assert.doesNotThrow(() => one(text({ scale: "text-small-at-base", fill: "rail", padding: ["u-1"], radius: "r-3", alignSelf: "end" })));
  const button = statusButton();
  assert.doesNotThrow(() => one({ ...button, look: { ...button.look, alignSelf: "end" } }));
  assert.doesNotThrow(() => one(owned("end")));
  assert.throws(() => one(owned("left")), /the modifier own alignSelf left is not start, center, end or stretch/);
});

test("the three hosts draw alignSelf of a text of a box and of a button on the outer element", () => {
  const boxed = one(text({ scale: "text-small-at-base", fill: "rail", padding: ["u-1"], radius: "r-3", alignSelf: "end" }));
  assert.match(pageCss(boxed), /^\.sample-line\{[^}]*align-self:flex-end[;}]/);
  assert.match(mygo(boxed), /\tui\.Box\(c\)[^\n]*\.AlignSelf\(ui\.End\)[^\n]*\.Children\(func\(\) \{/);
  assert.match(gpuikit(boxed), /\n {12}\.self_end\(\)\n/);
  const button = statusButton();
  const pressed = one({ ...button, look: { ...button.look, alignSelf: "center" } });
  assert.match(pageCss(pressed), /align-self:center/);
  assert.match(mygo(pressed), /\tbutton := s\.binder\.Press\([^\n]*\.AlignSelf\(ui\.Center\)\n/);
  assert.match(gpuikit(pressed), /\n {12}\.self_center\(\)\n/);
});

test("a modifier draws alignSelf while the caller chooses it", () => {
  const part = one(owned("end"));
  assert.match(pageCss(part), /\.sample-line--own\{align-self:flex-end\}/);
  assert.match(mygo(part), /\tline := ui\.Text\(c, text\)[^\n]*\n\tif own \{\n\t\tline\.AlignSelf\(ui\.End\)\n\t\}\n\}$/);
  assert.match(gpuikit(part), /\.when\(self\.own, \|text\| text\.self_end\(\)\)/);
});

test("the page writes align-self of the flex alignment", () => {
  assert.match(pageCss(one(text({ ...SMALL, alignSelf: "center" }))), /^\.sample-line\{[^}]*align-self:center[;}]/);
  assert.match(pageCss(one(text({ ...SMALL, alignSelf: "end" }))), /^\.sample-line\{[^}]*align-self:flex-end[;}]/);
  assert.match(pageCss(one(row({ gap: "u-1", alignSelf: "start" }))), /^\.sample-row\{[^}]*align-self:flex-start[;}]/);
  assert.match(pageCss(one(row({ gap: "u-1", alignSelf: "stretch" }))), /^\.sample-row\{[^}]*align-self:stretch[;}]/);
  assert.doesNotMatch(pageCss(one(text(SMALL))), /align-self/);
});

test("mygo calls AlignSelf on the text and on the row", () => {
  assert.match(mygo(one(text({ ...SMALL, alignSelf: "center" }))), /\tui\.Text\(c, text\)[^\n]*\.AlignSelf\(ui\.Center\)\n\}$/);
  assert.match(mygo(one(row({ gap: "u-1", alignSelf: "end" }))), /\tui\.Row\(c\)[^\n]*\.AlignSelf\(ui\.End\)/);
  assert.doesNotMatch(mygo(one(text(SMALL))), /AlignSelf/);
});

test("gpuikit calls self_start, self_center, self_end or self_stretch on the div of the text and of the row", () => {
  assert.match(gpuikit(one(text({ ...SMALL, alignSelf: "center" }))), /\n {12}\.self_center\(\)\n/);
  assert.match(gpuikit(one(row({ gap: "u-1", alignSelf: "end" }))), /\n {12}\.self_end\(\)\n/);
  assert.match(gpuikit(one(row({ gap: "u-1", alignSelf: "stretch" }))), /\n {12}\.self_stretch\(\)\n/);
  assert.doesNotMatch(gpuikit(one(text(SMALL))), /self_(start|center|end|stretch)/);
});
