import assert from "node:assert/strict";
import test from "node:test";
import { savesOf, open, rowsText, appRows, aroundRows, logPage, range } from "./support/debug-timeline.mjs";

test("the saved lines of selected rows are the lines of the events, also for a row that is only context", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-save-context", {
    replies: {
      logQuery: [
        logPage(appRows(range(10, 1)), { lines: 10, tail: { "host-a": 10 } }),
        logPage(appRows([9, 7, 5, 3, 1]), { lines: 5, tail: { "host-a": 10 } }),
        logPage(aroundRows(range(1, 10), 5), { lines: 10, tail: { "host-a": 10 } }),
      ],
      debugSaveText: { result: { saved: "x" } },
    },
  });
  try {
    await ui.showDebugTimeline();
    await ui.filterDebugTimeline({ level: "warn" });
    await ui.contextDebugRow(2);
    const contextIndex = rowsText().findIndex((text) => text.startsWith("  "));
    ui.selectDebugRow(contextIndex, true);
    await ui.saveDebugRows();
    const saved = savesOf(wire);
    assert.equal(saved.length, 1);
    assert.equal(saved[0].text.startsWith(" "), false, "the saved line has no indent");
    assert.equal(saved[0].text.split("\n").filter(Boolean).length, 1);
  } finally {
    await close();
  }
  await wire.finish();
});
