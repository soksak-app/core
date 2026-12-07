// The process table of Linux (docs/spec/verification.md#process-table) over procfs files of fixtures: the footprint, its peak and the
// runnable time of each process, and the errors of files that do not hold them. The count of the CPU time on the performance cores,
// which reads real processes, is in system/processes.test.mjs.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { processes } from "../../../platform/linux/processes.mjs";

const FIXTURE = JSON.parse(readFileSync(new URL("../../fixtures/linux-proc.json", import.meta.url), "utf8"));
const USAGE = { cpuSeconds: true, footprintBytes: true, peakFootprintBytes: true, runnableSeconds: true };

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

/** A procfs folder of the fixture with `change` applied to its files. */
const procOf = (t, change = (files) => files) => writeFiles(join(folderOf(t), "proc"), change({ ...FIXTURE.proc }));

/** The row of pid with its seconds rounded to the nanosecond, the unit of schedstat. */
function rowOf(rows, pid) {
  const row = rows.find((entry) => entry.pid === pid);
  assert.ok(row !== undefined, `the table holds pid ${pid}`);
  return Object.fromEntries(Object.entries(row).map(([key, value]) => [key, key.endsWith("Seconds") ? Math.round(value * 1e9) / 1e9 : value]));
}

test("the footprint is the anonymous memory and swap of smaps_rollup, its peak is VmHWM, and the runnable time adds the wait of each thread", (t) => {
  const rows = processes({ ...USAGE, residentKb: true, command: true }, { proc: procOf(t) });
  assert.deepEqual(rowOf(rows, 4101), {
    pid: 4101, ppid: 1, pgid: 4101, state: "running", name: "sok (tauri) x", command: "/opt/soksak/sok-tauriv2 --config-dir /c",
    residentKb: 65536, cpuSeconds: 3, footprintBytes: (51200 + 1024) * 1024, peakFootprintBytes: 81920 * 1024,
    // utime and stime give 3 s; the two threads waited 0.4 s and 0.1 s for a CPU.
    runnableSeconds: 3.5,
  });
  // A kernel thread has no memory of its own: its status holds no Vm lines, and it has no smaps_rollup.
  assert.deepEqual(rowOf(rows, 2), { pid: 2, ppid: 0, pgid: 0, state: "running", name: "kthreadd", command: "[kthreadd]", cpuSeconds: 0.01,
    runnableSeconds: 0.015 });
  // A zombie has released its memory and its threads, so it has none of the three.
  assert.deepEqual(rowOf(rows, 4103), { pid: 4103, ppid: 4101, pgid: 4101, state: "zombie", name: "worker", command: "[worker]", cpuSeconds: 0.1 });
});

test("a kernel without smaps_rollup or schedstat and a smaps_rollup without its lines are errors that name the file", (t) => {
  const without = (path) => (files) => { delete files[path]; return files; };
  let proc = procOf(t, without("self/smaps_rollup"));
  assert.throws(() => processes({ footprintBytes: true }, { proc }),
    { message: `the footprint is not readable: ${proc}/self/smaps_rollup does not exist, so the kernel gives no smaps_rollup` });
  proc = procOf(t, without("self/schedstat"));
  assert.throws(() => processes({ runnableSeconds: true }, { proc }),
    { message: `the runnable time is not readable: ${proc}/self/schedstat does not exist, so the kernel gives no schedstat` });
  proc = procOf(t, (files) => ({ ...files, "4101/smaps_rollup": "Rss: 65536 kB\nSwap: 1024 kB\n" }));
  assert.throws(() => processes({ footprintBytes: true }, { proc }), { message: `${proc}/4101/smaps_rollup holds no Anonymous line` });
  proc = procOf(t, (files) => ({ ...files, "4101/task/4102/schedstat": "100000000\n" }));
  assert.throws(() => processes({ runnableSeconds: true }, { proc }),
    { message: `${proc}/4101/task/4102/schedstat holds "100000000\\n", not the run time, the wait and the time slices` });
  proc = procOf(t, (files) => ({ ...files, "4101/status": "Name:\tsok\nVmRSS:\t65536 kB\n" }));
  assert.throws(() => processes({ peakFootprintBytes: true }, { proc }), { message: `${proc}/4101/status holds VmRSS and no VmHWM line` });
});
