import assert from "node:assert/strict";
import test from "node:test";
import { queriesOf, open, changed, startPage } from "./support/debug-timeline.mjs";

test("a notice of a file that is not an event file reads nothing, and a notice without a timeline too", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-follow-other-files", { replies: { logQuery: startPage() } });
  try {
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    assert.equal(queriesOf(wire).length, 0, "a notice while no timeline is shown asked");
    await ui.showDebugTimeline();
    const calls = queriesOf(wire).length;
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.stderr", size: 1 } });
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/state-20261009T010203Z.json", size: 1 } });
    assert.equal(queriesOf(wire).length, calls);
  } finally {
    await close();
  }
  await wire.finish();
});
