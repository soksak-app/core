// The project home lists the projects of the window and asks the folder of each listed project (docs/spec/projects.md#project-home) through its declared commands. The
// host calls and the notices of the page are answered by the page-wire case of each test (docs/spec/cases/page-wire/README.md); the
// case is selected before the modules are imported, because the page reads the host when it imports them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire } from "@soksak/runtime";
import exposureFile from "../exposure.json" with { type: "json" };
let pageMarkup;

const wire = selectPageWire("home-removed-project");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The folder answer of the host for the missing root: it names another folder (root and identity), which the home reads as a missing folder.
wire.declareReply("projectFolder", { result: { root: "/work/a", identity: "1:1" } });
const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.CSS = dom.window.CSS;
globalThis.PointerEvent = dom.window.PointerEvent;
globalThis.MouseEvent = dom.window.MouseEvent;
globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
globalThis.devicePixelRatio = dom.window.devicePixelRatio;
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 800 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 600 });
const cardMetrics = document.createElement("style");
cardMetrics.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.append(cardMetrics);
const { installExposure, registry } = await import("../exposure.js");
installExposure(exposureFile);
const { createHome } = await import("../home.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
const { adopt, capture, fresh, settle } = await import("../plane.js");
const { checkStoredLayout } = await import("../stored-layout.js");
const projects = await import("../projects.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { connectSettings } = await import("../settings.js");
const { installEnvironment } = await import("../environment.js");
// The environment of the window holds one placeholder tab, so the page loads without a plugin (the projects module needs it).
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "fixture-home", title: "Note" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [] }), []);

const PROJECT = { id: "prj-a", title: "test", root: "/work/missing", color: "#fff", named: 1, activeSpaceId: "s", spaces: [{ id: "s", title: "SPACE1", layout: fresh() }], settings: {} };

test("the project home asks the folder of a listed project", async () => {
  // The page connects its settings before the home starts, as the window does: the connection reads the appearance and applies the
  // theme. The connection runs under this case, so the case holds the appearance read and the setTheme that follows it.
  const memory = { common: {}, projects: [] };
  await connectSettings({
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => { memory.common = { ...memory.common, ...values }; },
    onChange: () => () => {},
  });
  wire.markStart();
  projects.onSwitch({
    check: checkStoredLayout, save: capture, load: adopt, update: settle,
    retain: async () => {}, presented: async () => {}, empty: async () => {}, settleTabs: async () => true,
  });
  const root = document.createElement("div");
  document.body.append(root);
  const home = createHome(root);
  await installCoreExposure({ home, renames: { state: () => null }, chrome: () => null, drawn: async () => {}, memorySaver: await pageMemorySaver() });
  projects.begin({ common: {}, projects: [PROJECT], open: [] });
  home.render();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(home.state().rows, ["prj-a"], "the listed project is shown");
  projects.begin({ common: {}, projects: [], open: [] });
  home.render();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(home.state().rows, [], "the empty list shows no project and asks no folder");
  projects.begin({ common: {}, projects: [PROJECT], open: [] });
  home.render();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(home.state().rows, ["prj-a"], "the project is listed again");
  await wire.finish();
});
