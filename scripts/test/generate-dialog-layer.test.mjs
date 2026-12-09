// The layer and the dialog card, two forms of a row that any dialog of the workbench takes (F1987-8.64,
// docs/spec/host-parity.md#components-from-one-spec): a layer covers the window over every other layer at its chrome z-index, dims what
// lies under it in black at its chrome alpha and holds its card; a dialog card is a named row of the role dialog, at most a share of the
// window high, with the radius of the theme at a chrome ratio and the line height that its texts inherit. The page draws no dim where
// the dialog document of the native modal dims the window (docs/spec/native-modals.md), a flag of the spec. The debug view is the first
// dialog that takes them (debugScrim and debugCard of docs/spec/components/debug.json).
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
const source = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A layer of the family debug over the window. */
const layer = (look = {}, page = {}) => ({
  name: "sampleLayer",
  family: "debug",
  summary: "a sample layer",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "card", kind: "children" }],
  parts: { kind: "row", children: "card", label: "label", placed: true },
  look: { layer: "dialog-layer-z", dim: "scrim-alpha", direction: "column", align: "center", padding: ["set-card-top", "u-0", "u-0", "u-0"], ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-layer", ...page } },
});

/** A dialog card of the family debug. */
const card = (look = {}) => ({
  name: "sampleCard",
  family: "debug",
  summary: "a sample dialog card",
  element: "name",
  role: "dialog",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "parts", kind: "children" }],
  parts: { kind: "row", children: "parts", label: "label" },
  look: {
    direction: "column", width: "w-debug-card", maxHeight: "set-card-max-h", background: "card", border: { sides: ["top", "right", "bottom", "left"], color: "edge" },
    radius: { ratio: "r-sm-ratio" }, shadow: "set-card-shadow", clip: true, line: "line-height", ...look,
  },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-card" } },
});

test("the reader takes a layer and refuses a layer that is no overlay of its own", () => {
  assert.equal(readOne(layer()).look.layer, "dialog-layer-z");
  assert.throws(() => readOne(layer({ layer: "set-card-top" })), /the look layer set-card-top is no chrome z-index/);
  assert.throws(() => readOne(layer({ dim: "set-card-top" })), /the look dim set-card-top is no chrome alpha/);
  assert.throws(() => readOne(layer({ layer: undefined })), /the look dim needs a layer/);
  assert.throws(() => readOne({ ...layer(), parts: { kind: "row", children: "card", label: "label" } }), /a layer is placed by its caller/);
  assert.throws(() => readOne(layer({}, { dim: "page" })), /the page dim page is not document/);
  assert.throws(() => readOne(layer({ dim: undefined }, { dim: "document" })), /the page dim needs a look dim/);
});

test("the reader takes a dialog card and refuses a height that is no share of the window and a ratio that is no chrome number", () => {
  assert.equal(readOne(card()).role, "dialog");
  // A chrome length is a maxHeight too (F1987-8.66); a ratio is neither.
  assert.throws(() => readOne(card({ maxHeight: "scrim-alpha" })), /the look maxHeight scrim-alpha is no chrome length and no chrome share vh of the window/);
  assert.throws(() => readOne(card({ radius: { ratio: "set-card-top" } })), /the look radius ratio set-card-top is no chrome ratio/);
  assert.throws(() => readOne(card({ line: "set-card-top" })), /the look line set-card-top is no chrome ratio/);
  assert.throws(() => readOne({ ...card(), parts: { kind: "row", children: "parts" } }), /a row of the role dialog needs a label/);
});

test("the page covers the window at the chrome z-index, dims unless the dialog document dims, and draws the card", () => {
  const rules = writerOf("page", 1)(readOne(layer()));
  for (const declaration of ["position:fixed", "inset:0", "z-index:var(--dialog-layer-z)", "flex-direction:column", "align-items:center",
    "padding:var(--set-card-top) 0 0 0", "background:rgb(0 0 0 / var(--scrim-alpha))"]) {
    assert.ok(rules.includes(declaration), `the rules lack ${declaration}:\n${rules}`);
  }
  const undimmed = writerOf("page", 1)(readOne(layer({}, { dim: "document" })));
  assert.ok(!undimmed.includes("background:"), `the page dims under the dialog document:\n${undimmed}`);
  const cardRules = writerOf("page", 1)(readOne(card()));
  for (const declaration of ["max-height:var(--set-card-max-h)", "border-radius:round(calc(var(--r) * var(--r-sm-ratio)),var(--pixel))",
    "line-height:var(--line-height)", "box-shadow:0 var(--set-card-shadow-y) var(--set-card-shadow-blur) rgb(0 0 0 / var(--set-card-shadow-opacity))",
    "width:var(--w-debug-card)", "overflow:hidden"]) {
    assert.ok(cardRules.includes(declaration), `the rules lack ${declaration}:\n${cardRules}`);
  }
  const factory = writerOf("page")(readOne(card()));
  for (const line of ['root.setAttribute("role", "dialog");', 'root.setAttribute("aria-modal", "true");', 'root.setAttribute("aria-label", label);', "root.dataset.expose = name;"]) {
    assert.ok(factory.includes(line), `the factory lacks ${line}:\n${factory}`);
  }
  assert.ok(writerOf("page")(readOne(layer())).includes('root.setAttribute("role", "group");'));
});

test("mygo returns the watched modal layer over the window and draws the focusable card", () => {
  const method = writerOf("mygo")(readOne(layer()));
  assert.ok(method.includes("func (s *Shell) sampleLayer(c *ui.Context, name, label string, card func()) ui.Element {"), method);
  for (const call of ['return s.binder.Watched(ui.Column(s.binder.Name(c, name, ""))).Absolute().Left(0).Top(0).Right(0).Bottom(0)', ".KeepAll().Modal()",
    '.Background(ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("scrim-alpha", ""))))', ".Padding(s.metrics.setCardTop, 0, 0, 0)",
    ".AlignItems(ui.Center)", ".Role(ui.RoleGroup).Label(label)"]) {
    assert.ok(method.includes(call), `the method lacks ${call}:\n${method}`);
  }
  const drawn = writerOf("mygo")(readOne(card()));
  for (const call of ['.MaxHeight(s.windowShare(c, "set-card-max-h"))', '.Radius(s.radiusRatio("r-sm-ratio"))',
    '.LineHeight(float32(s.options.Declared.ChromeNumber("line-height", "")))', ".Focusable().FocusRing(false)", ".Role(ui.RoleDialog).Label(label)",
    '.Shadow(0, s.metrics.setCardShadowY, s.metrics.setCardShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-card-shadow-opacity", ""))))']) {
    assert.ok(drawn.includes(call), `the method lacks ${call}:\n${drawn}`);
  }
});

test("gpuikit fills the holder that the Dialog of gpui_base places, dims it and draws the card at a share of the window", () => {
  const component = writerOf("gpuikit")(readOne(layer()));
  for (const call of [".size_full()", '.bg(gpui_kit::black().opacity(d.number("scrim-alpha")))', ".flex_col()", ".items_center()", '"group"']) {
    assert.ok(component.includes(call), `the component lacks ${call}:\n${component}`);
  }
  const drawn = writerOf("gpuikit")(readOne(card()));
  for (const call of ["fn render(self, window: &mut Window, _: &mut App)", '.max_h(window.viewport_size().height * (d.unit("set-card-max-h", "vh") / 100.))',
    '.rounded(self.look.radius_ratio("r-sm-ratio"))', '.line_height(gpui_kit::relative(d.number("line-height")))', '"dialog"']) {
    assert.ok(drawn.includes(call), `the component lacks ${call}:\n${drawn}`);
  }
  const components = source("packages/workbench-gpuikit/src/components.rs");
  assert.ok(components.includes('"dialog" => Role::Dialog,'), "accessible names no role dialog");
  assert.ok(components.includes("pub fn radius_ratio(&self, name: &str) -> Pixels"), "FrameLook has no radius_ratio");
  const cards = source("packages/workbench-mygo/src/cards.go");
  assert.ok(cards.includes("func (s *Shell) radiusRatio(name string) float32"), "mygo has no radiusRatio");
  assert.ok(cards.includes("func (s *Shell) windowShare(c *ui.Context, name string) float32"), "mygo has no windowShare");
});

test("the debug view takes the layer and the dialog card from the spec in every host", () => {
  const spec = Object.fromEntries(JSON.parse(source("docs/spec/components/debug.json")).components.map((component) => [component.name, component]));
  assert.equal(spec.debugScrim?.look.layer, "dialog-layer-z");
  assert.equal(spec.debugScrim.look.dim, "scrim-alpha");
  assert.equal(spec.debugScrim.targets.page.dim, "document");
  assert.equal(spec.debugCard?.role, "dialog");
  assert.deepEqual(spec.debugCard.look.radius, { ratio: "r-sm-ratio" });
  assert.equal(spec.debugCard.look.maxHeight, "set-card-max-h");
  const page = source("packages/workbench/components-debug.js");
  assert.ok(page.includes("debugScrimElement(") && page.includes("debugCardElement("), "the page does not call the generated layer and card");
  const css = source("packages/workbench/app.css");
  assert.ok(!/^\.set-scrim\{/m.test(css) && !/^\.set-card\{/m.test(css) && !/^\.dbg-card\{width/m.test(css), "app.css keeps the hand scrim or card");
  const go = source("packages/workbench-mygo/src/debug_screen.go");
  assert.ok(go.includes("s.debugScrim(c, ") && go.includes("s.debugCard(c, "), "mygo does not draw the generated layer and card");
  const goParts = source("packages/workbench-mygo/src/components_debug.go");
  assert.ok(!goParts.includes("func (s *Shell) drawDebugScrim(") && !goParts.includes("func (s *Shell) drawDebugCard("), "mygo keeps the hand scrim or card");
  const rust = source("packages/workbench-gpuikit/src/components_debug.rs");
  // gpui_base::Dialog keeps the focus and Escape and holds the generated layer, which holds the card.
  assert.ok(rust.includes("DebugScrim::new(") && rust.includes("DebugCard::new(") && rust.includes("Dialog::new(cx)"), "gpuikit does not compose the generated layer and card in its Dialog");
  assert.ok(!rust.includes(".popup(card)"), "gpuikit keeps the hand card as the popup");
  assert.equal(DECLARATION.chrome["dialog-layer-z"], "200");
  assert.ok(!Object.hasOwn(DECLARATION.chrome, "set-card-shadow-alpha"), "the card shadow keeps its old opacity name");
});

test("a gpuikit row keeps its look only when it reads it, as clippy denies a dead field", () => {
  // A layer without a padding reads the declarations only (a padding is a length at the factor of its look,
  // F1987-25.27); the card reads the palette and the radius of its look.
  const struct = (text) => text.slice(text.indexOf("pub struct"), text.indexOf("}"));
  const bare = layer();
  delete bare.look.padding;
  const layered = writerOf("gpuikit")(readOne(bare));
  assert.ok(!struct(layered).includes("look: FrameLook"), `the layer keeps a look it never reads:\n${layered}`);
  assert.ok(layered.includes("_look: FrameLook"), `the layer takes no look argument as the other rows do:\n${layered}`);
  const carded = writerOf("gpuikit")(readOne(card()));
  assert.ok(struct(carded).includes("look: FrameLook"), `the card drops the look it reads:\n${carded}`);
  // Each struct keeps a look exactly when its render reads it.
  const rust = source("packages/workbench-gpuikit/src/components_debug.rs");
  for (const name of ["DebugScrim", "DebugRows"]) {
    const body = rust.slice(rust.indexOf(`pub struct ${name} {`), rust.indexOf("}", rust.indexOf(`pub struct ${name} {`)));
    const from = rust.indexOf(`impl RenderOnce for ${name} {`);
    const render = rust.slice(from, rust.indexOf("\n}\n", from));
    assert.equal(body.includes("look: FrameLook"), render.includes("self.look"), `${name} keeps a look exactly when it reads it`);
  }
});
