// The physical footprint of a process is a figure of macOS (docs/spec/verification.md#process-table): the process table reads it
// through proc_pid_rusage of the real processes that the test starts and ends.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import test from "node:test";
import { processes } from "../../../../platform/platform.mjs";

test("the physical footprint and its lifetime peak of a process grow by the memory that it touched", { timeout: 20000 }, async (t) => {
  // Two children wait on their input; one of them touched 64 MiB before it printed its line, so its footprint is larger by at least
  // that memory, and the lifetime peak of each child is at least its footprint.
  const start = (bytes) => {
    const child = spawn(process.execPath, ["-e", `globalThis.held = Buffer.alloc(${bytes}, 1); process.stdout.write("ready\\n"); process.stdin.resume();`],
      { stdio: ["pipe", "pipe", "inherit"] });
    t.after(() => child.kill("SIGKILL"));
    return child;
  };
  const touched = 64 * 1024 * 1024;
  const small = start(1);
  const large = start(touched);
  await Promise.all([once(small.stdout, "data"), once(large.stdout, "data")]);
  const rows = processes({ footprintBytes: true, peakFootprintBytes: true });
  const [a, b] = [small, large].map((child) => rows.find((row) => row.pid === child.pid));
  for (const row of [a, b]) {
    assert.ok(Number.isSafeInteger(row.footprintBytes) && row.footprintBytes > 0, `footprint of ${row.pid}: ${row.footprintBytes}`);
    assert.ok(row.peakFootprintBytes >= row.footprintBytes, `peak ${row.peakFootprintBytes} of ${row.pid} is below ${row.footprintBytes}`);
  }
  assert.ok(b.footprintBytes - a.footprintBytes >= touched, `footprint ${b.footprintBytes} B exceeds ${a.footprintBytes} B by less than ${touched} B`);
});
