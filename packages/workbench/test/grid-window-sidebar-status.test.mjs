// core.grid reports null as the status of a fixed window sidebar, which has no status line, and the text of the content footer of a
// content card, as the mygo shell does (docs/spec/plugins.md#sections, docs/spec/external-sidebars.md#sidebar-head-and-edge).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-grid-window-status";

// contract: grid.window-sidebar.is-a-card-without-a-status
test("core.grid reports no status of a window sidebar", { timeout: 5000 }, async () => {
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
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

  // The environment of the page: one card with two tabs of the plugin.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "first" }, { plugin: pluginId, title: "second" }] } } },
    sidebars: { sets: [{ id: "list", title: "List", sections: [], layout: "list" }], links: [{ place: "left", plugin: null, set: "list" }] },
  }, { plugins: [{ id: pluginId, package: "@fixture/tab-close-order", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  try {
    plane.onLayout((made, draw) => draw());
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
    const left = grid.cards.find((card) => card.id === "left");
    assert.ok(left, `core.grid holds no left window sidebar: ${JSON.stringify(grid.cards.map((card) => card.id))}`);
    assert.equal(left.status, null, "a window sidebar reports the text of a status line that it does not have");
    assert.deepEqual([left.tabs, left.active], [[], null], "a window sidebar holds a tab");
    assert.equal(grid.cards.find((card) => card.id === "main").status, "", "a content card without a footer text reports no empty text");
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
