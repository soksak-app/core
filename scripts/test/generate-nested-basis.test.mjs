// A row that wraps at a basis and holds nested parts (F1987-27): each nested part and each part of the slot is an item that starts at the
// basis, in mygo and gpuikit as on the page, where the rule of the items of the row already holds every child.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const BASIS = "w-sort";

const sample = {
  name: "sampleBasis",
  family: "settings",
  summary: "a sample of a wrapping row of nested parts",
  element: null,
  role: null,
  params: [{ name: "title", kind: "text" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [{ kind: "text", text: "title", look: {} }, { kind: "slot", children: "children" }] },
  look: { gap: "u-2", wrap: { basis: BASIS } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-basis" } },
};

const write = (target, component) => generator.TARGETS.filter((entry) => entry.target === target).map((entry) => entry.write(component)).join("\n");

test("mygo and gpuikit keep the nested parts of a row that wraps at a basis", () => {
  const [component] = generator.readSpec({ components: [sample] }, DECLARATION);
  const mygo = write("mygo", component);
  assert.match(mygo, /basis := /);
  assert.match(mygo, /ui\.Box\(c\)\.Basis\(basis\)[^\n]*\.Children\(func\(\) \{\n\s*ui\.Text\([^\n]*title/);
  assert.match(mygo, /for _, item := range children \{/);
  const gpuikit = write("gpuikit", component);
  assert.match(gpuikit, /items\.extend\(self\.children\)/);
  assert.match(gpuikit, /\.children\(items\.into_iter\(\)\.map\(\|child\| \{/);
});
