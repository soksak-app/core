// The shared cases of the tab of a layer as a tab of its home card in one model (docs/spec/cases/layers.json,
// docs/spec/plugins.md#layers), which the mygo and the gpuikit workbenches run as well.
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

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layers.json", import.meta.url), "utf8"));
const WINDOW = "main";
// The plugins of the cases, each a fixture plugin whose surface declares the presentations of the case.
const PLUGINS = Object.fromEntries(Object.keys(CASES.plugins).map((name) => [name, `fixture-${name}`]));
const manifest = (id, presentations) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" }, presentations } });

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLUGINS.plain, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: Object.entries(CASES.plugins).map(([name, presentations]) => ({ id: PLUGINS[name], package: `@fixture/${name}`,
  version: "0.0.1", folder: "/installed/plugin", manifest: manifest(PLUGINS[name], presentations) })) }), [],
"the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const reports = await import("../tab-reports.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow(WINDOW);

const SPACE = "spc-aaaaaa";
const view = (id, plugin) => ({ id, plugin, title: id, origin: { directory: null }, role: null });
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: SPACE, title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [view("tab-start1", PLUGINS.plain)], activeId: "tab-start1" } } } } },
], activeSpaceId: SPACE, named: 1 }] });

const run = (name, params) => registry.run(name, params);
const status = async (name) => (await registry.handle({ id: 1, method: "status.get", params: { name } })).result;

// Each case runs on tabs of its own, so a tab of an earlier case is never one of a later case; the case names a tab by its letter.
let issued = 0;
async function arrange() {
  // default: a page without the status core.layers has no layer to end.
  for (const { tab } of (await status("core.layers")) ?? []) {
    reports.reportModified(tab, false);
    await run("core.layer.off", { tab });
  }
  issued += 1;
  const ids = {};
  const card = ({ card, tabs, active }) => ({ card, data: {
    tabs: tabs.map(({ tab, plugin }) => {
      ids[tab] = `tab-${tab}${String(issued).padStart(4, "0")}`;
      return view(ids[tab], PLUGINS[plugin]);
    }),
    activeId: null, active } });
  const nodes = CASES.start.map(card);
  for (const node of nodes) {
    node.data.activeId = ids[node.data.active];
    delete node.data.active;
  }
  const share = 1 / nodes.length;
  const state = { root: { cut: "x", kids: nodes.map((node) => ({ share, node })) } };
  plane.adopt({ focusedId: CASES.start[0].card, named: 0, windowSidebars: {}, sidebars: {}, leader: CASES.start[0].card,
    lastCard: nodes.length, state }, SPACE);
  return ids;
}

for (const kase of CASES.cases) {
  test(`layers case: ${kase.name}`, { timeout: 5000 }, async () => {
    const ids = await arrange();
    const letter = Object.fromEntries(Object.entries(ids).map(([name, id]) => [id, name]));
    const named = (value) => (typeof value === "string" && ids[value] !== undefined ? ids[value] : value);
    for (const step of kase.steps) {
      const params = Object.fromEntries(Object.entries(step.params).map(([key, value]) => [key, key === "tab" ? named(value) : value]));
      await run(step.command, params);
    }
    const grid = Object.fromEntries((await status("core.grid")).cards
      .filter((card) => !["left", "right", "top", "bottom"].includes(card.id))
      .map((card) => [card.id, card.tabs.map((tab) => ({ tab: letter[tab.tab] ?? tab.tab, active: tab.active, layer: tab.layer }))]));
    assert.deepEqual(grid, kase.grid, "the tabs of core.grid");
    const layers = (await status("core.layers")).map((layer) => ({ tab: letter[layer.tab] ?? layer.tab, home: layer.home }));
    assert.deepEqual(layers, kase.layers, "the layers of core.layers");
    if (kase.stored === undefined) return;
    // The content cards of the stored form of core.layout, wherever they sit in the tree.
    const stored = {};
    const visit = (node) => {
      if (node.card !== undefined) {
        if (node.data && !["left", "right", "top", "bottom"].includes(node.card)) {
          stored[node.card] = { active: letter[node.data.activeId] ?? node.data.activeId,
            tabs: node.data.tabs.map((tab) => ({ tab: letter[tab.id] ?? tab.id, layer: tab.layer !== undefined })) };
        }
      } else if (node.cut !== undefined) node.kids.forEach((kid) => visit(kid.node));
      else if (node.box !== undefined) visit(node.inner);
    };
    visit((await status("core.layout")).state.root);
    assert.deepEqual(stored, kase.stored, "the cards of the stored layout");
  });
}
