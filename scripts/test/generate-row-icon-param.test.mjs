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

// A row over the window that a flag modifier changes stands in an overlay of mygo and returns its element (F1987-36.11): the
// overlay assigns the row that the block declares, so the block declares row once, as the chip ghost of a chip drag lifts its row.
test("a mygo row over the window with a flag modifier declares its row once", () => {
  const ghost = {
    ...sampleChip,
    name: "sampleLifted",
    params: [...sampleChip.params, { name: "lifted", kind: "flag" }, { name: "left", kind: "length" }, { name: "top", kind: "length" }],
    parts: { ...sampleChip.parts, placed: true },
    modifiers: [{ modifier: "lifted", look: { opacity: "ghost-opacity" } }],
    place: { position: "fixed", left: "left", top: "top", over: "window" },
  };
  const block = writerOf("mygo")(readSpec({ components: [ghost] }, DECLARATION)[0]);
  assert.doesNotMatch(block, /row = row :=/, block);
  assert.equal((block.match(/\brow :?= /g) ?? []).length >= 1, true, block);
  assert.match(block, /var row ui\.Element\n\tui\.Overlay\(c, func\(\) \{\n\t\trow = ui\.Row\(/, block);
});

// A placed object of the top layer whose place names the length top keeps both: the length top of its place and the slots of the top
// layer of its window, which gpuikit keeps in a field of another name, so the struct names no field twice (F1982-3).
test("gpuikit keeps the place top and the slots of the top layer of a placed top item apart", () => {
  const target = {
    ...sampleChip,
    name: "sampleTarget",
    params: [...sampleChip.params, { name: "left", kind: "length" }, { name: "top", kind: "length" }],
    parts: { ...sampleChip.parts, placed: true },
    look: { ...sampleChip.look, pointerEvents: "none", topItem: true },
    place: { position: "fixed", left: "left", top: "top", over: "window" },
  };
  const block = writerOf("gpuikit")(readSpec({ components: [target] }, DECLARATION)[0]);
  const struct = /pub struct SampleTarget \{([^}]*)\}/.exec(block)?.[1] ?? "";
  const fields = [...struct.matchAll(/^\s*(\w+):/gm)].map(([, field]) => field);
  assert.deepEqual(fields.filter((field, at) => fields.indexOf(field) !== at), [], `the struct names a field twice: ${fields}`);
});

// pointer-events none of the page holds for the children of the part, which inherit it, so mygo lets the pointer through the part and
// everything inside it (IgnoreInput) and not the box alone (PassThrough): the label of the drop target and the title of the chip ghost
// then give no cover over a native view either (docs/spec/native-surfaces.md#top-layer, F1982-3).
test("mygo lets the pointer through a part of pointerEvents none and its children", () => {
  const ghost = { ...sampleChip, name: "sampleThrough", look: { ...sampleChip.look, pointerEvents: "none" } };
  const block = writerOf("mygo")(readSpec({ components: [ghost] }, DECLARATION)[0]);
  assert.match(block, /\.IgnoreInput\(true\)/, block);
  assert.doesNotMatch(block, /\.PassThrough\(\)/, block);
});

// A plate takes no pointer (pointer-events none on the page), so a named plate of mygo, as the drop preview core.drop, lets the pointer
// through and gives no cover over a native view while a drag goes on over it (docs/spec/native-surfaces.md#top-layer, F1982-3).
test("a named plate of mygo takes no pointer", () => {
  const plate = generator.repositorySpec().find((component) => component.name === "planeDropPreview");
  const block = writerOf("mygo")(plate);
  assert.match(block, /ui\.Box\(s\.binder\.Name\(c, name, ""\)\)[^\n]*\.IgnoreInput\(true\)/, block);
});
