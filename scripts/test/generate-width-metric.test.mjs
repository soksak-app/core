// A chrome width of a text (F1987-12.10): the look of a text may be as wide as a chrome metric, as a row is and as the mark of a notice
// is notice-glyph wide; each host reads the metric of the declaration.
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

const mark = (look = {}) => ({
  name: "sampleMark",
  family: "notice",
  summary: "a sample mark",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-base", color: "fg", width: "notice-glyph", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
});
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("the look of a text takes a chrome width and refuses a name that is no metric", () => {
  assert.doesNotThrow(() => read(mark()));
  // Only the width of a text, as of a row, is a chrome metric; its bounds take the steps of the scale.
  assert.throws(() => read(mark({ minWidth: "notice-glyph" })), /minWidth notice-glyph is no width step w- of the scale/);
  assert.throws(() => read(mark({ width: "no-such-metric" })), /width no-such-metric is no width step w- of the scale/);
});

test("each host draws the chrome width of a text by the metric", () => {
  const component = read(mark());
  assert.ok(writerOf("page", 1)(component).includes("width:var(--notice-glyph)"));
  assert.ok(writerOf("mygo")(component).includes(".Width(s.metrics.noticeGlyph)"), writerOf("mygo")(component));
  assert.ok(writerOf("gpuikit")(component).includes('.w(declarations().length("notice-glyph"))'), writerOf("gpuikit")(component));
});
