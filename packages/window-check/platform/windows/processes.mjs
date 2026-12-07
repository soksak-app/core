// Reads the process table of Windows through the system libraries kernel32, ntdll and shell32, so no check starts a process tool such
// as tasklist to read it (docs/spec/verification.md#process-table). Node has no process table interface, so koffi calls the C functions
// of the system: CreateToolhelp32Snapshot with Process32FirstW and Process32NextW for the table, NtQueryInformationProcess
// ProcessCommandLineInformation for the command line, which CommandLineToArgvW splits into its arguments, QueryFullProcessImageNameW
// for the executable, K32GetProcessMemoryInfo for the working set, the private commit and its peak, GetProcessTimes for the CPU time,
// GetSystemCpuSetInformation for the efficiency classes of the cores, and NtQueryInformationProcess ProcessBasicInformation with
// ReadProcessMemory of the process environment block for the working directory. The structure offsets are those of tlhelp32.h,
// psapi.h, winnt.h and winternl.h of the Windows SDK for 64-bit processes.
import koffi from "koffi";
import { jobGroups } from "./process-group.mjs";

/** The fields of a usage sample (platform.mjs usageFields): the working set and the CPU time; the footprint of macOS has no peer here. */
export const USAGE_FIELDS = Object.freeze({ residentKb: true, cpuSeconds: true });

const kernel32 = koffi.load("kernel32.dll");
const ntdll = koffi.load("ntdll.dll");
const shell32 = koffi.load("shell32.dll");
const GetLastError = kernel32.func("uint32_t __stdcall GetLastError()");
const CloseHandle = kernel32.func("int __stdcall CloseHandle(intptr_t handle)");
const CreateToolhelp32Snapshot = kernel32.func("intptr_t __stdcall CreateToolhelp32Snapshot(uint32_t flags, uint32_t pid)");
const Process32FirstW = kernel32.func("int __stdcall Process32FirstW(intptr_t snapshot, _Inout_ uint8_t *entry)");
const Process32NextW = kernel32.func("int __stdcall Process32NextW(intptr_t snapshot, _Inout_ uint8_t *entry)");
const OpenProcess = kernel32.func("intptr_t __stdcall OpenProcess(uint32_t access, int inherit, uint32_t pid)");
const GetExitCodeProcess = kernel32.func("int __stdcall GetExitCodeProcess(intptr_t process, _Out_ uint32_t *code)");
const QueryFullProcessImageNameW = kernel32.func("int __stdcall QueryFullProcessImageNameW(intptr_t process, uint32_t flags, _Out_ uint8_t *name, _Inout_ uint32_t *size)");
const GetProcessMemoryInfo = kernel32.func("int __stdcall K32GetProcessMemoryInfo(intptr_t process, _Out_ uint8_t *counters, uint32_t size)");
const GetProcessTimes = kernel32.func("int __stdcall GetProcessTimes(intptr_t process, _Out_ uint8_t *creation, _Out_ uint8_t *exit, _Out_ uint8_t *kernel, _Out_ uint8_t *user)");
const GetSystemCpuSetInformation = kernel32.func("int __stdcall GetSystemCpuSetInformation(_Out_ uint8_t *information, uint32_t length, _Out_ uint32_t *returned, intptr_t process, uint32_t flags)");
const ReadProcessMemory = kernel32.func("int __stdcall ReadProcessMemory(intptr_t process, uintptr_t address, _Out_ uint8_t *buffer, uintptr_t size, _Out_ uintptr_t *read)");
const LocalFree = kernel32.func("void * __stdcall LocalFree(void *memory)");
// NtQueryInformationProcess writes a command line that points into its own buffer, so that read takes memory of koffi whose address
// stays; the fixed structures are read into a buffer of Node.
const NtQueryInformationProcess = ntdll.func("int32_t __stdcall NtQueryInformationProcess(intptr_t process, int32_t information, void *buffer, uint32_t length, _Out_ uint32_t *returned)");
const NtQueryInformationProcessInto = ntdll.func("int32_t __stdcall NtQueryInformationProcess(intptr_t process, int32_t information, _Out_ uint8_t *buffer, uint32_t length, _Out_ uint32_t *returned)");
const CommandLineToArgvW = shell32.func("void * __stdcall CommandLineToArgvW(str16 line, _Out_ int *count)");

// winternl.h: UNICODE_STRING.
const UNICODE_STRING = koffi.struct("UNICODE_STRING", { Length: "uint16_t", MaximumLength: "uint16_t", Buffer: "void *" });

// tlhelp32.h: TH32CS_SNAPPROCESS and PROCESSENTRY32W, with the offsets of the read fields.
const TH32CS_SNAPPROCESS = 0x2;
const INVALID_HANDLE = -1;
const ENTRY_SIZE = 568;
const ENTRY = { pid: 8, ppid: 32, exeFile: 44 };
const EXE_FILE_BYTES = 520;
// winnt.h: the access rights of a process.
const PROCESS_QUERY_INFORMATION = 0x400;
const PROCESS_VM_READ = 0x10;
const PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
// winerror.h and ntstatus.h.
const ERROR_ACCESS_DENIED = 5;
const ERROR_INVALID_PARAMETER = 87;
const ERROR_NO_MORE_FILES = 18;
const ERROR_INSUFFICIENT_BUFFER = 122;
const STATUS_INFO_LENGTH_MISMATCH = 0xc0000004 | 0;
// minwinbase.h: STILL_ACTIVE, the exit code of a process that runs.
const STILL_ACTIVE = 259;
// psapi.h: PROCESS_MEMORY_COUNTERS_EX and the offsets of WorkingSetSize, PeakPagefileUsage and PrivateUsage.
const COUNTERS_SIZE = 80;
const COUNTERS = { workingSet: 16, peakPrivate: 64, private: 72 };
// winternl.h: PROCESSINFOCLASS, PROCESS_BASIC_INFORMATION.PebBaseAddress, PEB.ProcessParameters and
// RTL_USER_PROCESS_PARAMETERS.CurrentDirectory.DosPath, whose layout ntdll keeps for 64-bit processes.
const ProcessBasicInformation = 0;
const ProcessWow64Information = 26;
const ProcessCommandLineInformation = 60;
const BASIC_SIZE = 48;
const PEB_BASE = 8;
const PEB_PARAMETERS = 0x20;
const PARAMETERS_DIRECTORY = 0x38;
// winnt.h: SYSTEM_CPU_SET_INFORMATION, its Size and the EfficiencyClass of its CpuSet.
const CPU_SET = { size: 0, efficiencyClass: 18 };
// The CPU times of GetProcessTimes count 100-nanosecond intervals.
const TICKS_PER_SECOND = 1e7;

/** The text of the UTF-16 bytes from `start`, up to the first NUL within `length` bytes. */
function wide(bytes, start, length) {
  const text = Buffer.from(bytes.buffer, bytes.byteOffset + start, length).toString("utf16le");
  const end = text.indexOf("\0");
  return end < 0 ? text : text.slice(0, end);
}

/** The PROCESSENTRY32W records of every process of the system, read from one snapshot. */
function allProcesses() {
  const snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
  if (snapshot === INVALID_HANDLE) throw new Error(`CreateToolhelp32Snapshot failed (error ${GetLastError()})`);
  try {
    const entries = [];
    const entry = new Uint8Array(ENTRY_SIZE);
    new DataView(entry.buffer).setUint32(0, ENTRY_SIZE, true);
    let more = Process32FirstW(snapshot, entry);
    while (more !== 0) {
      entries.push(entry.slice());
      more = Process32NextW(snapshot, entry);
    }
    const error = GetLastError();
    if (error !== ERROR_NO_MORE_FILES) throw new Error(`Process32NextW failed (error ${error})`);
    return entries;
  } finally {
    CloseHandle(snapshot);
  }
}

// The answers of withProcess for a process that it does not open: one that ended since the table was read, and one that the system
// does not open for this user, such as a protected process or a process of another user.
const ENDED = Symbol("ended");
const DENIED = Symbol("denied");

/** What `use` reads from a handle of pid with `access`, closed after it, or ENDED or DENIED for a process that it does not open. */
function withProcess(pid, access, use) {
  const handle = OpenProcess(access, 0, pid);
  if (handle === 0) {
    const error = GetLastError();
    if (error === ERROR_INVALID_PARAMETER) return ENDED;
    if (error === ERROR_ACCESS_DENIED) return DENIED;
    throw new Error(`OpenProcess(${pid}) failed (error ${error})`);
  }
  try {
    // A process that ended is still opened while a handle of another process holds it, and it answers its exit code.
    const code = [0];
    if (GetExitCodeProcess(handle, code) === 0) throw new Error(`GetExitCodeProcess(${pid}) failed (error ${GetLastError()})`);
    return code[0] === STILL_ACTIVE ? use(handle) : ENDED;
  } finally {
    CloseHandle(handle);
  }
}

/**
 * The command line of the process of `handle`, or null when the system gives none to this user: a protected process and a process
 * without a user address space, such as System or Registry, answer no command line, as darwin answers no arguments for a system process.
 */
function commandLineOf(handle) {
  const length = [0];
  if (NtQueryInformationProcess(handle, ProcessCommandLineInformation, null, 0, length) !== STATUS_INFO_LENGTH_MISMATCH) return null;
  const memory = koffi.alloc("uint8_t", length[0]);
  try {
    if (NtQueryInformationProcess(handle, ProcessCommandLineInformation, memory, length[0], length) !== 0) return null;
    const line = koffi.decode(memory, UNICODE_STRING);
    return line.Length === 0 ? null : koffi.decode(line.Buffer, "char16_t", line.Length / 2);
  } finally {
    koffi.free(memory);
  }
}

/**
 * The arguments of a command line joined by spaces, as the other systems give the command: CommandLineToArgvW splits the line by
 * the rules of the C runtime by which Node and the hosts quote their arguments, so a path with spaces is one argument without quotes.
 */
function argumentsOf(line, pid) {
  const count = [0];
  const list = CommandLineToArgvW(line, count);
  if (list === null) throw new Error(`CommandLineToArgvW of the command line of ${pid} failed (error ${GetLastError()})`);
  try {
    return koffi.decode(list, koffi.array("str16", count[0])).join(" ");
  } finally {
    LocalFree(list);
  }
}

/** The path of the executable of the process of `handle`, or null for a process without an executable file, such as Registry. */
function executableOf(handle) {
  const name = new Uint8Array(2 * 32768);
  const size = [32768];
  return QueryFullProcessImageNameW(handle, 0, name, size) === 0 ? null : wide(name, 0, size[0] * 2);
}

/** The PROCESS_MEMORY_COUNTERS_EX of the process of `handle`, or null when the system does not give it to this user. */
function countersOf(handle, pid) {
  const counters = new Uint8Array(COUNTERS_SIZE);
  if (GetProcessMemoryInfo(handle, counters, COUNTERS_SIZE) === 0) {
    const error = GetLastError();
    if (error === ERROR_ACCESS_DENIED) return null;
    throw new Error(`K32GetProcessMemoryInfo(${pid}) failed (error ${error})`);
  }
  const view = new DataView(counters.buffer);
  const figure = (offset) => Number(view.getBigUint64(offset, true));
  return { workingSet: figure(COUNTERS.workingSet), private: figure(COUNTERS.private), peakPrivate: figure(COUNTERS.peakPrivate) };
}

/** The user and kernel CPU time of the process of `handle` in seconds, or null when the system does not give it to this user. */
function cpuSecondsOf(handle, pid) {
  const times = Array.from({ length: 4 }, () => new Uint8Array(8));
  if (GetProcessTimes(handle, ...times) === 0) {
    const error = GetLastError();
    if (error === ERROR_ACCESS_DENIED) return null;
    throw new Error(`GetProcessTimes(${pid}) failed (error ${error})`);
  }
  const ticks = (bytes) => new DataView(bytes.buffer).getBigUint64(0, true);
  return Number(ticks(times[2]) + ticks(times[3])) / TICKS_PER_SECOND;
}

/**
 * Requires that every core of the processor is of one kind, so that every CPU time of a process is time on a performance core. The
 * system gives each CPU set an efficiency class, the same for every set on a processor whose cores are of one kind.
 */
function requireOneCoreKind() {
  const length = [0];
  if (GetSystemCpuSetInformation(null, 0, length, 0, 0) === 0) {
    const error = GetLastError();
    if (error !== ERROR_INSUFFICIENT_BUFFER) throw new Error(`GetSystemCpuSetInformation failed (error ${error})`);
  }
  const information = new Uint8Array(length[0]);
  if (GetSystemCpuSetInformation(information, length[0], length, 0, 0) === 0) {
    throw new Error(`GetSystemCpuSetInformation failed (error ${GetLastError()})`);
  }
  const view = new DataView(information.buffer);
  const classes = new Set();
  for (let offset = 0; offset < length[0]; offset += view.getUint32(offset + CPU_SET.size, true)) {
    classes.add(information[offset + CPU_SET.efficiencyClass]);
  }
  if (classes.size > 1) {
    throw new Error(`the CPU time on the performance cores is not countable on a processor with cores of different kinds (the efficiency classes ${[...classes].sort((a, b) => a - b).join(" and ")} of GetSystemCpuSetInformation): `
      + "Windows gives the CPU time of a process without the cores that ran it");
  }
}

/** Reads the fields that need a handle of the process into row; ENDED or DENIED when the process is not opened. */
function readHandleFields(row, fields) {
  return withProcess(row.pid, PROCESS_QUERY_LIMITED_INFORMATION, (handle) => {
    if (fields.executable) row.executable = executableOf(handle);
    if (fields.residentKb || fields.footprintBytes || fields.peakFootprintBytes) {
      const counters = countersOf(handle, row.pid);
      if (counters !== null) {
        if (fields.residentKb) row.residentKb = Math.floor(counters.workingSet / 1024);
        if (fields.footprintBytes) row.footprintBytes = counters.private;
        if (fields.peakFootprintBytes) row.peakFootprintBytes = counters.peakPrivate;
      }
    }
    if (fields.cpuSeconds) {
      const seconds = cpuSecondsOf(handle, row.pid);
      if (seconds !== null) row.cpuSeconds = seconds;
    }
    if (fields.command) {
      const line = commandLineOf(handle);
      row.command = line === null ? `(${row.name})` : argumentsOf(line, row.pid);
    }
    return row;
  });
}

/**
 * The processes of the system: `{pid, ppid, pgid, state, name}` with `pgid` the leader of the job that joinProcessGroup of
 * process-group.mjs made for the group of the process, or null for a process of no such job, because Windows has no process groups,
 * `state` `running`, because the snapshot lists no process that ended, and `name` the file name of its executable, and with
 * `command` (the arguments joined by spaces), `executable` (the path that the process executes, or null), `residentKb` (its working
 * set), `cpuSeconds`, `footprintBytes` (its private commit) and `peakFootprintBytes` (the peak of its private commit) when `fields`
 * names them. Windows gives no time that
 * the threads of a process waited for a CPU, so a read of `runnableSeconds` is an error. A value that the system does not give to this
 * user, such as a figure of a protected process, is absent from its row; such a process has its name in parentheses as its command and
 * a null executable. A process that ends while the table is read is left out.
 */
export function processes(fields = {}) {
  if (fields.runnableSeconds) {
    throw new Error("runnableSeconds is not readable on Windows: the system gives no time that the threads of a process waited for a CPU");
  }
  const handled = fields.command || fields.executable || fields.residentKb || fields.cpuSeconds || fields.footprintBytes
    || fields.peakFootprintBytes;
  const rows = [];
  const groups = jobGroups();
  for (const entry of allProcesses()) {
    const view = new DataView(entry.buffer);
    const pid = view.getUint32(ENTRY.pid, true);
    // The process 0 is the idle time of the processors, which the system lists as a process and which runs no program.
    if (pid === 0) continue;
    const row = { pid, ppid: view.getUint32(ENTRY.ppid, true), pgid: groups.get(pid) ?? null, state: "running", name: wide(entry, ENTRY.exeFile, EXE_FILE_BYTES) };
    // A process that ended while a handle holds it stays in the snapshot; its exit code tells that it ended, so each row is read
    // through a handle, also when no field asks for one.
    const read = handled ? readHandleFields(row, fields) : withProcess(pid, PROCESS_QUERY_LIMITED_INFORMATION, () => true);
    if (read === ENDED) continue;
    if (handled) {
      if (read === DENIED) {
        if (fields.command) row.command = `(${row.name})`;
        if (fields.executable) row.executable = null;
      }
    }
    rows.push(row);
  }
  return rows;
}

/** The CPU time of pid in seconds, or null when the process ended or the system does not open it for this user. */
function cpuSecondsOfPid(pid) {
  const seconds = withProcess(pid, PROCESS_QUERY_LIMITED_INFORMATION, (handle) => cpuSecondsOf(handle, pid));
  return seconds === ENDED || seconds === DENIED ? null : seconds;
}

/**
 * Starts a count of the CPU time on the performance cores of the processes `pids`: `read()` gives a Map from each pid that lives and
 * that this user may read to the difference of its CPU time from its CPU time at the start, and `close()` ends the count. Windows gives
 * the CPU time of a process without the cores that ran it, so the count requires a processor whose cores are of one kind, on which
 * every CPU time is time on a performance core, and fails on another.
 */
export function countPerformanceCpuTime(pids) {
  requireOneCoreKind();
  const start = new Map();
  for (const pid of pids) {
    const seconds = cpuSecondsOfPid(pid);
    if (seconds !== null) start.set(pid, seconds);
  }
  let closed = false;
  return {
    read() {
      if (closed) throw new Error("the count of the CPU time on the performance cores is closed");
      const counted = new Map();
      for (const [pid, from] of start) {
        const seconds = cpuSecondsOfPid(pid);
        if (seconds !== null) counted.set(pid, seconds - from);
      }
      return counted;
    },
    close() {
      closed = true;
    },
  };
}

/** The 64-bit value at `address` of the process of `handle`. */
function readAddress(handle, address, pid) {
  const bytes = new Uint8Array(8);
  if (ReadProcessMemory(handle, address, bytes, 8, [0]) === 0) throw new Error(`ReadProcessMemory(${pid}) failed (error ${GetLastError()})`);
  return Number(new DataView(bytes.buffer).getBigUint64(0, true));
}

/** The structure of `information` of the process of `handle` in `size` bytes. */
function queryProcess(handle, information, size, pid) {
  const bytes = new Uint8Array(size);
  const status = NtQueryInformationProcessInto(handle, information, bytes, size, [0]);
  if (status !== 0) throw new Error(`NtQueryInformationProcess(${pid}, ${information}) returned 0x${(status >>> 0).toString(16)}`);
  return new DataView(bytes.buffer);
}

/**
 * The working directory of pid, or null when the process ended or the system does not open it for this user, as darwin answers a
 * process of another user.
 */
export function workingDirectory(pid) {
  const directory = withProcess(pid, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, (handle) => {
    // A 32-bit process keeps its working directory in its 32-bit environment block, which this module does not read.
    if (queryProcess(handle, ProcessWow64Information, 8, pid).getBigUint64(0, true) !== 0n) {
      throw new Error(`the working directory of the 32-bit process ${pid} is not readable: its 32-bit environment block holds it`);
    }
    const environment = Number(queryProcess(handle, ProcessBasicInformation, BASIC_SIZE, pid).getBigUint64(PEB_BASE, true));
    const parameters = readAddress(handle, environment + PEB_PARAMETERS, pid);
    const dosPath = new Uint8Array(16);
    if (ReadProcessMemory(handle, parameters + PARAMETERS_DIRECTORY, dosPath, 16, [0]) === 0) {
      throw new Error(`ReadProcessMemory(${pid}) failed (error ${GetLastError()})`);
    }
    const fields = new DataView(dosPath.buffer);
    const length = fields.getUint16(0, true);
    const text = new Uint8Array(length);
    if (length > 0 && ReadProcessMemory(handle, Number(fields.getBigUint64(8, true)), text, length, [0]) === 0) {
      throw new Error(`ReadProcessMemory(${pid}) failed (error ${GetLastError()})`);
    }
    const path = wide(text, 0, length);
    // The process keeps its directory with a final separator, which a path of Node has only at the root of a drive.
    return /^[A-Za-z]:\\$/.test(path) ? path : path.replace(/\\$/, "");
  });
  return directory === ENDED || directory === DENIED ? null : directory;
}
