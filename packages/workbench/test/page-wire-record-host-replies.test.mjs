// A recording answers the host calls whose reply the host derives from the call alone: a modal is shown at the rect that the page sends
// (modals.go OverlayShow), and the focus of a surface answers null (bindings.go SurfaceFocus). Without these replies a recording of the
// debug view stopped at its first overlayShow, and every later call of the page was refused (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";

process.env.PAGE_WIRE_RECORD = "page-wire-record-host-replies";
const { SHAPE } = await import("./runtime/page-wire.js");

test("a recording answers overlayShow with the sent rect and surfaceFocus with null", () => {
  const replies = SHAPE.recordReplies;
  assert.equal(typeof replies.overlayShow, "function", "a recording has no known reply for overlayShow");
  const rect = { x: 0, y: 0, w: 1024, h: 768 };
  assert.deepEqual(replies.overlayShow({ name: "overlayShow", payload: { id: "debug", title: "디버그", rect, mode: "dialog" } }), { result: rect });
  assert.deepEqual(replies.surfaceFocus, { result: null }, "a recording has no known reply for surfaceFocus");
});
