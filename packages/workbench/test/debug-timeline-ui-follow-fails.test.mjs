import assert from "node:assert/strict";
import test from "node:test";
import { open, shownWhere, changed, startPage } from "./support/debug-timeline.mjs";

test("a query that fails while following stops following and is shown with its file and line", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-follow-fails", {
    replies: { logQuery: [startPage(), { error: "logs/host-a.jsonl:4: not JSON: broken" }] },
  });
  try {
    await ui.showDebugTimeline();
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    assert.match(ui.debugState().error, /^follow: logs\/host-a\.jsonl:4: not JSON: broken/);
    assert.equal(shownWhere(), "debug");
    assert.equal(ui.debugState().timeline.following, false);
    assert.equal(ui.debugState().timeline.held, 3);
  } finally {
    await close();
  }
  await wire.finish();
});
