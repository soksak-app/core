// A preparation measures the body of a section at the size that its card has in the layout, so a section whose body moves with the
// width of its card, as the tab row of a tabs sidebar that wraps to a second row does, is prepared at the seat that the draw gives it
// (docs/spec/native-surfaces.md#section-seats).
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";

test("a preparation measures a section body at the size of its card in the layout and restores the drawn size", async () => {
  const dom = new JSDOM(`<div id="plane"><div data-card-id="side" style="width: 300px; height: 400px">
    <div class="sections"><div data-native-surface data-native-surface-id="section" data-native-plugin="probe" data-native-layer="10"></div></div>
  </div></div>`, { url: "https://example.test/", pretendToBeVisual: true });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.location = dom.window.location;
  globalThis.requestAnimationFrame = dom.window.requestAnimationFrame.bind(dom.window);
  const card = document.querySelector("[data-card-id]");
  const slot = document.querySelector("[data-native-surface]");
  // JSDOM computes no layout, so the rectangles follow the written size of the card as a browser lays it out: below a width of 280
  // the tab row of the sidebar takes a second row of 21, which moves the body down.
  const width = () => Number.parseFloat(card.style.width);
  const height = () => Number.parseFloat(card.style.height);
  const row = () => (width() < 280 ? 54 : 33);
  card.getBoundingClientRect = () => ({ left: 500, top: 0, width: width(), height: height() });
  slot.getBoundingClientRect = () => ({ left: 500, top: row(), width: width(), height: height() - row() });
  const { registerPlugin } = await import("../registry.js");
  registerPlugin({ id: "probe", surface: () => ({ module: "probe.js", composition: { kind: "dom" } }) });
  const { onCommit, publishAhead, setSlotSurface } = await import("../compositor.js?prediction-section-size");
  setSlotSurface(slot, { surfaceId: "section", pluginId: "probe", composition: { kind: "dom" } });
  const records = [];
  onCommit((record) => {
    records.push(record);
    return Promise.resolve({ placements: record.surfaces.map((surface) => ({ id: surface.id, ...surface.applied })), deferred: [] });
  });

  await publishAhead(new Map([["side", { x: 520, y: 0, w: 260, h: 400 }]]), new Map(), undefined, []);
  assert.deepEqual(records.at(-1).surfaces.map(({ id, applied }) => [id, applied.x, applied.y, applied.w, applied.h]),
    [["section", 520, 54, 260, 346]], "the section is prepared at the seat of the drawn size of its card, not at the seat of the new size");
  assert.deepEqual([card.style.width, card.style.height], ["300px", "400px"], "the preparation leaves its measured size on the card");
  dom.window.close();
});
