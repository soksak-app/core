// The disabled look of a button of an icon (F1987-33.11, docs/spec/host-parity.md#components-from-one-spec): the read-all control of the
// head of the notice center is an icon button that is disabled while no notice is unread, and draws then at the opacity
// button-disabled-opacity with the cursor not-allowed, as the Button component does. The state disabled of a button of an icon takes an
// opacity of a chrome ratio and a cursor, which each writer draws while the flag is set.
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

const sampleButton = (look) => ({
  name: "sampleButton",
  family: "notice",
  summary: "a sample icon button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "icon", kind: "icon" }, { name: "disabled", kind: "flag" }],
  parts: { kind: "button", text: "text", icon: "icon" },
  look: { icon: { size: "notice-glyph", stroke: "icon", width: "notice-icon-box", height: "notice-icon-box" }, radius: "notice-radius-sm", color: "fg2" },
  states: [{ state: "disabled", look }],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
});

test("the state disabled of a button of an icon draws its opacity and its cursor on every host", () => {
  const [component] = readSpec({ components: [sampleButton({ opacity: "button-disabled-opacity", cursor: "not-allowed" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(component), /button\.sample-button:disabled\{opacity:var\(--button-disabled-opacity\);cursor:not-allowed\}/);
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /\tif disabled \{\n\t\tbutton\.Opacity\(float32\(s\.options\.Declared\.ChromeNumber\("button-disabled-opacity", ""\)\)\)\.Cursor\(ui\.CursorNotAllowed\)\n\t\}/);
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /\.when\(self\.disabled, \|button\| \{\n {16}button\n {20}\.opacity\(declarations\(\)\.number\("button-disabled-opacity"\)\)\n {20}\.cursor_not_allowed\(\)\n {12}\}\)/);
  // The opacity is a step alpha- of the scale or a chrome ratio; a chrome length is neither.
  assert.throws(() => readSpec({ components: [sampleButton({ opacity: "notice-glyph" })] }, DECLARATION), /the state disabled opacity notice-glyph is no step alpha- of the scale and no chrome ratio/);
});
