// The count of the CPU time on the performance cores of Linux (docs/spec/verification.md#process-table) over real processes that
// taskset binds to one CPU, with sysfs files of fixtures that name the performance CPUs. It needs Linux with taskset and perf events,
// so the native test target of Linux runs it (packages/native/make/platform/linux/linux.mk).
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { countPerformanceCpuTime, processes } from "../../../../platform/linux/processes.mjs";

const FIXTURE = JSON.parse(readFileSync(new URL("../../../fixtures/linux-proc.json", import.meta.url), "utf8"));

/** Writes the files of `files` (a path relative to the folder and its contents) into the new folder `folder`. */
function writeFiles(folder, files) {
  for (const [path, contents] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), contents);
  }
  return folder;
}

/** A new folder that the test removes when it ends. */
function folderOf(t) {
  const folder = mkdtempSync(join(tmpdir(), "linux-proc-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  return folder;
}

/**
 * A Node process that taskset binds with all its threads to `cpu`: it prints a line when it started, uses 300 ms of CPU time when a
 * line comes on its input, prints a line when that run ends, and then waits on its input.
 */
async function boundChild(t, cpu) {
  const busy = "process.stdout.write('started\\n'); process.stdin.once('data', () => { const end = process.cpuUsage().user + 300000; "
    + "while (process.cpuUsage().user < end); process.stdout.write('ran\\n'); });";
  const child = spawn("taskset", ["--cpu-list", String(cpu), process.execPath, "-e", busy], { stdio: ["pipe", "pipe", "inherit"] });
  t.after(() => child.kill("SIGKILL"));
  await once(child.stdout, "data");
  return child;
}

/** The CPU time of the process pid from its stat, which counts clock ticks of 10 ms. */
const cpuSecondsOf = (pid) => processes({ cpuSeconds: true }).find((row) => row.pid === pid).cpuSeconds;

test("the count of the CPU time on the performance cores holds the time of the threads on the performance CPUs that sysfs names", { timeout: 30000 }, async (t) => {
  // The processes run on CPU 0 and CPU 1. Cores of one kind make both performance CPUs; cpu_core and the highest cpu_capacity name CPU 0.
  for (const [system, performance] of [["equal capacities", [0, 1]], ["no capacities", [0, 1]], ["different capacities", [0]], ["atom cores", [0]]]) {
    const sys = writeFiles(join(folderOf(t), "sys"), FIXTURE.systems[system]);
    const children = await Promise.all([0, 1].map((cpu) => boundChild(t, cpu)));
    const pids = children.map((child) => child.pid);
    const before = pids.map(cpuSecondsOf);
    const count = countPerformanceCpuTime(pids, { sys });
    try {
      for (const child of children) child.stdin.write("run\n");
      await Promise.all(children.map((child) => once(child.stdout, "data")));
      const seconds = count.read();
      for (const [cpu, pid] of pids.entries()) {
        const used = cpuSecondsOf(pid) - before[cpu];
        assert.ok(used > 0.25, `${system}: pid ${pid} used ${used} s of CPU time on CPU ${cpu}`);
        // The CPU time of stat counts ticks of 10 ms, and the count starts after it is read.
        if (performance.includes(cpu)) {
          assert.ok(Math.abs(seconds.get(pid) - used) < 0.03, `${system}: pid ${pid} counted ${seconds.get(pid)} s of ${used} s on CPU ${cpu}`);
        } else {
          assert.equal(seconds.get(pid), 0, `${system}: pid ${pid} on CPU ${cpu}`);
        }
      }
      // A process that ended is absent from the count.
      children[0].kill("SIGKILL");
      await once(children[0], "exit");
      assert.deepEqual([...count.read().keys()], [pids[1]], system);
    } finally {
      count.close();
    }
  }
});

