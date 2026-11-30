import assert from "node:assert/strict";
import test from "node:test";
import { PAGE_ROWS } from "../debug-timeline.js";
import { queriesOf, open, changed, names, startPage, logPage, hostRow, openRow, windowRow } from "./support/debug-timeline.mjs";

test("a changed event file adds the rows after the tail in time order, also a row with an earlier clock, and keeps the filter and the selection", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-follow-changed", {
    replies: {
      logQuery: [
        startPage(),
        logPage([windowRow(), openRow()], { lines: 2, tail: { "host-a": 3 } }),
        logPage([hostRow({ seq: 5, ts: 25, event: "host.late.row" }), hostRow({ seq: 4, ts: 40, event: "host.app.event" })], { lines: 2, tail: { "host-a": 5 } }),
        logPage([
          hostRow({ seq: 4, ts: 40, event: "host.app.event" }),
          hostRow({ seq: 3, ts: 30, level: "warn", layer: "workbench", event: "workbench.call.slow", fields: { name: "windows.list" } }),
          hostRow({ seq: 5, ts: 25, event: "host.late.row" }),
          windowRow(),
          openRow(),
        ], { lines: 5, tail: { "host-a": 5 } }),
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    ui.selectDebugRow(2, true);
    await ui.filterDebugTimeline({ layer: "host" });
    const before = queriesOf(wire).length;
    // The host wrote two rows: the row of seq 5 has a clock earlier than the newest held row, and it is the row that only `since` finds.
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    assert.equal(queriesOf(wire).length, before + 1);
    assert.deepEqual(queriesOf(wire).at(-1), { channel: "other", level: "trace", layer: "host", order: "asc", limit: PAGE_ROWS, since: { "host-a": 3 } });
    const status = ui.debugState().timeline;
    assert.equal(status.held, 4);
    assert.equal(status.appended, 2);
    // The appended rows are the rows after the tail of the page that showed the timeline, up to the tail of the last read.
    assert.deepEqual([status.start, status.tail], [{ "host-a": 3 }, { "host-a": 5 }]);
    assert.equal(status.layer, "host");
    assert.equal(status.selected, 1);
    assert.deepEqual(names(), ["log.open", "host.window.created", "host.late.row", "host.app.event"]);
    await ui.filterDebugTimeline({ layer: "all" });
    assert.equal(ui.debugState().timeline.selected, 1);
    assert.equal(ui.debugState().error, null);
  } finally {
    await close();
  }
  await wire.finish();
});
