// The layers of the main page (docs/spec/plugins.md#layers): core.layer.place turns a tab into a layer of the shown space, core.layer.show,
// hide and off show, hide and end it, core.layers lists them, the plane seats each at its frame, and the stored layout keeps the tab of a
// layer in its home card. The page runs without a host, as in the browser runtime.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { Soksak } from "soksak";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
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

const LAYERED = "fixture-layered";
const PLAIN = "fixture-plain";
const WINDOW = "main";
const manifest = (id, surface) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" }, ...surface } });

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLAIN, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: LAYERED, package: "@fixture/layered", version: "0.0.1", folder: "/installed/plugin",
    manifest: manifest(LAYERED, { presentations: ["tab", "layer"] }) },
  { id: PLAIN, package: "@fixture/plain", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(PLAIN, {}) },
] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const reports = await import("../tab-reports.js");
const plane = await import("../plane.js");
const { topLayerParts } = await import("../top-layer.js");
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
const layers = () => registry.handle({ id: null, method: "status.get", params: { name: "core.layers" } }).then((reply) => reply.result);
/** Shows the space with the card main, which holds the tabs and selects the first, and the card side, which holds one plain tab. */
let issued = 0;
async function arrange() {
  // Each case starts without a layer: the layers of the earlier cases end.
  // default: a page without the status core.layers has no layer to end.
  for (const { tab } of (await layers()) ?? []) {
    reports.reportModified(tab, false);
    await run("core.layer.off", { tab });
  }
  issued += 1;
  const ids = { layered: `tab-lay${String(issued).padStart(3, "0")}`, other: `tab-oth${String(issued).padStart(3, "0")}`,
    side: `tab-sid${String(issued).padStart(3, "0")}` };
  const state = { root: { cut: "x", kids: [
    { share: 0.5, node: { card: "main", data: { tabs: [view(ids.layered, LAYERED), view(ids.other, PLAIN)], activeId: ids.layered } } },
    { share: 0.5, node: { card: "card-2", data: { tabs: [view(ids.side, PLAIN)], activeId: ids.side } } },
  ] } };
  const cards = new Soksak(state).cards;
  plane.adopt({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: Math.max(2, cards.length), state }, SPACE);
  return ids;
}
const refuses = (promise, text) => assert.rejects(promise, (error) => error.message === text, `does not fail with ${text}`);
const tabsOfCard = (id) => plane.tabsOf(plane.currentGrid().card(id)).map((tab) => tab.id);
const DEFAULT_FRAME = { x: 80, y: 80, width: 640, height: 420 };
const seatOf = (tab) => document.querySelector(`.layer-seat[data-native-surface-id="${tab}"]`);

test("core.layer.place turns a tab into a shown layer at the default frame whose home is its card", { timeout: 5000 }, async () => {
  const ids = await arrange();
  const answer = await run("core.layer.place", { tab: ids.layered });
  assert.deepEqual(answer, { tab: ids.layered, frame: DEFAULT_FRAME });
  // The tab stays at its place in its card as a layer tab, and the card selects the tab that a close would select.
  assert.deepEqual(tabsOfCard("main"), [ids.layered, ids.other]);
  assert.equal(plane.currentGrid().card("main").data.activeId, ids.other);
  assert.deepEqual(await layers(), [{ tab: ids.layered, plugin: LAYERED, title: null, frame: DEFAULT_FRAME, shown: true, home: "main",
    activity: null, note: null }]);
});

test("core.layer.place with a frame on a layer changes only its frame, and without one nothing", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered, frame: { x: 10, y: 20, width: 300, height: 200 } });
  await run("core.layer.hide", { tab: ids.layered });
  const frame = { x: 40, y: 50, width: 360, height: 240 };
  assert.deepEqual(await run("core.layer.place", { tab: ids.layered, frame }), { tab: ids.layered, frame });
  assert.deepEqual(await run("core.layer.place", { tab: ids.layered }), { tab: ids.layered, frame });
  const [layer] = await layers();
  assert.deepEqual({ frame: layer.frame, shown: layer.shown, home: layer.home }, { frame, shown: false, home: "main" });
});

test("core.layer.show and core.layer.hide show and hide a layer, and core.layer.off ends it with its tab", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  assert.deepEqual(await run("core.layer.hide", { tab: ids.layered }), { tab: ids.layered, shown: false });
  assert.equal((await layers())[0].shown, false);
  assert.deepEqual(await run("core.layer.show", { tab: ids.layered }), { tab: ids.layered, shown: true });
  assert.equal((await layers())[0].shown, true);
  assert.deepEqual(await run("core.layer.off", { tab: ids.layered }), { closed: true });
  assert.deepEqual(await layers(), []);
  assert.equal(seatOf(ids.layered), null);
  // The ended tab is no tab of the window any more: no card holds it and the stored layout does not keep it.
  assert.equal(JSON.stringify(plane.capture().state).includes(ids.layered), false);
});

test("a layer command refuses a plugin without the presentation layer, a small frame and a tab that is no layer", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await refuses(run("core.layer.place", { tab: ids.other }), `plugin ${PLAIN} does not declare the presentation layer`);
  await refuses(run("core.layer.place", { tab: ids.layered, frame: { x: 0, y: 0, width: 199, height: 300 } }),
    "frame needs finite x and y and a size of at least 200 by 120");
  await refuses(run("core.layer.place", { tab: "tab-zzzzzz" }), `tab tab-zzzzzz is not in the layout of window ${WINDOW}`);
  for (const name of ["core.layer.show", "core.layer.hide", "core.layer.off"]) {
    await refuses(run(name, { tab: ids.layered }), `tab ${ids.layered} is no layer of window ${WINDOW}`);
  }
  // A refused place leaves the tab in its card.
  assert.deepEqual(tabsOfCard("main"), [ids.layered, ids.other]);
  assert.deepEqual(await layers(), []);
});

test("a layer whose tab holds changes that are not saved is not turned off", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  reports.reportModified(ids.layered, true);
  try {
    await refuses(run("core.layer.off", { tab: ids.layered }), `tab ${ids.layered} holds changes that are not saved`);
    assert.equal((await layers()).length, 1);
  } finally {
    reports.reportModified(ids.layered, false);
    await run("core.layer.off", { tab: ids.layered });
  }
});

test("the plane seats a shown layer at its frame above the cards and a hidden layer with a seat that is not visible", { timeout: 5000 }, async () => {
  const ids = await arrange();
  const frame = { x: 120, y: 90, width: 400, height: 260 };
  await run("core.layer.place", { tab: ids.layered, frame });
  const seat = seatOf(ids.layered);
  assert.ok(seat, "the shown layer has no seat");
  assert.deepEqual({ surface: seat.dataset.nativeSurface, seat: seat.dataset.nativeSeat, layer: seat.dataset.nativeLayer,
    plugin: seat.dataset.nativePlugin, hidden: seat.hidden },
  { surface: "view", seat: "layer", layer: "20", plugin: LAYERED, hidden: false });
  assert.deepEqual([seat.style.left, seat.style.top, seat.style.width, seat.style.height], ["120px", "90px", "400px", "260px"]);
  assert.equal(planeElement.querySelector(":scope > .dialog-seat"), null, "a layer does not use the dialog host");
  assert.equal(planeElement.querySelector(":scope > .dialog-backdrop"), null, "a layer does not add a window backdrop");
  await run("core.layer.hide", { tab: ids.layered });
  assert.equal(seatOf(ids.layered)?.hidden, true, "a hidden layer keeps a seat that is not visible");
  await run("core.layer.off", { tab: ids.layered });
});

test("the stored layout keeps the tab of a layer at its place in its home card with its mark, and a space shown again shows the layer", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  const stored = plane.capture();
  const main = stored.state.root.kids[0].node;
  assert.deepEqual(main.data.tabs.map((tab) => ({ tab: tab.id, layer: tab.layer })),
    [{ tab: ids.layered, layer: { frame: DEFAULT_FRAME, shown: true } }, { tab: ids.other, layer: undefined }]);
  assert.equal(main.data.activeId, ids.other);
  // The space is shown again from its stored layout: the tab is a layer tab of its home card again.
  plane.adopt(stored, SPACE);
  assert.deepEqual(tabsOfCard("main"), [ids.layered, ids.other]);
  assert.deepEqual((await layers()).map(({ tab, home }) => ({ tab, home })), [{ tab: ids.layered, home: "main" }]);
  await run("core.layer.off", { tab: ids.layered });
});

test("the stored layout of a home card whose every tab is a layer tab has no active tab", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.tab.move", { tab: ids.other, card: "card-2", zone: "strip", index: 1 });
  await run("core.layer.place", { tab: ids.layered });
  // The home card holds the layer tab and selects no tab.
  assert.deepEqual(tabsOfCard("main"), [ids.layered]);
  const main = plane.capture().state.root.kids[0].node;
  assert.deepEqual({ tabs: main.data.tabs.map((tab) => tab.id), active: main.data.activeId }, { tabs: [ids.layered], active: null });
  await run("core.layer.off", { tab: ids.layered });
});

test("a press outside the layer frame reaches the card under it", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.card.focus", { card: "main" });
  assert.equal(plane.focused(), "main");
  await run("core.layer.place", { tab: ids.layered, frame: { x: 80, y: 80, width: 400, height: 260 } });
  plane.pressSurface(ids.side);
  assert.equal(plane.focused(), "card-2", "the press outside the layer frame did not reach its underlying card");
  assert.equal(planeElement.querySelector(":scope > .dialog-seat"), null, "a layer does not use the dialog host");
  assert.equal(planeElement.querySelector(":scope > .dialog-backdrop"), null, "a layer does not add a window backdrop");
  await run("core.layer.off", { tab: ids.layered });
});

test("the preparation of a layout measures the seat of a shown layer in the window, as it measures the seat of a dialog", { timeout: 5000 }, async () => {
  const ids = await arrange();
  const frame = { x: 120, y: 90, width: 400, height: 260 };
  await run("core.layer.place", { tab: ids.layered, frame });
  const seat = seatOf(ids.layered);
  // JSDOM has no layout engine: the seat reports the box that its fixed position gives in a browser.
  seat.getBoundingClientRect = () => ({ left: 120, top: 90, right: 520, bottom: 350, width: 400, height: 260, x: 120, y: 90 });
  const compositor = await import("../compositor.js");
  let record = null;
  compositor.onCommit((made) => { record = made; });
  try {
    compositor.publishAhead(new Map(), new Map(), 0, []);
  } finally {
    compositor.onCommit(null);
  }
  const entry = record.surfaces.find((surface) => surface.id === ids.layered);
  assert.deepEqual({ layer: entry.layer, visible: entry.visible, frame: entry.declared },
    { layer: 20, visible: true, frame: { x: 120, y: 90, w: 400, h: 260 } });
});

test("core.layer.place with shown false makes a layer that is closed, and refuses a shown that is no boolean", { timeout: 5000 }, async () => {
  const ids = await arrange();
  assert.deepEqual(await run("core.layer.place", { tab: ids.layered, shown: false }), { tab: ids.layered, frame: DEFAULT_FRAME });
  assert.deepEqual((await layers()).map(({ tab, shown, home }) => ({ tab, shown, home })), [{ tab: ids.layered, shown: false, home: "main" }]);
  assert.equal(seatOf(ids.layered)?.hidden, true, "a closed layer has a seat that is not visible");
  // On a layer, shown changes with the frame.
  await run("core.layer.place", { tab: ids.layered, shown: true });
  assert.equal((await layers())[0].shown, true);
  // The registry refuses a shown that is no boolean by the declared params of the command.
  await refuses(run("core.layer.place", { tab: ids.layered, shown: "yes" }), "invalid params for core.layer.place");
});

test("the activities read the tab of a layer in its home card, so core.layers reports its activity", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  const main = plane.activityLayout().state.root.kids[0].node;
  assert.deepEqual(main.data.tabs.map((tab) => tab.id), [ids.layered, ids.other]);
});

test("a window that hides its surfaces keeps the seat of a layer, not visible, so the host keeps its view", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  plane.setSurfacesHidden(true);
  try {
    assert.equal(seatOf(ids.layered)?.hidden, true, "the seat of the layer is gone or visible while the surfaces are hidden");
  } finally {
    plane.setSurfacesHidden(false);
  }
  assert.equal(seatOf(ids.layered)?.hidden, false);
});

test("a hidden layer is not shown for the memory saver, and a shown layer is", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  assert.equal(plane.hiddenLayer(ids.layered), false);
  await run("core.layer.hide", { tab: ids.layered });
  assert.equal(plane.hiddenLayer(ids.layered), true);
  assert.equal(plane.hiddenLayer(ids.other), false, "a tab of a card is no hidden layer");
});

test("core.layout.move takes the tab of a layer into a card as its last tab with the same tab record, and a repeat changes nothing", { timeout: 5000 }, async () => {
  const ids = await arrange();
  const record = plane.tabsOf(plane.currentGrid().card("main")).find((tab) => tab.id === ids.layered);
  await run("core.layer.place", { tab: ids.layered });
  const answer = await run("core.layout.move", { tab: ids.layered, card: "card-2" });
  assert.deepEqual(answer, { card: "card-2", tab: ids.layered });
  assert.deepEqual(await layers(), []);
  assert.equal(seatOf(ids.layered), null);
  assert.deepEqual(tabsOfCard("card-2"), [ids.side, ids.layered]);
  assert.equal(plane.currentGrid().card("card-2").data.activeId, ids.layered);
  assert.equal(plane.focused(), "card-2");
  // The tab keeps its record, the record of its surface, so the surface and its view stay.
  assert.equal(plane.tabsOf(plane.currentGrid().card("card-2")).find((tab) => tab.id === ids.layered), record);
  assert.deepEqual(await run("core.layout.move", { tab: ids.layered, card: "card-2" }), answer);
  assert.deepEqual(tabsOfCard("card-2"), [ids.side, ids.layered]);
});

test("core.layout.move with a side splits the card into a new card that holds the tab of a layer", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  const answer = await run("core.layout.move", { tab: ids.layered, card: "card-2", side: "bottom" });
  assert.equal(answer.tab, ids.layered);
  assert.notEqual(answer.card, "card-2");
  assert.deepEqual(tabsOfCard(answer.card), [ids.layered]);
  assert.deepEqual(tabsOfCard("card-2"), [ids.side]);
  assert.deepEqual(await layers(), []);
  assert.deepEqual(await run("core.layout.move", { tab: ids.layered, card: "card-2", side: "bottom" }), answer);
});

test("core.layout.move of the tab of a layer into its home returns it, and a refused move keeps the layer", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  await refuses(run("core.layout.move", { tab: ids.layered, card: "card-9" }), `card card-9 is not in the layout of window ${WINDOW}`);
  await refuses(run("core.layout.move", { tab: ids.layered, card: "main", side: "middle" }), "invalid params for core.layout.move");
  assert.equal((await layers()).length, 1);
  assert.deepEqual(await run("core.layout.move", { tab: ids.layered, card: "main" }), { card: "main", tab: ids.layered });
  // The tab returns at its place.
  assert.deepEqual(tabsOfCard("main"), [ids.layered, ids.other]);
  assert.deepEqual(await layers(), []);
});

test("core.layout.move with a side splits the empty card that a layer left, which stays empty, and a repeat changes nothing", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layout.move", { tab: ids.other, card: "card-2" });
  await run("core.layer.place", { tab: ids.layered });
  assert.deepEqual(tabsOfCard("main"), [ids.layered]);
  const answer = await run("core.layout.move", { tab: ids.layered, card: "main", side: "right" });
  assert.equal(answer.tab, ids.layered);
  assert.notEqual(answer.card, "main");
  assert.deepEqual(tabsOfCard(answer.card), [ids.layered]);
  assert.deepEqual(tabsOfCard("main"), []);
  assert.deepEqual(await layers(), []);
  assert.deepEqual(await run("core.layout.move", { tab: ids.layered, card: "main", side: "right" }), answer);
  assert.deepEqual(tabsOfCard("main"), []);
});

const dragStatus = () => registry.handle({ id: null, method: "status.get", params: { name: "core.drag" } }).then((reply) => reply.result);

test("core.layer.drag names the content card under the point as the drop target, and a drop over it moves the tab into it", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase: "start" }), { tab: ids.layered, card: "card-2" });
  const started = await dragStatus();
  assert.deepEqual({ ...started, preview: started.preview !== null },
    { tab: ids.layered, card: "", moved: false, target: { card: "card-2", zone: "centre" }, preview: true, layer: true });
  // The drop target of the card under the point is drawn as the drop preview (F1980-3).
  assert.equal(document.getElementById("drop").hidden, false, "the drag over card-2 draws no drop preview");
  // Canvas 9 of Main.dc.html: the dashed drop target with its label and the chip ghost at the point, parts of the top layer of no input
  // above the native views (docs/spec/plugins.md#layers, docs/spec/native-surfaces.md#top-layer, F1982-3).
  const target = document.querySelector('[data-expose="core.layer.drop"]');
  assert.ok(target && !target.hidden, "the drag over card-2 draws no drop target core.layer.drop");
  assert.equal(target.querySelector(".drop__label")?.textContent, "여기에 놓으면 이 카드의 탭");
  const ghost = document.querySelector('[data-expose="core.layer.ghost"]');
  assert.ok(ghost && !ghost.hidden, "the drag draws no chip ghost core.layer.ghost");
  // The ghost copies the chip: the title of core.layers, or the plugin id before the tab reports one (docs/spec/plugins.md#layers).
  const [shown] = await layers();
  assert.equal(ghost.querySelector(".layer-ghost__title")?.textContent, shown.title ?? shown.plugin);
  assert.deepEqual([ghost.style.left, ghost.style.top], ["1200px", "600px"], "the ghost stands at the point of the drag");
  const parts = topLayerParts(document);
  assert.deepEqual(parts.filter(({ input }) => input === false).map(({ id }) => id), ["layer drop", "layer ghost"]);
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 400, y: 800, phase: "move" }), { tab: ids.layered, card: "main" });
  const moved = await dragStatus();
  assert.deepEqual({ moved: moved.moved, target: moved.target }, { moved: true, target: { card: "main", zone: "centre" } });
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase: "drop" }), { tab: ids.layered, card: "card-2" });
  assert.equal(await dragStatus(), null);
  assert.deepEqual(await layers(), []);
  assert.deepEqual(tabsOfCard("card-2"), [ids.side, ids.layered]);
});

test("core.layer.drag keeps the layer for a drop over no card and for a cancel, and a point over a shown layer names no card", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered });
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 300, y: 300, phase: "start" }), { tab: ids.layered, card: null });
  const over = await dragStatus();
  assert.deepEqual({ target: over.target, preview: over.preview }, { target: null, preview: null });
  assert.equal(document.getElementById("drop").hidden, true, "the drag over no card draws a drop preview");
  assert.equal(document.querySelector('[data-expose="core.layer.drop"]:not([hidden])'), null, "the drag over no card draws a drop target");
  assert.ok(document.querySelector('[data-expose="core.layer.ghost"]:not([hidden])'), "the drag over no card draws no chip ghost");
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 300, y: 300, phase: "drop" }), { tab: ids.layered, card: null });
  assert.equal((await layers()).length, 1);
  await run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase: "start" });
  assert.deepEqual(await run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase: "cancel" }), { tab: ids.layered, card: null });
  assert.equal(await dragStatus(), null);
  assert.equal(document.querySelector('[data-expose="core.layer.ghost"]:not([hidden])'), null, "a cancelled drag keeps its chip ghost");
  assert.equal((await layers()).length, 1);
  assert.deepEqual(tabsOfCard("card-2"), [ids.side]);
});

test("core.layer.drag refuses a tab that is no layer and a tab that is not dragged, and the end of the layer ends its drag", { timeout: 5000 }, async () => {
  const ids = await arrange();
  await refuses(run("core.layer.drag", { tab: ids.other, x: 1200, y: 600, phase: "start" }), `tab ${ids.other} is no layer of window ${WINDOW}`);
  await run("core.layer.place", { tab: ids.layered });
  for (const phase of ["move", "drop", "cancel"]) {
    await refuses(run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase }), `tab ${ids.layered} is not dragged`);
  }
  await run("core.layer.drag", { tab: ids.layered, x: 1200, y: 600, phase: "start" });
  await run("core.layer.off", { tab: ids.layered });
  assert.equal(await dragStatus(), null);
});

test("a press on a shown layer below another shown layer gives it the next raise of the window, and a press on the top layer none", { timeout: 5000 }, async () => {
  const ids = await arrange();
  // A second layer of the same plugin, in the card that holds the plain tab.
  const second = `tab-two${String(issued).padStart(3, "0")}`;
  const state = { root: { cut: "x", kids: [
    { share: 0.5, node: { card: "main", data: { tabs: [view(ids.layered, LAYERED), view(ids.other, PLAIN)], activeId: ids.layered } } },
    { share: 0.5, node: { card: "card-2", data: { tabs: [view(ids.side, PLAIN), view(second, LAYERED)], activeId: ids.side } } },
  ] } };
  plane.adopt({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 2, state }, SPACE);
  await run("core.layer.place", { tab: ids.layered });
  await run("core.layer.place", { tab: second });
  const raises = () => [seatOf(ids.layered)?.dataset.nativeRaise, seatOf(second)?.dataset.nativeRaise];
  assert.deepEqual(raises(), ["0", "0"], "a layer that was never raised carries the raise 0");
  plane.pressSurface(second);
  assert.deepEqual(raises(), ["0", "0"], "a press on the top layer raises nothing");
  plane.pressSurface(ids.layered);
  const [first] = raises().map(Number);
  assert.ok(first > 0, `a press on the layer below the other gave it no raise (${raises()})`);
  plane.pressSurface(ids.layered);
  assert.equal(Number(raises()[0]), first, "a second press on the raised layer, now on top, raises nothing");
  plane.pressSurface(second);
  assert.ok(Number(raises()[1]) > first, `the next raise is larger than every raise before it (${raises()})`);
  await run("core.layer.hide", { tab: second });
  plane.pressSurface(ids.layered);
  assert.equal(Number(raises()[0]), first, "a hidden layer stands above no layer, so the press raises nothing");
  assert.deepEqual((await layers()).map((layer) => layer.tab), [ids.layered, second], "core.layers keeps the order of the places");
  await run("core.layer.off", { tab: second });
});

// core.layers.waiting opens the menu of the idle layers of a room under its waiting button, a pick shows the layer, and a room without an
// idle layer is refused (docs/spec/plugins.md#layers, Status bar).
test("core.layers.waiting lists the idle layers of a room and a pick shows the layer", { timeout: 5000 }, async () => {
  // The page draws the work status bar with the folded layers on each render, as index.html does, since JSDOM runs no module script.
  const { createWorkStatusBar } = await import("../components-bars.js");
  const { drawnLayers } = await import("../layer-status.js");
  // A room wide enough for every full title folds no layer button, which JSDOM cannot lay out (layer-overflow-drawn.test.mjs).
  const wide = { layer: () => 0, fold: () => 0, gap: 0 };
  const bar = createWorkStatusBar(document.getElementById("statusBar"), { values: () => ({ project: "", cards: 0, theme: "t", mode: "m",
    settingsKey: "", ...drawnLayers(plane.layersState().map((layer) => ({ ...layer, icon: "" })), wide, 0) }), bind: (element, command, params) => {
    element.addEventListener("click", () => run(command, params));
  } });
  plane.onRender(() => bar.draw(true));
  const ids = await arrange();
  await run("core.layer.place", { tab: ids.layered, shown: false });
  plane.settle();
  bar.draw(true);
  assert.equal(await run("core.layers.waiting", { room: "main" }), null);
  const menu = plane.pickerState();
  assert.equal(menu.open, true);
  assert.equal(menu.title, "대기 1");
  assert.deepEqual(menu.items.map((item) => [item.key, item.name]), [[ids.layered, LAYERED]]);
  assert.ok(document.querySelector(`[data-expose="core.statusbar.waiting-item"][data-key="${ids.layered}"]`), "the item has its element name");
  await run("core.picker.pick", { index: 0 });
  assert.equal((await layers())[0].shown, true, "the pick shows the layer");
  assert.equal(plane.pickerState().open, false);
  await refuses(run("core.layers.waiting", { room: "main" }), `room main holds no idle layer of window ${WINDOW}`);
  await refuses(run("core.layers.waiting", { room: null }), `room null holds no idle layer of window ${WINDOW}`);
});

/** Draws the work status bar of the page with the drawn layers of measure at room on each render, as index.html does, and returns it. */
async function drawnBar(measure, room) {
  const { createWorkStatusBar } = await import("../components-bars.js");
  const { drawnLayers } = await import("../layer-status.js");
  // Each bar draws into a root of its own, so the elements of the bar of an earlier case do not stand in the document.
  for (const each of document.querySelectorAll("#statusBar")) each.replaceChildren();
  const root = document.getElementById("statusBar");
  const bar = createWorkStatusBar(root, { values: () => {
    const drawn = drawnLayers(plane.layersState().map((layer) => ({ ...layer, icon: "" })), measure, room);
    plane.setStatusFolds(drawn.folds);
    return { project: "", cards: 0, theme: "t", mode: "m", settingsKey: "", ...drawn };
  }, bind: (element, command, params) => element.addEventListener("click", () => run(command, params)) });
  plane.onRender(() => bar.draw(true));
  return { bar, root };
}

// A hidden layer whose activity is attention, running or failed keeps a button of its own, and a press of that button shows the layer; a
// press of the button of a shown layer hides it (docs/spec/plugins.md#layers, Status bar).
test("pressing the button of a hidden busy layer shows it", { timeout: 5000 }, async () => {
  const ids = await arrange();
  const { bar, root } = await drawnBar({ layer: () => 0, fold: () => 0, gap: 0 }, 0);
  let tabs = {};
  plane.setActivityReader(() => ({ tabs, groups: {} }));
  try {
    await run("core.layer.place", { tab: ids.layered, shown: false });
    bar.draw(true);
    const button = () => root.querySelector(`[data-expose="core.statusbar.layer"][data-key="${ids.layered}"]`);
    assert.equal(button(), null, "the hidden idle layer keeps a button of its own");
    tabs = { [ids.layered]: "attention" };
    plane.settle();
    bar.draw(true);
    assert.equal((await layers())[0].activity, "attention");
    for (const shown of [true, false]) {
      assert.ok(button(), "the hidden layer of attention has no button of its own");
      button().click();
      await Promise.resolve();
      assert.equal((await layers())[0].shown, shown, `the press flips the layer to shown ${shown}`);
      bar.draw(true);
    }
    assert.ok(button(), "the hidden layer of attention lost its button");
  } finally {
    plane.setActivityReader(() => ({ tabs: {}, groups: {} }));
  }
});

// A fold button runs core.layers.folded with its kind, which opens under it the menu of the layers that it folds in the order of the
// steps; a pick shows a hidden layer, a second press closes the menu, and a kind that the bar does not draw is refused
// (docs/spec/plugins.md#layers, Status bar overflow drawing).
test("core.layers.folded lists the layers of a fold button and a pick shows one", { timeout: 5000 }, async () => {
  const ids = await arrange();
  // Each button is 100 wide and the running fold 10, so a room of 50 folds the running layer into the running fold by the steps.
  const { bar, root } = await drawnBar({ layer: () => 100, fold: () => 10, gap: 0 }, 50);
  plane.setActivityReader(() => ({ tabs: { [ids.layered]: "running" }, groups: {} }));
  try {
    await run("core.layer.place", { tab: ids.layered, shown: false });
    plane.settle();
    bar.draw(true);
    const fold = root.querySelector('[data-expose="core.statusbar.fold"][data-key="fold"]');
    assert.ok(fold, "the bar draws no running fold");
    assert.equal(fold.textContent, "진행 +1");
    assert.equal(fold.classList.contains("statusbar__fold--attention"), false, "the running fold has a warn outline");
    assert.equal(await run("core.layers.folded", { kind: "fold" }), null);
    const menu = plane.pickerState();
    assert.equal(menu.open, true);
    assert.equal(menu.title, "진행 +1");
    assert.deepEqual(menu.items.map((item) => [item.key, item.name]), [[ids.layered, LAYERED]]);
    assert.ok(document.querySelector(`[data-expose="core.statusbar.fold-item"][data-key="${ids.layered}"]`), "the item has its element name");
    await run("core.picker.pick", { index: 0 });
    assert.equal((await layers())[0].shown, true, "the pick shows the layer");
    bar.draw(true);
    assert.equal(await run("core.layers.folded", { kind: "fold" }), null);
    assert.equal(plane.pickerState().open, true);
    assert.equal(await run("core.layers.folded", { kind: "fold" }), null);
    assert.equal(plane.pickerState().open, false, "a second press closes the menu");
    // A pick of the shown layer hides it, as its button does.
    assert.equal(await run("core.layers.folded", { kind: "fold" }), null);
    await run("core.picker.pick", { index: 0 });
    assert.equal((await layers())[0].shown, false, "the pick hides the shown layer");
    await refuses(run("core.layers.folded", { kind: "lump" }), `the status bar draws no lump button of window ${WINDOW}`);
  } finally {
    plane.setActivityReader(() => ({ tabs: {}, groups: {} }));
  }
});
