// The footprint of a process and its peak (docs/spec/verification.md#process-table): the process table of the platform reads them for a
// real process that the test starts and ends.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import test from "node:test";
import { processes } from "../platform/platform.mjs";

test("the physical footprint and its lifetime peak of a process grow by the memory that it touched", { timeout: 20000 }, async (t) => {
  // One child prints a line, waits for a line of its input, touches 64 MiB and prints a second line. The test reads its footprint before
  // and after the touch: the footprint of the same process grows by at least that memory, and so does its lifetime peak. Two different
  // processes are not compared, as their footprints differ by up to a few hundred KiB before any touch. The lifetime peak is not compared
  // with the footprint of the same reading: macOS updates the lifetime peak of the footprint ledger later than its balance, so a reading
  // shows the peak one page (16 KiB) below the footprint in about one of fifteen readings, and on Linux the peak is the peak of the
  // resident set, which leaves out the swapped pages that the footprint counts.
  const touched = 64 * 1024 * 1024;
  const child = spawn(process.execPath, ["-e",
    `process.stdout.write("base\\n"); process.stdin.once("data", () => { globalThis.held = Buffer.alloc(${touched}, 1); process.stdout.write("ready\\n"); });`],
  { stdio: ["pipe", "pipe", "inherit"] });
  t.after(() => child.kill("SIGKILL"));
  const read = () => {
    const row = processes({ footprintBytes: true, peakFootprintBytes: true }).find((item) => item.pid === child.pid);
    assert.ok(Number.isSafeInteger(row?.footprintBytes) && row.footprintBytes > 0, `footprint of ${child.pid}: ${row?.footprintBytes}`);
    assert.ok(Number.isSafeInteger(row.peakFootprintBytes) && row.peakFootprintBytes > 0, `peak of ${child.pid}: ${row.peakFootprintBytes}`);
    return row;
  };
  await once(child.stdout, "data");
  const before = read();
  child.stdin.write("touch\n");
  await once(child.stdout, "data");
  const after = read();
  assert.ok(after.footprintBytes - before.footprintBytes >= touched, `footprint ${after.footprintBytes} B exceeds ${before.footprintBytes} B by less than ${touched} B`);
  assert.ok(after.peakFootprintBytes - before.footprintBytes >= touched, `peak ${after.peakFootprintBytes} B exceeds ${before.footprintBytes} B by less than ${touched} B`);
});
