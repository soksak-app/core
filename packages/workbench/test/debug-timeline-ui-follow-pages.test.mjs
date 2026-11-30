import assert from "node:assert/strict";
import test from "node:test";
import { PAGE_ROWS } from "../debug-timeline.js";
import { queriesOf, open, changed, startPage, logPage, grownRows, range } from "./support/debug-timeline.mjs";

test("following pages through the rows that grew until none is left and asks again from the first tail", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-follow-pages", {
    replies: {
      logQuery: [
        startPage(),
        logPage(grownRows(range(10, 509), { counted: false }), { more: true, lines: 520, tail: { "host-a": 529 } }),
        logPage(grownRows(range(510, 529), { counted: false }), { lines: 20, tail: { "host-a": 529 } }),
        logPage([], { lines: 0, tail: { "host-a": 529 } }),
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    const asked = queriesOf(wire).slice(-2);
    assert.deepEqual(asked.map((request) => request.order), ["asc", "asc"]);
    assert.equal(asked[0].after, undefined);
    assert.equal(asked[1].after.seq, 10 + PAGE_ROWS - 1);
    assert.deepEqual(asked[1].since, { "host-a": 3 }, "every page of one read asks after the same tail");
    assert.equal(ui.debugState().timeline.held, 3 + PAGE_ROWS + 20);
    assert.equal(ui.debugState().timeline.appended, PAGE_ROWS + 20);
    const calls = queriesOf(wire).length;
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    assert.deepEqual(queriesOf(wire)[calls].since, { "host-a": 10 + PAGE_ROWS + 19 });
    assert.equal(ui.debugState().timeline.held, 3 + PAGE_ROWS + 20, "a read that found nothing changed the rows");
  } finally {
    await close();
  }
  await wire.finish();
});
