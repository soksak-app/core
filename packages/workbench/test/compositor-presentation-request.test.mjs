import assert from "node:assert/strict";
import { before, test } from "node:test";
import { JSDOM } from "jsdom";

// The layout queue starts the next layout when the presentation of the layout before it is requested
// (docs/spec/native-surfaces.md#placement-sequence): the drawn commit names that request when its host placement sends it, and the end
// of its placement names it too, so a placement that sends no presentation or fails holds no layout.
let compositor;
let placements;
const settled = () => new Promise((resolve) => setImmediate(resolve));
const place = (record) => ({ placements: record.surfaces.map((surface) => ({ id: surface.id, ...surface.applied })), deferred: [] });

before(async () => {
  const dom = new JSDOM(`<div class="app-background"></div><div id="plane"><div data-card-id="card">
    <div data-native-surface data-native-surface-id="surface" data-native-plugin="probe" data-native-layer="10"></div>
  </div></div>`, { url: "https://example.test/", pretendToBeVisual: true });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.location = dom.window.location;
  globalThis.requestAnimationFrame = dom.window.requestAnimationFrame.bind(dom.window);
  const card = document.querySelector("[data-card-id]");
  const slot = document.querySelector("[data-native-surface]");
  card.getBoundingClientRect = () => ({ left: 0, top: 0, width: 200, height: 150 });
  slot.getBoundingClientRect = () => ({ left: 2, top: 30, width: 196, height: 100 });
  const { registerPlugin } = await import("../registry.js");
  registerPlugin({ id: "probe", surface: () => ({ module: "probe.js", composition: { kind: "dom" } }) });
  compositor = await import("../compositor.js");
  compositor.setSlotSurface(slot, { surfaceId: "surface", pluginId: "probe", composition: { kind: "dom" } });
  placements = [];
  compositor.onCommit((record) => new Promise((resolve, reject) => {
    placements.push({ record, present: () => resolve(place(record)), fail: reject });
  }));
});

test("a drawn commit names its presentation request when its host placement sends it", { timeout: 1000 }, async () => {
  const drawn = compositor.publish();
  let requested = false;
  compositor.presentationRequested().then(() => { requested = true; });
  await settled();
  assert.equal(requested, false, "the drawn commit named a presentation request that its placement had not sent");
  const { record, present } = placements.shift();
  record.requested();
  await settled();
  assert.equal(requested, true, "the drawn commit did not name the presentation request that its placement sent");
  present();
  await drawn;
});

test("a drawn commit whose placement fails names the end of its placement as its presentation request", { timeout: 1000 }, async () => {
  const drawn = compositor.publish();
  let requested = false;
  compositor.presentationRequested().then(() => { requested = true; });
  await settled();
  assert.equal(requested, false);
  placements.shift().fail(new Error("placement refused"));
  await assert.rejects(drawn, /placement refused/);
  await settled();
  assert.equal(requested, true, "a failed placement held the layout that waits for its presentation request");
});
