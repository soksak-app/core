// A press on a card is the scope of the text size while the card is in the plane and the plane shows its space
// (docs/spec/text-size.md#scope). The press on a frame stays.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-text-scope";

test("the scope of a pressed card ends with the card and its space", { timeout: 30000 }, async (t) => {
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
  globalThis.devicePixelRatio = dom.window.devicePixelRatio;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // The environment file lays out the two cards, and the installed plugin is a view: without a native host the page draws its view
  // as a placeholder (surface-modules.js), so no surface is mounted.
  const { installEnvironment } = await import("../environment.js");
  const installErrors = installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: {
      root: { cut: "x", kids: [
        { share: 0.5, node: { card: "main", tabs: [{ plugin: pluginId, title: "main" }] } },
        { share: 0.5, node: { card: "other", tabs: [{ plugin: pluginId, title: "other" }] } },
      ] },
    } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: pluginId, package: `@fixture/${pluginId}`, version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path d='M0 0h1v1H0z'/>",
    surface: { composition: { kind: "view", page: "ui/page.html" } },
  } }] });
  assert.deepEqual(installErrors, [], "the plugin of the test is not loaded");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { setTextScope, textScope } = await import("../text-size.js");

  // Presses the focused card, which runs no command of the focus.
  const press = (card) => {
    plane.focusCard(card);
    plane.settle();
    const element = document.querySelector(`[data-card-id="${card}"]`);
    assert.ok(element, `card ${card} is not drawn`);
    element.dispatchEvent(new dom.window.PointerEvent("pointerdown", { bubbles: true }));
    assert.deepEqual(textScope(), { kind: "card", card });
  };

  try {
    await t.test("a closed card leaves the scope to the focused card", async () => {
      plane.adopt(plane.fresh(), "spc-aaaaaa");
      press("other");
      plane.focusCard("main");
      plane.closeCard("other");
      assert.deepEqual(plane.currentTextScope(), { kind: "card", card: "main" });
      await plane.changeTextSize(1, "test");
      assert.equal(plane.cardTextSizes().main, 1.1);
    });
    await t.test("another space does not take the press of a card of the same id", async () => {
      plane.adopt(plane.fresh(), "spc-bbbbbb");
      press("other");
      plane.focusCard("main");
      plane.adopt(plane.fresh(), "spc-cccccc");
      assert.deepEqual(plane.currentTextScope(), { kind: "card", card: "main" });
      await plane.changeTextSize(1, "test");
      assert.equal(plane.cardTextSizes().main, 1.1);
      assert.equal(plane.cardTextSizes().other, 1);
    });
    await t.test("a press on a card stays when its space draws again", () => {
      plane.adopt(plane.fresh(), "spc-dddddd");
      press("other");
      plane.focusCard("main");
      plane.adopt(plane.capture(), "spc-dddddd");
      assert.deepEqual(plane.currentTextScope(), { kind: "card", card: "other" });
    });
    await t.test("the plane that leaves takes the press of a card with it", () => {
      plane.adopt(plane.fresh(), "spc-eeeeee");
      press("other");
      plane.clear();
      assert.equal(textScope(), null);
    });
    await t.test("another space keeps the press of the frame", () => {
      plane.adopt(plane.fresh(), "spc-ffffff");
      setTextScope({ kind: "frame" });
      plane.adopt(plane.fresh(), "spc-gggggg");
      assert.deepEqual(plane.currentTextScope(), { kind: "frame" });
    });
  } finally {
    dom.window.close();
  }
});
