// A spec tab is drawn by the page and has no native seat, so the compositor record holds no surface for it. The memory saver still
// has to see a shown spec tab as shown: otherwise a spec tab of a plugin that declares surface.unload counts as hidden and never shown,
// the first drawn commit unloads it, and its service finds no mounted spec surface right after ui.mounted (F2175-2,
// docs/spec/plugin-ui.md#memory-saver).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<body><div id="plane"></div></body>', { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.requestAnimationFrame = () => 1;

const compositor = await import("../compositor.js");
const { memoryShownTabs } = await import("../surface-listing.js");

/** A slot of the plane for surface, as the plane writes it: a spec surface has no data-native-surface. */
function slotOf(surface, spec) {
  const slot = document.createElement("div");
  if (!spec) slot.dataset.nativeSurface = "view";
  slot.dataset.nativeSurfaceId = surface.surfaceId;
  slot.dataset.nativeLayer = "10";
  slot.dataset.nativePlugin = surface.pluginId;
  slot.dataset.nativeTitle = surface.surfaceId;
  slot.dataset.nativeDim = "false";
  slot.getBoundingClientRect = () => ({ left: 0, top: 0, x: 0, y: 0, width: 200, height: 100, right: 200, bottom: 100 });
  document.getElementById("plane").append(slot);
  compositor.setSlotSurface(slot, surface);
  return slot;
}

test("a shown spec tab is a shown tab of the memory saver, though the compositor record holds no seat for it", () => {
  const room = { surfaceId: "tab-room01", pluginId: "probe", composition: { kind: "spec", ui: "room" } };
  const view = { surfaceId: "tab-view01", pluginId: "probe", composition: { kind: "view", page: "ui/page.html" } };
  slotOf(room, true);
  slotOf(view, false);
  let record = null;
  compositor.onCommit((made) => { record = made; });
  try {
    compositor.publishAhead(new Map(), new Map(), 0, []);
  } finally {
    compositor.onCommit(null);
  }
  assert.deepEqual(record.surfaces.map(({ id }) => id), ["tab-view01"], "the record of the host holds the spec tab");
  assert.deepEqual([...compositor.specSurfaceSeats()], [["tab-room01", { visible: true, dim: false, frame: { x: 0, y: 0, w: 200, h: 100 } }]],
    "the seat of the spec tab is not the place of its slot in the plane");
  const shown = memoryShownTabs(record.surfaces, () => false, compositor.shownSpecSurfaces());
  assert.deepEqual([...shown].sort(), ["tab-room01", "tab-view01"], "the memory saver does not see the shown spec tab");
});
