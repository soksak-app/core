// The item keys of a row (F1987-8.16, docs/spec/host-parity.md#components-from-one-spec): a row that is an item of another row may grow
// from a basis, a chrome metric, and may push itself to the end of its holder, as the search of Browse grows from set-browse-search-min
// and the count line of Browse stands at the end of its line (.set-browse-top, .set-browse-sub), in the page, mygo and gpuikit alike.
// The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A row of no element name that is an item of another row. */
const row = (look = {}) => ({
  name: "sampleItemRow",
  family: "settings",
  summary: "a sample row that is an item of another row",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-item-row" } },
});

test("the reader takes a basis of a row that grows and a push to the end, and refuses the wrong ones", () => {
  assert.equal(read(row({ grow: true, basis: "set-browse-search-min" })).look.basis, "set-browse-search-min");
  assert.equal(read(row({ push: "end" })).look.push, "end");
  assert.throws(() => read(row({ basis: "set-browse-search-min" })), /the look basis needs grow/);
  assert.throws(() => read(row({ grow: true, basis: "no-such-metric" })), /basis/);
  assert.throws(() => read(row({ push: "start" })), /the look push start is not end/);
});

test("every host grows the row from its basis: flex 1 1 basis on the page, Basis in mygo, flex_basis in gpuikit", () => {
  const look = { grow: true, basis: "set-browse-search-min" };
  assert.ok(writerOf("page", 1)(read(row(look))).includes("flex:1 1 var(--set-browse-search-min);min-width:0"));
  assert.match(writerOf("mygo")(read(row(look))), /\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)\.Basis\(/);
  assert.match(writerOf("gpuikit")(read(row(look))), /\.flex_1\(\)\s*\.min_w_0\(\)\s*\.flex_basis\(self\.look\.length\("set-browse-search-min"\)\)/);
});

test("every host pushes the row to the end: an auto start margin on the page, in mygo and in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row({ push: "end" }))).includes("margin-inline-start:auto"));
  assert.ok(writerOf("mygo")(read(row({ push: "end" }))).includes(".Margin(0, 0, 0, ui.Auto)"));
  assert.match(writerOf("gpuikit")(read(row({ push: "end" }))), /\.ml_auto\(\)/);
});
