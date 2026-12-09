// A row of the height of its padding and of the width fill (F1987-6.46, docs/spec/host-parity.md#components-from-one-spec): the caption of
// a section is one line of a text step between the top and the bottom side of its padding, and the layout of the set in each host reads
// that height from the generated component in place of a number of its own.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A named row of the family sidebar whose height is the line of caption between the top and the bottom side of its padding. */
const sampleCaption = (look = {}) => ({
  name: "sampleCaption",
  family: "sidebar",
  summary: "a sample caption of a section",
  element: "name",
  role: "listitem",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "item", kind: "item" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", label: "label" },
  look: { align: "center", gap: "u-3", fixed: true, width: "fill", padding: ["u-3", "u-4", "u-1", "u-4"], height: { text: "caption", space: "padding" }, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-caption" } },
});

test("a row of the height of its padding gives that height to a layout of each host", () => {
  const [component] = readOne(sampleCaption());
  // The page sets the height as a property of the root, which the row and a rule of a layout read; the padding lies inside it.
  const css = writerOf("page", 1)(component);
  assert.match(css, /:root\{--sample-caption-height:calc\(var\(--line-caption\) \+ var\(--u-3\) \+ var\(--u-1\)\)\}/);
  assert.match(css, /\.sample-caption\{[^}]*height:var\(--sample-caption-height\);box-sizing:border-box/);
  assert.match(css, /\.sample-caption\{[^}]*padding:var\(--u-3\) var\(--u-4\) var\(--u-1\) var\(--u-4\)/);
  // mygo draws the row at the height of its method, which a layout reads.
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /\.Height\(s\.sampleCaptionHeight\(\)\)/);
  assert.match(mygo, /func \(s \*Shell\) sampleCaptionHeight\(\) float32 \{\n\treturn s\.step\("line-caption"\) \+ s\.step\("u-3"\) \+ s\.step\("u-1"\)\n\}/);
  // gpuikit draws the row at the height of its function, at the look of the row: a row of no frame takes the frame factor 1.
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /\.h\(sample_caption_height\(&self\.look\)\)/);
  assert.match(gpuikit, /pub fn sample_caption_height\(look: &FrameLook\) -> Pixels \{\n {4}let look = look\.unframed\(\);\n {4}look\.step\("line-caption"\) \+ look\.step\("u-3"\) \+ look\.step\("u-1"\)\n\}/);
  // A side of u-0 adds nothing.
  const [flush] = readOne(sampleCaption({ padding: ["u-0", "u-4"] }));
  assert.match(writerOf("page", 1)(flush), /--sample-caption-height:calc\(var\(--line-caption\)\)/);
  // The line may be a line step of its own, the loose line of a text step, in place of the line of the text step.
  const [loose] = readOne(sampleCaption({ height: { line: "line-loose-caption", space: "padding" } }));
  assert.match(writerOf("page", 1)(loose), /--sample-caption-height:calc\(var\(--line-loose-caption\) \+ var\(--u-3\) \+ var\(--u-1\)\)/);
  assert.match(writerOf("mygo")(loose), /return s\.step\("line-loose-caption"\) \+ s\.step\("u-3"\) \+ s\.step\("u-1"\)/);
  assert.match(writerOf("gpuikit")(loose), /look\.step\("line-loose-caption"\) \+ look\.step\("u-3"\) \+ look\.step\("u-1"\)/);
  assert.throws(() => readOne(sampleCaption({ height: { line: "size-caption", space: "padding" } })), /line size-caption is no step line- of the scale/);
  assert.throws(() => readOne(sampleCaption({ height: { text: "caption", line: "line-loose-caption", space: "padding" } })), /either a text, a line or a metric/);
});

test("a row of the width fill fills the width of its container in each host", () => {
  const [component] = readOne(sampleCaption());
  assert.match(writerOf("page", 1)(component), /\.sample-caption\{[^}]*width:var\(--fill\)/);
  assert.match(writerOf("mygo")(component), /\.FillWidth\(\)/);
  assert.match(writerOf("gpuikit")(component), /\.w_full\(\)/);
  // A row of no such height draws no height of its own and gives none.
  const [plain] = readOne(sampleCaption({ height: undefined }));
  assert.doesNotMatch(writerOf("page", 1)(plain), /:root|height/);
  assert.doesNotMatch(writerOf("mygo")(plain), /Height/);
  assert.doesNotMatch(writerOf("gpuikit")(plain), /_height/);
});

test("the height of the padding needs a row with a padding of space steps", () => {
  for (const [look, refusal] of [
    [{ padding: undefined }, /the look height of the padding needs a padding/],
    [{ padding: ["section-head-pad"] }, /the look height of the padding needs a padding of steps u- of the scale/],
    [{ height: { text: "nothing", space: "padding" } }, /the look height text nothing is no text step of the scale/],
    [{ height: { text: "caption", space: "padding", extra: 1 } }, /extra/],
  ]) {
    assert.throws(() => readOne(sampleCaption(look)), refusal);
  }
});

test("a row of a chrome metric height draws that height in each host (F1987-6.50)", () => {
  // The status line of a card sidebar is as high as a card footer, the chrome metric foot-h, so its rule lines up with the neighbouring
  // cards. The page has drawn such a height; mygo and gpuikit draw it too, so no caller sets it by hand.
  const [component] = readOne(sampleCaption({ height: "foot-h", padding: undefined }));
  assert.match(writerOf("page", 1)(component), /\.sample-caption\{[^}]*height:var\(--foot-h\)/);
  assert.match(writerOf("mygo")(component), /\.Height\(s\.metrics\.footH\)/);
  assert.match(writerOf("gpuikit")(component), /\.h\(self\.look\.length\("foot-h"\)\)/);
  // A row of the frame reads the metric at the frame factor.
  const [framed] = readOne(sampleCaption({ height: "foot-h", padding: undefined, frame: true }));
  assert.match(writerOf("mygo")(framed), /\.Height\(s\.frameLength\(s\.metrics\.footH\)\)/);
  assert.match(writerOf("gpuikit")(framed), /\.h\(self\.look\.length\("foot-h"\)\)/);
});
