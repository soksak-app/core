// The runnable time and the CPU time on the performance cores of a process are figures of rusage_info_v6 of macOS
// (docs/spec/verification.md#process-table): the process table reads them through proc_pid_rusage of the real processes that the
// test starts and ends.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { availableParallelism } from "node:os";
import test from "node:test";
import { processes } from "../../../../platform/platform.mjs";

test("the runnable time of processes, which holds their CPU time and their wait for a CPU, and their CPU time on the performance cores are read", { timeout: 30000 }, async (t) => {
  // Twice as many children as CPUs run for 600 ms each, so the system cannot run them all at once and some wait for a CPU; each
  // prints a line when its run ends and then waits on its input, so its row is read while it lives.
  const busy = "const end = Date.now() + 600; while (Date.now() < end); process.stdout.write('ran\\n'); process.stdin.resume();";
  const children = Array.from({ length: 2 * availableParallelism() }, () => spawn(process.execPath, ["-e", busy], { stdio: ["pipe", "pipe", "inherit"] }));
  t.after(() => { for (const child of children) child.kill("SIGKILL"); });
  await Promise.all(children.map((child) => once(child.stdout, "data")));
  const pids = new Set(children.map((child) => child.pid));
  const rows = processes({ cpuSeconds: true, runnableSeconds: true, performanceCpuSeconds: true }).filter((row) => pids.has(row.pid));
  assert.equal(rows.length, children.length);
  for (const row of rows) {
    assert.ok(row.cpuSeconds > 0.05, `pid ${row.pid} used ${row.cpuSeconds} s of CPU time`);
    assert.ok(row.performanceCpuSeconds >= 0 && row.performanceCpuSeconds <= row.cpuSeconds + 0.001,
      `pid ${row.pid}: ${row.performanceCpuSeconds} s on the performance cores of ${row.cpuSeconds} s`);
    // The runnable time holds the time on a CPU; the CPU time is read before it, so it may be ahead by the time of one read.
    assert.ok(row.runnableSeconds >= row.cpuSeconds - 0.01 && row.runnableSeconds < 30,
      `pid ${row.pid} was runnable ${row.runnableSeconds} s and used ${row.cpuSeconds} s of CPU time`);
  }
  const waited = rows.reduce((sum, row) => sum + row.runnableSeconds - row.cpuSeconds, 0);
  assert.ok(waited > 0.1, `the children waited ${waited} s for a CPU together`);
});
