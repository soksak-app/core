// The process table of Linux (docs/spec/verification.md#process-table) over procfs and sysfs files of fixtures: the footprint, its
// peak, the runnable time and the CPU time on the performance cores of each process, and the errors of files that do not hold them.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { processes } from "../../../platform/linux/processes.mjs";

const FIXTURE = JSON.parse(readFileSync(new URL("../../fixtures/linux-proc.json", import.meta.url), "utf8"));
const USAGE = { cpuSeconds: true, footprintBytes: true, peakFootprintBytes: true, runnableSeconds: true, performanceCpuSeconds: true };

/** Writes the files of `files` (a path relative to the folder and its contents) into the new folder `folder`. */
function writeFiles(folder, files) {
  for (const [path, contents] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), contents);
  }
  return folder;
}

/** A procfs folder and a sysfs folder of the fixture, with `system` the sysfs of the fixture and `change` applied to the procfs files. */
function roots(t, system, change = (files) => files) {
  const folder = mkdtempSync(join(tmpdir(), "linux-proc-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  return {
    proc: writeFiles(join(folder, "proc"), change({ ...FIXTURE.proc })),
    sys: writeFiles(join(folder, "sys"), FIXTURE.systems[system]),
  };
}

/** The row of pid with its seconds rounded to the nanosecond, the unit of schedstat. */
function rowOf(rows, pid) {
  const row = rows.find((entry) => entry.pid === pid);
  assert.ok(row !== undefined, `the table holds pid ${pid}`);
  return Object.fromEntries(Object.entries(row).map(([key, value]) => [key, key.endsWith("Seconds") ? Math.round(value * 1e9) / 1e9 : value]));
}

test("the footprint is the anonymous memory and swap of smaps_rollup, its peak is VmHWM, and the runnable time adds the wait of each thread", (t) => {
  for (const system of ["equal capacities", "no capacities"]) {
    const rows = processes({ ...USAGE, residentKb: true, command: true }, roots(t, system));
    assert.deepEqual(rowOf(rows, 4101), {
      pid: 4101, ppid: 1, pgid: 4101, state: "running", name: "sok (tauri) x", command: "/opt/soksak/sok-tauriv2 --config-dir /c",
      residentKb: 65536, cpuSeconds: 3, footprintBytes: (51200 + 1024) * 1024, peakFootprintBytes: 81920 * 1024,
      // utime and stime give 3 s; the two threads waited 0.4 s and 0.1 s for a CPU.
      runnableSeconds: 3.5, performanceCpuSeconds: 3,
    }, system);
    // A kernel thread has no memory of its own: its status holds no Vm lines, and it has no smaps_rollup.
    assert.deepEqual(rowOf(rows, 2), { pid: 2, ppid: 0, pgid: 0, state: "running", name: "kthreadd", command: "[kthreadd]", cpuSeconds: 0.01,
      runnableSeconds: 0.015, performanceCpuSeconds: 0.01 }, system);
    // A zombie has released its memory and its threads, so it has none of the four.
    assert.deepEqual(rowOf(rows, 4103), { pid: 4103, ppid: 4101, pgid: 4101, state: "zombie", name: "worker", command: "[worker]", cpuSeconds: 0.1 }, system);
  }
});

test("on a processor whose cores differ the CPU time on the performance cores is an error that names the cores, and the other fields are read", (t) => {
  for (const [system, cores] of [["different capacities", "the capacities 446 and 1024 of cpu_capacity"], ["atom cores", "the cores of devices/cpu_atom"]]) {
    const { proc, sys } = roots(t, system);
    assert.throws(() => processes({ performanceCpuSeconds: true }, { proc, sys }), { message:
      `performanceCpuSeconds is not readable on a processor with cores of different kinds (${cores} of ${sys}): `
      + "procfs gives the CPU time of a process without the cores that ran it" });
    const row = rowOf(processes({ footprintBytes: true, runnableSeconds: true }, { proc, sys }), 4101);
    assert.deepEqual([row.footprintBytes, row.runnableSeconds], [(51200 + 1024) * 1024, 3.5], system);
  }
});

test("a kernel without smaps_rollup or schedstat and a smaps_rollup without its lines are errors that name the file", (t) => {
  const without = (path) => (files) => { delete files[path]; return files; };
  let { proc, sys } = roots(t, "equal capacities", without("self/smaps_rollup"));
  assert.throws(() => processes({ footprintBytes: true }, { proc, sys }),
    { message: `the footprint is not readable: ${proc}/self/smaps_rollup does not exist, so the kernel gives no smaps_rollup` });
  ({ proc, sys } = roots(t, "equal capacities", without("self/schedstat")));
  assert.throws(() => processes({ runnableSeconds: true }, { proc, sys }),
    { message: `the runnable time is not readable: ${proc}/self/schedstat does not exist, so the kernel gives no schedstat` });
  ({ proc, sys } = roots(t, "equal capacities", (files) => ({ ...files, "4101/smaps_rollup": "Rss: 65536 kB\nSwap: 1024 kB\n" })));
  assert.throws(() => processes({ footprintBytes: true }, { proc, sys }), { message: `${proc}/4101/smaps_rollup holds no Anonymous line` });
  ({ proc, sys } = roots(t, "equal capacities", (files) => ({ ...files, "4101/task/4102/schedstat": "100000000\n" })));
  assert.throws(() => processes({ runnableSeconds: true }, { proc, sys }),
    { message: `${proc}/4101/task/4102/schedstat holds "100000000\\n", not the run time, the wait and the time slices` });
  ({ proc, sys } = roots(t, "equal capacities", (files) => ({ ...files, "4101/status": "Name:\tsok\nVmRSS:\t65536 kB\n" })));
  assert.throws(() => processes({ peakFootprintBytes: true }, { proc, sys }), { message: `${proc}/4101/status holds VmRSS and no VmHWM line` });
});
