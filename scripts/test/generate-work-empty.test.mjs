// The empty state over the body of an empty card is workEmptyState of docs/spec/components/status.json (F1987-26.03): a column of the
// add-tab button and the muted line, in reverse order and wrapping out of view when the body is too low, clipped to the body. The test reads
// the sources and spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf } from "../generate-components.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const FILES = ["packages/workbench/components-card.js", "packages/workbench-mygo/src/components_work.go", "packages/workbench-gpuikit/src/components_work.rs"];

test("the empty state of a card is generated in the page, mygo and gpuikit files", () => {
  for (const path of FILES) {
    const text = readFileSync(join(ROOT, path), "utf8");
    assert.ok(blocksOf(text, path).has("workEmptyState"), `${path} lacks the generated block workEmptyState`);
  }
});
