// The main page offers the tab overlays of its loaded plugins on the tabs that they match: it draws the toggles of the shown tab of a card in
// its head, reports the overlays in core.grid and shows an overlay over its tab with core.tab.overlay, in the seat of the tab, while the tab
// stays the active tab of its card (docs/spec/plugins.md#tab-overlays). The program states of the tabs come from the watches of their
// surfaces, which the page-wire case tab-overlays-page answers (docs/spec/cases/page-wire/README.md). The workbench of the mygo host runs
// the same cases (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const TERM = "termprobe";
const OTHER = "otherprobe";
const GUI = "guiprobe";
const WINDOW = "main";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("tab-overlays-page");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
const dom = new JSDOM(pageMarkup(), { url: "http://localhost/?project=prj-aaaaaa", pretendToBeVisual: true });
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

const surface = { composition: { kind: "view", page: "ui/index.html" } };
/** A plugin of the category whose tabs report their program state in the status <id>.program. */
const programPlugin = (id, category) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  categories: [category], surface: { ...surface, program: `${id}.program` },
  exposes: { status: [{ name: `${id}.program`, description: "The program state of the tab.", schema: { type: ["object", "null"], required: ["state"],
    properties: { state: { type: "string", enum: ["idle", "working", "blocked"] }, pid: { type: ["integer", "null"] }, app: { type: ["string", "null"] } } } }] } });
const view = (page) => ({ kind: "view", page });
// The gui plugin draws only over the tabs of other plugins: its overlays are its views, and it declares no surface of its own.
const gui = { id: GUI, name: GUI, description: "검사용 표면.", maker: "soksak fixtures", mark: "g", icon: "<path/>",
  exposes: { commands: [{ name: `${GUI}.run`, description: "A command of the overlay view.", params: { type: "object", properties: {} }, result: { type: "null" } }] },
  tabOverlays: [
    { id: "gui", label: "GUI", on: { category: "terminal", apps: ["claude-code", "codex"] }, composition: view("ui/gui.html") },
    { id: "log", label: "LOG", on: { category: "terminal" }, composition: view("ui/log.html") },
  ] };
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: TERM, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: TERM, package: "@fixture/term", version: "0.0.1", folder: "/installed/plugin", manifest: programPlugin(TERM, "terminal") },
  { id: OTHER, package: "@fixture/other", version: "0.0.1", folder: "/installed/plugin", manifest: programPlugin(OTHER, "edit") },
  { id: GUI, package: "@fixture/gui", version: "0.0.1", folder: "/installed/plugin", manifest: gui },
] }), [], "the fixture environment was refused");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const projects = await import("../projects.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { host, startPage } = await import("@soksak/runtime");
const plane = await import("../plane.js");
const { checkStoredLayout } = await import("../stored-layout.js");
const { coreChanged, installCoreExposure, syncActivity } = await import("../core-exposure.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
const { flushEvents } = await import("../page-log.js");
const registryModule = await import("../registry.js");
const { surfaceKindOf } = await import("../surface-listing.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow(WINDOW);

// The card main holds a terminal tab that runs claude-code, a terminal tab without a program state, a tab of another category that runs
// claude-code and a terminal tab that runs another program.
const view_ = (id, plugin) => ({ id, plugin, title: id, origin: { directory: null }, role: null });
const CLAUDE = "tab-aaaaa1";
const BARE = "tab-aaaaa2";
const ELSE = "tab-aaaaa3";
const SHELL = "tab-aaaaa4";
const tabs = [view_(CLAUDE, TERM), view_(BARE, TERM), view_(ELSE, OTHER), view_(SHELL, TERM)];
const layout = { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1,
  state: { root: { card: "main", data: { tabs, activeId: CLAUDE } } } };
const PROJECT = { id: "prj-aaaaaa", root: "/work/project", identity: "1:1", title: "project", color: "#fff", named: 1, activeSpaceId: "spc-aaaaaa",
  spaces: [{ id: "spc-aaaaaa", title: "SPACE1", layout }], settings: {} };
// A recording answers the host state from the workspace that the test seeds; the window owns the project that it activates, so the
// activities of the page follow the tabs of its shown space (docs/spec/program-state.md#following).
wire.seedWorkspace({ settings: { format: 1 }, "plugin-data": { format: 1, plugins: {} }, projects: { format: 5, projects: [structuredClone(PROJECT)] },
  open: [], geometry: { x: 1, y: 2, width: 300, height: 200 } });
// The projects switch the plane as the page connects them (index.html); the test keeps every surface module and waits for no presentation.
projects.onSwitch({ check: checkStoredLayout, save: plane.capture, load: plane.adopt, update: plane.settle, retain: () => {},
  presented: async () => {}, empty: async () => {}, settleTabs: plane.settleModifiedTabsToClose });
await startPage(wire, new HostWorkspaceStore(host), projects);
// The plane holds a layout before the activation keeps it, as the start document draws one (docs/spec/native-host.md#page-start).
plane.adopt(structuredClone(layout), "spc-aaaaaa");
await projects.activate(PROJECT.id);

const settle = async () => {
  for (let turn = 0; turn < 3; turn++) await new Promise((resolve) => setTimeout(resolve, 0));
};
const status = async (name) => (await registry.handle({ id: 1, method: "status.get", params: { name } })).result;
/** The overlays of each tab of the card main in core.grid, as [overlay, shown], by tab id. */
const gridOverlays = async () => Object.fromEntries((await status("core.grid")).cards.find((card) => card.id === "main").tabs
  .map(({ tab, overlays }) => [tab, overlays.map(({ overlay, shown }) => [overlay, shown])]));
const head = () => document.querySelector('#plane .card[data-card-id="main"] > .chrome');
/** The drawn overlay toggles of the head of the card main, as [label, pressed, params] in their order. */
const drawnToggles = () => [...head().querySelectorAll('[data-expose="core.tab.overlay"]')]
  .map((button) => [button.textContent, button.getAttribute("aria-pressed"), JSON.parse(button.dataset.params)]);
const slot = () => document.querySelector('#plane .card[data-card-id="main"] > .slot');
const activeOf = () => plane.layoutDescription().root.tabs.find(({ active }) => active).tab;
/** Delivers the program state value of the tab tab, as its surface reports it, and draws the tabs as the page draws them on a change. */
let version = 0;
const report = async (tab, plugin, value) => {
  registry.changed({ surface: tab, name: `${plugin}.program`, value, version: ++version });
  await registry.idle();
  plane.redrawActivities();
  coreChanged();
  await settle();
};
const program = (app) => ({ state: "idle", pid: 41, app });
const overlay = (tab, name, shown) => registry.run("core.tab.overlay", { tab, overlay: name, shown });

// contract: tab-overlay.matches-category-and-app, tab-overlay.stays-after-the-program-ends
test("a tab overlay is offered on the tabs of its category whose program state names a listed app, and the head draws the toggles of the shown tab only", { timeout: 5000 }, async () => {
  // The host accepts the forwarded watch of the program status of each of the four tabs that declare one.
  wire.declareReply("exposureForward", Array.from({ length: 4 }, () => ({ result: { result: null } })));
  for (const [tab, plugin] of [[CLAUDE, TERM], [BARE, TERM], [ELSE, OTHER], [SHELL, TERM]]) registry.registered({ surface: tab, kind: "status", name: `${plugin}.program` });
  syncActivity();
  await registry.idle();
  await report(CLAUDE, TERM, program("claude-code"));
  await report(ELSE, OTHER, program("claude-code"));
  await report(SHELL, TERM, program("bash"));
  assert.deepEqual(await gridOverlays(), {
    [CLAUDE]: [["guiprobe.gui", false], ["guiprobe.log", false]], [BARE]: [["guiprobe.log", false]], [ELSE]: [], [SHELL]: [["guiprobe.log", false]],
  });
  assert.deepEqual(drawnToggles(), [
    ["GUI", "false", { tab: CLAUDE, overlay: "guiprobe.gui", shown: true }], ["LOG", "false", { tab: CLAUDE, overlay: "guiprobe.log", shown: true }],
  ]);
  assert.equal(document.querySelectorAll('#plane .chrome__tabs [data-expose="core.tab.overlay"]').length, 0, "no tab draws a toggle");
  const toggle = head().querySelector('[data-expose="core.tab.overlay"]');
  assert.equal(toggle.tagName, "BUTTON", "a toggle is a control that the Tab key reaches");
  // The accessible name is the text of the label of the generated part controlsOverlayToggle (docs/spec/components/controls.json).
  assert.equal(toggle.querySelector(".set-overlay-toggle__label")?.textContent, "GUI");
  assert.equal(toggle.title, "GUI 보기");
  assert.equal(toggle.className, "set-overlay-toggle", "a toggle is not the OverlayToggle of the view kit");
  assert.ok(toggle.parentElement.nextElementSibling.classList.contains("chrome__acts"), "the toggles stand before the card tools");
  assert.ok(toggle.parentElement.previousElementSibling.classList.contains("chrome__tabs"), "the toggles stand after the tab strip");
  // The program of the tab ends: an overlay that matched the tab stays an overlay of it, which the tab stores, so the person still shows it.
  await report(CLAUDE, TERM, null);
  assert.deepEqual((await gridOverlays())[CLAUDE], [["guiprobe.gui", false], ["guiprobe.log", false]]);
  assert.deepEqual(drawnToggles().map(([label]) => label), ["GUI", "LOG"]);
  const stored = (id) => plane.capture().state.root.data.tabs.find((tab) => tab.id === id).overlays;
  assert.deepEqual(stored(CLAUDE), ["guiprobe.gui", "guiprobe.log"], "the tab stores the overlays that matched it");
  await report(CLAUDE, TERM, program("codex"));
  assert.deepEqual(drawnToggles().map(([label]) => label), ["GUI", "LOG"]);
  // A tab that no program state with a listed app matched has no such overlay, also with a program state without an app.
  await report(SHELL, TERM, program(null));
  assert.deepEqual((await gridOverlays())[SHELL], [["guiprobe.log", false]], "a program state without an app matches no listed app");
  assert.deepEqual(stored(SHELL), ["guiprobe.log"]);
  assert.equal(stored(ELSE), undefined, "a tab that no overlay matched stores none");
  await report(SHELL, TERM, program("bash"));
  await report(CLAUDE, TERM, program("claude-code"));
  // The head of a card draws the toggles of its shown tab: the tab of another category draws none.
  await registry.run("core.tab.select", { tab: ELSE });
  await settle();
  assert.deepEqual(drawnToggles(), []);
  assert.equal(head().querySelector(".chrome__overlays").hidden, true);
  await registry.run("core.tab.select", { tab: CLAUDE });
  await settle();
  assert.deepEqual(drawnToggles().map(([label]) => label), ["GUI", "LOG"]);
});

// contract: tab-overlay.shows-over-tab
test("core.tab.overlay shows an overlay in the seat of its tab, keeps the active tab, stores the shown overlay and keeps it open after a hide", { timeout: 5000 }, async () => {
  const surface = `overlay/${CLAUDE}/guiprobe.gui`;
  const declared = registryModule.overlay("guiprobe.gui").surface(CLAUDE);
  assert.deepEqual({ id: declared.surfaceId, plugin: declared.pluginId, params: declared.params, section: declared.section, dialog: declared.dialog,
    kind: surfaceKindOf(declared).kind, composition: declared.composition },
  { id: surface, plugin: GUI, params: { tab: CLAUDE }, section: null, dialog: null, kind: "overlay", composition: { kind: "view", page: "ui/gui.html" } });
  assert.equal(slot().dataset.nativeSurfaceId, CLAUDE);
  const first = await overlay(CLAUDE, "guiprobe.gui", true);
  await settle();
  assert.deepEqual(first, { tab: CLAUDE, overlay: "guiprobe.gui", shown: true, surface });
  assert.deepEqual(await overlay(CLAUDE, "guiprobe.gui", true), first, "the second application answers the same");
  assert.equal(slot().dataset.nativeSurfaceId, surface, "the overlay holds the seat of the tab");
  assert.equal(slot().dataset.nativePlugin, GUI);
  assert.equal(activeOf(), CLAUDE, "the tab stays the active tab of its card");
  assert.equal(plane.layoutDescription().root.tabs.length, 4, "no tab was added");
  assert.deepEqual((await gridOverlays())[CLAUDE], [["guiprobe.gui", true], ["guiprobe.log", false]]);
  assert.deepEqual(drawnToggles()[0], ["GUI", "true", { tab: CLAUDE, overlay: "guiprobe.gui", shown: false }]);
  assert.equal(head().querySelector('[data-expose="core.tab.overlay"]').title, "GUI 닫고 탭 보기");
  assert.equal(plane.capture().state.root.data.tabs[0].overlay, "guiprobe.gui", "the tab stores its shown overlay");
  // One overlay of a tab is shown at a time.
  await overlay(CLAUDE, "guiprobe.log", true);
  await settle();
  assert.deepEqual((await gridOverlays())[CLAUDE], [["guiprobe.gui", false], ["guiprobe.log", true]]);
  assert.equal(slot().dataset.nativeSurfaceId, `overlay/${CLAUDE}/guiprobe.log`);
  // Another tab of the card shows its own content, and its selection keeps the stored overlay of the first.
  await registry.run("core.tab.select", { tab: BARE });
  await settle();
  assert.equal(slot().dataset.nativeSurfaceId, BARE);
  await registry.run("core.tab.select", { tab: CLAUDE });
  await settle();
  assert.equal(slot().dataset.nativeSurfaceId, `overlay/${CLAUDE}/guiprobe.log`);
  // A hide shows the tab again; a press on a toggle shows its overlay.
  assert.deepEqual(await overlay(CLAUDE, "guiprobe.log", false), { tab: CLAUDE, overlay: "guiprobe.log", shown: false, surface: `overlay/${CLAUDE}/guiprobe.log` });
  await settle();
  assert.equal(slot().dataset.nativeSurfaceId, CLAUDE);
  assert.equal(Object.hasOwn(plane.capture().state.root.data.tabs[0], "overlay"), false, "a tab that shows itself stores no overlay");
  head().querySelector('[data-expose="core.tab.overlay"]').click();
  await settle();
  assert.equal(slot().dataset.nativeSurfaceId, surface);
  assert.equal(activeOf(), CLAUDE);
  // The program of the tab ends: the open overlays stay overlays of the tab, and the shown one stays shown.
  await report(CLAUDE, TERM, null);
  assert.deepEqual((await gridOverlays())[CLAUDE], [["guiprobe.gui", true], ["guiprobe.log", false]]);
  assert.equal(slot().dataset.nativeSurfaceId, surface);
  assert.deepEqual(plane.openOverlaysOf(CLAUDE), ["guiprobe.gui", "guiprobe.log"]);
  await overlay(CLAUDE, "guiprobe.gui", false);
  await settle();
});

// A tab overlay registers the statuses, commands and elements of its plugin on its surface, as a tab does (docs/spec/plugins.md#tab-overlays).
// contract: tab-overlay.registers-its-entries
test("a tab overlay registers the entries of its plugin on its surface", { timeout: 5000 }, async () => {
  const surface = `overlay/${CLAUDE}/guiprobe.gui`;
  await overlay(CLAUDE, "guiprobe.gui", true);
  await settle();
  registry.registered({ surface, kind: "command", name: `${GUI}.run` });
  assert.equal(registry.holdsSurface(GUI, surface), true, "the overlay surface is a surface of its plugin");
  assert.deepEqual(registry.namesOf(surface), [`command ${GUI}.run`], "the registration of the overlay stays pending");
  registry.registered({ surface, closed: true });
  await overlay(CLAUDE, "guiprobe.gui", false);
  await settle();
});

// A head too narrow for the toggles beside the grab width of its tab and ⋯ folds them into ⋯ before the tab drops, and the ⋯ menu lists them
// first (docs/spec/plugins.md#tab-overlays, docs/spec/example-model.md#card-tabs).
// contract: tab-overlay.folds-before-the-tab
test("a narrow head folds the overlay toggles into the tool menu before its tab drops, and the menu runs them", { timeout: 5000 }, async () => {
  const chrome = head();
  const Element = dom.window.Element;
  const measure = Element.prototype.getBoundingClientRect;
  // The head of a card at its minimum width: the toggle row, the tab and the tools take the widths of a drawn head.
  const widths = [[".chrome__overlays", 90], [".tab", 100], [".chrome__acts", 150], [".chrome__act", 24]];
  Element.prototype.getBoundingClientRect = function rect() {
    const width = this.closest('#plane .card[data-card-id="main"] > .chrome') ? widths.find(([selector]) => this.matches(selector))?.[1] : undefined;
    return width === undefined ? measure.call(this) : { x: 0, y: 0, left: 0, top: 0, right: width, bottom: 24, width, height: 24 };
  };
  Object.defineProperty(chrome, "clientWidth", { value: 130, configurable: true });
  try {
    plane.redrawActivities();
    await settle();
    assert.deepEqual([chrome.dataset.fit, chrome.dataset.tools, chrome.dataset.overlays], ["one", "all", "menu"],
      "the toggles fold into ⋯ while the grab width of the tab fits beside it");
    // core.grid reports the stage of the drawn card in acts (cardActs).
    const acts = plane.cardActs("main");
    assert.deepEqual([acts.fit, acts.tools, acts.overlays], ["one", "all", "menu"]);
    await registry.run("core.card.tools", { card: "main" });
    await settle();
    const items = (await status("core.picker")).items;
    assert.deepEqual(items.slice(0, 2).map(({ name, active }) => [name, active]), [["GUI 보기", false], ["LOG 보기", false]],
      "the menu lists the folded toggles first, under their tooltips");
    await registry.run("core.picker.pick", { index: 0 });
    await settle();
    assert.equal(slot().dataset.nativeSurfaceId, `overlay/${CLAUDE}/guiprobe.gui`, "the item runs the command of its toggle");
    assert.equal(activeOf(), CLAUDE);
    // A wide head draws the toggles in the head again.
    Object.defineProperty(chrome, "clientWidth", { value: 900, configurable: true });
    plane.redrawActivities();
    await settle();
    assert.deepEqual([chrome.dataset.fit, chrome.dataset.tools, chrome.dataset.overlays], ["strip", "bar", "bar"]);
  } finally {
    Element.prototype.getBoundingClientRect = measure;
    delete chrome.clientWidth;
  }
  await overlay(CLAUDE, "guiprobe.gui", false);
  await settle();
});

// contract: tab-overlay.refusals
test("core.tab.overlay with an overlay that is not an overlay of the tab, or on a tab outside the shown space, fails and changes nothing", { timeout: 5000 }, async () => {
  const before = plane.layoutDescription();
  const refuses = (params, text) => assert.rejects(registry.run("core.tab.overlay", params), (error) => error.message === text, `does not fail with ${text}`);
  await refuses({ tab: ELSE, overlay: "guiprobe.gui", shown: true }, `tab overlay guiprobe.gui does not match tab ${ELSE}`);
  await refuses({ tab: BARE, overlay: "guiprobe.gui", shown: true }, `tab overlay guiprobe.gui does not match tab ${BARE}`);
  await refuses({ tab: SHELL, overlay: "guiprobe.none", shown: true }, `tab overlay guiprobe.none does not match tab ${SHELL}`);
  await refuses({ tab: SHELL, overlay: "otherprobe.gui", shown: false }, `tab overlay otherprobe.gui does not match tab ${SHELL}`);
  await refuses({ tab: "tab-zzzzz9", overlay: "guiprobe.log", shown: true }, `tab tab-zzzzz9 is not in the layout of window ${WINDOW}`);
  assert.deepEqual(plane.layoutDescription(), before);
  assert.equal(slot().dataset.nativeSurfaceId, CLAUDE);
  await flushEvents();
  await wire.finish();
});
