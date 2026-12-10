// An object of the top layer (F2120-5, docs/spec/host-parity.md#components-from-one-spec): a component whose look holds topItem is a
// drawn object of the top layer of a window (docs/spec/native-surfaces.md#top-layer). gpuikit takes the slots of the window and the item
// id with top(slots, id) and draws the block inside TopShape with the radius of its look; the reader takes the mark only on a row and a
// button of a text, and the writers of the page and mygo draw the component as without the mark.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A placed row of the family toast, marked as an object of the top layer, of the radius radius. */
const sampleBox = (look = {}) => ({
  name: "sampleBox",
  family: "toast",
  summary: "a sample box",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", placed: true },
  look: { gap: "toast-gap", radius: "toast-line-h", topItem: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-box" } },
});

/** The components that the reader gives for component, or the message of its error, so a refusal fails by assertion. */
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
/** The text that the writer of target gives for the read component, or the message of its error. */
const written = (target, component, index = 0) => {
  const read = readOne(component);
  if (typeof read === "string") return read;
  try {
    return writerOf(target, index)(read[0]);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};

test("the reader keeps topItem out of the look and refuses a mark that is not true or not on a row or a text button", () => {
  const [read] = readOne(sampleBox());
  assert.equal(read.topItem, true);
  assert.equal(read.look.topItem, undefined, "the parts read a look without the mark");
  assert.match(readOne(sampleBox({ topItem: "yes" })), /the look topItem is not true/);
  const space = { ...sampleBox(), parts: { kind: "space" }, look: { grow: true, topItem: true } };
  assert.match(readOne(space), /the look topItem marks only a row or a button of a text/);
});

test("gpuikit keeps the slots and the id, and draws the block inside TopShape with the radius of its look", () => {
  const block = written("gpuikit", sampleBox());
  for (const line of [
    "    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,",
    "            top: None,",
    "impl SampleBox {\n    fn object(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "    pub fn top(\n        mut self,\n        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,\n        id: impl Into<SharedString>,\n    ) -> Self {",
    "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    '        let radius = self.look.length("toast-line-h");',
    "        crate::components_top::TopShape::of(top, radius, self.object(window, cx))",
  ]) {
    assert.ok(block.includes(line), `the block lacks ${line}:\n${block}`);
  }
  assert.equal(block.match(/impl RenderOnce for SampleBox/g)?.length, 1, "one render");
  assert.ok(written("gpuikit", sampleBox({ radius: "r-1" })).includes('        let radius = self.look.step("r-1");'));
  assert.ok(written("gpuikit", sampleBox({ radius: undefined })).includes("        let radius = Pixels::ZERO;"));
});

test("the page and mygo draw a marked component as an unmarked one", () => {
  const { topItem, ...look } = sampleBox().look;
  assert.equal(topItem, true);
  const unmarked = { ...sampleBox(), look };
  for (const target of ["page", "mygo"]) {
    assert.equal(written(target, sampleBox()), written(target, unmarked), target);
  }
});
