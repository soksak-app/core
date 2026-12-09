// A width that fills its holder (F1987-6.68, docs/spec/host-parity.md#components-from-one-spec): a row or a text of the spec states that it
// is as wide as its holder, so a line that stands in for the rows of the home and a line that its row cuts with an ellipsis take the width
// of the list in every host, and no host leaves it to the stretch of its holder, which mygo does not give a row in a column. The test reads
// the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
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
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A row of no element name as wide as its holder. */
const row = (look = {}) => ({
  name: "sampleFillRow",
  family: "home",
  summary: "a sample row as wide as its holder",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "home-empty-gap", width: "fill", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-fill-row" } },
});

/** A text cut with an ellipsis, as wide as its holder. */
const line = (look = {}) => ({
  name: "sampleFillLine",
  family: "home",
  summary: "a sample line as wide as its holder",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "set-text", line: "line-height", wrap: "ellipsis", color: "fg2", width: "fill", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-fill-line", tag: "div" } },
});

test("the reader takes the width fill of a row and of a text, and refuses another word", () => {
  assert.equal(read(row()).look.width, "fill");
  assert.equal(read(line()).look.width, "fill");
  refused(row({ width: "full" }), /the look width full is no width step w- of the scale and not fill/);
  refused(line({ minWidth: "fill" }), /the look minWidth fill is no width step w- of the scale/);
});

test("the page writes the width fill as the fill metric", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("width:var(--fill)"));
  assert.ok(writerOf("page", 1)(read(line())).includes("width:var(--fill)"));
});

test("mygo draws the width fill as FillWidth", () => {
  assert.ok(writerOf("mygo")(read(row())).includes(".FillWidth()"));
  const drawn = writerOf("mygo")(read(line()));
  assert.ok(drawn.includes(".FillWidth()"), drawn);
  assert.equal(drawn.includes(".Width("), false, drawn);
});

test("gpuikit draws the width fill as w_full", () => {
  assert.ok(writerOf("gpuikit")(read(row())).includes(".w_full()"));
  assert.ok(writerOf("gpuikit")(read(line())).includes(".w_full()"));
});
