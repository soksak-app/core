// The text fields of the timeline filter (F1987-7.13, docs/spec/debug.md): each field, the text of the rows and the filter members, is
// controlsTextInput of docs/spec/components/controls.json in every workbench, labelled and hinted by the name of its member, growing in
// the wrapping row of the filter; the plain input of the page and the plain field of mygo are gone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the page draws the filter fields with formField, the field of controlsTextInput", () => {
  const ui = read("packages/workbench/debug-ui.js");
  assert.match(ui, /formField\(document, \{ placeholder: label, label \}\)/, "a filter field is no formField");
  assert.doesNotMatch(ui, /debugFilterInput/, "debug-ui.js keeps the plain input");
  assert.doesNotMatch(read("packages/workbench/components-debug.js"), /export function debugFilterInput/, "debugFilterInput stays");
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.dbg-card__filters \.set-text\{/, "app.css keeps the rule of the plain input");
  assert.match(css, /\.dbg-card__filters \.set-input\{flex:1 1 auto;width:auto;min-width:0\}/, "the field grows in the filter row");
});

test("mygo draws the filter fields with controlsTextInput", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /field := s\.controlsTextInput\(c, "core\.debug\.timeline\."\+name, &text, label, label, false, false, false, false, 0, 0\)\.Grow\(1\)/);
  assert.doesNotMatch(go, /st\.Plain\.field\(/, "mygo keeps the plain field");
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_controls.go"), /func \(p PlainControls\) field\(/, "PlainControls.field stays");
});

test("gpuikit draws the filter fields with ControlsTextInput and runs submit on Enter and blur", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  const at = rust.indexOf("pub fn debug_filter_field(");
  assert.ok(at >= 0, "debug_filter_field is gone");
  const body = rust.slice(at, rust.indexOf("\n}\n", at));
  assert.match(body, /ControlsTextInput::new\(/, "gpuikit draws no ControlsTextInput");
  assert.match(body, /field_events\(/, "the field runs no submit");
  assert.match(body, /\.flex_1\(\)/, "the field does not grow in the filter row");
  assert.doesNotMatch(body, /Field::new\(|act_w \* 2\./, "gpuikit keeps the hand field");
});

test("the inventory names controlsTextInput for the filter field and drops the plain field", () => {
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  assert.equal(inventory.parts.find((part) => part.name === "debugFilterField").spec, "controlsTextInput");
  assert.equal(inventory.parts.find((part) => part.name === "controlsPlainField"), undefined);
});
