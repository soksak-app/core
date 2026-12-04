import assert from "node:assert/strict";
import test from "node:test";

import { kernelLog, kernelPredicate, logTime, memoryState } from "../../../../platform/darwin/signal-end.mjs";

test("the memory state names the free percentage of the kernel, the pressure, the swap and the page counts of vm_stat", async () => {
  assert.match(await memoryState(),
    /^free \d+% \(kern\.memorystatus_level\), pressure (normal|warning|critical|level \d+), swap total = .+; pages of \d+ bytes: free \d+, active \d+, inactive \d+, wired \d+, compressor \d+, pageouts \d+, swapouts \d+$/);
});

test("the kernel lines are read from the unified log with the predicate of the pid and of the kills, from a local start time", async () => {
  assert.equal(logTime(new Date(2026, 0, 2, 3, 4, 5).getTime()), "2026-01-02 03:04:05");
  assert.equal(kernelPredicate(4242),
    'process == "kernel" AND (eventMessage CONTAINS "4242" OR eventMessage CONTAINS[c] "memorystatus" OR eventMessage CONTAINS[c] "jetsam" OR eventMessage CONTAINS[c] "CODE SIGNING" OR eventMessage CONTAINS[c] "kill" OR eventMessage CONTAINS[c] "sok")');
  assert.equal(kernelPredicate(undefined).includes('CONTAINS "'), false);
  const lines = await kernelLog({ sinceMs: Date.now() - 2000, pid: process.pid });
  assert.ok(Array.isArray(lines));
  for (const line of lines) assert.match(line, /^\d{4}-\d\d-\d\d /);
});
