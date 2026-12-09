// Parts moved from hand drawing to the components spec (docs/spec/host-parity.md#components-from-one-spec): each part named here is
// written from its family file of docs/spec/components in the page, mygo and gpuikit, and no workbench draws it outside its generated
// block. The test reads the inventory and the sources only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { INVENTORY, coverage } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const inventory = JSON.parse(readFileSync(join(REPOSITORY, INVENTORY), "utf8"));
const states = coverage(inventory, (path) => readFileSync(join(REPOSITORY, path), "utf8"));

/** Asserts that the part name is written from the spec, the component spec, in every workbench that draws it. */
function fromSpec(name, spec = name) {
  const at = inventory.parts.findIndex((part) => part.name === name);
  assert.ok(at >= 0, `the inventory lists ${name}`);
  assert.equal(inventory.parts[at].spec, spec, `${name} names its component`);
  for (const host of ["page", "mygo", "gpuikit"]) assert.equal(states[at].hosts[host], "spec", `${name} in ${host}`);
}

test("the actions of the debug list and the save row of the timeline are written from the spec", () => {
  fromSpec("debugActions");
  fromSpec("debugSaveRow");
});

test("the groups of lines of the debug view are written from the spec", () => {
  fromSpec("debugRows");
});

test("the action columns of a debug file row and their empty column are written from the spec", () => {
  fromSpec("debugFileActions");
  fromSpec("debugFileSpace");
});

test("a file row of the debug list is written from the spec", () => {
  fromSpec("debugFileRow");
});

test("the question line of a picker is written from the spec", () => {
  fromSpec("pickerHead");
});

test("the head row of the debug card is written from the spec", () => {
  fromSpec("debugHead");
});

test("a button of the debug view is the workbench button of the spec, its width the column of its row", () => {
  fromSpec("debugButton", "cardButton");
});

test("the hint of a closed settings tab, its text and its place, is written from the spec", () => {
  fromSpec("closedHint");
});

test("a tab of a set of the tab layout, selected or missing, is written from the spec", () => {
  fromSpec("sidebarTab");
});

test("a line of the timeline, of a state tree or of a difference is written from the spec", () => {
  fromSpec("debugLine");
});

test("the progress of a save of the logs folder, its row, its bar and its text, is written from the spec", () => {
  fromSpec("debugProgress");
});

test("the scrolling pane of the debug card is written from the spec", () => {
  fromSpec("debugPane");
});

test("the warning of a missing plugin of a sidebar is a notice, so no workbench draws a note of its own", () => {
  const at = inventory.parts.findIndex((part) => part.name === "sidebarMissingNote");
  assert.ok(at >= 0, "the inventory lists sidebarMissingNote");
  for (const host of ["page", "mygo", "gpuikit"]) assert.equal(states[at].hosts[host], "none", `sidebarMissingNote in ${host}`);
  assert.ok(states[at].fromSpec, "sidebarMissingNote is written from the spec");
});

test("the head row of a window sidebar is written from the spec", () => {
  fromSpec("sidebarHead");
});

test("the fold control of the head of a window sidebar is written from the spec", () => {
  fromSpec("sidebarFold");
});
