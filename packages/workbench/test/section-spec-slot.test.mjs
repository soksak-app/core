// A section whose composition is a spec has no view: the window draws its tree in the body of the section, so that body is no native
// surface seat, as the slot of a spec tab is none (docs/spec/spec-renderer.md#seats-without-a-view, F2175). The compositor sends a seat
// that carries data-native-surface to the host, which would place no view for a spec section and leave it applied at 0×0.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<body><div id="plane"></div></body>', { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.ErrorEvent = dom.window.ErrorEvent;
globalThis.dispatchEvent = (event) => dom.window.dispatchEvent(event);
globalThis.requestAnimationFrame = () => 1;
globalThis.fetch = async () => ({ ok: true, json: async () => ({ kind: "statusBar", children: [] }) });

const { registry } = await import("../exposure.js");
const { readFileSync } = await import("node:fs");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { registerPlugin, registerSection } = await import("../registry.js");
const { drawSet } = await import("../sidebar-sections.js");

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const view = { kind: "view", page: "ui/tree.html" };
const spec = { kind: "spec", ui: "members" };
const surface = (composition) => (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [],
  diagnostics: null, unload: false, params: null, section: start,
  spec: (ui) => ({ address: `soksak://probe/ui/${ui}.json`, maxBytes: 1 << 20 }) });
registerSection({ actions: [], id: "probe.tree", name: "Tree", composition: view, height: 100, plugin: "probe", surface: surface(view) });
registerSection({ actions: [], id: "probe.members", name: "Members", composition: spec, height: "fill", plugin: "probe", surface: surface(spec) });
// environment.js registers a section of a manifest with its surface only: the composition is a member of the surface, not of the section.
registerSection({ id: "probe.roster", name: "Roster", height: "fill", plugin: "probe", caption: false, surface: surface(spec) });

const context = { space: "spc-dddddd", orientation: "vertical", window: true, statusText: "왼쪽 창 사이드바" };

test("the body of a spec section is no native surface seat, and the body of a view section is one", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "left", { id: "both", title: "Both", layout: "list", sections: ["probe.tree", "probe.members"] }, context);
  const body = (id) => container.querySelector(`[data-section="${id}"] .set__body`);
  assert.equal(body("probe.tree").dataset.nativeSurface, "view", "the body of a view section is no native surface seat");
  assert.equal(body("probe.members").dataset.nativeSurface, undefined, "the body of a spec section is a native surface seat");
  assert.equal(body("probe.members").dataset.nativeSurfaceId, "spc-dddddd/left/probe.members", "the body of a spec section names no surface");
  container.remove();
});

// The section of a manifest names its composition through its surface, as environment.js registers it (F2175-2): the wails log showed the
// members section declared to the host at 770,29 183x591 and applied 0x0 (V7b).
test("the body of a spec section of a manifest is no native surface seat", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "right", { id: "roster", title: "Roster", layout: "list", sections: ["probe.roster"] }, context);
  const body = container.querySelector('[data-section="probe.roster"] .set__body');
  assert.equal(body.dataset.nativeSurface, undefined, "the body of a spec section of a manifest is a native surface seat");
  container.remove();
});

// A spec section has no seat in the compositor record, as a spec tab has none, so the commit keeps it among the surfaces that it
// retains, or the release of the surfaces outside retain disposes it right after its mount: the room card of tauriv2 reported the
// members section mounted while core.surfaces and core.ui.load held no such surface and its body stayed empty (#F2181).
test("the drawn spec sections are listed for the commit to retain, and a view section is not", async () => {
  const { drawnSpecSections } = await import("../sidebar-sections.js");
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "left", { id: "both", title: "Both", layout: "list", sections: ["probe.tree", "probe.members"] }, context);
  assert.deepEqual(drawnSpecSections().map(({ id, plugin }) => [id, plugin]), [["spc-dddddd/left/probe.members", "probe"]]);
  assert.equal(drawnSpecSections()[0].surface.composition.kind, "spec");
  container.remove();
});
