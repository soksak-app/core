// Reads the process table of Linux from procfs (proc(5)), so no check starts a process tool to read it
// (docs/spec/verification.md#process-table). The memory of a process comes from /proc/<pid>/smaps_rollup and /proc/<pid>/status, its
// CPU time from /proc/<pid>/stat and the wait of each thread for a CPU from /proc/<pid>/task/<tid>/schedstat. The CPU time on the
// performance cores is counted through perf events (perf_event_open(2)), because the kernel keeps no CPU time of a task by the CPU that
// ran it; koffi opens them through syscall(2) of libc, because glibc has no wrapper of the system call and no maintained npm package
// opens perf events (cpu-perf-counters, the one package for perf_event_open, had its last release in 2021). sysfs names the
// performance CPUs.
import { closeSync, existsSync, readFileSync, readSync, readdirSync, readlinkSync, statSync } from "node:fs";
import { createRequire } from "node:module";

// The clock ticks of the CPU times of /proc/<pid>/stat. USER_HZ is 100 on every architecture that Linux supports for user space.
const USER_HZ = 100;

/** The fields of a usage sample (platform.mjs usageFields): the resident size and the CPU time; procfs gives no footprint. */
export const USAGE_FIELDS = Object.freeze({ residentKb: true, cpuSeconds: true });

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

/**
 * The processes of the system: `{pid, ppid, pgid, state, name}` with `state` `running`, `exiting` (X, dead) or `zombie` (Z), and with
 * `command` (the arguments joined by spaces), `executable` (the path that the process executes, or null), `residentKb`, `cpuSeconds`,
 * `footprintBytes` (the anonymous memory and the swap of the process), `peakFootprintBytes` (the peak of its resident set),
 * and `runnableSeconds` (its CPU time and the wait of its live threads for a CPU, so the wait is `runnableSeconds` minus `cpuSeconds`)
 * when `fields` names them. A value that the system does not give to this user, or of a process without an address space, is absent
 * from its row, a zombie has none of the last three, and a process that ends while the table is read is left out. `proc` is the folder
 * of procfs.
 */
export function processes(fields = {}, { proc = "/proc" } = {}) {
  if (fields.footprintBytes) requireProcFile(proc, "smaps_rollup", "the footprint");
  if (fields.runnableSeconds) requireProcFile(proc, "schedstat", "the runnable time");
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
    }
    rows.push(row);
  }
  return rows;
}

/** The working directory of pid, or null when the process ended. */
export function workingDirectory(pid) {
  return read(`/proc/${pid}/cwd`, (path) => readlinkSync(path));
}

/**
 * koffi and the syscall function of libc, loaded at the first opening of an event: the module reads procfs without them, and its
 * import on another system, such as the platform selector that a test imports as Linux, loads no library of Linux.
 */
let native = null;
function libc() {
  if (native === null) {
    const koffi = createRequire(import.meta.url)("koffi");
    native = { koffi, syscall: koffi.load("libc.so.6").func("long syscall(long number, ...)") };
  }
  return native;
}
// asm/unistd.h: the number of perf_event_open on each architecture of Node that Linux runs.
const PERF_EVENT_OPEN = new Map([["x64", 298], ["arm64", 241]]);
// linux/perf_event.h: struct perf_event_attr of PERF_ATTR_SIZE_VER0, the offsets of the written fields and the bits of its flags.
const ATTR_SIZE = 64;
const ATTR = { type: 0, size: 4, config: 8, flags: 40 };
const PERF_TYPE_SOFTWARE = 1;
const PERF_COUNT_SW_TASK_CLOCK = 1n;
const INHERIT = 1n << 1n;
const EXCLUDE_KERNEL = 1n << 5n;
const EXCLUDE_HV = 1n << 6n;
const INHERIT_THREAD = 1n << 35n;
const PERF_FLAG_FD_CLOEXEC = 8;
const EPERM = 1;
const ESRCH = 3;
const EACCES = 13;
// A process whose threads differ after this many openings of its events is an error, so a process that starts threads without end
// does not hold the count.
const OPENINGS = 100;

/** The CPUs of a CPU list of sysfs such as `0-3,8-11`. */
function cpuList(path) {
  const text = readFileSync(path, "utf8").trim();
  return text.split(",").flatMap((range) => {
    const bounds = /^(\d+)(?:-(\d+))?$/.exec(range);
    if (bounds === null) throw new Error(`${path} holds ${JSON.stringify(text)}, not a list of CPUs`);
    const [first, last] = [Number(bounds[1]), Number(bounds[2] ?? bounds[1])];
    return Array.from({ length: last - first + 1 }, (_, index) => first + index);
  });
}

/**
 * The performance CPUs of the processor of `sys`, or null when its cores are of one kind: the CPUs of the PMU cpu_core of a hybrid
 * Intel processor, or else the CPUs of the highest cpu_capacity when the capacities differ.
 */
function performanceCpus(sys) {
  if (existsSync(`${sys}/devices/cpu_core/cpus`)) return cpuList(`${sys}/devices/cpu_core/cpus`);
  const cpus = `${sys}/devices/system/cpu`;
  const capacities = new Map();
  for (const cpu of readdirSync(cpus).filter((entry) => /^cpu\d+$/.test(entry))) {
    const capacity = read(`${cpus}/${cpu}/cpu_capacity`);
    if (capacity !== null) capacities.set(Number(cpu.slice(3)), Number(capacity.trim()));
  }
  if (new Set(capacities.values()).size < 2) return null;
  const highest = Math.max(...capacities.values());
  return [...capacities].filter(([, capacity]) => capacity === highest).map(([cpu]) => cpu).sort((a, b) => a - b);
}

/** The descriptor of a task-clock event of the thread tid on `cpu` (-1 for every CPU), or the errno of its refusal. */
function openTaskClock(tid, cpu) {
  const number = PERF_EVENT_OPEN.get(process.arch);
  if (number === undefined) throw new Error(`perf_event_open has no system call number for the architecture ${process.arch}`);
  const attr = Buffer.alloc(ATTR_SIZE);
  attr.writeUInt32LE(PERF_TYPE_SOFTWARE, ATTR.type);
  attr.writeUInt32LE(ATTR_SIZE, ATTR.size);
  attr.writeBigUInt64LE(PERF_COUNT_SW_TASK_CLOCK, ATTR.config);
  attr.writeBigUInt64LE(INHERIT | INHERIT_THREAD | EXCLUDE_KERNEL | EXCLUDE_HV, ATTR.flags);
  const { koffi, syscall } = libc();
  const fd = syscall(number, "uint8_t *", attr, "int", tid, "int", cpu, "int", -1, "unsigned long", PERF_FLAG_FD_CLOEXEC);
  return fd >= 0 ? { fd: Number(fd) } : { errno: koffi.errno() };
}

/** The threads of the process pid, or null when it ended. */
function threadsOf(pid) {
  try {
    return readdirSync(`/proc/${pid}/task`).sort();
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "ESRCH") return null;
    throw error;
  }
}

/** Whether the process pid belongs to the user of this process, or null when it ended. */
function ownProcess(pid) {
  try {
    return statSync(`/proc/${pid}`).uid === process.geteuid();
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

/**
 * The descriptors of the task-clock events of each thread of the process pid on each CPU of `cpus`, or null when the process ended
 * or belongs to another user, whose threads the kernel does not let this user count.
 */
function openProcess(pid, cpus) {
  for (let opening = 0; opening < OPENINGS; opening += 1) {
    const threads = threadsOf(pid);
    if (threads === null) return null;
    const fds = [];
    let refusal = null;
    for (const tid of threads) {
      for (const cpu of cpus) {
        const opened = openTaskClock(Number(tid), cpu);
        if (opened.fd === undefined) {
          refusal = opened.errno;
          break;
        }
        fds.push(opened.fd);
      }
      if (refusal !== null) break;
    }
    if (refusal === null && threadsOf(pid)?.join(" ") === threads.join(" ")) return fds;
    for (const fd of fds) closeSync(fd);
    // A thread that started or ended between the reads of the threads, or that ended before its event opened (ESRCH), makes the
    // threads read again.
    if (refusal === null || refusal === ESRCH) continue;
    if (refusal !== EACCES && refusal !== EPERM) throw new Error(`perf_event_open of a thread of pid ${pid} failed (errno ${refusal})`);
    const own = ownProcess(pid);
    if (!own) return null;
    const paranoid = readFileSync("/proc/sys/kernel/perf_event_paranoid", "utf8").trim();
    throw new Error(`perf_event_open of a thread of pid ${pid} of this user failed (errno ${refusal}): kernel.perf_event_paranoid is `
      + `${paranoid}, and a count without CAP_PERFMON needs 2 or less`);
  }
  throw new Error(`the threads of pid ${pid} differed after each of ${OPENINGS} openings of their perf events`);
}

/** Whether the process pid lives: it has a stat and is no zombie. */
function lives(pid) {
  const stat = read(`/proc/${pid}/stat`);
  return stat !== null && !["Z", "X"].includes(statFields(stat).fields[0]);
}

/**
 * Starts a count of the CPU time on the performance cores of the processes `pids`: a task-clock perf event for each thread and each
 * performance CPU, which counts the thread from its opening and the threads that it starts later. `read()` gives a Map from each pid
 * that lives and that this user may count to the seconds that its threads ran on a performance core since the start, and `close()`
 * closes the events. `sys` is the folder of sysfs.
 */
export function countPerformanceCpuTime(pids, { sys = "/sys" } = {}) {
  const cpus = performanceCpus(sys) ?? [-1];
  const counted = new Map();
  try {
    for (const pid of pids) {
      const fds = openProcess(pid, cpus);
      if (fds !== null) counted.set(pid, fds);
    }
  } catch (error) {
    for (const fds of counted.values()) for (const fd of fds) closeSync(fd);
    throw error;
  }
  let closed = false;
  return {
    read() {
      if (closed) throw new Error("the count of the CPU time on the performance cores is closed");
      const seconds = new Map();
      const value = Buffer.alloc(8);
      for (const [pid, fds] of counted) {
        if (!lives(pid)) continue;
        let nanoseconds = 0n;
        for (const fd of fds) {
          const length = readSync(fd, value, 0, 8, null);
          if (length !== 8) throw new Error(`the perf event of pid ${pid} gave ${length} of 8 bytes`);
          nanoseconds += value.readBigUInt64LE();
        }
        seconds.set(pid, Number(nanoseconds) / 1e9);
      }
      return seconds;
    },
    close() {
      if (closed) return;
      closed = true;
      for (const fds of counted.values()) for (const fd of fds) closeSync(fd);
    },
  };
}
