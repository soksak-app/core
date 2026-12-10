// The padding of a modifier of a component is a step of the scale or a chrome metric of the declaration (F1987-29.04). gpuikit reads a
// step from the scale, so a chrome padding such as set-btn-sm-pad of the small button must read its length, not a step, or the small
// ControlsButton panics at draw time with "the scale has no step set-btn-sm-pad".
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the small ControlsButton reads its chrome padding as a length in gpuikit, not as a step of the scale", () => {
  const rust = read("packages/workbench-gpuikit/src/components_controls.rs");
  assert.doesNotMatch(rust, /self\.look\.step\("set-btn-sm-pad"\)/);
  assert.match(rust, /\.pr\((?:declarations\(\)|self\.look)\.length\("set-btn-sm-pad"\)\)/);
  assert.match(rust, /\.pl\((?:declarations\(\)|self\.look)\.length\("set-btn-sm-pad"\)\)/);
});

// The disabled opacity of a button is the chrome number set-disabled-opacity, which the scale does not hold, so gpuikit reads it as a number
// (F1987-29.05); an icon-only button draws no text, as the page does not draw its label, which is its title and its accessible name.
test("a disabled ControlsButton reads its chrome opacity as a number in gpuikit", () => {
  const rust = read("packages/workbench-gpuikit/src/components_controls.rs");
  assert.doesNotMatch(rust, /self\.look\.opacity\("set-disabled-opacity"\)/);
  assert.match(rust, /\.opacity\(declarations\(\)\.number\("set-disabled-opacity"\)\)/);
});

test("an icon-only ControlsButton draws no text in gpuikit", () => {
  const rust = read("packages/workbench-gpuikit/src/components_controls.rs");
  // The Bound text of an icon-only button is empty and its label child is not drawn; rustfmt may break the expression over lines.
  assert.match(rust, /\.text\(if self\.icon_only \{\s*SharedString::default\(\)\s*\} else \{\s*self\.label\.clone\(\)\s*\}\)/);
  assert.match(rust, /\.when\(!self\.icon_only, \|button\| \{/);
});
