// Holder rules of a row (F1987-45.33, docs/spec/host-parity.md#components-from-one-spec): a holder draws the place of a row it holds, as
// .card-sidebar[data-side=left] > .set {margin-right} and .chrome[data-tools=all] .chrome__acts {display:none} on the page. The spec
// names the holder and its condition on the held row, and each host reads the same entry: the page from its CSS context, mygo and
// gpuikit from a flag that the holder sets. A row takes background, border, margin, hidden and push (F1987-51.03) from a holder.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

/** A side that names its side by a choice. */
const side = () => ({
  name: "sampleSide",
  family: "debug",
  summary: "a sample side",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "side", kind: "choice", values: ["left", "right"], default: "left" }],
  parts: { kind: "row", children: "children" },
  look: { direction: "column" },
  states: [],
  modifiers: [{ modifier: "side", value: "right", look: { align: "end" } }],
  behaviors: [],
  targets: { page: { class: "sample-side" } },
});

/** A row that its side holds, with the holder rules holders. */
const body = (holders) => ({
  name: "sampleBody",
  family: "debug",
  summary: "a sample body",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { gap: "u-1" },
  states: [],
  holders,
  behaviors: [],
  targets: { page: { class: "sample-body" } },
});

const MARGIN = [{ holder: "sampleSide", flag: "side", value: "left", direct: true, look: { margin: ["u-0", "divider", "u-0", "u-0"] } }];
const HIDDEN = [{ holder: "toolHead", page: "tool-head", flag: "tools", value: "all", look: { hidden: true } }];
const read = (holders) => readSpec({ components: [side(), body(holders)] }, DECLARATION)[1];

test("the reader takes a margin and hidden of a holder on a row and refuses a field a row does not take", () => {
  assert.doesNotThrow(() => read(MARGIN));
  assert.doesNotThrow(() => read(HIDDEN));
  assert.throws(() => read([{ ...MARGIN[0], look: { weight: "weight-strong" } }]), /the holder sampleSide draws over a row only background, border, margin, hidden, push and level/);
  assert.throws(() => read([{ ...MARGIN[0], look: { margin: ["nothing"] } }]), /margin nothing is no step u- of the scale and no chrome metric/);
  assert.throws(() => read([{ ...HIDDEN[0], look: { hidden: false } }]), /hidden is not true/);
});

test("the page draws the margin and the display of the row under its holder in its condition, and the factory takes no flag of it", () => {
  const css = write("page", "css")(read(MARGIN));
  assert.ok(css.split("\n").includes('.sample-side[data-side="left"] > .sample-body{margin:0 var(--divider) 0 0}'), css);
  const hidden = write("page", "css")(read(HIDDEN));
  assert.ok(hidden.split("\n").includes('.tool-head[data-tools="all"] .sample-body{display:none}'), hidden);
  const factory = write("page", "js")(read(MARGIN));
  assert.ok(!/insamplesidesideleft\s*=/.test(factory), factory);
});

test("mygo takes the flag that the holder sets and draws the margin and the hidden row while it is set", () => {
  const go = write("mygo", "go")(read(MARGIN));
  assert.ok(/insamplesidesideleft bool/.test(go), go);
  assert.ok(/if insamplesidesideleft \{\n\t\trow\.Margin\(0, float32\(s\.options\.Declared\.ChromeNumber\("divider", "px"\)\), 0, 0\)/.test(go), go);
  const hidden = write("mygo", "go")(read(HIDDEN));
  assert.ok(/if intoolheadtoolsall \{\n\t\trow\.Hidden\(true\)/.test(hidden), hidden);
});

test("gpuikit takes the flag that the holder sets and draws the margin and the hidden row in when", () => {
  const rust = write("gpuikit", "rust")(read(MARGIN));
  assert.ok(rust.includes("insamplesidesideleft: bool"), rust);
  assert.ok(/\.when\(self\.insamplesidesideleft, \|row\| \{\s*row\.mr\(self\.look\.length\("divider"\)\)/.test(rust), rust);
  const hidden = write("gpuikit", "rust")(read(HIDDEN));
  assert.ok(/\.when\(self\.intoolheadtoolsall, \|row\| row\.hidden\(\)\)/.test(hidden), hidden);
});
