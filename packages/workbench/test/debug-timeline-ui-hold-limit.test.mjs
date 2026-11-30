import assert from "node:assert/strict";
import test from "node:test";
import { HOLD_LIMIT, PAGE_ROWS } from "../debug-timeline.js";
import { queriesOf, open, shownWhere, rowsText, logPage, fixtureRows, range } from "./support/debug-timeline.mjs";

test("the view holds at most 2000 rows and refuses an older page beyond them with an error", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-hold-limit", {
    replies: {
      logQuery: [
        logPage(fixtureRows(range(3000, 2501)), { more: true, lines: 3000, tail: { "host-a": 3000 } }),
        logPage(fixtureRows(range(2500, 2001)), { more: true, lines: 2500, tail: { "host-a": 3000 } }),
        logPage(fixtureRows(range(2000, 1501)), { more: true, lines: 2000, tail: { "host-a": 3000 } }),
        logPage(fixtureRows(range(1500, 1001)), { more: true, lines: 1500, tail: { "host-a": 3000 } }),
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    for (let page = 0; page < 3; page += 1) await ui.olderDebugTimeline();
    assert.equal(rowsText().length, HOLD_LIMIT);
    assert.equal(queriesOf(wire).at(-1).limit, HOLD_LIMIT - 3 * PAGE_ROWS, "the last page asks only for the room that is left");
    assert.equal(ui.debugState().timeline.older, true);
    await assert.rejects(ui.olderDebugTimeline(), /the timeline holds 2000 rows; narrow the filter or the time/);
    assert.match(ui.debugState().error, /^older: the timeline holds 2000 rows/);
    assert.equal(shownWhere(), "debug");
    assert.equal(rowsText().length, HOLD_LIMIT);
  } finally {
    await close();
  }
  await wire.finish();
});
