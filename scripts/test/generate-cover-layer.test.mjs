// The cover, a form of a layer placed without the Dialog of gpui_base (F1987-8.69, docs/spec/host-parity.md#components-from-one-spec): a
// layer of cover covers the window by itself and takes every pointer under it, as the cover of gpuikit behind a dialog surface does,
// while a layer of no cover fills the holder that the Dialog of gpui_base places. The page and mygo draw a cover as any layer.
// The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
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

/** A layer of the family menu over the window, a cover unless look says otherwise. */
const cover = (look = {}, fields = {}) => ({
  name: "sampleCover",
  family: "menu",
  summary: "a sample cover",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "card", kind: "children" }],
  parts: { kind: "row", children: "card", label: "label", placed: true },
  look: { layer: "dialog-layer-z", cover: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-cover" } },
  ...fields,
});

/** The same cover with no element name, which a cover of no focus scope may be. */
const bareCover = (look = {}) =>
  cover(look, { element: null, role: null, params: [{ name: "card", kind: "children" }], parts: { kind: "row", children: "card", placed: true } });

test("the reader takes a cover of a layer, of an element name or none, and refuses another cover", () => {
  assert.equal(readOne(cover()).look.cover, true);
  assert.equal(readOne(bareCover()).look.cover, true);
  assert.throws(() => readOne(cover({ cover: "yes" })), /the look cover is not true/);
  assert.throws(() => readOne(cover({ layer: undefined })), /the look cover needs a layer/);
  // A layer of no cover still keeps the modal focus by its element name.
  assert.throws(() => readOne(bareCover({ cover: undefined })), /a layer needs an element name/);
});

test("gpuikit places a cover over the window by itself, which takes the pointer, and a layer of no cover fills its Dialog holder", () => {
  const component = writerOf("gpuikit")(readOne(cover()));
  assert.ok(component.includes('.absolute().top_0().left_0().size_full().occlude()') || /\.absolute\(\)\s*\.top_0\(\)\s*\.left_0\(\)\s*\.size_full\(\)\s*\.occlude\(\)/.test(component),
    `the cover is not placed over the window by itself:\n${component}`);
  const bare = writerOf("gpuikit")(readOne(bareCover()));
  assert.ok(/\.absolute\(\)\s*\.top_0\(\)\s*\.left_0\(\)\s*\.size_full\(\)\s*\.occlude\(\)/.test(bare), `the bare cover is not placed:\n${bare}`);
  const held = writerOf("gpuikit")(readOne(cover({ cover: undefined })));
  assert.ok(held.includes(".size_full()") && !held.includes(".occlude()") && !held.includes(".absolute()"), `a held layer places itself:\n${held}`);
});

test("mygo and the page draw a cover as any layer: the same input and the same rules", () => {
  const strip = (text) => text.replaceAll("sampleCover", "x").replaceAll("sample-cover", "x");
  const goCover = writerOf("mygo")(readOne(cover()));
  const goLayer = writerOf("mygo")(readOne(cover({ cover: undefined })));
  assert.ok(goCover.includes(".KeepAll().Modal()") && goCover.includes(".Absolute().Left(0).Top(0).Right(0).Bottom(0)"), goCover);
  assert.equal(strip(goCover).replace(/\/\/[^\n]*\n/g, ""), strip(goLayer).replace(/\/\/[^\n]*\n/g, ""));
  const pageCover = writerOf("page", 1)(readOne(cover()));
  assert.equal(pageCover, writerOf("page", 1)(readOne(cover({ cover: undefined }))));
  assert.ok(pageCover.includes("position:fixed") && pageCover.includes("inset:0"), pageCover);
  const goBare = writerOf("mygo")(readOne(bareCover()));
  assert.ok(goBare.includes("s.binder.Watched(ui.Row(c))"), `the bare cover is not an overlay root:\n${goBare}`);
});

// The blur of a cover (F1987-8.70): what lies under an open dialog is blurred by a chrome length, as the design blurs the workbench by
// scrim-blur. Each host blurs the window root and not the cover: the host blurs each web document, the main page included, with the rule
// of background.js (backgroundBlurRule of chrome-metrics.js), so the page writes no rule; mygo blurs the root of the window by the
// generated <name>Blur; gpui has no filter of an element (no blur primitive in the scene of gpui-pre), so the gpuikit host blurs the
// drawing of the window natively on setDialogBackground and the component writes no call.
test("the reader takes a blur of a cover, a chrome length, and refuses another blur", () => {
  assert.equal(readOne(bareCover({ blur: "scrim-blur" })).look.blur, "scrim-blur");
  assert.throws(() => readOne(bareCover({ blur: "scrim-alpha" })), /the look blur scrim-alpha is no chrome length/);
  assert.throws(() => readOne(cover({ cover: undefined, blur: "scrim-blur" })), /the look blur needs a cover/);
});

test("mygo returns the blur of the window root, and the page and gpuikit write no blur of the cover", () => {
  const goBlur = writerOf("mygo")(readOne(bareCover({ blur: "scrim-blur" })));
  assert.ok(goBlur.includes("func (s *Shell) sampleCoverBlur() float32 {"), goBlur);
  assert.ok(goBlur.includes('return float32(s.options.Declared.ChromeNumber("scrim-blur", "px"))'), goBlur);
  assert.ok(!goBlur.includes(".Blur("), `the cover blurs itself:\n${goBlur}`);
  const page = writerOf("page", 1)(readOne(bareCover({ blur: "scrim-blur" })));
  assert.equal(page, writerOf("page", 1)(readOne(bareCover())));
  const rust = writerOf("gpuikit")(readOne(bareCover({ blur: "scrim-blur" })));
  assert.equal(rust, writerOf("gpuikit")(readOne(bareCover())));
});

// The backdrop of a dialog from the spec (F1987-8.71, docs/spec/plugins.md#dialogs): while the window shows a dialog, every element
// outside its surface takes no pointer, the title bar included, and the workbench under it is blurred, while the dialog surface stands in
// its seat, the content of the window below the title bar (docs/spec/native-surfaces.md#dialog-seat). dialogBackdrop of menu.json is the
// cover over the whole window at dialog-cover-z, below the error toasts, blurred by scrim-blur.
test("the backdrop of a dialog is the generated cover over the whole window, and the seat stays below the title bar in every host", () => {
  const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
  const menu = Object.fromEntries(JSON.parse(read("docs/spec/components/menu.json")).components.map((component) => [component.name, component]));
  const backdrop = menu.dialogBackdrop;
  assert.ok(backdrop, "menu.json has no dialogBackdrop");
  assert.equal(backdrop.element, null);
  assert.deepEqual({ layer: backdrop.look.layer, cover: backdrop.look.cover, blur: backdrop.look.blur }, { layer: "dialog-cover-z", cover: true, blur: "scrim-blur" });
  // Only the error toasts lie above the backdrop on the page.
  const css = read("packages/workbench/app.css");
  const toasts = Number(/^\.toasts\{[^}]*z-index:(\d+)/m.exec(css)[1]);
  assert.ok(Number(DECLARATION.chrome["dialog-cover-z"]) < toasts, "the backdrop covers the error toasts");
  assert.ok(Number(DECLARATION.chrome["dialog-cover-z"]) > 50, "the backdrop lies under a placeholder of a surface");
  // The page draws the backdrop with the seat; gpuikit draws it in place of the hand cover; mygo blurs its root by its generated blur.
  const seat = read("packages/workbench/dialog-seat.js");
  assert.ok(seat.includes("dialogBackdropElement("), "the page draws no generated backdrop");
  const shell = read("packages/workbench-gpuikit/src/shell.rs");
  assert.ok(!shell.includes("div().absolute().top_0().left_0().size_full().occlude()"), "gpuikit keeps the hand cover");
  assert.ok(shell.includes("DialogBackdrop::new("), "gpuikit draws no generated backdrop");
  assert.ok(read("packages/workbench-mygo/src/shell.go").includes("root.Blur(s.dialogBackdropBlur())"), "mygo blurs its root by a hand value");
  assert.ok(!read("packages/workbench-mygo/src/picker.go").includes("func (s *Shell) dialogBlur()"), "mygo keeps the hand blur");
  // One seat in every host: the content of the window below the title bar.
  assert.ok(read("packages/workbench/plane.js").includes('drawDialogSeat(plane, document.querySelector(".chrome-bar").getBoundingClientRect().bottom)'));
  assert.ok(seat.includes("entry.slot.style.top = `${top}px`;"));
  const placement = read("packages/workbench-gpuikit/src/placement.rs");
  assert.ok(placement.includes("let top = number(placement.row);") && placement.includes('"layer": DIALOG_LAYER, "x": 0., "y": top'));
  const surface = read("packages/workbench-mygo/src/dialog_surface.go");
  assert.ok(surface.includes("top := s.chromeHeight()") && surface.includes("Y: float64(top)"));
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const parts = inventory.parts ?? inventory.components ?? Object.values(inventory).find(Array.isArray);
  assert.equal(parts.find((part) => part.name === "dialogBackdrop")?.spec, "dialogBackdrop");
});

// The radius of the native blur behind a dialog is the chrome metric scrim-blur (F1987-8.72): setDialogBackground carries
// {enabled, radius}, each workbench that calls it sends scrim-blur in px, and each host hands the radius to its native blur in place of
// a constant. The test reads the sources only; it spawns nothing.
test("setDialogBackground carries the radius scrim-blur to the native blur", () => {
  const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
  for (const path of ["docs/spec/hosts.md", "docs/spec/hosts.ko.md"]) {
    assert.ok(read(path).includes("`setDialogBackground` with `{enabled, radius}`") || read(path).includes("`{enabled, radius}`를 받는 host call `setDialogBackground`"), path);
  }
  assert.ok(read("packages/workbench-gpuikit/src/shell.rs").includes('json!({ "enabled": open, "radius": declarations().number("scrim-blur") })'), "gpuikit sends no radius");
  assert.ok(read("packages/workbench-mygo/src/picker.go").includes("host.DialogBackground{Enabled: open, Radius: float64(s.dialogBackdropBlur())}"), "mygo sends no radius");
  assert.ok(read("packages/host/go/src/modals.go").includes('Radius  float64 `json:"radius"`'), "the Go host takes no radius");
  assert.ok(read("packages/host/rust/src/modals.rs").includes("pub radius: Option<f64>,"), "the Rust host takes no radius");
  const native = read("packages/native/src/platform/darwin/webview_geometry.m");
  assert.ok(native.includes("bool sp_window_dialog_background(void *window, bool enabled, double radius)"), "darwin takes no radius");
  assert.ok(!native.includes("[filter setValue:@3 forKey:kCIInputRadiusKey]"), "darwin keeps the constant radius");
  assert.match(read("packages/host/rust/src/platform/platform.rs"), /fn set_window_dialog_background\(\s*&self,\s*window: Handle,\s*enabled: bool,\s*radius: f64,?\s*\)/);
  // The page blurs each web document by the rule of the chrome metric (chrome-metrics.test.mjs), not by a native radius.
  assert.equal(DECLARATION.chrome["scrim-blur"], "3px");
});
