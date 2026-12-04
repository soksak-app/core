// Checks that a plugin that the window does not load runs no service (docs/spec/plugins.md#services): a disabled or removed plugin is
// not in the installed list of the page that the change reloads, and a plugin whose required category no loaded plugin serves is left
// out, so the placement holds no service surface of it. The workbench of the mygo host runs the same case
// (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const manifest = (id, extra = {}) => ({ id, name: id, description: "검사용 service.", maker: "soksak fixtures",
  service: { page: "ui/service.html" }, ...extra });
const { installEnvironment } = await import("../environment.js");
const errors = installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: "fieldprobe", package: "@fixture/field", version: "0.0.1", folder: "/installed/plugin", manifest: manifest("fieldprobe") },
  { id: "boxprobe", package: "@fixture/box", version: "0.0.1", folder: "/installed/plugin", manifest: manifest("boxprobe", { requires: ["terminal"] }) },
] });
const { serviceCandidates, serviceSurfacePlugin } = await import("../services.js");

// contract: service.ends-with-the-plugin
test("only a loaded plugin has a service surface, so a plugin that the window leaves out has none", () => {
  assert.deepEqual(errors.map(({ plugin }) => plugin), ["boxprobe"], "the plugin without its required category is left out");
  assert.deepEqual(serviceCandidates("main").map(({ id }) => id), ["service/main/fieldprobe"]);
  assert.equal(serviceSurfacePlugin("service/main/boxprobe"), null);
});
