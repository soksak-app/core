// A row placed at a percentage chrome length (F1987-42.17): a chrome metric whose value ends with % is the share of the parent axis. The page
// keeps the chrome name as a custom property, mygo calls its percent setter with the number of percent, and gpuikit takes a relative length
// of the fraction. minWidth and maxHeight take no percentage, as mygo has no percent setter for them. The test runs the page, mygo and
// gpuikit writers only; it spawns nothing.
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
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

const edge = (place = {}) => ({
  name: "sampleEdge",
  family: "notice",
  summary: "a sample row at the edge of the sidebar",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", label: "label", placed: true },
  look: { direction: "column" },
  place: { position: "absolute", top: "sidebar-edge-offset", ...place },
  states: [],
  modifiers: [],
  behaviors: [],
  targets: { page: { class: "sample-edge" } },
});

test("a row places its top at a percentage chrome length", () => {
  const component = read(edge());
  assert.equal(component.place.top, "sidebar-edge-offset");
});

test("the page places the percentage as the chrome custom property", () => {
  const js = writerOf("page")(read(edge()));
  assert.match(js, /el\.style\.top = "var\(--sidebar-edge-offset\)";/);
});

test("mygo calls the percent setter with the number of percent", () => {
  const go = writerOf("mygo")(read(edge()));
  assert.match(go, /\.TopPercent\(30\)/);
});

test("gpuikit takes a relative length of the fraction", () => {
  const rust = writerOf("gpuikit")(read(edge()));
  assert.match(rust, /\.top\(gpui_kit::relative\(0\.3\)\)/);
});

test("a percentage is refused on minWidth", () => {
  assert.throws(() => read(edge({ minWidth: "sidebar-edge-offset" })), /the place minWidth sidebar-edge-offset is a percentage/);
});
