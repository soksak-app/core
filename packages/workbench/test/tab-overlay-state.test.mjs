// A shown tab overlay holds the seat of its tab, and the mount in that seat reports the state of the overlay surface, not of the tab
// (docs/spec/plugins.md#tab-overlays). The page has no host, so the mount draws a placeholder and is ready at once.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const TERM = "fixture-overlay-term";
const GUI = "fixture-overlay-gui";

test("the mount of a shown tab overlay reports the state of the overlay surface", { timeout: 5000 }, async () => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  globalThis.devicePixelRatio = dom.window.devicePixelRatio;
  // The size of the plane and the border width that app.css gives a card; JSDOM computes no layout and loads no stylesheet.
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  const view = (page) => ({ kind: "view", page });
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: TERM, title: "t" }] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [
    { id: TERM, package: "@fixture/overlay-term", version: "0.0.1", folder: "/installed/plugin", manifest: {
      id: TERM, name: "Term", description: "Fixture surface.", maker: "soksak fixtures", mark: "t", icon: "<path/>",
      categories: ["terminal"], surface: { composition: view("ui/index.html") } } },
    { id: GUI, package: "@fixture/overlay-gui", version: "0.0.1", folder: "/installed/plugin", manifest: {
      id: GUI, name: "Gui", description: "Fixture overlay.", maker: "soksak fixtures", mark: "g", icon: "<path/>",
      tabOverlays: [{ id: "gui", label: "GUI", on: { category: "terminal" }, composition: view("ui/gui.html") }] } },
  ] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  try {
    let held = null;
    plane.onLayout((made, draw) => { held = draw; });
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    held();
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    const [tab] = plane.currentGrid().card("main").data.tabs;
    const overlay = `${GUI}.gui`;
    const surface = `overlay/${tab.id}/${overlay}`;
    assert.deepEqual(await registry.run("core.tab.overlay", { tab: tab.id, overlay, shown: true }),
      { tab: tab.id, overlay, shown: true, surface });
    held?.();
    const slot = document.querySelector('[data-card-id="main"] > .slot');
    assert.equal(slot.dataset.nativeSurfaceId, surface);
    await new Promise((resolve) => setTimeout(resolve, 0));
    assert.equal(slot.dataset.surfaceStatus, "ready");
    assert.equal(slot.querySelector(".surface-placeholder")?.textContent, "Gui 표면은 네이티브 호스트가 있어야 열립니다");
    assert.deepEqual(plane.surfaceState(surface), { phase: "ready", error: null }, "the mount reported the state of the tab, not of its overlay");
  } finally {
    dom.window.close();
  }
});
