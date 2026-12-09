// The arrows of the plain select are gone (F1987-7.11): since every select is controlsSelect of the spec (F1987-7.06), no workbench draws the
// declared icon control-select-arrows or the named stroke select, so workbench.json, its copies and the icons of the view kit declare neither.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const COPIES = ["packages/workbench/workbench.json", "packages/host/go/src/workbench.json", "packages/host/rust/src/workbench.json",
  "packages/sok/go/src/workbench.json", "packages/workbench-mygo/src/workbench.json", "packages/workbench-gpuikit/src/workbench.json"];

test("no declaration holds the select arrows or the select stroke", () => {
  for (const path of COPIES) {
    const declaration = JSON.parse(read(path));
    assert.equal(declaration.icons["control-select-arrows"], undefined, path);
    assert.equal(declaration.iconStrokes.select, undefined, path);
  }
  const icons = read("packages/plugin-api/ui-icons.js");
  assert.doesNotMatch(icons, /control-select-arrows|"select": "1\.1"/);
});

test("the icon tests of the three workbenches name neither", () => {
  for (const path of ["packages/workbench/test/icons.test.mjs", "packages/workbench-mygo/tests/declarations_test.go",
    "packages/workbench-mygo/src/icon_stroke_test.go", "packages/workbench-gpuikit/tests/declarations_test.rs",
    "packages/workbench-gpuikit/tests/components_test.rs", "packages/workbench/test/icon-strokes.test.mjs"]) {
    assert.doesNotMatch(read(path), /control-select-arrows|"select", "1\.1"|"select": "1\.1"|select: "1\.1"/, path);
  }
});
