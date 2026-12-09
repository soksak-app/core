// The window asks about a modified section surface of a window sidebar that a fullscreen card hides: it restores the arrangement, so
// the sidebar shows, and asks at the section (docs/spec/plugins.md#tab-reports).
// The host calls of the page are answered by the page-wire case fullscreen-section-asks-session (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-fullscreen-section";
const setId = "fixture-fullscreen-section-set";
const wire = selectPageWire("fullscreen-section-asks-session");

test("a close of the window restores a fullscreen card to ask about the modified section surface of the window sidebar that it hides", { timeout: 5000 }, async () => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
  globalThis.devicePixelRatio = 2;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  // The border width that app.css gives a card; JSDOM does not load app.css.
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // The environment of the page: one card with a tab of the plugin, and the set of the section of the plugin that the right window
  // sidebar shows.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "document" }] } } },
    sidebars: {
      sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${pluginId}.tree`] }],
      links: [{ place: "right", plugin: null, set: setId }],
    },
  }, { plugins: [{ id: pluginId, package: "@fixture/fullscreen-section", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
    sections: [{ id: `${pluginId}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }],
  } }] }), [], "the fixture environment refused a plugin");
  const { beginSettings } = await import("../settings.js");
  beginSettings({ common: { sidebarWidth: 120 }, projects: [] }, null);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const reports = await import("../tab-reports.js");
  const { flushEvents } = await import("../page-log.js");
  try {
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    const sectionId = `spc-aaaaaa/right/${pluginId}.tree`;
    const sectionShown = () => planeEl.querySelector(`[data-native-surface-id="${sectionId}"]`)?.isConnected === true
      && plane.currentGrid().card("right") !== undefined && plane.fullscreenCard() === null;
    assert.ok(sectionShown(), "the right window sidebar does not draw its section");
    plane.toggleCardFullscreen("main");
    plane.settle();
    assert.equal(plane.fullscreenCard(), "main");
    reports.reportModified(sectionId, true);
    const asked = plane.settleModifiedTabsToClose();
    await drained();
    // The question stands at the section, which the window shows after it restored the arrangement; the plugin declares no surface.save.
    assert.equal(plane.pickerState().open, true, "the window did not ask about the section that the fullscreen card hides");
    assert.equal(plane.pickerState().title, "Tree 섹션에 저장하지 않은 변경이 있습니다");
    assert.deepEqual(plane.pickerState().items.map(({ name }) => name), ["저장하지 않고 닫기", "닫지 않기"]);
    assert.equal(plane.fullscreenCard(), null, "the fullscreen card still hides the sidebar of the question");
    // The person keeps the section: the close ends, and the arrangement stays restored.
    plane.pickItem(1);
    assert.equal(await asked, false);
    assert.equal(plane.fullscreenCard(), null);
    await drained();
    await flushEvents();
    await wire.finish();
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
