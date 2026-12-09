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
