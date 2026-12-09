// The check of the order of layered parts in gpuikit (F1987-14.15): GPUI paints the children of a div in the order they are added, so a
// hand parent adds the siblings of a part of a LAYER in the order of their LAYER, as the page and mygo order them by their z-index.
import assert from "node:assert/strict";
import test from "node:test";

import { auditLayerOrder, auditRepository, layersOf } from "../check-layer-order.mjs";

// A generated block of a part of the layer rail (3) and one of the layer grip (2), as the generator writes them.
const GENERATED = [
  "// generated:begin sampleRail by scripts/generate-components.mjs from docs/spec/components/sample.json; edit the spec, not this block",
  "pub struct SampleRail {",
  "    children: Vec<AnyElement>,",
  "}",
  "",
  "impl SampleRail {",
  "    /// LAYER is the level of the layer of the part: its holder adds the siblings in the order of their LAYER.",
  "    pub const LAYER: u8 = 3;",
  "",
  "    pub fn new() -> Self {",
  "        Self { children: Vec::new() }",
  "    }",
  "}",
  "// generated:end sampleRail",
  "// generated:begin sampleGrip by scripts/generate-components.mjs from docs/spec/components/sample.json; edit the spec, not this block",
  "pub struct SampleGrip;",
  "impl SampleGrip {",
  "    pub const LAYER: u8 = 2;",
  "}",
  "// generated:end sampleGrip",
].join("\n");

test("the layers are read from the LAYER constants of the generated parts", () => {
  assert.deepEqual([...layersOf([GENERATED])], [["SampleRail", 3], ["SampleGrip", 2]]);
});

test("a hand parent that adds a layered part before a sibling of a lower layer is a finding at the line of that sibling", () => {
  const layers = layersOf([GENERATED]);
  const text = [
    "fn render(self) -> impl IntoElement {",
    "    div()",
    "        .child(SampleRail::new())",
    "        .child(Label::new(\"x\"))",
    "        .child(SampleGrip::new())",
    "}",
  ].join("\n");
  assert.deepEqual(auditLayerOrder("packages/workbench-gpuikit/src/components_sample.rs", text, layers), [
    { file: "packages/workbench-gpuikit/src/components_sample.rs", line: 4, what: "adds Label (layer 0) after SampleRail (layer 3); GPUI paints the later child over the earlier, so the siblings go in the order of their LAYER" },
    { file: "packages/workbench-gpuikit/src/components_sample.rs", line: 5, what: "adds SampleGrip (layer 2) after SampleRail (layer 3); GPUI paints the later child over the earlier, so the siblings go in the order of their LAYER" },
  ]);
});

test("siblings in the order of their LAYER, the children of a nested parent and those of another statement are no finding", () => {
  const layers = layersOf([GENERATED]);
  const text = [
    "fn render(self) -> impl IntoElement {",
    "    // .child(SampleRail::new()).child(Label::new()) in a comment",
    "    let rail = div().child(SampleRail::new());",
    "    div()",
    "        .child(Label::new(\"x\"))",
    "        .child(div().child(SampleRail::new()).child(SampleRail::new()))",
    "        .child(SampleGrip::new())",
    "        .child(SampleRail::new())",
    "        .child(\".child(Label::new())\")",
    "}",
  ].join("\n");
  assert.deepEqual(auditLayerOrder("x.rs", text, layers).map(({ line }) => line), [9]);
  // The string literal is a child too, of no layer, after a part of the layer rail; without it, the order is clean.
  assert.deepEqual(auditLayerOrder("x.rs", text.replace("        .child(\".child(Label::new())\")\n", ""), layers), []);
});

test("the gpuikit workbench adds its layered parts in the order of their LAYER", () => {
  assert.deepEqual(auditRepository(), []);
});
