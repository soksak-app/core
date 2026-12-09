// core.space.close asks for each modified surface of the window before it removes the active space: the modified tab first, then the
// modified section surface of a hidden window sidebar, which the window shows for the question (docs/spec/plugins.md#tab-reports).
// The host calls of the page are answered by the page-wire case section-close-asks-session (docs/spec/cases/page-wire/README.md). The case is
// selected before the modules are imported, because the page reads the host when it imports them. The plane and the project list are the
// real modules of the page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire, startPage } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-section-close";
const setId = "fixture-section-close-set";
const wire = selectPageWire("section-close-asks-session");
// The overlay that shows the close question answers with the anchor rect of its tab; a recording answers with this declared reply.
wire.declareReply("overlayShow", { result: { x: 2, y: 2, w: 1, h: 1 } });
// The native open of the project answers that the project is local and its data is staged, the reply that the case holds.
wire.declareReply("projectOpen", { result: { local: true, staged: true } });

const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true,
  addEventListener: () => {}, removeEventListener: () => {} });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.history = dom.window.history;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.CSS = dom.window.CSS;
globalThis.PointerEvent = dom.window.PointerEvent;
globalThis.MouseEvent = dom.window.MouseEvent;
globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
globalThis.ErrorEvent = dom.window.ErrorEvent;
globalThis.devicePixelRatio = dom.window.devicePixelRatio;
// The size of the plane and the border width that app.css gives a card; JSDOM computes no layout and loads no stylesheet.
// JSDOM has no adoptedStyleSheets, which the page reads when it shows a modal; no sheet is adopted here.
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
const planeEl = document.getElementById("plane");
Object.defineProperty(planeEl, "clientWidth", { value: 800 });
Object.defineProperty(planeEl, "clientHeight", { value: 600 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
// The failures reported through the window error event.
const reported = [];
dom.window.addEventListener("error", (event) => reported.push(event.message));

// The environment of the page: one card with one tab of the plugin, and the set of the section of the plugin that the right window sidebar
// shows.
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "document" }] } } },
  sidebars: {
    sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${pluginId}.tree`] }],
    links: [{ place: "right", plugin: null, set: setId }],
  },
}, { plugins: [{ id: pluginId, package: "@fixture/section-close", version: "0.0.1", folder: "/installed/plugin", manifest: {
  id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" } },
  sections: [{ id: `${pluginId}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }],
} }] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const plane = await import("../plane.js");
const projects = await import("../projects.js");
const reports = await import("../tab-reports.js");
const { sidebarsState } = await import("../sidebar-sections.js");
const { value } = await import("../settings.js");
const { connectSettingsRedraw } = await import("../settings-redraw.js");
// The page start connects the redraw of a setting change (index.html), so the switch of a side draws its sidebar. drawFrame of
// page-layout.js settles the plane that the window holds; the chrome of the page is not part of this test.
connectSettingsRedraw({ drawFrame: () => plane.settle(), redraw: () => {} });
const { checkStoredLayout } = await import("../stored-layout.js");
const { orderedCallsAnswered } = await import("../host.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { flushEvents } = await import("../page-log.js");
const { installCoreExposure } = await import("../core-exposure.js");

// The stored layouts of the two spaces: the plane of the environment with the tab ids that the bytes of the draw give.
const layoutOf = (byte) => {
  const kept = plane.fresh((buffer) => buffer.fill(byte));
  return { state: kept.state, leader: kept.leader, lastCard: kept.lastCard, focusedId: kept.focusedId, windowSidebars: kept.windowSidebars,
    named: kept.named, sidebars: kept.sidebars };
};
const PROJECT = {
  id: "prj-one", root: "/work/one", identity: "1:1", title: "one", color: "#fff", named: 2, activeSpaceId: "spc-aaaaaa",
  spaces: [
    { id: "spc-aaaaaa", title: "SPACE1", layout: layoutOf(1) },
    { id: "spc-bbbbbb", title: "SPACE2", layout: layoutOf(2) },
    { id: "spc-cccccc", title: "SPACE3", layout: layoutOf(3) },
  ],
  settings: {},
};
// The right window sidebar is hidden: its switch is off.
const COMMON = { "diagnostics.log": { lifecycle: "info", call: "info" }, right: false };

projects.onSwitch({
  check: checkStoredLayout, save: plane.capture, load: plane.adopt, update: plane.settle,
  retain: async () => {}, presented: async () => {},
  settleTabs: plane.settleModifiedTabsToClose,
  empty: async (show) => { plane.clear(); show?.(); },
});
projects.begin(structuredClone({ common: COMMON, projects: [PROJECT], open: [] }));
await orderedCallsAnswered();
const store = new HostWorkspaceStore(host);
// A recording answers the host state from the workspace that the test seeds: the project of the three spaces that the test starts with.
wire.seedWorkspace({ settings: { format: 1, right: false }, "plugin-data": { format: 1, plugins: {} }, projects: { format: 5, projects: structuredClone([PROJECT]) },
  open: [], geometry: { x: 1, y: 2, width: 300, height: 200 } });
await startPage(wire, store, projects, {});

test("core.space.close asks about the modified section surface of a hidden window sidebar after the modified tab, at its shown sidebar", { timeout: 5000 }, async () => {
  try {
    await projects.activate(PROJECT.id);
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    const tabId = plane.currentGrid().card("main").data.tabs[0].id;
    const sectionId = `spc-aaaaaa/right/${pluginId}.tree`;
    const spaceIds = () => projects.active().spaces.map(({ id }) => id);
    const shownSidebars = () => sidebarsState().map(({ sidebar }) => sidebar);
    assert.deepEqual(shownSidebars(), [], "the right window sidebar is shown before the question");
    reports.reportModified(tabId, true);
    reports.reportModified(sectionId, true);
    const asked = registry.run("core.space.close", { id: "spc-aaaaaa" });
    await drained();
    // The tab of the shown space is asked about first.
    assert.match(plane.pickerState().title, / document 탭에 저장하지 않은 변경이 있습니다$/);
    plane.pickItem(0);
    await drained();
    // Then the section surface, at its sidebar, which the window shows; its plugin declares no surface.save, so 저장하고 닫기 is absent.
    assert.equal(plane.pickerState().open, true, "the space was removed without the question about the modified section surface");
    assert.equal(plane.pickerState().title, "Tree 섹션에 저장하지 않은 변경이 있습니다");
    assert.deepEqual(plane.pickerState().items.map(({ name }) => name), ["저장하지 않고 닫기", "닫지 않기"]);
    assert.equal(value("right"), true, "the window did not show the hidden sidebar of the section");
    assert.deepEqual(shownSidebars(), ["right"]);
    // The person keeps the section: the space stays, and the sidebar stays shown.
    plane.pickItem(1);
    assert.deepEqual(await asked, { closed: false });
    assert.deepEqual(spaceIds(), ["spc-aaaaaa", "spc-bbbbbb", "spc-cccccc"]);
    assert.deepEqual(shownSidebars(), ["right"]);
    assert.deepEqual(reported, []);
    await drained();
    await flushEvents();
    await wire.finish();
  } finally {
    dom.window.close();
  }
});
