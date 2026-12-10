// A row of a border keeps its padding (F1987-8.12, docs/spec/host-parity.md#components-from-one-spec): the dashed box of the card that
// opens Browse is padded inside its line, as the design draws .pl-browse, in the page, mygo and gpuikit alike. The test reads the spec and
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

/** A row of no element name in a dashed line, padded inside it. */
const row = () => ({
  name: "sampleBorderRow",
  family: "settings",
  summary: "a sample row in a dashed line",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { padding: ["u-4", "u-6"], border: { sides: ["top", "right", "bottom", "left"], color: "line2", style: "dashed" }, radius: "r-2" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-border-row" } },
});

test("every host pads a row of a border: padding on the page, Padding in mygo, the sides in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("padding:var(--u-4) var(--u-6)"));
  assert.ok(writerOf("mygo")(read(row())).includes(".Padding(s.step(\"u-4\"), s.step(\"u-6\"), s.step(\"u-4\"), s.step(\"u-6\"))"));
  assert.ok(writerOf("gpuikit")(read(row())).includes(".pt("));
});
