import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { kernelLog, kernelPredicate, logTime, memoryState } from "../../../../platform/darwin/signal-end.mjs";

test("the memory state names the free percentage of the kernel, the pressure, the swap and the page counts of vm_stat", async () => {
  assert.match(await memoryState(),
    /^free \d+% \(kern\.memorystatus_level\), pressure (normal|warning|critical|level \d+), swap total = .+; pages of \d+ bytes: free \d+, active \d+, inactive \d+, wired \d+, compressor \d+, pageouts \d+, swapouts \d+$/);
});

test("the kernel lines are read from the unified log with the predicate of the pid and of the kills, from a local start time", async () => {
  assert.equal(logTime(new Date(2026, 0, 2, 3, 4, 5).getTime()), "2026-01-02 03:04:05");
  assert.equal(kernelPredicate(4242),
    'process == "kernel" AND (eventMessage CONTAINS "4242" OR eventMessage CONTAINS[c] "memorystatus" OR eventMessage CONTAINS[c] "jetsam" OR eventMessage CONTAINS[c] "CODE SIGNING" OR eventMessage CONTAINS[c] "kill" OR eventMessage CONTAINS "[sok]" OR eventMessage CONTAINS "sok[")');
  assert.equal(kernelPredicate(undefined), kernelPredicate(4242).replace('eventMessage CONTAINS "4242" OR ', ""));
  const lines = await kernelLog({ sinceMs: Date.now() - 2000, pid: process.pid });
  assert.ok(Array.isArray(lines));
  for (const line of lines) assert.match(line, /^\d{4}-\d\d-\d\d /);
});

test("the kernel lines leave out the code signature notes that the first start of each ad-hoc signed sok writes", async () => {
  // The kernel writes `has no CMS blob?` and `Unrecoverable CT signature issue, bailing out.` with the path of a new ad-hoc signed
  // executable at its first start, whether or not anything ends it; they name no kill of a process sok.
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "signal-end-")));
  try {
    const sok = join(folder, "sok");
    execFileSync("/usr/bin/cc", ["-x", "c", "-", "-o", sok], { input: "int main(void) { return 0; }\n" });
    const sinceMs = Date.now() - 1000;
    execFileSync(sok);
    const notes = () => execFileSync("/usr/bin/log", ["show", "--style", "compact", "--start", logTime(sinceMs), "--predicate",
      `process == "kernel" AND eventMessage CONTAINS "${folder}"`], { encoding: "utf8" }).split("\n").filter((line) => line.includes(folder));
    let noted = notes();
    for (let wait = 0; noted.length === 0 && wait < 50; wait += 1) {
      await new Promise((resolve) => setTimeout(resolve, 200));
      noted = notes();
    }
    assert.ok(noted.some((line) => line.includes("has no CMS blob?")), `the kernel wrote no note of the signature of ${sok}`);
    const lines = await kernelLog({ sinceMs, pid: undefined });
    assert.deepEqual(lines.filter((line) => line.includes(folder)), []);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
