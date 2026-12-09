// The ratio width of a part (F1987-6.85, docs/spec/host-parity.md#components-from-one-spec): width, minWidth and maxWidth of a look may be
// {"ratio": "ratio-<name>"}, a declared ratio of the scale times the width of the holder, as the room keeps a bubble at most 88% of its
// conversation. This test runs only the page, mygo and gpuikit writers of scripts/generate-components.mjs on sample components and reads
// the declaration; it starts no process and does not reach the writer of the plugin binding.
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
const RATIO = { ratio: "ratio-row-label" };
const BOX = { ...SMALL, fill: "rail", padding: ["u-1"], radius: "r-3" };

test("the reader takes a ratio of the scale as a width and refuses another name and an of", () => {
  for (const key of ["width", "minWidth", "maxWidth"]) {
    assert.doesNotThrow(() => one(text({ ...SMALL, [key]: RATIO })));
    assert.doesNotThrow(() => one(row({ gap: "u-1", [key]: RATIO })));
  }
  assert.doesNotThrow(() => one(text({ ...BOX, maxWidth: RATIO })));
  assert.throws(() => one(text({ ...SMALL, maxWidth: { ratio: "ratio-nothing" } })), /the look maxWidth ratio ratio-nothing is no ratio of the scale/);
  assert.throws(() => one(text({ ...SMALL, maxWidth: { ratio: "ratio-row-label", of: "w-label" } })), /the look maxWidth has the unknown field of/);
});

test("the page writes the ratio times the width of the holder", () => {
  assert.match(pageCss(one(text({ ...SMALL, maxWidth: RATIO }))), /^\.sample-line\{[^}]*max-width:calc\(var\(--ratio-row-label\) \* 100%\)[;}]/);
  assert.match(pageCss(one(row({ gap: "u-1", width: RATIO }))), /^\.sample-row\{[^}]*width:calc\(var\(--ratio-row-label\) \* 100%\)[;}]/);
});

test("mygo calls the percent width of the ratio", () => {
  assert.match(mygo(one(text({ ...SMALL, maxWidth: RATIO }))), /\.MaxWidthPercent\(100 \* s\.step\("ratio-row-label"\)\)/);
  assert.match(mygo(one(row({ gap: "u-1", minWidth: RATIO }))), /\tui\.Row\(c\)[^\n]*\.MinWidthPercent\(100 \* s\.step\("ratio-row-label"\)\)/);
  assert.match(mygo(one(text({ ...BOX, width: RATIO }))), /\tui\.Box\(c\)[^\n]*\.WidthPercent\(100 \* s\.step\("ratio-row-label"\)\)/);
});

test("gpuikit calls the relative width of the ratio", () => {
  assert.match(gpuikit(one(text({ ...SMALL, maxWidth: RATIO }))), /\.max_w\(gpui_kit::relative\(self\.look\.ratio\("ratio-row-label"\)\)\)/);
  assert.match(gpuikit(one(row({ gap: "u-1", width: RATIO }))), /\.w\(gpui_kit::relative\(self\.look\.ratio\("ratio-row-label"\)\)\)/);
});
