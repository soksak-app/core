// The placeholder of a tab whose plugin is not loaded is workPlaceholder of docs/spec/components/status.json (F1987-26.02): a column of the
// reason line and the button, centered in the slot the caller places, written into the page, mygo and gpuikit files of the card and work
// screens. The test reads the sources and spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf } from "../generate-components.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const FILES = ["packages/workbench/components-card.js", "packages/workbench-mygo/src/components_work.go", "packages/workbench-gpuikit/src/components_work.rs"];

test("the placeholder of a tab is generated in the page, mygo and gpuikit files", () => {
  for (const path of FILES) {
    const text = readFileSync(join(ROOT, path), "utf8");
    assert.ok(blocksOf(text, path).has("workPlaceholder"), `${path} lacks the generated block workPlaceholder`);
  }
});
