// core.grid reports the least size of a content card, {width, height}, which the layout holds for every split, move and boundary drag
// and which the card sidebars leave to the content of a card (docs/spec/groups.md#minimum-size).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-grid-minimum";

test("core.grid reports the least size of a content card", { timeout: 5000 }, async () => {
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
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: pluginId, package: "@fixture/tab-close-order", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  const { minimumCardWidth } = await import("../head-fit.js");
  const { CHROME } = await import("../chrome-metrics.js");
  try {
    plane.onLayout((made, draw) => draw());
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
    assert.deepEqual(grid.minimum, { width: plane.currentGrid().minWidth, height: plane.currentGrid().minHeight });
    assert.ok(grid.minimum.width >= minimumCardWidth(CHROME, [1]), `the least width ${grid.minimum.width} is below the head of a card`);
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
