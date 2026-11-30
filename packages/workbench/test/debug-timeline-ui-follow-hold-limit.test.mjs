import assert from "node:assert/strict";
import test from "node:test";
import { HOLD_LIMIT } from "../debug-timeline.js";
import { open, changed, rowsText, startPage, logPage, grownRows, range } from "./support/debug-timeline.mjs";

test("the rows beyond the hold limit leave the view from the old end and are counted", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-follow-hold-limit", {
    replies: {
      logQuery: [
        startPage(),
        logPage(grownRows(range(10, 509)), { more: true, lines: 2000, tail: { "host-a": 2009 } }),
        logPage(grownRows(range(510, 1009)), { more: true, lines: 1500, tail: { "host-a": 2009 } }),
        logPage(grownRows(range(1010, 1509)), { more: true, lines: 1000, tail: { "host-a": 2009 } }),
        logPage(grownRows(range(1510, 2009)), { lines: 500, tail: { "host-a": 2009 } }),
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    await changed(wire, { event: "debug-log-changed", payload: { path: "logs/host-a.jsonl", size: 1 } });
    const status = ui.debugState().timeline;
    assert.equal(status.held, HOLD_LIMIT);
    assert.equal(status.omitted, 3);
    assert.equal(status.older, true);
    assert.equal(status.appended, HOLD_LIMIT);
    assert.match(rowsText().at(-1), new RegExp(`n=${HOLD_LIMIT - 1}$`));
    assert.match(rowsText()[0], /n=0$/);
    const label = document.querySelector('[data-expose="core.debug.timeline.omitted"]');
    assert.equal(label.hidden, false);
    assert.match(label.textContent, /앞쪽 3행은 보관하지 않음/);
    assert.equal(document.querySelector('[data-key="timeline-older"]').hidden, false);
  } finally {
    await close();
  }
  await wire.finish();
});
