// A row that justifies its items between (F1987-8.11, docs/spec/host-parity.md#components-from-one-spec): the foot of the settings tab
// puts the line of saving at its start and the undo toast at its end, as the design draws .c-foot (justify-content: space-between), in
// the page, mygo and gpuikit alike. The test reads the spec and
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

/** A row of no element name that justifies its items between. */
const row = (look = {}) => ({
  name: "sampleJustifyRow",
  family: "home",
  summary: "a sample row that justifies its items between",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "home-foot-gap", justify: "between", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-justify-row" } },
});

test("the reader takes a row that justifies its items between, and refuses another value", () => {
  assert.equal(read(row()).look.justify, "between");
  assert.throws(() => read(row({ justify: "around" })), /the look justify around is not between/);
});

test("every host justifies the row: space-between on the page, Justify(ui.SpaceBetween) in mygo, justify_between in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("justify-content:space-between"));
  assert.ok(writerOf("mygo")(read(row())).includes(".Justify(ui.SpaceBetween)"));
  assert.ok(writerOf("gpuikit")(read(row())).includes(".justify_between()"));
});
