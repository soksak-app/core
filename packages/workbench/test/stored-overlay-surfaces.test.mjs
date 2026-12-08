// The overlay surfaces of a stored tab, which the retain snapshot of the page lists after the tab and the adoption after a restart counts as
// owners (docs/spec/persistent-services.md#owned-sessions).
import assert from "node:assert/strict";
import test from "node:test";
import { storedOverlaySurfaces } from "../layout-tree.js";

// contract: tab-overlay.keeps-its-sessions
test("a stored tab gives the surface of each overlay that it stores in overlays and then overlay, once, with the plugin of the overlay name", () => {
  assert.deepEqual(storedOverlaySurfaces({ id: "tab-b", plugin: "fixture", overlays: ["probe.gui", "agent-gui.list"], overlay: "probe.gui" }), [
    { surface: "overlay/tab-b/probe.gui", plugin: "probe" },
    { surface: "overlay/tab-b/agent-gui.list", plugin: "agent-gui" },
  ]);
  assert.deepEqual(storedOverlaySurfaces({ id: "tab-c", plugin: "fixture", overlay: "probe.gui" }), [{ surface: "overlay/tab-c/probe.gui", plugin: "probe" }]);
  assert.deepEqual(storedOverlaySurfaces({ id: "tab-d", plugin: "fixture" }), []);
});
