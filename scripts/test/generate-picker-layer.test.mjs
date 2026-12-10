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
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, y: "picker-shadow-alpha" } })), /the look shadow y picker-shadow-alpha is no step u- of the scale and no chrome length/);
  assert.throws(() => readOne(card({ shadow: { ...STEP_SHADOW, blur: "w-picker" } })), /the look shadow blur w-picker is no step u- of the scale and no chrome length/);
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

/** A card row of a flag grouped whose modifier widens it and bounds its height by a chrome length and by the window less a step. */
const GROUPED = { modifier: "grouped", look: { maxWidth: "w-picker-grouped", maxHeight: { length: "picker-grouped-max-h", margin: "u-12" } } };
const grouped = (modifier = GROUPED) => card({ maxWidth: "w-picker", maxHeight: "picker-max-h" }, {
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "items", kind: "children" }, { name: "grouped", kind: "flag" }],
  modifiers: [modifier],
});

test("the reader takes a modifier of a row that draws its maxWidth and maxHeight, and refuses another field", () => {
  assert.deepEqual(readOne(grouped()).modifiers[0].look, GROUPED.look);
  assert.throws(() => readOne(grouped({ modifier: "grouped", look: { maxWidth: "w-picker-grouped", background: "card" } })), /the modifier grouped of a bound draws only maxWidth and maxHeight/);
  assert.throws(() => readOne(grouped({ modifier: "grouped", look: { maxWidth: "picker-max-h" } })), /the modifier grouped maxWidth picker-max-h is no width step w- of the scale/);
  assert.throws(() => readOne(grouped({ modifier: "grouped", look: { maxHeight: { length: "picker-grouped-max-h", margin: "picker-max-h" } } })),
    /the modifier grouped maxHeight margin picker-max-h is no step u- of the scale/);
  assert.throws(() => readOne(grouped({ modifier: "grouped", look: { maxHeight: { length: "u-12", margin: "u-12" } } })),
    /the modifier grouped maxHeight u-12 is no chrome length/);
});

test("the page marks a grouped row by its class and bounds it by the window less the margin at the frame factor", () => {
  const rules = writerOf("page", 1)(readOne(grouped()));
  const rule = ".sample-card--grouped{max-width:calc(var(--w-picker-grouped) * var(--frame-text));"
    + "max-height:min(calc(var(--picker-grouped-max-h) * var(--frame-text)),calc(var(--viewport-h) - calc(var(--u-12) * var(--frame-text))))}";
  assert.ok(rules.includes(rule), `the rules lack ${rule}:\n${rules}`);
  const factory = writerOf("page")(readOne(grouped()));
  assert.ok(factory.includes('export function sampleCardApply(root, { name, label = "", grouped = false } = {}) {'), factory);
  assert.ok(factory.includes('root.classList.toggle("sample-card--grouped", grouped);'), factory);
});

test("mygo and gpuikit draw the grouped bounds while the flag is set", () => {
  const go = writerOf("mygo")(readOne(grouped()));
  assert.ok(go.includes("func (s *Shell) sampleCard(c *ui.Context, name, label string, items func(), grouped bool) {"), go);
  const goBounds = 'row.MaxWidth(s.frameLength(s.step("w-picker-grouped"))).MaxHeight(min(s.frameLength(float32(s.options.Declared.ChromeNumber("picker-grouped-max-h", "px"))), '
    + 's.windowLess(c, s.frameLength(s.step("u-12")))))';
  assert.ok(go.includes(`if grouped {\n\t\t${goBounds}\n\t}`), `the method lacks ${goBounds}:\n${go}`);
  const rust = writerOf("gpuikit")(readOne(grouped()));
  assert.ok(rust.includes("fn render(self, window: &mut Window, _: &mut App)"), rust);
  for (const line of [".when(self.grouped, |row| {", 'row.max_w(self.look.step("w-picker-grouped")).max_h(', '.length("picker-grouped-max-h")',
    '.min(window.viewport_size().height - self.look.step("u-12"))']) {
    assert.ok(rust.includes(line), `the component lacks ${line}:\n${rust}`);
  }
  const cards = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/cards.go"), "utf8");
  assert.ok(cards.includes("func (s *Shell) windowLess(c *ui.Context, length float32) float32"), "mygo has no windowLess");
});

const source = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the page scrolls a row of the page target scroll, which the other hosts scroll in an inner list, and keeps a ratio radius unscaled", () => {
  const rules = writerOf("page", 1)(readOne(card({ radius: { ratio: "r-sm-ratio" } }, { targets: { page: { class: "sample-card", frame: "carried", scroll: true } } })));
  for (const declaration of ["overflow-y:auto", "scrollbar-width:thin", "border-radius:round(calc(var(--r) * var(--r-sm-ratio)),var(--pixel))"]) {
    assert.ok(rules.includes(declaration), `the rules lack ${declaration}:\n${rules}`);
  }
  assert.throws(() => readOne(card({}, { targets: { page: { class: "sample-card", scroll: "y" } } })), /the page scroll is not true/);
});

test("the picker layer is the generated pickerLayer card inside the placement of each host", async () => {
  const spec = JSON.parse(source("docs/spec/components/menu.json")).components.find((component) => component.name === "pickerLayer");
  assert.ok(spec !== undefined, "menu.json has no pickerLayer");
  assert.deepEqual(spec.look.shadow, STEP_SHADOW);
  assert.equal(spec.look.maxHeight, "picker-max-h");
  assert.deepEqual(spec.modifiers, [GROUPED]);
  assert.equal(spec.targets.page.class, "picker");
  assert.ok(source("packages/workbench/plane.js").includes("pickerLayerApply(pickerEl, {"), "plane.js does not mark the picker by the generated factory");
  const css = source("packages/workbench/app.css");
  assert.ok(!css.includes(".picker{position:absolute;z-index:41;min-width"), "app.css keeps the hand picker card");
  const go = source("packages/workbench-mygo/src/components_picker.go");
  assert.ok(go.includes("ui.PopoverBase(") && go.includes('s.pickerLayer(c, "core.picker.layer", layer.title,'), "mygo does not hold the generated card in its popover");
  assert.ok(!go.includes(".Shadow(0, metrics.shadowY"), "mygo keeps the hand card");
  const rust = source("packages/workbench-gpuikit/src/components_picker.rs");
  assert.ok(rust.includes("PickerLayer::new(") && rust.includes("Positioner::side(") && rust.includes("deferred("), "gpuikit does not hold the generated card in its positioner");
  assert.ok(!rust.includes("pub fn picker_size(") && !rust.includes(".shadow(vec![BoxShadow {"), "gpuikit keeps the hand card");
  const exposure = JSON.parse(source("packages/workbench/exposure.json"));
  assert.ok(JSON.stringify(exposure).includes('"name":"core.picker.layer"'), "the exposure declares no element core.picker.layer");
  const { coverage } = await import("../component-coverage.mjs");
  const inventory = JSON.parse(source("docs/spec/component-inventory.json"));
  const state = coverage(inventory, source).find((part) => part.name === "pickerLayer");
  assert.equal(state.fromSpec, true, `pickerLayer is drawn by hand: ${JSON.stringify(state.hand)}`);
});
