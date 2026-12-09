// Checks the service of a plugin in the main page (docs/spec/plugins.md#services): a loaded plugin with service gets one surface
// service/<window>/<plugin> in each placement with a seat that is never shown, which core.surfaces lists with the kind service and whose
// start values carry no params, no directory, no section and no dialog; a placement that gives it another project restarts it; and a
// failure of its view is shown in the error display with the place service <plugin>. The workbench of the mygo host runs the same cases
// (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM(`<body><div id="plane"></div></body>`, { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const PLUGIN = "fieldprobe";
const manifest = {
  id: PLUGIN, name: PLUGIN, description: "검사용 service.", maker: "soksak fixtures",
  service: { page: "ui/service.html" },
  exposes: {
    status: [{ name: `${PLUGIN}.rows`, description: "The rows.", schema: { type: "array" } }],
    commands: [{ name: `${PLUGIN}.read`, description: "Reads the rows.", params: { type: "object" }, result: {} }],
  },
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: PLUGIN, package: "@fixture/field", version: "0.0.1", folder: "/installed/plugin", manifest }] }), [],
"the fixture environment was refused");
const { createProjectFollower, serviceCandidates, serviceSurfaceOf, serviceSurfacePlugin, showServiceState } = await import("../services.js");
const { surfaceKindOf } = await import("../surface-listing.js");
const { viewStartValues } = await import("../surface-modules.js");
const { hasPlugin, hasSection } = await import("../registry.js");
const { notificationStore } = await import("../tab-reports.js");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);

// contract: service.one-per-window
test("a loaded plugin with a service has one hidden service surface in the window, which no tab or section holds", () => {
  assert.equal(hasPlugin(PLUGIN), false, "the plugin has no tab surface");
  assert.equal(hasSection(`${PLUGIN}.tree`), false, "the plugin has no section");
  const candidates = serviceCandidates("main");
  assert.deepEqual(candidates.map(({ id, plugin, visible, dim, layer }) => ({ id, plugin, visible, dim, layer })),
    [{ id: "service/main/fieldprobe", plugin: PLUGIN, visible: false, dim: false, layer: 10 }]);
  const [{ surface, declared }] = candidates;
  assert.deepEqual(declared, { x: 0, y: 0, w: 0, h: 0 });
  assert.deepEqual(surface.composition, { kind: "view", page: "ui/service.html" });
  assert.deepEqual(surfaceKindOf(surface), { kind: "service", sidebar: null, dialog: null });
  assert.equal(serviceSurfacePlugin("service/main/fieldprobe"), PLUGIN);
  assert.equal(serviceSurfacePlugin("service/main/otherprobe"), null, "a plugin without a service has no service surface");
  const start = viewStartValues(surface, { id: "prj-aaaaaa", root: "/work/a", title: "a" });
  assert.deepEqual([start.params, start.origin, start.section, start.dialog, start.project],
    [null, { directory: null }, null, null, { id: "prj-aaaaaa", root: "/work/a" }]);
  assert.equal(viewStartValues(surface, null).project, null, "a window without a project gives the service no project");
});

// contract: service.follows-the-project
test("a placement that gives a service another project restarts it, and a placement with the same project does not", () => {
  const follow = createProjectFollower();
  const id = "service/main/fieldprobe";
  assert.deepEqual(follow([{ id, project: "prj-aaaaaa" }]), [], "the first placement starts the service");
  assert.deepEqual(follow([{ id, project: "prj-aaaaaa" }]), [], "the same project keeps it");
  assert.deepEqual(follow([{ id, project: "prj-bbbbbb" }]), [id], "another project restarts it");
  assert.deepEqual(follow([{ id, project: null }]), [id], "a window that no longer holds a project restarts it");
});

test("the reload of a plugin without a service in the window is refused", () => {
  assert.equal(serviceSurfaceOf("main", PLUGIN), "service/main/fieldprobe");
  assert.throws(() => serviceSurfaceOf("main", "otherprobe"), { message: "plugin otherprobe has no service in this window" });
});

test("a failed service is shown in the error display with the place service <plugin>, and a load withdraws it", () => {
  const text = "the view failed 4 times within 300 seconds and is created again when core.service.reload runs";
  showServiceState(PLUGIN, { phase: "error", error: new Error(text) });
  const store = notificationStore();
  assert.equal(store.textOf(`service ${PLUGIN}`), text);
  showServiceState(PLUGIN, { phase: "ready" });
  assert.equal(store.toasts().some((toast) => toast.origin === `service ${PLUGIN}`), false, "the load withdraws the error");
});
