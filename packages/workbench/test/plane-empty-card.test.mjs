// The last tab that leaves a card that cannot close leaves the card empty: the card stays without tabs and without an active tab, and
// no tab of another plugin takes its place (docs/spec/cli.md#acting-on-a-layout, F1148-1).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-empty-card";

test("closing the only tab of the only card leaves the card empty", { timeout: 5000 }, async () => {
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

  // The environment of the page: one card with one tab of the plugin.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "only" }] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: pluginId, package: "@fixture/tab-close", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  try {
    let held = null;
    plane.onLayout((made, draw) => { held = draw; });
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    held();
    await installCoreExposure({
      memorySaver: await pageMemorySaver(),
      home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
      drawn: async () => {},
    });
    const [only] = plane.currentGrid().card("main").data.tabs;
    assert.deepEqual(await registry.run("core.tab.close", { tab: only.id }), { closed: true });
    const main = plane.currentGrid().card("main");
    assert.ok(main, "the card that cannot close was closed");
    assert.deepEqual({ tabs: main.data.tabs, activeId: main.data.activeId }, { tabs: [], activeId: null },
      "the card took another tab instead of staying empty");
    // The empty card draws its head with the card tools, whose add tab tool opens a tab, and a body without a surface.
    held?.();
    const el = document.querySelector('[data-card-id="main"]');
    assert.ok(el?.querySelector('[data-expose="core.card.tools"]'), "the empty card has no card tools in its head");
    const slot = el.querySelector(":scope > .slot");
    assert.equal(slot.dataset.nativeSurfaceId, undefined, "the empty card seats a surface");
    assert.equal(slot.dataset.surfaceStatus, "empty");
    assert.equal(slot.querySelector(".surface-placeholder"), null, "the empty card shows a placeholder");

    // The body shows the empty state: the line and the add button, which opens the add menu of the card under it
    // (docs/spec/example-model.md#empty-card, F1872).
    const empty = slot.querySelector(":scope > [data-empty-card]");
    assert.ok(empty, "the body of the empty card is blank");
    assert.equal(empty.querySelector("p")?.textContent, "열린 탭이 없습니다.");
    const button = empty.querySelector('button[data-expose="core.card.empty-add"]');
    assert.ok(button, "the empty state has no button");
    assert.deepEqual([button.textContent, button.title, button.disabled, button.type], ["탭 추가", "", false, "button"]);
    assert.equal(button.style.whiteSpace, "nowrap", "the label of the button wraps");
    button.click();
    const status = async (name) => (await registry.handle({ id: 1, method: "status.get", params: { name } })).result;
    const picker = await status("core.picker");
    assert.deepEqual([picker.open, picker.title, picker.items.map((item) => item.name)], [true, "새 탭에 무엇을 띄울까", ["Fixture"]]);
    // A second run on the same button closes the menu, as a second press of the add tool does.
    await registry.run("core.card.empty-add", { card: "main" });
    assert.equal((await status("core.picker")).open, false, "a second run left the menu open");
    await registry.run("core.card.empty-add", { card: "main" });
    await registry.run("core.picker.pick", { index: 0 });
    held?.();
    assert.deepEqual(plane.currentGrid().card("main").data.tabs.map((tab) => tab.plugin), [pluginId], "the pick added no tab");
    assert.equal(slot.querySelector(":scope > [data-empty-card]"), null, "the card with a tab keeps the empty state");
    await assert.rejects(registry.run("core.card.empty-add", { card: "main" }), /card main is not empty/);
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
