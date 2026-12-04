// The main page draws the tab actions of its loaded plugins on the tabs that they match, reports them in core.grid and runs
// core.tab.action as core.layout.open of the declaring plugin in the card of the tab (docs/spec/plugins.md#tab-actions). The program
// states of the tabs come from the watches of their surfaces, which the page-wire case tab-actions-page answers
// (docs/spec/cases/page-wire/README.md). The workbench of the mygo host runs the same cases (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMarkup } from "./support/page-markup.mjs";

const TERM = "termprobe";
const OTHER = "otherprobe";
const GUI = "guiprobe";
const WINDOW = "main";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("tab-actions-page");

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
const gui = { id: GUI, name: GUI, description: "검사용 표면.", maker: "soksak fixtures", mark: "g", icon: "<path/>",
  surface: { ...surface, params: { type: "object", properties: { tab: { type: "string" } } } },
  tabActions: [
    { id: "gui", label: "GUI", on: { category: "terminal", apps: ["claude-code", "codex"] }, open: { params: { tab: "$tab" } } },
    { id: "log", label: "LOG", on: { category: "terminal" }, open: { params: { tab: "$tab" } } },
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
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow(WINDOW);

// The card main holds a terminal tab that runs claude-code, a terminal tab without a program state, a tab of another category that runs
// claude-code and a terminal tab that runs another program; the tab of the gui plugin of the last terminal tab is open already.
const view = (id, plugin, params) => ({ id, plugin, title: id, origin: { directory: null }, role: null, ...(params === undefined ? {} : { params }) });
const CLAUDE = "tab-aaaaa1";
const BARE = "tab-aaaaa2";
const ELSE = "tab-aaaaa3";
const SHELL = "tab-aaaaa4";
const OPENED = "tab-aaaaa5";
const tabs = [view(CLAUDE, TERM), view(BARE, TERM), view(ELSE, OTHER), view(SHELL, TERM), view(OPENED, GUI, { tab: SHELL })];
const layout = { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1,
  state: { root: { card: "main", data: { tabs, activeId: CLAUDE } } } };
const PROJECT = { id: "prj-aaaaaa", root: "/work/project", identity: "1:1", title: "project", color: "#fff", named: 1, activeSpaceId: "spc-aaaaaa",
  spaces: [{ id: "spc-aaaaaa", title: "SPACE1", layout }], settings: {} };
// A recording answers the host state from the workspace that the test seeds; the window owns the project that it activates, so the
// activities of the page follow the tabs of its shown space (docs/spec/program-state.md#following).
wire.seedWorkspace({ settings: { format: 1 }, "plugin-data": { format: 1, plugins: {} }, projects: { format: 4, projects: [structuredClone(PROJECT)] },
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
/** The actions of each tab of the card main in core.grid, by tab id. */
const gridActions = async () => Object.fromEntries((await status("core.grid")).cards.find((card) => card.id === "main").tabs
  .map(({ tab, actions }) => [tab, actions.map(({ action }) => action)]));
/** The drawn tab action buttons of each tab of the card main, as [label, params] in their order, by tab id. */
const drawnActions = () => Object.fromEntries([...document.querySelectorAll('#plane .card[data-card-id="main"] .chrome__tabs .tab[data-tab-id]')]
  .map((b) => [b.dataset.tabId, [...b.querySelectorAll('[data-expose="core.tab.action"]')].map((button) => [button.textContent, JSON.parse(button.dataset.params)])]));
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

// contract: tab-action.matches-category-and-app
test("a tab action stands on the tabs of its category whose program state names a listed app, and follows the program state", { timeout: 5000 }, async () => {
  // The host accepts the forwarded watch of the program status of each of the four tabs that declare one.
  wire.declareReply("exposureForward", Array.from({ length: 4 }, () => ({ result: { result: null } })));
  for (const [tab, plugin] of [[CLAUDE, TERM], [BARE, TERM], [ELSE, OTHER], [SHELL, TERM]]) registry.registered({ surface: tab, kind: "status", name: `${plugin}.program` });
  syncActivity();
  await registry.idle();
  await report(CLAUDE, TERM, program("claude-code"));
  await report(ELSE, OTHER, program("claude-code"));
  await report(SHELL, TERM, program("bash"));
  assert.deepEqual(await gridActions(), {
    [CLAUDE]: ["guiprobe.gui", "guiprobe.log"], [BARE]: ["guiprobe.log"], [ELSE]: [], [SHELL]: ["guiprobe.log"], [OPENED]: [],
  });
  assert.deepEqual(drawnActions(), {
    [CLAUDE]: [["GUI", { tab: CLAUDE, action: "guiprobe.gui" }], ["LOG", { tab: CLAUDE, action: "guiprobe.log" }]],
    [BARE]: [["LOG", { tab: BARE, action: "guiprobe.log" }]], [ELSE]: [], [SHELL]: [["LOG", { tab: SHELL, action: "guiprobe.log" }]], [OPENED]: [],
  });
  const button = document.querySelector(`#plane .tab[data-tab-id="${CLAUDE}"] [data-expose="core.tab.action"]`);
  assert.equal(button.tagName, "BUTTON", "a tab action is a control that the Tab key reaches");
  assert.equal(button.getAttribute("aria-label"), "GUI");
  assert.equal(button.nextElementSibling.textContent, "LOG", "the actions stand in their order");
  assert.ok(button.parentElement.lastElementChild.classList.contains("tab__x"), "the close button stands after the actions");
  // The program of the tab ends, so the action that names apps leaves the tab; a codex program brings it back.
  await report(CLAUDE, TERM, null);
  assert.deepEqual((await gridActions())[CLAUDE], ["guiprobe.log"]);
  assert.deepEqual(drawnActions()[CLAUDE], [["LOG", { tab: CLAUDE, action: "guiprobe.log" }]]);
  await report(CLAUDE, TERM, program("codex"));
  assert.deepEqual((await gridActions())[CLAUDE], ["guiprobe.gui", "guiprobe.log"]);
  await report(CLAUDE, TERM, program(null));
  assert.deepEqual((await gridActions())[CLAUDE], ["guiprobe.log"], "a program state without an app matches no listed app");
  await report(CLAUDE, TERM, program("claude-code"));
});

// contract: tab-action.opens-once
test("core.tab.action applied twice opens one tab of the declaring plugin in the card of the tab, and selects an equal tab that is open", { timeout: 5000 }, async () => {
  const first = await registry.run("core.tab.action", { tab: CLAUDE, action: "guiprobe.gui" });
  const after = plane.layoutDescription();
  const second = await registry.run("core.tab.action", { tab: CLAUDE, action: "guiprobe.gui" });
  assert.deepEqual(second, first, "the second application answers the same card and tab");
  assert.deepEqual(plane.layoutDescription(), after, "the second application leaves the same layout");
  assert.equal(first.card, "main");
  const opened = after.root.tabs.find(({ tab }) => tab === first.tab);
  assert.deepEqual({ plugin: opened.plugin, params: opened.params, active: opened.active }, { plugin: GUI, params: { tab: CLAUDE }, active: true });
  assert.equal(after.root.tabs.filter(({ plugin }) => plugin === GUI).length, 2, "one tab was added beside the open one");
  // The open tab of the gui plugin whose params name SHELL is selected, and no tab is added.
  assert.deepEqual(await registry.run("core.tab.action", { tab: SHELL, action: "guiprobe.log" }), { card: "main", tab: OPENED });
  assert.equal(plane.layoutDescription().root.tabs.length, 6);
  assert.equal(plane.layoutDescription().root.tabs.find(({ active }) => active).tab, OPENED);
  // A press on a drawn action runs the command with its tab and action.
  document.querySelector(`#plane .tab[data-tab-id="${CLAUDE}"] [data-expose="core.tab.action"]`).click();
  await settle();
  assert.equal(plane.layoutDescription().root.tabs.find(({ active }) => active).tab, first.tab);
  assert.equal(plane.layoutDescription().root.tabs.length, 6);
});

// contract: tab-action.refusals
test("core.tab.action on a tab that the action does not match, or on a tab outside the shown space, fails and changes nothing", { timeout: 5000 }, async () => {
  const before = plane.layoutDescription();
  const refuses = (params, text) => assert.rejects(registry.run("core.tab.action", params), (error) => error.message === text, `does not fail with ${text}`);
  await refuses({ tab: ELSE, action: "guiprobe.gui" }, `tab action guiprobe.gui does not match tab ${ELSE}`);
  await refuses({ tab: BARE, action: "guiprobe.gui" }, `tab action guiprobe.gui does not match tab ${BARE}`);
  await refuses({ tab: CLAUDE, action: "guiprobe.none" }, `tab action guiprobe.none does not match tab ${CLAUDE}`);
  await refuses({ tab: CLAUDE, action: "otherprobe.gui" }, `tab action otherprobe.gui does not match tab ${CLAUDE}`);
  await refuses({ tab: "tab-zzzzz9", action: "guiprobe.log" }, `tab tab-zzzzz9 is not in the layout of window ${WINDOW}`);
  assert.deepEqual(plane.layoutDescription(), before);
  await flushEvents();
  await wire.finish();
});
