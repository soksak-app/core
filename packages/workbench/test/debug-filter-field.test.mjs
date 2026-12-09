// A text field of the timeline filter of the debug view is the text field of the component set (controlsTextInput) on every host, and it
// starts at twice dbg-act-w and grows into the free room of its line of the wrapping filter row (docs/spec/debug.md, F1987-7.85).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const page = read("../components-debug.js");
const css = read("../app.css");
const go = read("../../workbench-mygo/src/components_debug.go");
const controls = read("../../workbench-mygo/src/components_controls.go");
const rust = read("../../workbench-gpuikit/src/components_debug.rs");

test("the page draws a filter field as the generated field and grows it from twice dbg-act-w", () => {
  assert.match(page, /export function debugFilterInput\([^)]*\) \{\s*return formField\(/);
  assert.match(css, /\.dbg-card__filters \.set-input\{flex:1 1 calc\(var\(--dbg-act-w\) \+ var\(--dbg-act-w\)\);min-width:0\}/);
});

test("mygo draws a filter field as controlsTextInput, and the plain field is gone", () => {
  assert.doesNotMatch(go, /Plain\.field\(/);
  assert.match(go, /st\.TextField\(c, "core\.debug\.timeline\."\+name, &text, label\)/);
  assert.doesNotMatch(controls, /func \(p PlainControls\) field\(/);
});

test("gpuikit grows a filter field from twice dbg-act-w", () => {
  const body = rust.slice(rust.indexOf("pub fn debug_filter_field("), rust.indexOf("/// debug_save_row"));
  assert.match(body, /\.flex_basis\(style\.act_w \* 2\.\)/);
  // Styled::flex_grow takes the grow factor (gpui-pre 0.3.15 src/styled.rs:224).
  assert.match(body, /\.flex_grow\(1\.\)/);
  assert.match(body, /\.min_w_0\(\)/);
});
