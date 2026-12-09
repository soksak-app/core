// The project home asks the host for the folder of each listed project once for each distinct list of project roots (docs/spec/projects.md#project-home).
// The host answers are those of the page-wire case home-folder-asks, and the case holds the calls in order, so a repeated ask of the same roots fails.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire } from "@soksak/runtime";
import exposureFile from "../exposure.json" with { type: "json" };
let pageMarkup;

const wire = selectPageWire("home-folder-asks");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The folder answers of the host, in the order of the three asks of the case: the root and identity of each folder that the case holds.
wire.declareReply("projectFolder", [
  { result: { root: "/work/a", identity: "1:1" } },
  { result: { root: "/work/a", identity: "1:1" } },
  { result: { root: "/work/b", identity: "2:2" } },
]);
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

const PROJECT_A = { id: "prj-a", title: "a", root: "/work/a", color: "#fff", named: 1, activeSpaceId: "s", spaces: [{ id: "s", title: "SPACE1", layout: fresh() }], settings: {} };
const PROJECT_B = { ...PROJECT_A, id: "prj-b", title: "b", root: "/work/b" };

test("the project home asks each root once for each distinct list of roots", async () => {
  const memory = { common: {}, projects: [] };
  await connectSettings({
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => { memory.common = { ...memory.common, ...values }; },
    onChange: () => () => {},
  });
  projects.onSwitch({
    check: checkStoredLayout, save: capture, load: adopt, update: settle,
    retain: async () => {}, presented: async () => {}, empty: async () => {}, settleTabs: async () => true,
  });
  const root = document.createElement("div");
  document.body.append(root);
  const home = createHome(root);
  await installCoreExposure({ home, renames: { state: () => null }, chrome: () => null, drawn: async () => {}, memorySaver: await pageMemorySaver() });
  const list = async (projectsOfList) => {
    projects.begin({ common: {}, projects: projectsOfList, open: [] });
    home.render();
    await new Promise((resolve) => setImmediate(resolve));
  };
  await list([PROJECT_A]);
  await list([PROJECT_A]);
  await list([PROJECT_A, PROJECT_B]);
  const asked = wire.calls.filter(({ name }) => name === "projectFolder").map(({ payload }) => payload);
  assert.deepEqual(asked, ["/work/a", "/work/a", "/work/b"], "one ask per root for each distinct list of roots");
  const perRoot = asked.reduce((count, path) => ({ ...count, [path]: (count[path] ?? 0) + 1 }), {});
  assert.deepEqual(perRoot, { "/work/a": 2, "/work/b": 1 }, "the count of asks per root");
  await wire.finish();
});
