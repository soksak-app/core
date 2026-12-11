// The generated page, mygo and gpuikit components no longer contain a closed-settings hint.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");

test("workbench files contain no closed-settings hint renderer", () => {
  const paths = [
    "packages/workbench/settings-chip.js",
    "packages/workbench/components-shell.js",
    "packages/workbench/settings-components.js",
    "packages/workbench/app.css",
    "packages/workbench-mygo/src/components_settings.go",
    "packages/workbench-gpuikit/src/components_settings.rs",
  ];
  for (const path of paths) {
    assert.doesNotMatch(read(path), /closedHint|ClosedHint|closed-hint|closed_hint|설정이 닫혀/, path);
  }
});
