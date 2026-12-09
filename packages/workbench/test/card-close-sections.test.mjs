// core.card.close asks, after the tabs of the card, about each modified section surface of the card sidebars of the card, which end with
// the card, and a discarded section is not asked about again (docs/spec/plugins.md#tab-reports).
// The host calls of the page are answered by the page-wire case card-close-sections-session (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-card-close";
const setId = "fixture-card-close-set";
const wire = selectPageWire("card-close-sections-session");

test("core.card.close asks about the modified section surface of a card sidebar of the card and closes the card after a discard", { timeout: 5000 }, async () => {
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

  // The environment of the page: two cards with a tab of the plugin each, and the set of the section of the plugin that the left side of a
  // card of the plugin shows.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { cut: "x", kids: [
      { share: 0.5, node: { card: "main", tabs: [{ plugin: pluginId, title: "document" }] } },
      { share: 0.5, node: { card: "other", tabs: [{ plugin: pluginId, title: "other" }] } },
    ] } } },
    sidebars: {
      sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${pluginId}.tree`] }],
      links: [{ place: "card-left", plugin: pluginId, set: setId }],
    },
  }, { plugins: [{ id: pluginId, package: "@fixture/card-close", version: "0.0.1", folder: "/installed/plugin", manifest: {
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
    const sectionId = `spc-aaaaaa/main:left/${pluginId}.tree`;
    assert.ok(planeEl.querySelector(`[data-native-surface-id="${sectionId}"]`), "the left sidebar of the card does not draw its section");
    reports.reportModified(sectionId, true);
    // The card has no modified tab, so the question is about its section surface, without 저장하고 닫기: the plugin declares no
    // surface.save.
    assert.deepEqual(plane.closeCard("main"), { closed: false });
    await drained();
    assert.equal(plane.pickerState().open, true, "the card closed without the question about its modified section surface");
    assert.equal(plane.pickerState().title, "Tree 섹션에 저장하지 않은 변경이 있습니다");
    assert.deepEqual(plane.pickerState().items.map(({ name }) => name), ["저장하지 않고 닫기", "닫지 않기"]);
    assert.ok(plane.currentGrid().card("main"), "the card closed before the answer");
    // The person discards the changes: the card closes, and the section that stays modified is not asked about again.
    plane.pickItem(0);
    await drained();
    assert.equal(plane.currentGrid().card("main"), undefined, "the card stayed after the discard");
    assert.equal(plane.pickerState().open, false, "the discarded section was asked about again");
    await drained();
    await flushEvents();
    await wire.finish();
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
