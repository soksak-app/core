import assert from "node:assert/strict";
import test from "node:test";
import { open, changed, rowsText, startPage, logPage, hostRow, openRow, windowRow, slowRow } from "./support/debug-timeline.mjs";

test("a row that a context query brought in and that following reads again stops being context", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-context-followed", {
    replies: {
      logQuery: [
        startPage(),
        logPage([
          { ...openRow(), context: true },
          { ...windowRow(), context: true },
          { ...slowRow(), context: false },
          { ...hostRow({ seq: 4, ts: 40, event: "host.app.event" }), context: true },
        ], { lines: 4, tail: { "host-a": 4 } }),
        logPage([hostRow({ seq: 4, ts: 40, event: "host.app.event" })], { lines: 1, tail: { "host-a": 4 } }),
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    await ui.contextDebugRow(2);
    assert.equal(ui.debugState().timeline.context, 1, "the row that came after the tail is context");
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    assert.equal(ui.debugState().timeline.context, 0);
    assert.equal(rowsText().length, 4);
    assert.equal(rowsText().filter((text) => text.startsWith("  ")).length, 0);
  } finally {
    await close();
  }
  await wire.finish();
});
