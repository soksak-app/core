// Looks of generated controls that the hosts must keep (F1987-30). The Folder holds the path and the Browse button; in a narrow column
// of mygo its row must not shrink below its content, so its look is fixed and every host draws it unshrinking.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const block = (text, name) => {
  const at = text.indexOf(`generated:begin ${name} `);
  assert.ok(at >= 0, `no generated block ${name}`);
  return text.slice(at, text.indexOf(`generated:end ${name}`, at));
};

test("the generated Folder does not shrink in a narrow column in mygo and gpuikit", () => {
  assert.match(block(read("packages/workbench-mygo/src/components_controls.go"), "controlsFolder"), /\.Shrink\(0\)/);
  assert.match(block(read("packages/workbench-gpuikit/src/components_controls.rs"), "controlsFolder"), /\.(?:flex_none|flex_shrink_0)\(\)/);
});
