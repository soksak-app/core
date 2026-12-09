// A held object of the top layer (F1987-25.28): a component whose look holds hold, beside topItem, reports the pointer on it and keeps
// the focus handle of its holder, as a toast that the pointer or the focus holds (docs/spec/notifications.md#toasts). gpuikit takes a
// crate::components::Hold with hold(hold) and gives it the div of the object, so its caller draws no element around the part; the page
// and mygo read the pointer and the focus from the element that the part gives, so their writers draw the component as without the mark.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A placed row of the family toast of the top layer, held when hold is true. */
const sampleBox = (look = {}) => ({
  name: "sampleBox",
  family: "toast",
  summary: "a sample box",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", placed: true },
  look: Object.fromEntries(Object.entries({ gap: "toast-gap", topItem: true, hold: true, ...look }).filter(([, value]) => value !== undefined)),
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-box" } },
});

const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const written = (target, component, index = 0) => writerOf(target, index)(readOne(component)[0]);

test("the reader keeps hold out of the look and refuses it when it is not true or not on a row", () => {
  const [read] = readOne(sampleBox());
  assert.equal(read.hold, true);
  assert.equal(read.look.hold, undefined);
  assert.match(readOne(sampleBox({ hold: "yes" })), /the look hold is not true/);
  assert.equal(readOne(sampleBox({ topItem: undefined }))[0].hold, true);
  const text = { ...sampleBox(), parts: { kind: "text", text: "label" }, params: [{ name: "label", kind: "text" }] };
  assert.match(readOne(text), /the look hold needs a row/);
});

test("gpuikit keeps the hold and gives it the div of the object, which it draws inside TopShape", () => {
  const block = written("gpuikit", sampleBox());
  for (const line of ["    hold: Option<crate::components::Hold>,", "            hold: None,",
    "    pub fn hold(mut self, hold: crate::components::Hold) -> Self {",
    "    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {",
    "        let hold = self.hold.take();",
    "        let object = self.object(window, cx);",
    "        crate::components_top::TopShape::of(top, radius, crate::components::Hold::on(hold, object))"]) {
    assert.ok(block.includes(line), `the block lacks ${line}:\n${block}`);
  }
  assert.ok(!written("gpuikit", sampleBox({ hold: undefined })).includes("hold"), "an object of no hold keeps none");
});

test("the page and mygo draw a held component as without the mark", () => {
  for (const [target, index] of [["page", 0], ["page", 1], ["mygo", 0]]) {
    assert.equal(written(target, sampleBox(), index), written(target, sampleBox({ hold: undefined }), index), target);
  }
});

test("gpuikit gives the hold the div of a held row of the base layer, which it draws without TopShape", () => {
  const block = written("gpuikit", sampleBox({ topItem: undefined }));
  for (const line of ["    hold: Option<crate::components::Hold>,", "            hold: None,",
    "    pub fn hold(mut self, hold: crate::components::Hold) -> Self {",
    "    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {",
    "        let hold = self.hold.take();",
    "        let object = self.object(window, cx);",
    "        crate::components::Hold::on(hold, object)"]) {
    assert.ok(block.includes(line), `the block lacks ${line}:\n${block}`);
  }
  assert.ok(!block.includes("TopShape"), `a row of the base layer draws no TopShape:\n${block}`);
});
