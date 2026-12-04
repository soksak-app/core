// Reads the process table of Linux from procfs (proc(5)), so no check starts a process tool to read it
// (docs/spec/verification.md#process-table). The memory of a process comes from /proc/<pid>/smaps_rollup and /proc/<pid>/status, its
// CPU time from /proc/<pid>/stat, the wait of each thread for a CPU from /proc/<pid>/task/<tid>/schedstat, and the kinds of the cores
// of the processor from sysfs.
import { existsSync, readFileSync, readdirSync, readlinkSync } from "node:fs";

// The clock ticks of the CPU times of /proc/<pid>/stat. USER_HZ is 100 on every architecture that Linux supports for user space.
const USER_HZ = 100;

/** The contents of a file of /proc/<pid>, or null when the process ended or the file is not readable by this user. */
function read(path, reader = readFileSync) {
  try {
    return reader(path, "utf8");
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "ESRCH" || error.code === "EACCES") return null;
    throw error;
  }
}

/** The fields of /proc/<pid>/stat after the name, which is in parentheses and may hold spaces and parentheses. */
function statFields(stat) {
  const close = stat.lastIndexOf(")");
  return { name: stat.slice(stat.indexOf("(") + 1, close), fields: stat.slice(close + 2).split(" ") };
}

/** The kilobytes of the line `name` of a procfs file that lists sizes as `<name>: <n> kB`, or undefined when the file has no such line. */
function kilobytes(text, name) {
  const line = new RegExp(`^${name}:\\s+(\\d+) kB$`, "m").exec(text);
  return line === null ? undefined : Number(line[1]);
}

/** Requires that the kernel gives the procfs file `file` of a process, which `${proc}/self/${file}` shows; `figure` names the field. */
function requireProcFile(proc, file, figure) {
  if (!existsSync(`${proc}/self/${file}`)) throw new Error(`${figure} is not readable: ${proc}/self/${file} does not exist, so the kernel gives no ${file}`);
}

/**
 * The bytes of the footprint of the process of `folder`: the anonymous memory and the swap of smaps_rollup, or null when the process
 * has no address space (a kernel thread), ended, or is not readable by this user.
 */
function footprintOf(folder) {
  const path = `${folder}/smaps_rollup`;
  const rollup = read(path);
  if (rollup === null || rollup === "") return null;
  const anonymous = kilobytes(rollup, "Anonymous");
  if (anonymous === undefined) throw new Error(`${path} holds no Anonymous line`);
  const swap = kilobytes(rollup, "Swap");
  if (swap === undefined) throw new Error(`${path} holds no Swap line`);
  return (anonymous + swap) * 1024;
}

/**
 * The seconds that the live threads of the process of `folder` waited for a CPU, the second figure of each schedstat in nanoseconds, or
 * null when the process ended. A thread that ends while its folder is read is left out.
 */
function waitOf(folder) {
  let threads;
  try {
    threads = readdirSync(`${folder}/task`);
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "ESRCH") return null;
    throw error;
  }
  let nanoseconds = 0;
  for (const thread of threads) {
    const path = `${folder}/task/${thread}/schedstat`;
    const schedstat = read(path);
    if (schedstat === null) continue;
    const figures = /^(\d+) (\d+) (\d+)\n$/.exec(schedstat);
    if (figures === null) throw new Error(`${path} holds ${JSON.stringify(schedstat)}, not the run time, the wait and the time slices`);
    nanoseconds += Number(figures[2]);
  }
  return nanoseconds / 1e9;
}

/** The numbers of the CPUs of the folder `cpus` of sysfs (`cpu<N>`). */
const cpuFolders = (cpus) => readdirSync(cpus).filter((entry) => /^cpu\d+$/.test(entry));

/**
 * Requires that every core of the processor is of one kind, so that every CPU time of a process is time on a performance core. The
 * scheduler gives each CPU a capacity in cpu_capacity (the same for every CPU, or no file, on a processor of one kind), and the kernel
 * adds the performance-monitoring folders devices/cpu_core and devices/cpu_atom on an Intel processor with cores of two kinds.
 */
function requireOneCoreKind(sys) {
  const cpus = `${sys}/devices/system/cpu`;
  const capacities = new Set();
  for (const cpu of cpuFolders(cpus)) {
    const capacity = read(`${cpus}/${cpu}/cpu_capacity`);
    if (capacity !== null) capacities.add(Number(capacity.trim()));
  }
  let kinds = null;
  if (capacities.size > 1) kinds = `the capacities ${[...capacities].sort((a, b) => a - b).join(" and ")} of cpu_capacity`;
  else if (existsSync(`${sys}/devices/cpu_atom`)) kinds = "the cores of devices/cpu_atom";
  if (kinds !== null) {
    throw new Error(`performanceCpuSeconds is not readable on a processor with cores of different kinds (${kinds} of ${sys}): `
      + "procfs gives the CPU time of a process without the cores that ran it");
  }
}

/**
 * The processes of the system: `{pid, ppid, pgid, state, name}` with `state` `running`, `exiting` (X, dead) or `zombie` (Z), and with
 * `command` (the arguments joined by spaces), `executable` (the path that the process executes, or null), `residentKb`, `cpuSeconds`,
 * `footprintBytes` (the anonymous memory and the swap of the process), `peakFootprintBytes` (the peak of its resident set),
 * `runnableSeconds` (its CPU time and the wait of its live threads for a CPU, so the wait is `runnableSeconds` minus `cpuSeconds`) and
 * `performanceCpuSeconds` (its CPU time on a processor whose cores are of one kind) when `fields` names them. A value that the system
 * does not give to this user, or of a process without an address space, is absent from its row, a zombie has none of the last four,
 * and a process that ends while the table is read is left out. `proc` and `sys` are the folders of procfs and sysfs.
 */
export function processes(fields = {}, { proc = "/proc", sys = "/sys" } = {}) {
  if (fields.footprintBytes) requireProcFile(proc, "smaps_rollup", "the footprint");
  if (fields.runnableSeconds) requireProcFile(proc, "schedstat", "the runnable time");
  if (fields.performanceCpuSeconds) requireOneCoreKind(sys);
  const rows = [];
  for (const entry of readdirSync(proc)) {
    if (!/^\d+$/.test(entry)) continue;
    const folder = `${proc}/${entry}`;
    const stat = read(`${folder}/stat`);
    if (stat === null) continue;
    const { name, fields: parts } = statFields(stat);
    // proc(5): state, ppid, pgrp, ..., utime (14), stime (15) counted from the state as field 3.
    const row = {
      pid: Number(entry),
      ppid: Number(parts[1]),
      pgid: Number(parts[2]),
      state: parts[0] === "Z" ? "zombie" : parts[0] === "X" ? "exiting" : "running",
      name,
    };
    if (fields.command) {
      const line = read(`${folder}/cmdline`);
      if (line === null) continue;
      row.command = line === "" ? `[${name}]` : line.replace(/\0$/, "").split("\0").join(" ");
    }
    if (fields.executable) row.executable = read(`${folder}/exe`, (path) => readlinkSync(path));
    const status = fields.residentKb || (fields.peakFootprintBytes && row.state !== "zombie") ? read(`${folder}/status`) : null;
    if (fields.residentKb && status !== null) {
      const resident = kilobytes(status, "VmRSS");
      if (resident !== undefined) row.residentKb = resident;
    }
    const cpuSeconds = (Number(parts[11]) + Number(parts[12])) / USER_HZ;
    if (fields.cpuSeconds) row.cpuSeconds = cpuSeconds;
    if (row.state !== "zombie") {
      if (fields.footprintBytes) {
        const footprint = footprintOf(folder);
        if (footprint !== null) row.footprintBytes = footprint;
      }
      // A kernel thread has no Vm lines in its status; a process with an address space has VmRSS and VmHWM.
      if (fields.peakFootprintBytes && status !== null && kilobytes(status, "VmRSS") !== undefined) {
        const peak = kilobytes(status, "VmHWM");
        if (peak === undefined) throw new Error(`${folder}/status holds VmRSS and no VmHWM line`);
        row.peakFootprintBytes = peak * 1024;
      }
      if (fields.runnableSeconds) {
        const wait = waitOf(folder);
        if (wait !== null) row.runnableSeconds = cpuSeconds + wait;
      }
      if (fields.performanceCpuSeconds) row.performanceCpuSeconds = cpuSeconds;
    }
    rows.push(row);
  }
  return rows;
}

/** The working directory of pid, or null when the process ended. */
export function workingDirectory(pid) {
  return read(`/proc/${pid}/cwd`, (path) => readlinkSync(path));
}
