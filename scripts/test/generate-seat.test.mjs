// A seat is the place where a host stands a native surface of its own, as the seat of a plugin dialog (docs/spec/native-surfaces.md#dialog-seat):
// the content of the window below the title bar, at a chrome layer over every other surface. Each host takes its seat from the generated
// part dialogSeat of menu.json: the page its element and rule, mygo the box that it places the dialog view at, and gpuikit the frame and the
// layer of the dialog surface that it places.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const seat = () => ({
  name: "sampleSeat",
  family: "menu",
  summary: "the seat of a sample surface",
  element: null,
  role: null,
  params: [],
  parts: { kind: "seat" },
  look: { layer: "dialog-seat-z", top: "chrome" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-seat" } },
});

const written = (target, index = 0) => {
  const [component] = readSpec({ components: [seat()] }, DECLARATION);
  return writerOf(target, index)(component);
};

test("a seat stands below the title bar at its chrome layer on every host", () => {
  assert.equal(DECLARATION.chrome["dialog-seat-z"], "30", "workbench.json names no layer dialog-seat-z of the dialog seat");
  const factory = written("page");
  assert.match(factory, /export function sampleSeatElement\(doc\)/);
  assert.match(factory, /el\.className = "sample-seat";/);
  assert.match(factory, /el\.dataset\.nativeLayer = "30";/);
  assert.match(written("page", 1), /\.sample-seat\{position:fixed;left:0;right:0;bottom:0;top:var\(--chrome-row\);z-index:var\(--dialog-seat-z\)\}/);
  const go = written("mygo");
  assert.match(go, /func \(s \*Shell\) sampleSeat\(width, height float32\) layout\.Rect \{/);
  assert.match(go, /top := s\.chromeHeight\(\)/);
  const rust = written("gpuikit");
  assert.match(rust, /pub const SAMPLE_SEAT_LAYER: u8 = 30;/);
  assert.match(rust, /pub fn sample_seat\(row: f64, width: f64, height: f64\) -> \(f64, f64, f64, f64\)/);
});

test("a seat refuses a top other than the title bar and a layer that is no chrome z-index", () => {
  assert.throws(() => readSpec({ components: [{ ...seat(), look: { layer: "dialog-seat-z", top: "u-4" } }] }, DECLARATION), /top/);
  assert.throws(() => readSpec({ components: [{ ...seat(), look: { layer: "u-4", top: "chrome" } }] }, DECLARATION), /layer/);
});

test("every host takes the dialog seat from the generated dialogSeat", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "dialogSeat");
  assert.equal(menu?.parts.kind, "seat", "menu.json declares no seat dialogSeat");
  const dialogs = read("packages/workbench/dialogs.js");
  assert.ok(dialogs.includes("dialogSeatElement(document)"), "dialogs.js makes no generated seat");
  assert.ok(!dialogs.includes("slot.dataset.nativeLayer = "), "dialogs.js states the layer of the seat by hand");
  assert.ok(!read("packages/workbench/components-shell.js").includes('element("div", "dialog-seat slot")'), "the page keeps the hand seat");
  assert.ok(!read("packages/workbench/app.css").includes(".slot.dialog-seat{"), "app.css keeps the hand rule of the seat");
  assert.ok(!read("packages/workbench/dialog-seat.js").includes("style.top"), "the page places the seat by a measured top");
  assert.ok(read("packages/workbench-mygo/src/dialog_surface.go").includes("s.dialogSeat(width, height)"), "mygo places the dialog by hand");
  const placement = read("packages/workbench-gpuikit/src/placement.rs");
  assert.ok(placement.includes("dialog_seat(") && placement.includes("DIALOG_SEAT_LAYER"), "gpuikit places the dialog by hand");
  assert.ok(!placement.includes("const DIALOG_LAYER"), "gpuikit keeps the hand layer of the dialog");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const parts = inventory.parts ?? inventory.components ?? Object.values(inventory).find(Array.isArray);
  assert.equal(parts.find((part) => part.name === "dialogSeat")?.spec, "dialogSeat");
});

// A seat at the frame of its surface stands where its host places it, at a chrome layer: the seat of a layer of the plane, whose frame
// the layer holds (F1987-48.05). The page fixes it at its layer and sets its frame on the element; mygo and gpuikit take its layer.
test("a seat at the frame of its surface takes only its layer, and its host places it", () => {
  assert.equal(DECLARATION.chrome["layer-seat-z"], "20", "workbench.json names no layer layer-seat-z of the layer seat");
  const framed = () => ({ ...seat(), look: { layer: "layer-seat-z", top: "frame" } });
  const writtenFramed = (target, index = 0) => writerOf(target, index)(readSpec({ components: [framed()] }, DECLARATION)[0]);
  assert.match(writtenFramed("page"), /el\.dataset\.nativeLayer = "20";/);
  assert.equal(writtenFramed("page", 1), ".sample-seat{position:fixed;z-index:var(--layer-seat-z)}");
  assert.match(writtenFramed("mygo"), /const sampleSeatLayer = 20/);
  assert.doesNotMatch(writtenFramed("mygo"), /func \(s \*Shell\) sampleSeat\(/);
  assert.match(writtenFramed("gpuikit"), /pub const SAMPLE_SEAT_LAYER: u8 = 20;/);
  assert.doesNotMatch(writtenFramed("gpuikit"), /pub fn sample_seat\(/);
  assert.throws(() => readSpec({ components: [{ ...seat(), look: { layer: "layer-seat-z", top: "middle" } }] }, DECLARATION), /the look top middle of a seat is not chrome or frame/);
});

test("the seat of a layer of the plane is layerSeat of menu.json, and no hand rule places it", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json")).components.find((each) => each.name === "layerSeat");
  assert.deepEqual(menu?.look, { layer: "layer-seat-z", top: "frame" });
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.slot\.layer-seat\{/);
  // The block reads the chrome metric that the page root sets, the layer 20 that the hand rule wrote (installChromeMetrics).
  assert.match(read("packages/workbench/app.css"), /^\.layer-seat\{position:fixed;z-index:var\(--layer-seat-z\)\}$/m);
  assert.match(read("packages/workbench/chrome-metrics.js"), /for \(const \[name, value\] of Object\.entries\(CHROME\)\) root\.style\.setProperty\(`--\$\{name\}`, value\);/);
  assert.match(read("packages/workbench/plane.js"), /layerSeatElement\(document\)/);
  assert.doesNotMatch(read("packages/workbench/plane.js"), /const LAYER_SEAT = /);
  assert.match(read("packages/workbench-gpuikit/src/placement.rs"), /LAYER_SEAT_LAYER/);
  assert.match(read("packages/workbench-mygo/src/surfaces.go"), /return layerSeatLayer/);
  assert.match(read("packages/workbench-mygo/src/surfaces.go"), /return dialogSeatLayer/);
});
