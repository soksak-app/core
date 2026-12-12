// An open select of the settings tab has no native surface over it: the settings tab in front hides the native surfaces of the window
// (index.html routes onSettingsTabFront to setSurfacesHidden), so the layout request of the plane seats no surface, and the list of the
// select lies in the settings tab, in the main document (docs/spec/settings.md#opening-and-closing, docs/spec/native-surfaces.md#top-layer).
// Without a seat no native view stands in the window, so the list needs no item of the top layer.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-select-over";

test("an open select of the settings tab in front has no seated surface over it", { timeout: 5000 }, async (t) => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  t.after(() => dom.window.close());
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  globalThis.devicePixelRatio = dom.window.devicePixelRatio;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // The page routes the front of the settings tab to the visibility of the native surfaces.
  const page = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(page, /onSettingsTabFront\(\(front\) => \{ setSurfacesHidden\(front\);/);

  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "only" }] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: pluginId, package: "@fixture/select-over", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  let seats = null;
  plane.onLayout((made, drawNow, seated) => { seats = seated; drawNow(); });
  plane.adopt(plane.fresh(), "spc-selover0");
  plane.settle();
  assert.equal(seats.size, 1, "the card seats its surface while the work is in front");

  // The settings tab comes to the front and a select of it opens its list.
  plane.setSurfacesHidden(true);
  plane.settle();
  const tab = document.getElementById("settingsTab");
  const { formSelect } = await import("../components-form.js");
  const { wrap, box } = formSelect(document, { label: "모드", options: [{ value: "dark", text: "어두움" }, { value: "light", text: "밝음" }],
    now: "dark", report: (text) => assert.fail(text), chevron: "", check: "", gap: 4, edge: 8, choose: () => {} });
  tab.append(wrap);
  box.click();
  const list = document.querySelector(".set-pop");
  assert.ok(list, "the select opened its list");
  assert.ok(tab.contains(list), "the list lies in the settings tab of the main document");
  assert.equal(seats.size, 0, "no surface has a seat, so no native view stands over the list");
});
