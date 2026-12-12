// A content card draws a sidebar on each of its four sides: each side is a card sidebar of a set and no status line, as the members
// column of the room board (Main.dc.html .members) ends in its list, the set stops before the band of its grip, and a folded side
// hides its set (docs/spec/example-model.md#example-model). The case records
// the elements of the sides for the oracle of the loose rules (scripts/loose-rules.mjs), which reads the page cases.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { drained } from "./support/drained.mjs";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const pluginId = "fixture-sides";
const setId = "fixture-sides-set";
const SIDES = ["top", "bottom", "left", "right"];

const wire = selectPageWire("card-sidebar-sides-session");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));

test("a card draws a sidebar on each side without a status line, and a folded side hides its set", { timeout: 5000 }, async () => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
  globalThis.devicePixelRatio = 2;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 1600 });
  Object.defineProperty(planeEl, "clientHeight", { value: 1200 });
  // The border width and the width of a folded sidebar that app.css gives a card; JSDOM does not load app.css.
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "main" }] } } },
    sidebars: {
      sets: [{ id: setId, title: "Fixture", layout: "tabs", sections: [`${pluginId}.tree`] }],
      links: SIDES.map((side) => ({ place: `card-${side}`, plugin: pluginId, set: setId })),
    },
  }, { plugins: [{ id: pluginId, package: "@fixture/sides", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
    sections: [{ id: `${pluginId}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }],
  } }] }), [], "the fixture environment refused a plugin");
  const { beginSettings } = await import("../settings.js");
  beginSettings({ common: { sidebarWidth: 120 }, projects: [] }, null);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { flushEvents } = await import("../page-log.js");
  try {
    let held = null;
    plane.onLayout((made, draw) => { held = draw; });
    const drawHeld = () => { const draw = held; held = null; draw?.(); };
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    drawHeld();
    const card = planeEl.querySelector('.card[data-card-id="main"]');
    assert.ok(card, "the content card stands");
    for (const side of SIDES) {
      const body = card.querySelector(`:scope > .card-sidebar[data-side="${side}"]`);
      assert.ok(body, `the ${side} side stands`);
      assert.ok(body.querySelector(":scope > .set"), `the ${side} side holds its set`);
      assert.equal(body.querySelector(":scope > .card-sidebar__status"), null, `the ${side} side draws a status line`);
      assert.equal(card.dataset[`sidebar${side[0].toUpperCase()}${side.slice(1)}`], "open", `the ${side} side is open`);
    }
    // A fold of the top side marks it folded on the card, which the rules of the page read to hide its set.
    plane.foldSidebar("main", "top");
    drawHeld();
    assert.equal(card.dataset.sidebarTop, "folded", "the top side is folded");
    const top = card.querySelector(':scope > .card-sidebar[data-side="top"]');
    assert.equal(top.querySelector(":scope > .card-sidebar__status"), null, "the folded side keeps a status line element");
    // The body of the folded side is the generated sidebarCard folded, whose holder rules hide its set.
    assert.ok(top.classList.contains("card-sidebar--folded"), "the body of the folded side is not marked folded");
    for (const side of ["bottom", "left", "right"]) {
      assert.equal(card.querySelector(`:scope > .card-sidebar[data-side="${side}"]`).classList.contains("card-sidebar--folded"), false, `the open ${side} side is marked folded`);
    }
    await drained();
    await flushEvents();
    await wire.finish();
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
