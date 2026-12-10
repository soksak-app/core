// Placement holder rules of a button (F1987-45.39, docs/spec/host-parity.md#components-from-one-spec): a holder places a button it holds,
// as .dbg-card__pick .ui-button {flex:none} keeps the pick button of a debug timeline row at its own width. The spec names the holder and
// its condition on the held button, and each host reads the same entry: the page from its CSS context, mygo and gpuikit from the flag
// that the holder sets. A button takes from a holder its colors and its placement: fixed, margin and alignSelf.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

/** A row that holds buttons. */
const holder = () => ({
  name: "sampleRow", family: "debug", summary: "a sample row", element: null, role: null,
  params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look: { gap: "u-1" },
  states: [], behaviors: [], targets: { page: { class: "sample-row" } },
});

/** A button that its row holds, with the holder rules holders. */
const button = (holders) => ({
  name: "sampleButton", family: "debug", summary: "a sample button", element: "name", role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }], parts: { kind: "button", text: "label" }, look: { color: "fg" },
  states: [], holders, behaviors: ["press"], targets: { page: { class: "sample-button" } },
});

const FIXED = [{ holder: "sampleRow", look: { fixed: true } }];
const PLACED = [{ holder: "sampleRow", look: { margin: ["u-2", "u-0", "u-0", "u-0"], alignSelf: "end" } }];
const read = (holders) => readSpec({ components: [holder(), button(holders)] }, DECLARATION)[1];

test("the reader takes fixed, margin and alignSelf of a holder on a button and refuses a field of the box", () => {
  assert.doesNotThrow(() => read(FIXED));
  assert.doesNotThrow(() => read(PLACED));
  assert.doesNotThrow(() => read([{ holder: "sampleRow", look: { color: "muted" } }]));
  assert.throws(() => read([{ holder: "sampleRow", look: { fixed: false } }]), /the holder sampleRow fixed is not true/);
  assert.throws(() => read([{ holder: "sampleRow", look: { padding: ["u-1"] } }]), /the holder sampleRow draws over a button only color, weight, background, border, fixed, margin and alignSelf/);
});

test("the page draws the placement of the button under its holder", () => {
  const css = write("page", "css")(read(FIXED)).split("\n");
  assert.ok(css.includes(".sample-row button.sample-button{flex:0 0 auto}"), css.join("\n"));
  const placed = write("page", "css")(read(PLACED)).split("\n");
  assert.ok(placed.includes(".sample-row button.sample-button{margin:var(--u-2) 0 0 0;align-self:flex-end}"), placed.join("\n"));
});

test("mygo takes the flag that the holder sets and places the button while it is set", () => {
  const go = write("mygo", "go")(read(FIXED));
  assert.ok(/insamplerow bool/.test(go), go);
  assert.ok(/if insamplerow \{\n\t\tbutton\.Shrink\(0\)\n\t\}/.test(go), go);
  const placed = write("mygo", "go")(read(PLACED));
  assert.ok(/if insamplerow \{\n\t\tbutton\.Margin\(s\.step\("u-2"\), 0, 0, 0\)\.AlignSelf\(ui\.End\)\n\t\}/.test(placed), placed);
});

test("gpuikit takes the flag that the holder sets and places the button in when", () => {
  const rust = write("gpuikit", "rust")(read(FIXED));
  assert.ok(rust.includes("insamplerow: bool"), rust);
  assert.ok(rust.includes(".when(self.insamplerow, |button| button.flex_none())"), rust);
  const placed = write("gpuikit", "rust")(read(PLACED));
  assert.ok(/\.when\(self\.insamplerow, \|button\| \{?\s*button\.mt\([^)]*"u-2"[^)]*\)\)?\s*\.self_end\(\)/.test(placed), placed);
});

/** A text that its row holds, with the holder rules holders. */
const text = (holders) => ({
  name: "sampleText", family: "debug", summary: "a sample text", element: null, role: null,
  params: [{ name: "text", kind: "text" }], parts: { kind: "text", text: "text" }, look: { color: "fg", size: "set-text-sm" },
  states: [], holders, behaviors: [], targets: { page: { class: "sample-text" } },
});

test("a text takes the same placement from its holder on every host", () => {
  const held = readSpec({ components: [holder(), text([{ holder: "sampleRow", look: { fixed: true, margin: ["u-2", "u-0", "u-0", "u-0"] } }])] }, DECLARATION)[1];
  const css = write("page", "css")(held).split("\n");
  assert.ok(css.includes(".sample-row .sample-text{margin:var(--u-2) 0 0 0;flex:0 0 auto}"), css.join("\n"));
  const go = write("mygo", "go")(held);
  assert.ok(/if insamplerow \{\n\t\tline\.Margin\(s\.step\("u-2"\), 0, 0, 0\)\.Shrink\(0\)\n\t\}/.test(go), go);
  const rust = write("gpuikit", "rust")(held);
  assert.ok(/\.when\(self\.insamplerow, \|text\| \{\s*text\.mt\(self\.look\.step\("u-2"\)\)\.flex_none\(\)/.test(rust), rust);
});
