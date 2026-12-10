// The start parameter role of core.layout.open and the failures of a role assignment, against the page-wire case layout-open-role
// (docs/spec/agent-roles.md#start-parameters): an open names a role that roles.json does not define and is refused before the layout
// changes; an open with a defined role stores the layout of the tab that it adds and then assigns the role, and answers after it; an
// assignment that the host refuses is the error of its tab, which core.grid reports, and a later assignment removes it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const OWNER = "tab-aaaaa1";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("layout-open-role");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), history: dom.window.history, CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 1600 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 1200 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const PLUGIN = "agent";
const manifest = {
  id: PLUGIN, name: PLUGIN, description: "검사용 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] },
    params: { type: "object", properties: { program: { type: "string" }, role: { type: ["string", "null"] } } } },
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLUGIN, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: PLUGIN, package: "@fixture/agent", version: "0.0.1", folder: "/installed/plugin", manifest }] }), [], "the fixture environment was refused");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const projects = await import("../projects.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { host } = await import("@soksak/runtime");
const plane = await import("../plane.js");
const reports = await import("../tab-reports.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");
const PROJECT = { id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [{ id: OWNER, plugin: PLUGIN, title: PLUGIN, origin: { directory: null }, role: null }], activeId: OWNER } } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 };
projects.begin({ common: {}, open: [], projects: [structuredClone(PROJECT)] });
if ((process.env.PAGE_WIRE_RECORD ?? "") !== "") wire.seedWorkspace({ projects: { format: 5, projects: [structuredClone(PROJECT)] } });

// The plane of the window takes the layout that a project switch loads and gives the layout that a store writes.
projects.onSwitch({
  check: () => {},
  save: () => ({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, ...JSON.parse(plane.storedLayoutText()) }),
  load: () => {},
  update: () => {},
  retain: async () => {},
  presented: async () => true,
  settleTabs: async () => true,
  empty: async (show) => { show?.(); },
});
const store = new HostWorkspaceStore(host);
const { connectSettings } = await import("../settings.js");
await connectSettings(store);
await projects.initialise(store, () => false);
const DEFINED = { seq: 0, roles: [{ id: "reviewer", text: "Review.", ko: "검토한다.", files: [] }] };
const FAILED = "role file /config/agents/x/role.md: write failed: disk full";
wire.declareReply("workspace:rolesStatus", { result: DEFINED });
wire.declareReply("workspace:rolePut", [
  { result: { role: "reviewer", generation: 1, state: "pending", seq: 1, fingerprint: "0123456789abcdef", path: "/config/agents/tab/role.md" } },
  { error: FAILED },
  { result: { role: "reviewer", generation: 1, state: "pending", seq: 1, fingerprint: "0123456789abcdef", path: `/config/agents/${OWNER}/role.md` } },
]);
wire.markStart();

const run = (name, params) => registry.run(name, params);
const tabsOfLayout = () => plane.shownTabIds();

test("an open with a role assigns it to the tab that it adds, and a role that core cannot assign is the error of its tab", { timeout: 5000 }, async () => {
  await projects.activate("prj-aaaaaa");
  const layout = structuredClone(PROJECT.spaces[0].layout);
  plane.adopt(layout, "spc-aaaaaa");
  const before = [...tabsOfLayout()];
  await assert.rejects(run("core.layout.open", { card: "main", plugin: PLUGIN, params: { program: "cat", role: "writer" } }), { message: "unknown agent role writer" });
  assert.deepEqual([...tabsOfLayout()], before, "the refused open changed the layout");
  const placed = await run("core.layout.open", { card: "main", plugin: PLUGIN, params: { program: "cat", role: "reviewer" } });
  assert.ok(!before.includes(placed.tab), "the open added no tab");
  const kinds = wire.calls.filter((call) => call.name === "workspace").map((call) => call.payload.kind);
  assert.deepEqual(kinds.slice(kinds.lastIndexOf("rolesStatus")), ["rolesStatus", "patch", "rolePut"], "the open stored the tab before its role");
  // The repeated open selects the tab and assigns nothing.
  assert.deepEqual(await run("core.layout.open", { card: "main", plugin: PLUGIN, params: { program: "cat", role: "reviewer" } }), placed);
  // A role change that the host refuses is the error of the tab; the next assignment removes it.
  await assert.rejects(run("core.tab.role", { tab: OWNER, role: "reviewer" }), { message: FAILED });
  assert.equal(reports.tabError(OWNER), `역할을 지정하지 못했습니다 · reviewer: ${FAILED}`);
  await run("core.tab.role", { tab: OWNER, role: "reviewer" });
  assert.equal(reports.tabError(OWNER), null);
  await wire.finish();
});
