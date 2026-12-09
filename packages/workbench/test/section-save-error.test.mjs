// A save of a modified section surface that answers and leaves the section modified shows its error as an error notice of the sidebar of
// the section, which the status line of a card sidebar shows and which writes its error line with the sidebar as its place, and the
// question keeps the section (docs/spec/plugins.md#tab-reports).
// The host calls of the page are answered by the page-wire case section-save-error-session (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-section-save";
const setId = "fixture-section-save-set";
const saveName = `${pluginId}.save`;
const wire = selectPageWire("section-save-error-session");
// The save command of the section answers without an error; the section still reports tab.modified true after it.
wire.declareReply("exposureForward", { result: { result: null } });
const forwardCount = () => wire.calls.filter(({ name }) => name === "exposureForward").length;

test("a save that leaves a section surface modified shows its error as an error notice of the card sidebar and keeps the card", { timeout: 5000 }, async () => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
  globalThis.ErrorEvent = dom.window.ErrorEvent;
  Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
  globalThis.devicePixelRatio = 2;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  // The border width that app.css gives a card; JSDOM does not load app.css.
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // The environment of the page: two cards with a tab of the plugin each, and the set of the section of the plugin that the left side of a
  // card of the plugin shows; the plugin saves with surface.save.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { cut: "x", kids: [
      { share: 0.5, node: { card: "main", tabs: [{ plugin: pluginId, title: "document" }] } },
      { share: 0.5, node: { card: "other", tabs: [{ plugin: pluginId, title: "other" }] } },
    ] } } },
    sidebars: {
      sets: [{ id: setId, title: "Fixture", layout: "list", sections: [`${pluginId}.tree`] }],
      links: [{ place: "card-left", plugin: pluginId, set: setId }],
    },
  }, { plugins: [{ id: pluginId, package: "@fixture/section-save", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" }, save: saveName },
    exposes: { commands: [{ name: saveName, description: "Saves the surface.", params: { type: "object", properties: {} }, result: { type: "null" } }] },
    sections: [{ id: `${pluginId}.tree`, name: "Tree", height: "fill", composition: { kind: "view", page: "ui/tree.html" } }],
  } }] }), [], "the fixture environment refused a plugin");
  const { beginSettings } = await import("../settings.js");
  beginSettings({ common: { sidebarWidth: 120 }, projects: [] }, null);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const reports = await import("../tab-reports.js");
  const { flushEvents } = await import("../page-log.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  // The registry of the page connects to the host, so it forwards the command of a surface to the surface.
  await installCoreExposure({
    memorySaver: await pageMemorySaver(),
    home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
    drawn: async () => {},
  });
  // The lines that the page wrote to the application log: the error records of the log batches that the page sent to the host.
  const loggedLines = async () => {
    await flushEvents();
    return wire.calls.filter(({ name, payload }) => name === "log" && payload.action === "batch")
      .flatMap(({ payload }) => payload.events).filter(({ event }) => event === "workbench.record.error")
      .map(({ fields }) => `${fields.where}: ${fields.text}`);
  };
  try {
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    const sidebar = "main:left";
    const sectionId = `spc-aaaaaa/${sidebar}/${pluginId}.tree`;
    assert.ok(planeEl.querySelector(`[data-native-surface-id="${sectionId}"]`), "the left sidebar of the card does not draw its section");
    // The section surface registers the save command that its plugin declares, as the host reports a registration of the surface.
    registry.registered({ surface: sectionId, kind: "command", name: saveName });
    reports.reportModified(sectionId, true);
    assert.deepEqual(plane.closeCard("main"), { closed: false });
    await drained();
    assert.equal(plane.pickerState().title, "Tree 섹션에 저장하지 않은 변경이 있습니다");
    assert.deepEqual(plane.pickerState().items.map(({ name }) => name), ["저장하고 닫기", "저장하지 않고 닫기", "닫지 않기"]);
    const before = forwardCount();
    plane.pickItem(0);
    // The save leaves the page after the steps of the command runner, and its answer decides the question; the wire has no event for
    // either, so the test waits one turn at a time for the notice of the sidebar, and fails when it does not come.
    const { notificationStore } = reports;
    for (let turns = 0; notificationStore().sidebarLineOf(sidebar) === null; turns += 1) {
      assert.ok(turns < 100, "the save that left the section modified showed no notice of its sidebar");
      await drained();
    }
    assert.equal(forwardCount(), before + 1, "the save command did not reach the section surface");
    const text = `저장하지 못했습니다 · ${saveName} left the section modified`;
    const notice = notificationStore().sidebarLineOf(sidebar);
    assert.deepEqual({ kind: notice.kind, title: notice.base, text: notice.text, source: notice.source },
      { kind: "error", title: "Tree", text, source: { kind: "sidebar", sidebar, card: "main", plugin: pluginId } });
    assert.ok(plane.currentGrid().card("main"), "the card closed after a save that left its section modified");
    assert.equal(plane.pickerState().open, false);
    assert.ok((await loggedLines()).includes(`sidebar ${sidebar}: ${text}`), "the error notice wrote no error line with the sidebar as its place");
    await drained();
    await flushEvents();
    await wire.finish();
  } finally {
    delete globalThis.devicePixelRatio;
    dom.window.close();
  }
});
