// A row that wraps (F1987-6.70, docs/spec/host-parity.md#components-from-one-spec): the key hints of the home footer start a new line
// when they do not fit, as the design draws .ln-foot (flex-wrap: wrap), in the page, mygo and gpuikit alike. The test reads the spec and
// runs the page, mygo and gpuikit writers only; it spawns nothing.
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

/** A row of no element name that wraps its items. */
const row = (look = {}) => ({
  name: "sampleWrapRow",
  family: "home",
  summary: "a sample row that wraps",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "home-foot-gap", wrap: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-wrap-row" } },
});

test("the reader takes a row that wraps, and refuses a wrap of a column or of another value", () => {
  assert.equal(read(row()).look.wrap, true);
  assert.throws(() => read(row({ wrap: "yes" })), /the look wrap is not true and no basis/);
  assert.throws(() => read(row({ direction: "column" })), /a column does not wrap/);
});

test("every host wraps the row: flex-wrap on the page, Wrap in mygo, flex_wrap in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("flex-wrap:wrap"));
  assert.ok(writerOf("mygo")(read(row())).includes(".Wrap()"));
  assert.ok(writerOf("gpuikit")(read(row())).includes(".flex_wrap()"));
});
