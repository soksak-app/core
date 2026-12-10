// The close boundary consumes a surface's modified report; a successful save reply alone does not make a tab clean
// (docs/spec/plugins.md#tab-reports). The plane, the reports and the registry are real; the host answers the save command that the registry
// forwards to the surface through the page-wire case plane-close-modified-session (docs/spec/cases/page-wire/README.md), which holds each
// reply until the test releases it.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMemorySaver } from "./support/memory-saver.mjs";
let pageMarkup;

const behaviorName = "a save refused with a cause longer than the tab error limit shows the operation and the cause, and nothing is unhandled";
const pluginId = "fixture-close-modified";
const saveName = `${pluginId}.save`;

// The case is selected before the modules are imported, because the page reads the host when it imports them.
const wire = selectPageWire("plane-save-refusal-session");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The save refusal carries a cause of 1100 characters, which is longer than a tab error text may be.
const LONG_CAUSE = `write refused ${"x".repeat(1100)}`;
wire.declareReply("exposureForward", { result: { error: { code: -32000, message: LONG_CAUSE } } });
// The overlay that shows the close question answers with the anchor rect of its tab; a recording answers with this declared reply.
wire.declareReply("overlayShow", { result: { x: 2, y: 2, w: 1, h: 1 } });
const drained = () => new Promise((resolve) => setImmediate(resolve));

test(behaviorName, { timeout: 5000 }, async (t) => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
  t.after(() => dom.window.close());
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener() {}, removeEventListener() {} });
  for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document,
    getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS,
    PointerEvent: dom.window.PointerEvent, MouseEvent: dom.window.MouseEvent,
    addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
    ErrorEvent: dom.window.ErrorEvent,
    // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
    devicePixelRatio: dom.window.devicePixelRatio })) {
    const before = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
    t.after(() => before ? Object.defineProperty(globalThis, name, before) : delete globalThis[name]);
  }
  // JSDOM has no layout engine and does not load the application stylesheet.
  const element = document.getElementById("plane");
  Object.defineProperty(element, "clientWidth", { value: 800 });
  Object.defineProperty(element, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // JSDOM has no adoptedStyleSheets, which the page reads when it shows a modal; no sheet is adopted here.
  Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
  // The environment of the page: the plugin with the command that saves its tabs (surface.save), and the card with two tabs.
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [
        { plugin: pluginId, title: "document" }, { plugin: pluginId, title: "other" },
      ] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: pluginId, package: "@fixture/close-modified", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "Fixture surface.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" }, save: saveName },
    exposes: { commands: [{ name: saveName, description: "Saves the tab.", params: { type: "object", properties: {} }, result: { type: "null" } }] },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const reports = await import("../tab-reports.js");
  const { installCoreExposure } = await import("../core-exposure.js");
  const plane = await import("../plane.js");
  const { flushEvents } = await import("../page-log.js");
  // The registry of the page connects to the host, so it forwards the command of a surface to the surface.
  await installCoreExposure({
    memorySaver: await pageMemorySaver(),
    home: { state: () => null }, renames: { state: () => null }, chrome: () => null,
    drawn: async () => {},
  });
  // The lines that the plane wrote to the application log: the error records of the log batches that the page sent to the host.
  const loggedLines = async () => {
    await flushEvents();
    return wire.calls.filter(({ name, payload }) => name === "log" && payload.action === "batch")
      .flatMap(({ payload }) => payload.events).filter(({ event }) => event === "workbench.record.error")
      .map(({ fields }) => `${fields.where}: ${fields.text}`);
  };
  // The tabs for which the registry forwarded the save command to the surface, in order.
  // The page forwards the command to the surface with the request {id, surface, method, params}.
  let origin = 0;
  const saves = () => wire.calls.slice(origin).filter(({ name }) => name === "exposureForward").map(({ payload }) => payload.surface);
  // The ids of the tabs come from a source that draws successive bytes, so that the case records them.
  let draws = 0;
  const random = (buffer) => { buffer.fill(draws++ % 32); };

  let held = null;
  const decisions = new Set();
  const changed = () => { for (const check of decisions) check(); };
  plane.onLayout((made, draw) => { held = draw; changed(); });
  const stopReports = reports.onTabReports(changed);
  t.after(stopReports);
  const draw = () => { const render = held; held = null; assert.ok(render); render(); };
  const tabs = () => plane.currentGrid().card("main").data.tabs;
  const has = (id) => tabs().some((tab) => tab.id === id);
  const fresh = () => {
        plane.closePicker("fixture reset");
    if (plane.currentGrid()) for (const tab of tabs()) reports.forgetTab(tab.id);
    plane.adopt(plane.fresh(random), "spc-aaaaaa");
    draw();
    // Each tab of the surface registers the save command that its plugin declares, as the host reports a registration of the surface.
    for (const tab of tabs()) registry.registered({ surface: tab.id, kind: "command", name: saveName });
    origin = wire.calls.length;
    return tabs()[0].id;
  };
  const decision = (id) => new Promise((resolve) => {
    const check = () => {
      if (has(id) && reports.tabError(id) === null) return;
      decisions.delete(check);
      resolve();
    };
    decisions.add(check);
    check();
  });
  const ask = async (id) => {
    assert.deepEqual(await plane.closeTabById(id), { closed: false }, "modified tab close must ask before removing it");
    assert.equal(has(id), true, "asking to close retains the modified tab");
    const picker = plane.pickerState();
    assert.equal(picker.open, true);
    assert.match(picker.title, /저장하지 않은 변경/);
    assert.deepEqual(picker.items.map(({ name }) => name), ["저장하고 닫기", "저장하지 않고 닫기", "닫지 않기"]);
  };

  const id = fresh();
  reports.reportModified(id, true);
  await ask(id);
  wire.holdNext("exposureForward");
  plane.pickItem(0);
  await drained();
  await flushEvents();
  const failed = decision(id);
  wire.release();
  await failed;
  assert.equal(has(id), true, "a refused save must retain the tab");
  const shown = reports.tabError(id);
  assert.ok(shown.startsWith(`저장하지 못했습니다 · ${saveName}: `), `the error names the operation: ${shown.slice(0, 80)}`);
  assert.ok(shown.length <= 1024, "the shown error is within the tab error limit");
  assert.ok(shown.includes("write refused"), "the shown error keeps the cause");
  draw();
  assert.ok((await loggedLines()).some((line) => line.includes(LONG_CAUSE)), "the full cause reaches the application log");
});
