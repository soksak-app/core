import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

// The shapes of a frame reach the host as the member `shapes` of the layout request of that frame, in the coordinates of the surface
// rectangles and with their colours as sRGB arrays; the member is absent while the window shows no shape
// (docs/spec/hosts.md#platform-interface).
//
// The host calls of each test are answered by its page-wire case (docs/spec/cases/page-wire/README.md). The test selects its case before
// it imports host.js, because host.js reads the host when it is imported.
const drop = { id: "drop", rect: { x: 10, y: 20, w: 300, h: 200 }, radius: 6, lineWidth: 2,
  fill: "rgba(51, 102, 204, 0.2)", line: "rgb(51, 102, 204)" };
const record = (shapes) => ({ surfaces: [], grabs: [], shapes, settled: true, drawn: true, requested() {}, titlebar: 38 });
const syncedShapes = (wire) => wire.calls.filter(({ name }) => name === "syncSurfaces").map(({ payload }) => payload.shapes);

test("a placement carries the shapes of its frame and leaves the member out when the frame has none", async (t) => {
  const wire = selectPageWire("placement-shapes");
  // The host answers each layout without a surface.
  const chrome = { controls: { x: 13, y: 13, w: 54, h: 14 }, row: 40 };
  wire.declareReply("syncSurfaces", [{ result: { ticket: 1, placements: [], chrome } }, { result: { ticket: 2, placements: [], chrome } }]);
  wire.declareReply("presentSurfaces", [{ result: [] }, { result: [] }]);
  const dom = new JSDOM('<div id="plane"></div>', { url: "http://localhost/" });
  globalThis.document = dom.window.document;
  t.after(() => dom.window.close());
  const { surfaces } = await import("../host.js?placement-shapes");
  await surfaces.place(record([drop]));
  await surfaces.place(record([]));
  assert.deepEqual(syncedShapes(wire), [
    [{ id: "drop", rect: { x: 10, y: 20, w: 300, h: 200 }, radius: 6, lineWidth: 2, fill: [51, 102, 204, 0.2], line: [51, 102, 204, 1] }],
    undefined,
  ], "the layout requests did not carry the shapes of their frames");
  await assert.rejects(surfaces.place({ ...record([]), shapes: undefined }), /a placement needs the shapes of its frame/);
  await wire.finish();
});
