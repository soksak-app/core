// A text button of no box may take the height of its look, as a filter of the notice center (.notice-center__filter, height
// notice-seg-h): the page states the height on the button, mygo on the pressed element and gpuikit on the button div, each with the
// label centered across.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const filter = {
  name: "sampleFilter",
  family: "notice",
  summary: "a sample text radio of a height",
  element: "name",
  role: "radio",
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "checked", kind: "flag" }],
  parts: { kind: "button", text: "text" },
  look: { scale: "text-caption-at-base", wrap: "none", color: "muted", padding: ["u-0", "notice-filter-pad"], height: "notice-seg-h" },
  states: [{ state: "checked", look: { color: "fg", weight: "weight-strong" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-filter" } },
};

const written = (target, index = 0) => {
  let [component] = [];
  assert.doesNotThrow(() => { [component] = readSpec({ components: [filter] }, DECLARATION); });
  return writerOf(target, index)(component);
};

test("the reader takes the height of a text button of no box", () => {
  assert.doesNotThrow(() => readSpec({ components: [filter] }, DECLARATION));
});

test("the page states the height of a text button of no box on the button", () => {
  assert.match(written("page", 1) + written("page", 0), /button\.sample-filter\{[^}]*height:var\(--notice-seg-h\)/);
});

test("mygo states the height on the pressed element of a text button of no box", () => {
  assert.match(written("mygo"), /\.Height\(s\.metrics\.\w+\)|\.Height\([^)]*notice-seg-h[^)]*\)/);
});

test("gpuikit states the height on the button div of a text button of no box", () => {
  assert.match(written("gpuikit"), /\.h\((?:declarations\(\)\.length|self\.look\.length)\("notice-seg-h"\)\)/);
});
