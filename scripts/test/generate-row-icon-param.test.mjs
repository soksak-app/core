// A row of nested parts whose icon child draws an icon parameter takes that parameter on every host (F1982-3): the chip ghost of a
// drag of the chip of a layer, layerChipGhost of docs/spec/components/card.json, draws the grip of the chip. mygo reads the icon in
// the body of its draw method, so the method takes it as a string parameter as a button of an icon does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A named row of nested parts: an icon of the parameter mark, a text and the slot of its children. */
const sampleChip = {
  name: "sampleChip",
  family: "card",
  summary: "a sample chip",
  element: "name",
  role: "group",
  params: [
    { name: "name", kind: "element" },
    { name: "label", kind: "text" },
    { name: "title", kind: "text" },
    { name: "mark", kind: "icon", default: "settings-grip" },
    { name: "children", kind: "children" },
  ],
  parts: {
    kind: "row",
    label: "label",
    children: [
      { kind: "icon", icon: "mark", look: { size: "set-text-help", stroke: "design", color: "muted" } },
      { kind: "text", text: "title", look: { size: "set-text-xs", wrap: "none" } },
      { kind: "slot", children: "children" },
    ],
  },
  look: { align: "center", gap: "set-chip-gap" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-chip" } },
};

const writerOf = (target) => generator.TARGETS.find((entry) => entry.target === target).write;

test("a row of nested parts takes the icon parameter of its icon child in mygo", () => {
  const block = writerOf("mygo")(readSpec({ components: [sampleChip] }, DECLARATION)[0]);
  const signature = /func \(s \*Shell\) sampleChip\(([^)]*)\)/.exec(block)?.[1];
  assert.ok(signature, block);
  assert.match(signature, /\bmark\b[^,]*string|\bmark string/, `the signature ${signature} takes no mark`);
  assert.match(block, /s\.declaredIcon\(mark, "design"\)/);
});

// An object of the top layer that takes no pointer (pointerEvents none) is an item of no input (docs/spec/native-surfaces.md#top-layer):
// gpuikit records its box as an item of input false, so the layer draws it and its hit takes no point there, as the chip ghost of a
// chip drag; an object that takes the pointer keeps the item of input.
test("gpuikit records a top item that takes no pointer as an item of no input", () => {
  const ghost = { ...sampleChip, name: "sampleGhost", look: { ...sampleChip.look, pointerEvents: "none", topItem: true } };
  const block = writerOf("gpuikit")(readSpec({ components: [ghost] }, DECLARATION)[0]);
  assert.match(block, /crate::components_top::TopShape::of\(top, radius, self\.object\(window, cx\)\)\.no_input\(\)/, block);
  const taking = writerOf("gpuikit")(readSpec({ components: [{ ...ghost, name: "sampleMenu", look: { ...sampleChip.look, topItem: true } }] }, DECLARATION)[0]);
  assert.doesNotMatch(taking, /no_input/);
});
