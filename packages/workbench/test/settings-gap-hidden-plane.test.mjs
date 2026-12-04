// A setting that changes while the plane is hidden, such as while the settings tab or the project home is in front, keeps the size of
// the plane: a hidden plane measures 0 by 0, and a grid of that size holds no card area and refuses every window sidebar
// (docs/spec/external-sidebars.md#fixed-placement-and-persistence).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

test("a gap change while the plane is hidden keeps the size of the plane and the area of its cards", { timeout: 5000 }, async (t) => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.devicePixelRatio = dom.window.devicePixelRatio;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  t.after(() => dom.window.close());
  // JSDOM has no layout, so the test gives the plane its size, which is 0 by 0 while the plane is hidden.
  const planeEl = document.getElementById("plane");
  let shown = true;
  Object.defineProperty(planeEl, "clientWidth", { get: () => (shown ? 800 : 0) });
  Object.defineProperty(planeEl, "clientHeight", { get: () => (shown ? 600 : 0) });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  const { installEnvironment } = await import("../environment.js");
  const refused = installEnvironment({
    runtime: "runtime",
    workspace: { focus: "one", grid: {
      root: { cut: "x", kids: [
        { share: 0.5, node: { card: "one", tabs: [{ plugin: "fixture-gap", title: "one" }] } },
        { share: 0.5, node: { card: "two", tabs: [{ plugin: "fixture-gap", title: "two" }] } },
      ] },
    } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [] });
  assert.deepEqual(refused, []);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const memory = { common: {}, projects: [] };
  const settings = await import("../settings.js");
  await connectSettingsWithAppearance(t, settings.connectSettings, {
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => { memory.common = { ...memory.common, ...values }; },
    onChange: () => () => {},
  });
  const plane = await import("../plane.js");
  plane.adopt(plane.fresh(), "spc-aaaaaa");

  shown = false;
  await settings.set({ gap: 12 }, "common", "test");
  plane.setGap(settings.halfGap());
  plane.settle();
  const grid = plane.currentGrid();
  assert.deepEqual([grid.width, grid.height], [800, 600], "the hidden plane gave the grid its size of 0 by 0");
  assert.ok(grid.rect("one").w > 0 && grid.rect("two").w > 0, "the cards lost their area while the plane was hidden");
});
