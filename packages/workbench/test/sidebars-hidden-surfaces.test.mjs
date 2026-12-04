// The status core.sidebars reports every drawn sidebar (docs/spec/plugins.md#sections). While the settings tab is in front, the window
// draws no surface and no sidebar (docs/spec/settings.md#opening-and-closing), so the status reports no sidebar; when the work screen
// comes to the front again, the status reports its window sidebars again.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-hidden-bars";
const setId = "fixture-hidden-bars-set";

test("core.sidebars reports no sidebar while the window hides its surfaces", { timeout: 5000 }, async () => {
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  globalThis.devicePixelRatio = 2;
  Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  // The border width and the width of a collapsed sidebar that app.css gives a card; JSDOM does not load app.css.
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);
  // JSDOM lays out nothing, so the set of a sidebar takes the rectangle of the card that holds it.
  dom.window.HTMLElement.prototype.getBoundingClientRect = function rect() {
    const box = this.closest(".card") ? { x: 10, y: 20, width: 120, height: 300 } : { x: 0, y: 0, width: 0, height: 0 };
    return { ...box, left: box.x, top: box.y, right: box.x + box.width, bottom: box.y + box.height };
  };

  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "main" }] } } },
    sidebars: { sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${pluginId}.tree`] }], links: [{ place: "top", plugin: null, set: setId }] },
  }, { plugins: [{ id: pluginId, package: "@fixture/hidden-bars", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: pluginId, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
    sections: [{ id: `${pluginId}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }],
  } }] }), [], "the fixture environment refused a plugin");
  const { beginSettings } = await import("../settings.js");
  beginSettings({ common: { top: true, sidebarWidth: 120 }, projects: [] }, null);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { sidebarsState } = await import("../sidebar-sections.js");
  const reported = () => sidebarsState().map((entry) => entry.sidebar);
  try {
    plane.onLayout((made, draw) => { draw(); });
    plane.adopt(plane.fresh(), "spc-hidbar0");
    plane.settle();
    assert.deepEqual(reported(), ["top"], "core.sidebars does not report the drawn top sidebar");

    plane.setSurfacesHidden(true);
    plane.settle();
    assert.deepEqual(reported(), [], "core.sidebars reports a sidebar while the settings tab is in front");

    plane.setSurfacesHidden(false);
    plane.settle();
    assert.deepEqual(reported(), ["top"], "core.sidebars does not report the top sidebar after the settings tab leaves the front");
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
