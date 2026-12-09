// The pre-wrapped text (F1987-6.86, docs/spec/host-parity.md#components-from-one-spec): the look wrap pre keeps the line breaks and the
// spaces of the text, wraps its lines and breaks a word that no line holds, as the room draws a bubble and a section text. This test runs
// only the page, mygo and gpuikit writers of scripts/generate-components.mjs on sample components and reads the declaration; it starts no
// process and does not reach the writer of the plugin binding.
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
  name: "sampleLine", family: "room", summary: "a sample line", element: null, role: null, params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" }, look, states: [], behaviors: [], targets: { page: { class: "sample-line" } },
});

/** A row of no element name of the family room whose look is look. */
const row = (look) => ({
  name: "sampleRow", family: "room", summary: "a sample row", element: null, role: null, params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" }, look, states: [], behaviors: [], targets: { page: { class: "sample-row" } },
});

const SMALL = { scale: "text-small-at-base", color: "muted" };
const BOX = { ...SMALL, fill: "rail", padding: ["u-1"], radius: "r-3" };

test("the reader takes wrap pre on a text and a text of a box", () => {
  assert.doesNotThrow(() => one(text({ ...SMALL, wrap: "pre" })));
  assert.doesNotThrow(() => one(text({ ...BOX, wrap: "pre" })));
  assert.throws(() => one(text({ ...SMALL, wrap: "pre-line" })), /the look wrap pre-line is not none or wrap or anywhere or ellipsis or elide-start or pre/);
});

test("the page keeps the breaks and the spaces and breaks a long word", () => {
  assert.match(pageCss(one(text({ ...SMALL, wrap: "pre" }))), /^\.sample-line\{[^}]*white-space:pre-wrap;overflow-wrap:anywhere[;}]/);
});

test("mygo wraps the text, which keeps its breaks and spaces, and shrinks it to any width", () => {
  assert.match(mygo(one(text({ ...SMALL, wrap: "pre" }))), /\tui\.Text\(c, text\)\.Wrap\(\)\.MinWidth\(0\)\.Shrink\(1\)/);
});

test("gpuikit shrinks the div to any width and keeps the breaks of its text", () => {
  const out = gpuikit(one(text({ ...SMALL, wrap: "pre" })));
  assert.match(out, /\n {12}\.min_w_0\(\)\n/);
  assert.doesNotMatch(out, /whitespace_nowrap/);
});
