// The runnable time and the count of the CPU time on the performance cores of a process (docs/spec/verification.md#process-table): the
// process table and the count of the platform read them for the real processes that the test starts and ends.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { availableParallelism } from "node:os";
import test from "node:test";
import { countPerformanceCpuTime, processes } from "../platform/platform.mjs";

// Windows gives no time that the threads of a process waited for a CPU, so its runnable time is not readable (the process table).
const NO_RUNNABLE = process.platform === "win32" && "Windows gives no time that the threads of a process waited for a CPU";

test("the runnable time of processes, which holds their CPU time and their wait for a CPU, and their CPU time on the performance cores are read", { timeout: 30000, skip: NO_RUNNABLE }, async (t) => {
  // Twice as many children as CPUs run for 600 ms each, so the system cannot run them all at once and some wait for a CPU; each
  // prints a line when it started and runs when a line comes on its input, prints a line when its run ends and then waits on its
  // input, so its count covers the run and its row is read while it lives.
  const busy = "process.stdout.write('started\\n'); process.stdin.once('data', () => { const end = Date.now() + 600; while (Date.now() < end); "
    + "process.stdout.write('ran\\n'); });";
  const children = Array.from({ length: 2 * availableParallelism() }, () => spawn(process.execPath, ["-e", busy], { stdio: ["pipe", "pipe", "inherit"] }));
  t.after(() => { for (const child of children) child.kill("SIGKILL"); });
  await Promise.all(children.map((child) => once(child.stdout, "data")));
  const pids = new Set(children.map((child) => child.pid));
  const count = countPerformanceCpuTime([...pids]);
  let performance;
  try {
    for (const child of children) child.stdin.write("run\n");
    await Promise.all(children.map((child) => once(child.stdout, "data")));
    performance = count.read();
  } finally {
    count.close();
  }
  const rows = processes({ cpuSeconds: true, runnableSeconds: true }).filter((row) => pids.has(row.pid));
  assert.equal(rows.length, children.length);
  assert.deepEqual(new Set(performance.keys()), pids);
  for (const row of rows) {
    assert.ok(row.cpuSeconds > 0.05, `pid ${row.pid} used ${row.cpuSeconds} s of CPU time`);
    // The count covers the run, and the CPU time of the table also holds the start of the process.
    assert.ok(performance.get(row.pid) >= 0 && performance.get(row.pid) <= row.cpuSeconds + 0.01,
      `pid ${row.pid}: ${performance.get(row.pid)} s on the performance cores of ${row.cpuSeconds} s`);
    // The runnable time holds the time on a CPU; the CPU time is read before it, so it may be ahead by the time of one read.
    assert.ok(row.runnableSeconds >= row.cpuSeconds - 0.01 && row.runnableSeconds < 30,
      `pid ${row.pid} was runnable ${row.runnableSeconds} s and used ${row.cpuSeconds} s of CPU time`);
  }
  const waited = rows.reduce((sum, row) => sum + row.runnableSeconds - row.cpuSeconds, 0);
  assert.ok(waited > 0.1, `the children waited ${waited} s for a CPU together`);
});
