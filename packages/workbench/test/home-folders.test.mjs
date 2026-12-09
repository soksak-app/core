// The project home removes a project whose folder is missing (docs/spec/projects.md#project-home) through its declared commands. The
// host calls and the notices of the page are answered by the page-wire case of each test (docs/spec/cases/page-wire/README.md); the
// case is selected before the modules are imported, because the page reads the host when it imports them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire, startPage } from "@soksak/runtime";
import exposureFile from "../exposure.json" with { type: "json" };
let pageMarkup;

const wire = selectPageWire("home-folders-remove");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The stored workspace holds the project whose folder is missing and the project that stays.
wire.seedWorkspace({"projects": {"format": 5, "projects": [{"id": "prj-a", "title": "test", "root": "/work/missing", "identity": "id", "color": "#fff", "named": 1, "activeSpaceId": "s", "spaces": [{"id": "s", "title": "SPACE1", "layout": {"state": {"root": {"card": "main", "data": {"tabs": [{"id": "tab-a", "plugin": "fixture-library", "role": null}], "activeId": "tab-a"}}}, "leader": "main", "lastCard": 1}}], "settings": {}}, {"id": "prj-b", "title": "here", "root": "/work/here", "identity": "id", "color": "#fff", "named": 1, "activeSpaceId": "s", "spaces": [{"id": "s", "title": "SPACE1", "layout": {"state": {"root": {"card": "main", "data": {"tabs": [{"id": "tab-b", "plugin": "fixture-library", "role": null}], "activeId": "tab-b"}}}, "leader": "main", "lastCard": 1}}], "settings": {}}]}, "open": []});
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

test("the project home removes the project whose folder is missing and keeps the other", async () => {
  // The listener of the window (index.html) also disposes the surfaces of tabs that a layout no longer holds, shows the presented
  // plane, empties it and settles the modified tabs. This flow opens no tab, so those callbacks have nothing to act on here.
  projects.onSwitch({
    check: checkStoredLayout, save: capture, load: adopt, update: settle,
    retain: async () => {}, presented: async () => {}, empty: async () => {}, settleTabs: async () => true,
  });
  const store = new HostWorkspaceStore(host);
  await startPage(wire, store, projects, {});
  const root = document.createElement("div");
  document.body.append(root);
  const home = createHome(root);
  await installCoreExposure({ home, renames: { state: () => null }, chrome: () => null, drawn: async () => {}, memorySaver: await pageMemorySaver() });
  home.render();
  await registry.run("core.home.confirm", { project: "prj-a", answer: "yes" });
  await wire.finish();
  home.render();
  assert.deepEqual(home.state().rows, ["prj-b"], "the removed project left the list and the other project stayed");
});
