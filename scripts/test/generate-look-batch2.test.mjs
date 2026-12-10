// The place, the pointer and the scrollbar of a part (F1987-45.32): the look fields position, pointerEvents and scrollbarWidth are rows of the
// one table of the look properties, so the page, mygo and gpuikit writers of scripts/generate-components.mjs draw each of them on a text and
// on a row. The test runs only those writers on sample components; it starts no process.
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

test("position is drawn by the page, mygo and gpuikit on a text and on a row", () => {
  for (const part of [one(text({ ...SMALL, position: "absolute" })), one(row({ gap: "u-1", position: "absolute" }))]) {
    assert.match(pageCss(part), /^\.sample-(line|row)\{[^}]*position:absolute[;}]/);
    assert.match(mygo(part), /\.Absolute\(\)/);
    assert.match(gpuikit(part), /\n {12}\.absolute\(\)\n/);
  }
  for (const part of [one(text({ ...SMALL, position: "relative" })), one(row({ gap: "u-1", position: "relative" }))]) {
    assert.match(pageCss(part), /^\.sample-(line|row)\{[^}]*position:relative[;}]/);
    assert.match(gpuikit(part), /\n {12}\.relative\(\)\n/);
    // mygo places an absolute child from its parent box, so relative is its default and draws no call.
    assert.doesNotMatch(mygo(part), /\.Absolute\(\)/);
  }
  assert.throws(() => one(text({ ...SMALL, position: "sticky" })), /the look position sticky is not relative or absolute/);
});

test("pointerEvents none lets the pointer through on the page and in mygo, and gpuikit draws no hitbox", () => {
  for (const part of [one(text({ ...SMALL, pointerEvents: "none" })), one(row({ gap: "u-1", pointerEvents: "none" }))]) {
    assert.match(pageCss(part), /^\.sample-(line|row)\{[^}]*pointer-events:none[;}]/);
    // pointer-events is inherited on the page, so mygo lets the pointer through the part and its children (F1982-3).
    assert.match(mygo(part), /\.IgnoreInput\(true\)/);
    // A div of gpui has a hitbox only where it has a handler or occludes, and a text or a row of the spec has none.
    assert.doesNotMatch(gpuikit(part), /occlude|block_mouse|on_click|on_mouse/);
  }
  assert.match(pageCss(one(row({ gap: "u-1", pointerEvents: "auto" }))), /pointer-events:auto/);
  assert.throws(() => one(text({ ...SMALL, pointerEvents: "all" })), /the look pointerEvents all is not none or auto/);
});

test("scrollbarWidth none hides the scrollbar in each host and thin is the scrollbar that the hosts draw", () => {
  const none = one(row({ gap: "u-1", direction: "column", scroll: true, scrollbarWidth: "none" }));
  assert.match(pageCss(none), /scrollbar-width:none/);
  assert.match(mygo(none), /\.Scrollbars\(false\)/);
  assert.match(gpuikit(none), /\n {12}\.scrollbar_width\(gpui_kit::px\(0\.\)\)\n/);
  const thin = one(row({ gap: "u-1", direction: "column", scroll: true, scrollbarWidth: "thin" }));
  assert.match(pageCss(thin), /scrollbar-width:thin/);
  assert.doesNotMatch(mygo(thin), /Scrollbars\(/);
  assert.doesNotMatch(gpuikit(thin), /scrollbar_width/);
  assert.throws(() => one(row({ gap: "u-1", scrollbarWidth: "wide" })), /the look scrollbarWidth wide is not none, thin or auto/);
});
