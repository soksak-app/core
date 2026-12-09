// The looks that the popover card of a picker layer takes (F1987-8.65.., docs/spec/host-parity.md#components-from-one-spec): a shadow of
// steps of the scale, which a row of the frame draws at the frame factor; a maxHeight that is a chrome length besides a share of the window;
// and a flag modifier of a row that draws its maxWidth and its maxHeight, the latter at most the window less a step.
// The test reads the spec and the sources and runs the page, mygo and gpuikit writers only; it spawns nothing.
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
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A card row of the family menu of the frame, whose page rules carry the frame factor. */
const card = (look = {}, extra = {}) => ({
  name: "sampleCard",
  family: "menu",
  summary: "a sample card",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "items", kind: "children" }],
  parts: { kind: "row", children: "items", label: "label" },
  look: { direction: "column", frame: true, background: "card", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-card", frame: "carried" } },
  ...extra,
});

const STEP_SHADOW = { y: "u-6", blur: "u-16", opacity: "picker-shadow-alpha" };

test("the reader takes a shadow of steps and refuses one that is no step or no alpha", () => {
  assert.deepEqual(readOne(card({ shadow: STEP_SHADOW })).look.shadow, STEP_SHADOW);
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, y: "picker-max-h" } })), /the look shadow y picker-max-h is no step u- of the scale/);
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, blur: "w-picker" } })), /the look shadow blur w-picker is no step u- of the scale/);
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, opacity: "picker-max-h" } })), /the look shadow opacity picker-max-h is no chrome alpha/);
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, spread: "u-2" } })), /spread/);
});

test("every host draws a shadow of steps at the frame factor of the row", () => {
  const rules = writerOf("page", 1)(readOne(card({ shadow: STEP_SHADOW })));
  const shadow = "box-shadow:0 calc(var(--u-6) * var(--frame-text)) calc(var(--u-16) * var(--frame-text)) rgb(0 0 0 / var(--picker-shadow-alpha))";
  assert.ok(rules.includes(shadow), `the rules lack ${shadow}:\n${rules}`);
  const unframed = writerOf("page", 1)(readOne(card({ shadow: STEP_SHADOW, frame: undefined }, { targets: { page: { class: "sample-card" } } })));
  assert.ok(unframed.includes("box-shadow:0 var(--u-6) var(--u-16) rgb(0 0 0 / var(--picker-shadow-alpha))"), unframed);
  const go = writerOf("mygo")(readOne(card({ shadow: STEP_SHADOW })));
  const goShadow = '.Shadow(0, s.frameLength(s.step("u-6")), s.frameLength(s.step("u-16")), 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("picker-shadow-alpha", ""))))';
  assert.ok(go.includes(goShadow), `the method lacks ${goShadow}:\n${go}`);
  const rust = writerOf("gpuikit")(readOne(card({ shadow: STEP_SHADOW })));
  for (const line of ['color: gpui_kit::black().opacity(d.number("picker-shadow-alpha")),', 'offset: gpui_kit::point(gpui_kit::px(0.), self.look.step("u-6")),',
    'blur_radius: self.look.step("u-16"),']) {
    assert.ok(rust.includes(line), `the component lacks ${line}:\n${rust}`);
  }
});

test("the reader takes a maxHeight of a chrome length besides a share of the window, and refuses another name", () => {
  assert.equal(readOne(card({ maxHeight: "picker-max-h" })).look.maxHeight, "picker-max-h");
  assert.equal(readOne(card({ maxHeight: "set-card-max-h" })).look.maxHeight, "set-card-max-h");
  assert.throws(() => readOne(card({ maxHeight: "picker-shadow-alpha" })), /the look maxHeight picker-shadow-alpha is no chrome length and no chrome share vh of the window/);
  assert.throws(() => readOne(card({ maxHeight: "u-6" })), /the look maxHeight u-6 is no chrome length and no chrome share vh of the window/);
});

test("every host draws a maxHeight of a chrome length at the frame factor of the row", () => {
  const rules = writerOf("page", 1)(readOne(card({ maxHeight: "picker-max-h" })));
  assert.ok(rules.includes("max-height:calc(var(--picker-max-h) * var(--frame-text))"), rules);
  const go = writerOf("mygo")(readOne(card({ maxHeight: "picker-max-h" })));
  assert.ok(go.includes('.MaxHeight(s.frameLength(float32(s.options.Declared.ChromeNumber("picker-max-h", "px"))))'), go);
  const rust = writerOf("gpuikit")(readOne(card({ maxHeight: "picker-max-h" })));
  assert.ok(rust.includes('.max_h(self.look.length("picker-max-h"))'), rust);
  assert.ok(rust.includes("fn render(self, _: &mut Window, _: &mut App)"), `a height of a length reads no window:\n${rust}`);
  // A share of the window stays as the dialog card draws it.
  const share = writerOf("gpuikit")(readOne(card({ maxHeight: "set-card-max-h" })));
  assert.ok(share.includes('.max_h(window.viewport_size().height * (d.unit("set-card-max-h", "vh") / 100.))'), share);
});
