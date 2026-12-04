import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

// A plane that the page adopts while it is hidden has no size yet, so its window sidebars wait for the size of the shown plane: the
// adoption refuses no sidebar, and the shown plane places them (docs/spec/external-sidebars.md#fixed-placement-and-persistence).
test("a plane adopted while hidden places its window sidebars once it is shown", { timeout: 5000 }, async (t) => {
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
  const planeEl = document.getElementById("plane");
  let shown = false;
  Object.defineProperty(planeEl, "clientWidth", { get: () => (shown ? 800 : 0) });
  Object.defineProperty(planeEl, "clientHeight", { get: () => (shown ? 600 : 0) });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "one", grid: { root: { card: "one", tabs: [{ plugin: "fixture-gap", title: "one" }] } } },
    sidebars: { sets: [{ id: "empty", title: "Empty", layout: "list", sections: [] }], links: [{ place: "left", plugin: null, set: "empty" }] },
  }, { plugins: [] }), []);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const settings = await import("../settings.js");
  settings.beginSettings({ common: { left: true, sidebarWidth: 120 }, projects: [] }, null);
  const plane = await import("../plane.js");
  plane.adopt(plane.fresh(), "spc-aaaaaa");
  assert.equal(plane.currentGrid().card("left"), undefined, "the hidden plane placed a window sidebar");
  shown = true;
  plane.setGap(settings.halfGap());
  plane.settle();
  assert.ok(plane.currentGrid().card("left"), "the shown plane did not place the left window sidebar");
  // A layout that holds the left sidebar, adopted while the plane is hidden, draws without an error and places the sidebar when shown.
  const kept = plane.capture();
  shown = false;
  plane.adopt(kept, "spc-bbbbbb");
  plane.settle();
  shown = true;
  plane.setGap(settings.halfGap());
  plane.settle();
  assert.ok(plane.currentGrid().card("left"), "the shown plane did not place the left window sidebar of the adopted layout");
});
