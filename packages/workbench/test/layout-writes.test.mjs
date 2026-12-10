// The page writes each change of the layout of its shown project through the host call workspace {kind: patch}, after the render of the
// plane as index.html connects it (docs/spec/projects.md#persistence). The shared cases of docs/spec/cases/layout-writes.json give the
// record that the host stores after each layout command; the workbenches of the mygo and gpuikit hosts run the same file
// (docs/spec/host-contract.md#workbench-cases). The page-wire case layout-writes answers the calls of the page
// (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layout-writes.json", import.meta.url), "utf8"));
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("layout-writes");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
const dom = new JSDOM(pageMarkup(), { url: `http://localhost/?project=${cases.project.id}`, pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 1600 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 1200 });
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.append(style);

// The installed plugins of the case file, with the members of a manifest that the file does not state: a view surface for the plugin
// of a category and a view for each tab overlay.
const view = (page) => ({ kind: "view", page });
const manifest = ({ id, categories, tabOverlays }) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  ...(categories ? { categories, surface: { composition: view("ui/index.html") } } : {}),
  ...(tabOverlays ? { tabOverlays: tabOverlays.map((overlay) => ({ ...overlay, composition: view(`ui/${overlay.id}.html`) })) } : {}) });
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "termprobe", title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: cases.plugins.map((plugin) => ({ id: plugin.id, package: `@fixture/${plugin.id}`, version: "0.0.1", folder: "/installed/plugin",
  manifest: manifest(plugin) })) }), [], "the fixture environment was refused");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const projects = await import("../projects.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { host, startPage } = await import("@soksak/runtime");
const plane = await import("../plane.js");
const { checkStoredLayout } = await import("../stored-layout.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
const { flushEvents } = await import("../page-log.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");

wire.seedWorkspace({ settings: { format: 1 }, "plugin-data": { format: 1, plugins: {} }, projects: { format: 5, projects: [structuredClone(cases.project)] },
  open: [], geometry: { x: 1, y: 2, width: 300, height: 200 } });
// The projects switch the plane as the page connects them (index.html); the test keeps every surface module and waits for no presentation.
projects.onSwitch({ check: checkStoredLayout, save: plane.capture, load: plane.adopt, update: plane.settle, retain: () => {},
  presented: async () => {}, empty: async () => {}, settleTabs: plane.settleModifiedTabsToClose });
await startPage(wire, new HostWorkspaceStore(host), projects);
// The plane holds a layout before the activation keeps it, as the start document draws one (docs/spec/native-host.md#page-start).
const active = cases.project.spaces.find((space) => space.id === cases.project.activeSpaceId);
plane.adopt(structuredClone(active.layout), active.id);
await projects.activate(cases.project.id);
// Each render of the plane stores the drawn layout, as index.html connects the render to the project list.
let stored = Promise.resolve();
plane.onRender(() => { stored = projects.keep(); });

const settle = async () => {
  for (let turn = 0; turn < 3; turn++) await new Promise((resolve) => setTimeout(resolve, 0));
};
/** The card nodes that hold card data under node, in the order of the tree. */
const cardsOf = (node) => node.data !== undefined ? [node] : node.inner ? cardsOf(node.inner) : (node.kids ?? []).flatMap((kid) => cardsOf(kid.node));
/** The values of the case file that the stored record of a project holds: its active space and the focused card, the active tab of each
 * content card and the stored overlays of each space. */
const written = (record) => ({ activeSpaceId: record.activeSpaceId, spaces: Object.fromEntries(record.spaces.map(({ id, layout }) => {
  const cards = cardsOf(layout.state.root).filter((card) => Array.isArray(card.data?.tabs));
  return [id, { focusedId: layout.focusedId, active: Object.fromEntries(cards.map((card) => [card.card, card.data.activeId])),
    overlays: Object.fromEntries(cards.flatMap((card) => card.data.tabs.filter((tab) => tab.overlay !== undefined).map((tab) => [tab.id, tab.overlay]))) }];
})) });
/** The record that the host stores after the layout patches of the page: the case project with the members of each patch. */
const hostRecord = () => wire.calls.filter(({ name, payload }) => name === "workspace" && payload.kind === "patch" && payload.patch.spaces !== undefined)
  .reduce((record, { payload }) => ({ ...record, ...payload.patch }), structuredClone(cases.project));

// The shared cases of the layout writes (docs/spec/cases/layout-writes.json) run in order on the window: after each command the record
// that the host stores holds the values of the case.
// contract: layout.write.through-the-host
test("each shared layout write case stores the layout that its command leaves through the host", { timeout: 5000 }, async () => {
  for (const item of cases.cases) {
    await registry.run(item.command, item.params);
    await settle();
    await stored;
    assert.deepEqual(written(hostRecord()), item.written, item.name);
  }
  await flushEvents();
  await wire.finish();
});
