// Checks that core.service.reload sends viewReload with the service surface of the plugin in the window to the host and answers that
// surface, and refuses a plugin without a service in the window (docs/spec/plugins.md#services). The host call is the page-wire case of
// the test. The workbench of the mygo host runs the same case (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMemorySaver } from "./support/memory-saver.mjs";
let pageMarkup;

// contract: service.reload
test("core.service.reload restarts the service of its plugin through the host and refuses a plugin without one", { timeout: 5000 }, async (t) => {
  const wire = selectPageWire("service-reload-command");
  // The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
  ({ pageMarkup } = await import("./support/page-markup.mjs"));
  wire.declareReply("notificationState", { result: { authorization: "denied", error: null } });
  wire.declareReply("viewReload", { result: null });
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  t.after(() => dom.window.close());
  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: "fieldprobe", package: "@fixture/field", version: "0.0.1", folder: "/installed/plugin",
    manifest: { id: "fieldprobe", name: "fieldprobe", description: "검사용 service.", maker: "soksak fixtures", service: { page: "ui/service.html" } } }] }), []);
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const { nameWindow } = await import("../plane.js");
  nameWindow("main");
  const { installCoreExposure } = await import("../core-exposure.js");
  const parts = { home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {} };
  // The case has no log calls, so the classes of the page log are off while the command runs.
  const { logGate } = await import("../log-gate.js");
  logGate.set({ lifecycle: "off", input: "off", call: "off", io: "off", frame: "off" });
  await installCoreExposure({ ...parts, memorySaver: await pageMemorySaver() });
  assert.deepEqual(await registry.run("core.service.reload", { plugin: "fieldprobe" }), { surface: "service/main/fieldprobe" });
  await assert.rejects(registry.run("core.service.reload", { plugin: "otherprobe" }), { message: "plugin otherprobe has no service in this window" });
  await wire.finish();
});
