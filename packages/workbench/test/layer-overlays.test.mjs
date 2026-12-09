// The tab overlays of the tab of a layer in the main page (docs/spec/plugins.md#tab-overlays, docs/spec/plugins.md#layers): core.tab.overlay
// takes the tab of a layer with a home or without one, a shown overlay takes the seat of a shown layer at its frame while the tab keeps its
// surface out of sight, and core.grid reports the overlays of the tabs of the layers without a home. The mygo and the gpuikit workbenches
// run the same checks (tests/layer_overlays_test.go, tests/layer_overlays_test.rs). The page runs without a host, as in the browser runtime.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
// JSDOM has no layout engine and does not load the application stylesheet: the plane gets a size with room to split.
const planeElement = document.getElementById("plane");
Object.defineProperty(planeElement, "clientWidth", { value: 1600 });
Object.defineProperty(planeElement, "clientHeight", { value: 1200 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

// layered is a terminal whose tabs may be layers, plain a plugin of another category, and gui draws the overlay log over every tab of the
// category terminal.
const LAYERED = "fixture-layered";
const PLAIN = "fixture-plain";
const GUI = "fixture-gui";
const LOG = `${GUI}.log`;
const WINDOW = "main";
const manifest = (id, more, surface) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  ...more, surface: { composition: { kind: "view", page: "ui/index.html" }, ...surface } });
const gui = { id: GUI, name: GUI, description: "검사용 표면.", maker: "soksak fixtures", mark: "g", icon: "<path/>",
  tabOverlays: [{ id: "log", label: "LOG", on: { category: "terminal" }, composition: { kind: "view", page: "ui/log.html" } }] };

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLAIN, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: LAYERED, package: "@fixture/layered", version: "0.0.1", folder: "/installed/plugin",
    manifest: manifest(LAYERED, { categories: ["terminal"] }, { presentations: ["tab", "layer"] }) },
  { id: PLAIN, package: "@fixture/plain", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(PLAIN, {}, {}) },
  { id: GUI, package: "@fixture/gui", version: "0.0.1", folder: "/installed/plugin", manifest: gui },
] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow(WINDOW);

const view = (id, plugin) => ({ id, plugin, title: id, origin: { directory: null }, role: null });
const SPACE = "spc-aaaaaa";
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: SPACE, title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [view("tab-aaaaa1", PLAIN)], activeId: "tab-aaaaa1" } } } } },
], activeSpaceId: SPACE, named: 1 }] });

const run = (name, params) => registry.run(name, params);
const status = (name) => registry.handle({ id: null, method: "status.get", params: { name } }).then((reply) => reply.result);
const settle = async () => {
  for (let turn = 0; turn < 3; turn++) await new Promise((resolve) => setTimeout(resolve, 0));
};
/** Shows the space with the card main, which holds a layered tab and a plain tab and selects the first, and the card card-2 with a plain tab. */
let issued = 0;
async function arrange() {
  // Each case starts without a layer: the layers of the earlier cases end.
  for (const { tab } of await status("core.layers")) await run("core.layer.off", { tab });
  issued += 1;
  const ids = { layered: `tab-lay${String(issued).padStart(3, "0")}`, other: `tab-oth${String(issued).padStart(3, "0")}`,
    side: `tab-sid${String(issued).padStart(3, "0")}` };
  const state = { root: { cut: "x", kids: [
    { share: 0.5, node: { card: "main", data: { tabs: [view(ids.layered, LAYERED), view(ids.other, PLAIN)], activeId: ids.layered } } },
    { share: 0.5, node: { card: "card-2", data: { tabs: [view(ids.side, PLAIN)], activeId: ids.side } } },
  ] } };
  plane.adopt({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 2, state }, SPACE);
  return ids;
}
const FRAME = { x: 40, y: 50, width: 360, height: 240 };
/** The layer seats of the plane as {surface, shown, frame}: the surface that each seat holds and whether the seat is visible. */
const seats = () => [...document.querySelectorAll("#plane > .layer-seat")].map((seat) => ({ surface: seat.dataset.nativeSurfaceId,
  shown: !seat.hidden, frame: { x: parseFloat(seat.style.left), y: parseFloat(seat.style.top), width: parseFloat(seat.style.width),
    height: parseFloat(seat.style.height) } }));
/** The overlays of the tab of each layer without a home in core.grid as [overlay, shown], by tab id. */
const looseOverlays = async () => Object.fromEntries(((await status("core.grid")).layers ?? [])
  .map(({ tab, overlays }) => [tab, overlays.map(({ overlay, shown }) => [overlay, shown])]));
const layerOf = async (tab) => {
  const layer = (await status("core.layers")).find((entry) => entry.tab === tab);
  return { frame: layer.frame, shown: layer.shown, home: layer.home };
};

test("a shown overlay of the tab of a layer with a home takes the seat of the layer at its frame and keeps the layer", { timeout: 5000 },
  async () => {
    const ids = await arrange();
    await run("core.layer.place", { tab: ids.layered, frame: FRAME });
    await settle();
    const surface = `overlay/${ids.layered}/${LOG}`;
    assert.deepEqual(await run("core.tab.overlay", { tab: ids.layered, overlay: LOG, shown: true }),
      { tab: ids.layered, overlay: LOG, shown: true, surface });
    await settle();
    assert.deepEqual(seats(), [{ surface, shown: true, frame: FRAME }], "the overlay holds the seat of the layer");
    assert.deepEqual(await layerOf(ids.layered), { frame: FRAME, shown: true, home: "main" });
    // A hidden layer seats its overlay invisibly, and a hide of the overlay gives the seat back to the tab.
    await run("core.layer.hide", { tab: ids.layered });
    await settle();
    assert.deepEqual(seats(), [{ surface, shown: false, frame: FRAME }]);
    await run("core.layer.show", { tab: ids.layered });
    await run("core.tab.overlay", { tab: ids.layered, overlay: LOG, shown: false });
    await settle();
    assert.deepEqual(seats(), [{ surface: ids.layered, shown: true, frame: FRAME }]);
  });

test("core.tab.overlay takes the tab of a layer without a home, whose overlay takes the seat of the layer, and core.grid reports it",
  { timeout: 5000 }, async () => {
    const ids = await arrange();
    await run("core.layer.place", { tab: ids.layered, frame: FRAME });
    // The close of the home card keeps the layer as a layer without a home.
    await run("core.card.close", { card: "main" });
    await settle();
    assert.deepEqual(await layerOf(ids.layered), { frame: FRAME, shown: true, home: null });
    assert.deepEqual(await looseOverlays(), { [ids.layered]: [[LOG, false]] });
    const surface = `overlay/${ids.layered}/${LOG}`;
    const shown = await run("core.tab.overlay", { tab: ids.layered, overlay: LOG, shown: true })
      .catch((error) => assert.fail(`core.tab.overlay refused the tab of a layer without a home: ${error.message}`));
    assert.deepEqual(shown, { tab: ids.layered, overlay: LOG, shown: true, surface });
    await settle();
    assert.deepEqual(await looseOverlays(), { [ids.layered]: [[LOG, true]] });
    assert.deepEqual(seats(), [{ surface, shown: true, frame: FRAME }], "the overlay holds the seat of the layer");
    assert.deepEqual(await layerOf(ids.layered), { frame: FRAME, shown: true, home: null });
    assert.equal(plane.capture().layers[0].overlay, LOG, "the stored tab keeps its shown overlay");
    // A change of a program state stores the offered overlays on each tab, as the page draws the activities again after it.
    plane.redrawActivities();
    assert.deepEqual(plane.capture().layers[0].overlays, [LOG], "the stored tab keeps the overlays that matched it");
    // An overlay that is not an overlay of the tab is refused as on the tab of a card.
    await assert.rejects(run("core.tab.overlay", { tab: ids.layered, overlay: `${GUI}.none`, shown: true }),
      { message: `tab overlay ${GUI}.none does not match tab ${ids.layered}` });
    assert.deepEqual(await run("core.tab.overlay", { tab: ids.layered, overlay: LOG, shown: false }),
      { tab: ids.layered, overlay: LOG, shown: false, surface });
    await settle();
    assert.deepEqual(seats(), [{ surface: ids.layered, shown: true, frame: FRAME }]);
    assert.equal(Object.hasOwn(plane.capture().layers[0], "overlay"), false, "a tab that shows itself stores no overlay");
  });

// The view of the tab of a layer without a home and of a tab overlay of that tab reads the frame factor, as a section does, because the
// layer is in no card; the tab of a layer with a home reads the effective factor of its home card (docs/spec/text-size.md).
test("the text size of a layer without a home and of its overlay is the frame factor, and a layer with a home takes its card", { timeout: 5000 },
  async () => {
    const { surfaceTextSize } = await import("../text-size.js");
    const { value } = await import("../settings.js");
    const ids = await arrange();
    // The home card main scales its text by 1.25 over the frame factor.
    const capture = plane.capture();
    capture.state.root.kids[0].node.data.textSize = 1.25;
    plane.adopt(capture, SPACE);
    await settle();
    await run("core.layer.place", { tab: ids.layered, frame: FRAME });
    await settle();
    assert.equal(surfaceTextSize(ids.layered), value("textSize") * 1.25, "a layer with a home takes the factor of its home card");
    await run("core.card.close", { card: "main" });
    await settle();
    assert.deepEqual(await layerOf(ids.layered), { frame: FRAME, shown: true, home: null });
    assert.equal(surfaceTextSize(ids.layered), value("textSize"), "the view of a layer without a home reads no frame factor");
    assert.equal(surfaceTextSize(`overlay/${ids.layered}/${LOG}`), value("textSize"),
      "the overlay of the tab of a layer without a home reads no frame factor");
  });
