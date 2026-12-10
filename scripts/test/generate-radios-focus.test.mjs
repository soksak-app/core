// The focus of an item of radios (F1987-55.02, docs/spec/host-parity.md#components-from-one-spec): the item state focus draws a line of
// ringWidth in the color ring inside the edge of the item while the keys focus it, over the ring of a checked item. The page writes the
// outline of :focus-visible at the negative offset of its width, mygo strokes it inside the box of the radio in place of the ring of the
// theme, and gpuikit lays an inset shadow of that width on focus_visible. The test reads the spec and runs the writers only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CONTROLS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/controls.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const FOCUS = { state: "focus", look: { ring: "rail", ringWidth: "focus-outline" } };
const segmented = (focus) => {
  const raw = structuredClone(CONTROLS.components.find((each) => each.name === "controlsSegmented"));
  raw.parts.item.states = raw.parts.item.states.filter((state) => state.state !== "focus");
  if (focus !== undefined) raw.parts.item.states.push(focus);
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the reader takes the item state focus of a ring and its width, and refuses a focus of no width or of another look", () => {
  assert.doesNotThrow(() => read(segmented(FOCUS)));
  assert.throws(() => read(segmented({ state: "focus", look: { ring: "rail" } })), /the item state focus needs a ring and a ringWidth/);
  assert.throws(() => read(segmented({ state: "focus", look: { ring: "rail", ringWidth: "nothing" } })), /the item state focus ringWidth nothing is no chrome length/);
  assert.throws(() => read(segmented({ state: "focus", look: { ring: "rail", ringWidth: "focus-outline", color: "fg" } })), /the item state focus draws only its ring/);
  assert.throws(() => read(segmented({ state: "checked", look: { ring: "rail", ringWidth: "focus-outline" } })), /the item state checked has no ringWidth/);
});

test("the segmented choice of the spec draws the focus ring of the design in rail", () => {
  const states = CONTROLS.components.find((each) => each.name === "controlsSegmented").parts.item.states;
  assert.deepEqual(states.find((state) => state.state === "focus")?.look, FOCUS.look);
});

test("the page draws the focus as an outline inside the edge of the item", () => {
  const css = write("page", "css")(read(segmented(FOCUS))).split("\n");
  assert.ok(css.includes(".set-segmented__b:focus-visible{outline:var(--focus-outline) solid var(--rail);outline-offset:calc(0px - var(--focus-outline))}"), css.join("\n"));
  assert.ok(!write("page", "css")(read(segmented(undefined))).includes(":focus-visible"));
});

test("mygo strokes the focus inside the radio in place of the ring of the theme, after the ring of a checked radio", () => {
  const go = write("mygo", "go")(read(segmented(FOCUS)));
  assert.ok(go.includes("\t\t\tfocused := button.FocusVisible()\n"), go);
  assert.ok(go.includes("\t\t\tbutton.FocusRing(false).DrawOver(func(painter *ui.Painter, box ui.Rect) {\n"), go);
  assert.ok(go.includes("\t\t\t\tif focused {\n\t\t\t\t\tpainter.Stroke(box, s.palette.Rail, s.metrics.setRIn, float32(s.options.Declared.ChromeNumber(\"focus-outline\", \"px\")))\n\t\t\t\t}\n"), go);
  assert.ok(go.indexOf("if on {\n\t\t\t\t\tpainter.Stroke(box,") < go.indexOf("if focused {"), go);
  const plain = write("mygo", "go")(read(segmented(undefined)));
  assert.ok(!plain.includes("FocusVisible") && !plain.includes("FocusRing(false)"), plain);
});

test("gpuikit lays the focus as an inset shadow of its width on focus_visible, after the ring of a checked radio", () => {
  const rust = write("gpuikit", "rust")(read(segmented(FOCUS)));
  assert.ok(rust.includes("                .focus_visible(move |style| style.shadow(focus_ring))\n"), rust);
  assert.ok(rust.includes("                spread_radius: d.length(\"focus-outline\"),\n"), rust);
  assert.ok(rust.includes("                color: p.rail.into(),\n"), rust);
  const plain = write("gpuikit", "rust")(read(segmented(undefined)));
  assert.ok(!plain.includes("focus_visible") && !plain.includes("focus_ring"), plain);
});
