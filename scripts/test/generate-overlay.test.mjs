// The overlay row (F1987-6.90, docs/spec/host-parity.md#components-from-one-spec): a row placed over its holder at an anchor, such as the
// pill that counts unseen lines at the bottom center of the lines and the mention list above the composer. It names no coordinate, only
// the anchor, whether it lies inside the holder or beyond its edge, and an inset step. This test runs only the page, mygo and gpuikit
// writers of scripts/generate-components.mjs on sample components and reads the declaration; it starts no process and does not reach the
// writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A row of no element name of the family room whose look is look. */
const row = (look) => ({
  name: "samplePill", family: "room", summary: "a sample pill", element: null, role: null, params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" }, look, states: [], behaviors: [], targets: { page: { class: "sample-pill" } },
});
const PILL = { overlay: { anchor: "bottom", over: "inside", inset: "u-2" } };
const LIST = { overlay: { anchor: "top-start", over: "outside", inset: "u-1" } };

test("the reader takes an anchor, inside or outside, and an inset step, and refuses a coordinate or a row field that fights it", () => {
  assert.doesNotThrow(() => one(row(PILL)));
  assert.doesNotThrow(() => one(row(LIST)));
  assert.throws(() => one(row({ overlay: { anchor: "middle", over: "inside", inset: "u-2" } })), /the look overlay anchor middle is none of top-start/);
  assert.throws(() => one(row({ overlay: { anchor: "top", over: "beside", inset: "u-2" } })), /the look overlay over beside is neither inside nor outside/);
  assert.throws(() => one(row({ overlay: { anchor: "top", over: "inside", inset: "r-1" } })), /the look overlay inset is no space step u-/);
  assert.throws(() => one(row({ overlay: { anchor: "top", over: "inside", inset: "u-2", left: 10 } })), /the look overlay has the unknown field left/);
  assert.throws(() => one(row({ ...PILL, padX: "u-2" })), /an overlay row takes no padX/);
  assert.throws(() => one(row({ ...PILL, direction: "column" })), /an overlay row lays its items in a row/);
});

test("the page places the row absolutely in a holder that it positions with no specificity", () => {
  const pill = write("page", "css")(one(row(PILL)));
  assert.match(pill, /\.sample-pill\{display:flex;position:absolute;left:var\(--u-2\);right:var\(--u-2\);bottom:var\(--u-2\);justify-content:center;pointer-events:none;z-index:1\}/);
  assert.match(pill, /:where\(:has\(> \.sample-pill\)\)\{position:relative\}/);
  assert.match(pill, /\.sample-pill > \*\{pointer-events:auto\}/);
  const list = write("page", "css")(one(row(LIST)));
  assert.match(list, /position:absolute;left:var\(--u-1\);right:var\(--u-1\);bottom:100%;padding-bottom:var\(--u-1\);justify-content:flex-start/);
});

test("mygo takes the row out of the layout at its anchor and lets the pointer through", () => {
  const pill = write("mygo", "go")(one(row(PILL)));
  assert.match(pill, /\.Absolute\(\)\.Left\(s\.step\("u-2"\)\)\.Right\(s\.step\("u-2"\)\)\.Bottom\(s\.step\("u-2"\)\)\.Justify\(ui\.Center\)\.PassThrough\(\)/);
  const list = write("mygo", "go")(one(row(LIST)));
  assert.match(list, /\.Absolute\(\)\.Left\(s\.step\("u-1"\)\)\.Right\(s\.step\("u-1"\)\)\.BottomPercent\(100\)\.Padding\(0, 0, s\.step\("u-1"\), 0\)\.Justify\(ui\.Start\)\.PassThrough\(\)/);
});

test("gpuikit places the div absolutely at its anchor", () => {
  const pill = write("gpuikit", "rust")(one(row(PILL)));
  assert.match(pill, /\.absolute\(\)\n\s+\.left\(self\.look\.step\("u-2"\)\)\n\s+\.right\(self\.look\.step\("u-2"\)\)\n\s+\.bottom\(self\.look\.step\("u-2"\)\)\n\s+\.justify_center\(\)/);
  const list = write("gpuikit", "rust")(one(row(LIST)));
  assert.match(list, /\.bottom\(gpui_kit::relative\(1\.\)\)\n\s+\.pb\(self\.look\.step\("u-1"\)\)\n\s+\.justify_start\(\)/);
});
