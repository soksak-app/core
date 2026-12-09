// A row with a margin (F1987-8.41, docs/spec/host-parity.md#components-from-one-spec): the actions of the debug list keep
// set-actions-margin below them, outside their box, in the page, mygo and gpuikit alike. The test reads the spec and runs the page,
// mygo and gpuikit writers only; it spawns nothing.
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

/** A row of no element name with a margin below it. */
const row = (look = {}) => ({
  name: "sampleMarginRow",
  family: "debug",
  summary: "a sample row with a margin",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "set-actions-gap", margin: ["u-0", "u-0", "set-actions-margin", "u-0"], ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-margin-row" } },
});

test("the reader takes a margin of steps and chrome metrics, and refuses another value", () => {
  assert.deepEqual(read(row()).look.margin, ["u-0", "u-0", "set-actions-margin", "u-0"]);
  assert.throws(() => read(row({ margin: [] })), /margin holds one to four sides/);
  assert.throws(() => read(row({ margin: ["nowhere"] })), /margin nowhere is no step u- of the scale and no chrome metric/);
});

test("every host keeps the margin: margin on the page, Margin in mygo, the side calls in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("margin:0 0 var(--set-actions-margin) 0"));
  assert.ok(writerOf("mygo")(read(row())).includes(".Margin(0, 0, s.metrics.setActionsMargin, 0)"));
  const rust = writerOf("gpuikit")(read(row()));
  assert.ok(rust.includes('.mb(declarations().length("set-actions-margin"))'), rust);
  assert.ok(!/\.m[trl]\(/.test(rust));
});
