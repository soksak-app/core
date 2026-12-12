// A side whose links give no set for the focused card holds no window sidebar: a plugin window link of another plugin than the one of
// the focused card leaves the side without a set, so the plane draws no sidebar there, takes no room for it and core.sidebars reports
// none, as the room design shows no window sidebar beside the room card (docs/spec/external-sidebars.md#fixed-placement-and-persistence).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { drained } from "./support/drained.mjs";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const pluginId = "fixture-unset";
const otherId = "fixture-other";
const setId = "fixture-unset-set";

const wire = selectPageWire("window-sidebar-unset-session");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));

test("a side whose links give no set for the focused card holds no window sidebar", { timeout: 5000 }, async () => {
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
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
  // The border width and the width of a collapsed sidebar that app.css gives a card; JSDOM does not load app.css.
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);
  // JSDOM lays out nothing, so the set of a sidebar takes the rectangle of the card that holds it.
  dom.window.HTMLElement.prototype.getBoundingClientRect = function rect() {
    const card = this.closest("[data-card-id]");
    const box = card ? { x: 10, y: 20, width: 120, height: 300 } : { x: 0, y: 0, width: 0, height: 0 };
    return { ...box, left: box.x, top: box.y, right: box.x + box.width, bottom: box.y + box.height };
  };

  // The tab plugin, and the plugin whose window link gives the top side its sidebar.
  const manifest = (id) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
    sections: [{ id: `${id}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }] });
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: {
      root: { card: "main", tabs: [{ plugin: pluginId, title: "main" }] },
    } },
    sidebars: {
      sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${otherId}.tree`] }],
      links: [{ place: "window-top", plugin: otherId, set: setId }],
    },
  }, { plugins: [pluginId, otherId].map((id) => ({ id, package: `@fixture/${id}`, version: "0.0.1", folder: "/installed/plugin", manifest: manifest(id) })) }), [],
  "the fixture environment refused a plugin");
  const { beginSettings } = await import("../settings.js");
  beginSettings({ common: { top: true, sidebarWidth: 120 }, projects: [] }, null);

  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { sidebarsState } = await import("../sidebar-sections.js");
  const { flushEvents } = await import("../page-log.js");
  const errorRecords = () => wire.calls.filter(({ name, payload }) => name === "log" && payload.action === "batch")
    .flatMap(({ payload }) => payload.events).filter(({ event }) => event === "workbench.record.error");
  try {
    let held = null;
    plane.onLayout((made, draw) => { held = draw; });
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    held?.();
    assert.equal(planeEl.querySelector('[data-card-id="top"]'), null, "the top side without a set holds a sidebar");
    assert.equal(planeEl.querySelector(".sidebar-none"), null, "the plane shows where a set is chosen");
    assert.deepEqual(sidebarsState().filter((entry) => entry.sidebar === "top"), [], "core.sidebars reports the top side without a set");
    assert.deepEqual([...planeEl.querySelectorAll("[data-card-id]")].map((card) => card.dataset.cardId), ["main"],
      "the plane holds a card beside the main card");
    const { sidebarChoices } = await import("../sidebar-sections.js");
    assert.equal(Object.hasOwn(sidebarChoices(), "top"), false, "the report of a sidebar without a set made a choice that the space stores");
    await drained();
    await flushEvents();
    assert.deepEqual(errorRecords(), []);
    await wire.finish();
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
