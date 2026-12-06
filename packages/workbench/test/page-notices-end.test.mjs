// The page notice store ends with the page (docs/spec/notifications.md): a toast timer that is still running when the page ends does not redraw.
import assert from "node:assert/strict";
import test from "node:test";

const reports = await import("../tab-reports.js");

test("after the page ends, a toast timer that is still running does not redraw the toasts", async () => {
  let redraws = 0;
  const off = reports.onToastChange(() => { redraws += 1; });
  reports.reportPageNotice({ kind: "info", title: "Built" }, "fixture-plain");
  const before = redraws;
  reports.endNotices();
  // The info toast closes at its declared time, so this wait covers the expiry with real time and no mock timers.
  await new Promise((resolve) => setTimeout(resolve, 4500));
  off();
  assert.equal(redraws, before, "a toast timer that ran after the page ended redrew the toasts");
});
