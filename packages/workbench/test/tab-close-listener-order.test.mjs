// A tab close takes the tab out of its card and selects another tab before it tells the listeners of closed tabs, because a listener
// draws again from the card: the error display withdraws the errors of the closed tab and draws the card status lines, which read the
// active tab of each card. A listener that ran between the two steps read a card whose active tab had left it and failed the draw
// (docs/spec/cli.md#acting-on-a-layout).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-tab-close-order";

test("a listener of closed tabs reads the card with an active tab among its tabs", { timeout: 5000 }, async () => {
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
  const { onTabsClosed } = await import("../closed-tabs.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  try {
    plane.onLayout((made, draw) => draw());
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    const card = () => plane.currentGrid().card("main").data;
    const [closing, staying] = card().tabs.map(({ id }) => id);
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    // A listener of closed tabs, such as the error display that withdraws the errors of a closed tab and draws the card status lines
    // again, reads the card while the close runs.
    const seen = [];
    const stop = onTabsClosed(() => seen.push({ tabs: card().tabs.map(({ id }) => id), active: card().activeId }));
    registry.run("core.tab.select", { tab: closing });
    assert.deepEqual(await registry.run("core.tab.close", { tab: closing }), { closed: true });
    stop();
    assert.deepEqual(seen, [{ tabs: [staying], active: staying }], "a listener of closed tabs read a card whose active tab had left it");
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
