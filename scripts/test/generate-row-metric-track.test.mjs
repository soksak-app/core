// A column track of a chrome metric (F1987-8.44, docs/spec/host-parity.md#components-from-one-spec): the three action columns of a file
// row of the debug list are dbg-act-w wide, a chrome metric, in the page, mygo and gpuikit alike. The test reads the spec and runs the
// page, mygo and gpuikit writers only; it spawns nothing.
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

/** A row of no element name of two tracks of a chrome metric. */
const row = (columns = ["dbg-act-w", "dbg-act-w"]) => ({
  name: "sampleTrackRow",
  family: "debug",
  summary: "a sample row of metric tracks",
  element: null,
  role: null,
  params: [{ name: "cells", kind: "children" }],
  parts: { kind: "row", children: "cells" },
  look: { gap: "u-4", columns },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-track-row" } },
});

test("the reader takes a column track of a chrome metric, and refuses a track of no metric", () => {
  assert.deepEqual(read(row()).look.columns, ["dbg-act-w", "dbg-act-w"]);
  assert.throws(() => read(row(["nowhere"])), /the look columns track nowhere is not fr, auto, a width w- of the scale, a chrome metric or fill:<chrome metric>/);
});

test("every host draws the track of the metric: the grid track on the page, Fixed in mygo, a fixed cell in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(row())).includes("grid-template-columns:var(--dbg-act-w) var(--dbg-act-w)"));
  assert.ok(writerOf("mygo")(read(row())).includes(".ColumnTracks(ui.Fixed(s.metrics.dbgActW), ui.Fixed(s.metrics.dbgActW))"));
  assert.ok(writerOf("gpuikit")(read(row())).includes('div().flex_none().w(declarations().length("dbg-act-w"))'));
});
