// A spec surface mounted on the page (docs/spec/plugin-ui.md, F2175): its mount reports its status {phase, error} as a view mount does,
// so liveMounts, core.surfaces and the mounted-change listeners read it; a spec that does not load is the error of the mount.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const { registerPlugin } = await import("../registry.js");
const { setSurfaceTextSize } = await import("../text-size.js");
const { recordOrigin } = await import("../tab-reports.js");

setSurfaceTextSize(() => 1);

const SPEC = { kind: "statusBar", children: [{ kind: "statusText", expose: "spec-mount.title", props: { text: "/title" } }] };

/** The document of a test, with the frames that the spec host asks for, and a fetch that answers the spec of the surface. */
function openDocument(answer) {
  const dom = new JSDOM("<main><div id=slot></div></main>", { url: "http://localhost/" });
  // jsdom has no ResizeObserver, with which the host follows the width of a mounted surface; no size changes in this document.
  dom.window.ResizeObserver = class { observe() {} disconnect() {} };
  globalThis.document = dom.window.document;
  globalThis.requestAnimationFrame = () => 1;
  // The layout engine is built by the app, not by this test, so it stays on its way and the surface keeps its first tree.
  globalThis.fetch = (address) => (String(address).endsWith("/layout.wasm") ? new Promise(() => {}) : Promise.resolve(answer()));
  return dom;
}

/** The descriptor of the spec tab surfaceId of pluginId, whose spec is read from the address ui/<ui>.json. */
const specSurface = (surfaceId, pluginId) => ({
  module: null, surfaceId, pluginId, declarations: { status: [], commands: [], element: [] }, sidecars: [],
  composition: { kind: "spec", ui: "room" }, params: null, spec: (ui) => ({ address: `soksak://${pluginId}/ui/${ui}.json`, maxBytes: 1 << 20 }),
});

test("a mounted spec surface is listed by liveMounts with its status until it is disposed", async () => {
  const dom = openDocument(() => ({ ok: true, json: async () => SPEC }));
  const { mountSurface, disposeSurface, liveMounts, onMountedChange } = await import("../surface-modules.js?spec-live");
  const pluginId = "fixture-spec-live";
  const surfaceId = "tab-specl1";
  recordOrigin(surfaceId, null, "test fixture");
  registerPlugin({ id: pluginId, surface: () => null });
  const surface = specSurface(surfaceId, pluginId);
  const states = [];
  let changes = 0;
  const removeListener = onMountedChange(() => { changes += 1; });
  try {
    await mountSurface(document.querySelector("#slot"), surface, { onState: (state) => states.push(state.phase) });
    assert.deepEqual(liveMounts(), [{ surface: surfaceId, plugin: pluginId, descriptor: surface, status: { phase: "ready", error: null } }],
      "the mounted spec surface is not listed with its plugin and phase");
    assert.deepEqual(states, ["loading", "ready"], "the drawing of the spec surface did not receive its loading and ready states");
    const before = changes;
    await disposeSurface(surfaceId);
    assert.deepEqual(liveMounts(), [], "a disposed spec surface is still listed");
    assert.ok(changes > before, "disposing a spec surface did not notify the mounted-change listeners");
  } finally {
    removeListener();
    dom.window.close();
  }
});

test("a spec surface whose spec does not load reports the error of its mount and is not listed", async () => {
  const dom = openDocument(() => ({ ok: false, status: 404, json: async () => null }));
  const { mountSurface, liveMounts } = await import("../surface-modules.js?spec-failed");
  const pluginId = "fixture-spec-failed";
  const surfaceId = "tab-specf1";
  recordOrigin(surfaceId, null, "test fixture");
  registerPlugin({ id: pluginId, surface: () => null });
  const states = [];
  try {
    await assert.rejects(mountSurface(document.querySelector("#slot"), specSurface(surfaceId, pluginId),
      { onState: (state) => states.push([state.phase, state.phase === "error" ? String(state.error?.message ?? state.error) : null]) }),
    { message: `ui ${surfaceId}: spec soksak://${pluginId}/ui/room.json of ${pluginId}: 404` });
    assert.deepEqual(states, [["loading", null], ["error", `ui ${surfaceId}: spec soksak://${pluginId}/ui/room.json of ${pluginId}: 404`]],
      "the drawing of the spec surface did not receive the error of its mount");
    assert.deepEqual(liveMounts(), [], "a failed spec mount is listed");
  } finally {
    dom.window.close();
  }
});

// The dispose of a spec surface unmounts it from the spec host in the same turn, so the service hears ui.unmounted before the ui.mounted of a
// mount that follows, and a mount during the dispose draws a tree of its own that the end of the dispose does not remove.
test("a spec surface leaves the spec host when its dispose starts, and a mount that follows keeps its own tree", async () => {
  const dom = openDocument(() => ({ ok: true, json: async () => SPEC }));
  const { mountSurface, disposeSurface, specFieldSet } = await import("../surface-modules.js?spec-redispose");
  const pluginId = "fixture-spec-again";
  const surfaceId = "tab-speca1";
  recordOrigin(surfaceId, null, "test fixture");
  registerPlugin({ id: pluginId, surface: () => null });
  const surface = specSurface(surfaceId, pluginId);
  const slot = document.querySelector("#slot");
  try {
    await mountSurface(slot, surface);
    const disposing = disposeSurface(surfaceId);
    assert.deepEqual(specFieldSet({ surface: surfaceId, name: "spec-mount.title", value: "x" }),
      { inert: false, message: `ui ${surfaceId}: not a mounted spec surface` }, "a disposing spec surface is still mounted in the spec host");
    const again = mountSurface(slot, surface);
    await Promise.all([disposing, again]);
    assert.equal(slot.querySelectorAll(`[data-surface="${surfaceId}"]`).length, 1, "the mount after the dispose has no tree of its own");
    assert.notDeepEqual(specFieldSet({ surface: surfaceId, name: "spec-mount.title", value: "x" }),
      { inert: false, message: `ui ${surfaceId}: not a mounted spec surface` }, "the mount after the dispose is not in the spec host");
    await disposeSurface(surfaceId);
  } finally {
    dom.window.close();
  }
});
