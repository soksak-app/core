// A row shown by the keyboard focus (F1987-34.27): the close mark of a tab of the project column keeps its place at no opacity and shows
// while the pointer is over its tab or while the keyboard focus is inside the mark, in the page, mygo and gpuikit alike. A row of reveal
// focus takes no flag of its own when its group or its focus shows it. The test reads the spec and runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
/** The part sampleTab, which holds the group sample-tab that a row of reveal of it reads. */
const tab = {
  name: "sampleTab",
  family: "home",
  summary: "a sample tab",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { group: "sample-tab" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-tab" } },
};
const read = (component) => readSpec({ components: [tab, component] }, DECLARATION).at(-1);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A row of no element name of the item item, shown under the hover of the part sampleTab or while the focus is inside the mark. */
const mark = (reveal = {}, change = {}) => ({
  name: "sampleMark",
  family: "home",
  summary: "a sample close mark",
  element: null,
  role: null,
  params: [{ name: "item", kind: "item" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { fixed: true, reveal: { flags: [], on: "hover", of: "sampleTab", focus: true, ...reveal } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
  ...change,
});

test("the reader takes a row shown by the focus inside it and needs a flag, a hover or the focus", () => {
  assert.deepEqual(read(mark()).look.reveal, { flags: [], on: "hover", of: "sampleTab", group: "sample-tab", focus: true });
  assert.throws(() => read(mark({ focus: "yes" })), /the look reveal focus is not true/);
  assert.throws(() => read(mark({ on: undefined, of: undefined, focus: undefined }, { params: [{ name: "children", kind: "children" }] })), /the look reveal needs flags, a hover or the focus/);
  assert.throws(() => read(mark({}, { params: [{ name: "children", kind: "children" }] })), /a row of reveal focus is keyed by an item parameter/);
});

test("the page shows the row while the focus is inside it", () => {
  const rules = writerOf("page", 1)(read(mark()));
  assert.ok(rules.includes(".sample-tab:hover .sample-mark,.sample-mark:focus-within{opacity:var(--opaque)}"), rules);
});

test("mygo shows the row while the focus is inside it", () => {
  const drawn = writerOf("mygo")(read(mark()));
  assert.ok(drawn.includes("\tif !(hovered || row.FocusWithin()) {\n\t\trow.Opacity(0)\n\t}"), drawn);
});

test("gpuikit keeps a focus handle of the row by its item and shows the row while the handle holds the focus", () => {
  // rustfmt breaks the lines of the output, so the test reads it without white space.
  const drawn = writerOf("gpuikit")(read(mark())).replace(/\s+/g, "");
  assert.ok(drawn.includes('letfocus=crate::components::part_focus_handle(ElementId::Name(format!("sampleMark/{}",self.item).into()),false,window,cx,);'), drawn);
  assert.ok(drawn.includes("letwithin=focus.contains_focused(window,cx);"), drawn);
  assert.ok(drawn.includes(".track_focus(&focus)"), drawn);
  assert.ok(drawn.includes(".when(!(within),|row|{"), drawn);
});
