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
const manifest = (id, { presentations, unload }) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f",
  icon: "<path/>", surface: { composition: { kind: "view", page: "ui/index.html" }, presentations,
    ...(unload ? { unload: { format: 1, maxBytes: 4096 } } : {}) } });

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLUGINS.plain, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: Object.entries(CASES.plugins).map(([name, declared]) => ({ id: PLUGINS[name], package: `@fixture/${name}`,
  version: "0.0.1", folder: "/installed/plugin", manifest: manifest(PLUGINS[name], declared) })) }), [],
"the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const reports = await import("../tab-reports.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
const memorySaver = await pageMemorySaver();
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver });
const compositor = await import("../compositor.js");
const { memoryShownTabs } = await import("../surface-listing.js");
plane.nameWindow(WINDOW);

const SPACE = CASES.spaces[0].space;
const view = (id, plugin) => ({ id, plugin, title: id, origin: { directory: null }, role: null });
// A later space holds one card other with the tab of its letter, the same in every case.
const laterTab = (letter) => `tab-${letter}0000`;
const one = (id) => ({ focusedId: "other", named: 0, windowSidebars: {}, sidebars: {}, leader: "other", lastCard: 1, state: {
  root: { card: "other", data: { tabs: [view(id, PLUGINS.plain)], activeId: id } } } });
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: CASES.spaces.map(({ space, tab }, index) => (
  { id: space, title: `SPACE${index + 1}`, layout: one(index === 0 ? "tab-start1" : laterTab(tab)) })),
activeSpaceId: SPACE, named: 1 }] });
// The page markup starts on the project home, and the window shows the work screen once a project shows, which this window has not
// asked of the host (test/support/group-page.mjs alike).
document.body.dataset.screen = "workspace";

// The stored layouts of the spaces of the project in this window. The page switches a space in projects.js, whose keep and restore need the
// workspace store of the host, which this window has not; the runner does the two steps of the plane that they call, plane.capture of the
// shown space into its stored layout and plane.adopt of the stored layout of the next space (projects.js, onSwitch save and load).
const spaceLayouts = new Map(CASES.spaces.slice(1).map(({ space, tab }) => [space, one(laterTab(tab))]));
let shownSpace = SPACE;
// A close of a space that is not shown removes its stored layout, as projects.js removes the space (removeSpace); the cases close only a
// space that is not shown.
const run = async (name, params) => {
  if (name === "core.space.close") {
    assert.notEqual(params.id, shownSpace, "the cases close a space that is not shown");
    spaceLayouts.delete(params.id);
    return { closed: true };
  }
  if (name !== "core.space.activate") return registry.run(name, params);
  spaceLayouts.set(shownSpace, structuredClone(plane.capture()));
  plane.adopt(structuredClone(spaceLayouts.get(params.id)), params.id);
  shownSpace = params.id;
  return null;
};
const status = async (name) => (await registry.handle({ id: 1, method: "status.get", params: { name } })).result;

// Each case runs on tabs of its own, so a tab of an earlier case is never one of a later case; the case names a tab by its letter.
let issued = 0;
async function arrange() {
  // Each case starts with no notice: the notices of the case before it are removed, so no case reads them.
  await run("core.notices.clear-all", {});
  // default: a page without the status core.layers has no layer to end.
  for (const { tab } of (await status("core.layers")) ?? []) {
    reports.reportModified(tab, false);
    await run("core.layer.show", { tab });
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
  shownSpace = SPACE;
  plane.adopt({ focusedId: CASES.start[0].card, named: 0, windowSidebars: {}, sidebars: {}, leader: CASES.start[0].card,
    lastCard: CASES.lastCard, state }, SPACE);
  return ids;
}

for (const kase of CASES.cases) {
  test(`layers case: ${kase.name}`, { timeout: 5000 }, async () => {
    const ids = await arrange();
    for (const { tab } of CASES.spaces.slice(1)) ids[tab] = laterTab(tab);
    // A tab that the case opened is named new.
    const letters = Object.fromEntries(Object.entries(ids).map(([name, id]) => [id, name]));
    const letter = new Proxy(letters, { get: (target, id) => target[id] ?? (typeof id === "string" && id.startsWith("tab-") ? "new" : undefined) });
    const named = (value) => (typeof value === "string" && ids[value] !== undefined ? ids[value] : value);
    for (const step of kase.steps) {
      if (step.modified !== undefined) {
        reports.reportModified(named(step.modified), true);
        continue;
      }
      const params = Object.fromEntries(Object.entries(step.params).map(([key, value]) => [key,
        key === "tab" ? named(value) : key === "plugin" ? PLUGINS[value] : value]));
      if (step.error !== undefined) {
        // A refusal names a plugin by its id, which the fixture gives each plugin of the cases.
        const message = step.error.replace(/plugin (\w+)/g, (text, name) => (PLUGINS[name] ? `plugin ${PLUGINS[name]}` : text));
        await assert.rejects(run(step.command, params), { message }, `the refusal of ${step.command}`);
        continue;
      }
      const answer = await run(step.command, params).catch((error) => assert.fail(`${step.command} was refused: ${error.message}`));
      // The member tab of an answer names its tab by its letter, as the steps do.
      const read = typeof answer?.tab === "string" ? { ...answer, tab: letter[answer.tab] ?? answer.tab } : answer;
      if (step.answer !== undefined) assert.deepEqual(read, step.answer, `the answer of ${step.command}`);
    }
    const gridStatus = await status("core.grid");
    // The notice of a tab is the shown notice of its card, {kind, title}, or null (docs/spec/groups.md#status-and-queries).
    const gridTab = (tab) => ({ tab: letter[tab.tab] ?? tab.tab, active: tab.active, layer: tab.layer, visible: tab.visible,
      notice: tab.notice ? { kind: tab.notice.kind, title: tab.notice.title } : null });
    const grid = Object.fromEntries(gridStatus.cards
      .filter((card) => !["left", "right", "top", "bottom"].includes(card.id))
      .map((card) => [card.id, card.tabs.map(gridTab)]));
    assert.deepEqual(grid, kase.grid, "the tabs of core.grid");
    // The member layers of core.grid lists the tabs of the layers without a home; a status without it fails here.
    assert.deepEqual(gridStatus.layers?.map(gridTab), kase.gridLayers ?? [], "the member layers of core.grid");
    const layers = (await status("core.layers")).map((layer) => ({ tab: letter[layer.tab] ?? layer.tab, home: layer.home }));
    assert.deepEqual(layers, kase.layers, "the layers of core.layers");
    if (kase.memory !== undefined) {
      // The page gives the memory saver each commit record in index.html (observeMemory), and this window has no host that draws a
      // commit: the runner publishes the plane as the layout run does (test/layer-commands.test.mjs alike) and gives the memory saver the
      // shown tabs of that record by the rule of the page, memoryShownTabs, and every tab of the plane.
      let record = null;
      compositor.onCommit((made) => { record = made; });
      try {
        compositor.publishAhead(new Map(), new Map(), 0, []);
      } finally {
        compositor.onCommit(null);
      }
      const tabs = plane.currentGrid().cards.flatMap((card) => plane.tabsOf(card)).map(({ id, plugin }) => ({ id, plugin, kind: "tab",
        unload: CASES.plugins[Object.keys(PLUGINS).find((name) => PLUGINS[name] === plugin)].unload }));
      memorySaver.observe(memoryShownTabs(record.surfaces, plane.hiddenLayer), tabs);
      let entries;
      try {
        entries = (await status("core.tab.memory")).tabs;
      } finally {
        // The memory saver forgets the tabs of the case, so no unload of a hidden tab is due after the case.
        memorySaver.observe(new Set(), []);
      }
      const memory = Object.fromEntries(Object.keys(kase.memory).map((name) => [name,
        entries.find((entry) => entry.tab === ids[name])?.reasons.includes("shown") ?? false]));
      assert.deepEqual(memory, kase.memory, "the reason shown of core.tab.memory");
    }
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
    const layout = await status("core.layout");
    visit(layout.state.root);
    assert.deepEqual(stored, kase.stored, "the cards of the stored layout");
    // default: a stored layout without layers without a home does not store the member layers.
    const storedLayers = (layout.layers ?? []).map((tab) => ({ tab: letter[tab.id] ?? tab.id, layer: tab.layer !== undefined }));
    assert.deepEqual(storedLayers, kase.storedLayers ?? [], "the member layers of the stored layout");
  });
}
