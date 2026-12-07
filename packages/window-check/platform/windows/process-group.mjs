// The process group of a test or a command on Windows, which has no process groups and no signals (docs/spec/verification.md#process-groups).
// The group is a job object: the system puts each process that a process of the job starts into the job, also one started with
// `detached: true`, and TerminateJobObject ends them all. joinProcessGroup assigns a started process to a new job that ends its processes
// when its last handle closes (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE), so a run that ends leaves no process of its tests behind. The job is
// named by the pid of its leader, which the process table gives as the pgid of each member (jobGroups). koffi calls the C functions of
// kernel32 and ntdll; the structure offsets are those of winnt.h of the Windows SDK for 64-bit processes.
import koffi from "koffi";

const kernel32 = koffi.load("kernel32.dll");
const ntdll = koffi.load("ntdll.dll");
const GetLastError = kernel32.func("uint32_t __stdcall GetLastError()");
const CloseHandle = kernel32.func("int __stdcall CloseHandle(intptr_t handle)");
const OpenProcess = kernel32.func("intptr_t __stdcall OpenProcess(uint32_t access, int inherit, uint32_t pid)");
const GetExitCodeProcess = kernel32.func("int __stdcall GetExitCodeProcess(intptr_t process, _Out_ uint32_t *code)");
const CreateJobObjectW = kernel32.func("intptr_t __stdcall CreateJobObjectW(void *attributes, void *name)");
const SetInformationJobObject = kernel32.func("int __stdcall SetInformationJobObject(intptr_t job, int32_t information, uint8_t *buffer, uint32_t length)");
const AssignProcessToJobObject = kernel32.func("int __stdcall AssignProcessToJobObject(intptr_t job, intptr_t process)");
const TerminateJobObject = kernel32.func("int __stdcall TerminateJobObject(intptr_t job, uint32_t code)");
const QueryInformationJobObject = kernel32.func("int __stdcall QueryInformationJobObject(intptr_t job, int32_t information, _Out_ uint8_t *buffer, uint32_t length, void *returned)");
const NtSuspendProcess = ntdll.func("int32_t __stdcall NtSuspendProcess(intptr_t process)");

// winnt.h: JOBOBJECTINFOCLASS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION with the LimitFlags of its basic limits, and
// JOBOBJECT_BASIC_PROCESS_ID_LIST: two numbers of 32 bits, the assigned processes and those in the list, then the list of ULONG_PTR.
const JobObjectBasicProcessIdList = 3;
const JobObjectExtendedLimitInformation = 9;
const EXTENDED_LIMIT_SIZE = 144;
const LIMIT_FLAGS = 16;
const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x2000;
const ID_LIST = { listed: 4, first: 8 };
// winnt.h: the access rights of a process.
const PROCESS_TERMINATE = 0x1;
const PROCESS_SET_QUOTA = 0x100;
const PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
const PROCESS_SUSPEND_RESUME = 0x800;
// winerror.h, and STILL_ACTIVE of minwinbase.h, the exit code of a process that runs.
const ERROR_INVALID_PARAMETER = 87;
const ERROR_MORE_DATA = 234;
const STILL_ACTIVE = 259;
// The exit code of a process that the end of its group ended, as the Go host ends a sidecar group.
const ENDED_CODE = 1;

/**
 * The kind of the group: a job object, whose members receive no signal. A signal that ends the group ends each member with an exit code,
 * and no member can handle or ignore it.
 */
export const groupKind = "job object";

/**
 * The spawn options that start a child for a group. The child starts without `detached`, so it shares the console of the run: a child
 * started detached has no console, and each console program that it starts then gets a console of its own, whose console host
 * (conhost.exe) the system starts in the job beside the processes of the test. The job, not a console process group, makes the group.
 */
export const groupStartOptions = {};

/** The job of each group by the pid of its leader. */
const jobs = new Map();

/** The error of a signal to a group without a process, as kill(2) answers it. */
const noGroup = (pgid) => Object.assign(new Error(`kill ESRCH: no process in group ${pgid}`), { code: "ESRCH", errno: -3, syscall: "kill" });

/** Runs `use` with a handle of pid with `access`, closed after it, or returns null when the process does not exist or has ended. */
function withProcess(pid, access, use) {
  const handle = OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
  if (handle === 0) {
    const error = GetLastError();
    if (error === ERROR_INVALID_PARAMETER) return null;
    throw new Error(`OpenProcess(${pid}) failed (error ${error})`);
  }
  try {
    const code = [0];
    if (GetExitCodeProcess(handle, code) === 0) throw new Error(`GetExitCodeProcess(${pid}) failed (error ${GetLastError()})`);
    return code[0] === STILL_ACTIVE ? use(handle) : null;
  } finally {
    CloseHandle(handle);
  }
}

/**
 * Makes the started process pid the leader of a new group: a job that ends its processes when its last handle closes. Node starts a
 * process without suspending it, so the caller joins it in the turn of the event loop of its start; a process that ended before has
 * nothing to join.
 */
export function joinProcessGroup(pid) {
  const job = CreateJobObjectW(null, null);
  if (job === 0) throw new Error(`CreateJobObjectW failed (error ${GetLastError()})`);
  let joined = false;
  try {
    const limits = new Uint8Array(EXTENDED_LIMIT_SIZE);
    new DataView(limits.buffer).setUint32(LIMIT_FLAGS, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, true);
    if (SetInformationJobObject(job, JobObjectExtendedLimitInformation, limits, EXTENDED_LIMIT_SIZE) === 0) {
      throw new Error(`SetInformationJobObject failed (error ${GetLastError()})`);
    }
    joined = withProcess(pid, PROCESS_SET_QUOTA | PROCESS_TERMINATE, (handle) => {
      if (AssignProcessToJobObject(job, handle) === 0) throw new Error(`AssignProcessToJobObject(${pid}) failed (error ${GetLastError()})`);
      return true;
    }) === true;
    if (joined) jobs.set(pid, job);
  } finally {
    if (!joined) CloseHandle(job);
  }
}

/** The pids of the processes of `job` that run. */
function jobMembers(job) {
  for (let size = 64; ; size *= 2) {
    const buffer = new Uint8Array(ID_LIST.first + 8 * size);
    if (QueryInformationJobObject(job, JobObjectBasicProcessIdList, buffer, buffer.length, null) === 0) {
      const error = GetLastError();
      if (error === ERROR_MORE_DATA) continue;
      throw new Error(`QueryInformationJobObject failed (error ${error})`);
    }
    const view = new DataView(buffer.buffer);
    const listed = view.getUint32(ID_LIST.listed, true);
    return Array.from({ length: listed }, (_, index) => Number(view.getBigUint64(ID_LIST.first + 8 * index, true)));
  }
}

/** The members of the group pgid that run; a job without a member is closed and forgotten, so its group no longer exists. */
function groupMembers(pgid) {
  const job = jobs.get(pgid);
  const members = jobMembers(job);
  if (members.length === 0) {
    jobs.delete(pgid);
    CloseHandle(job);
  }
  return members;
}

/** The leader of the group of each process of a group that this process made, by its pid. */
export function jobGroups() {
  const groups = new Map();
  for (const pgid of [...jobs.keys()]) for (const pid of groupMembers(pgid)) groups.set(pid, pgid);
  return groups;
}

/** Suspends the process pid, as SIGSTOP stops a process, and answers whether it ran; a process that ended has nothing to suspend. */
function suspend(pid) {
  return withProcess(pid, PROCESS_SUSPEND_RESUME, (handle) => {
    const status = NtSuspendProcess(handle);
    if (status !== 0) throw new Error(`NtSuspendProcess(${pid}) failed (status 0x${(status >>> 0).toString(16)})`);
    return true;
  }) === true;
}

/**
 * Sends `signal` to the group pgid by the rule of kill(-pgid, signal): 0 asks whether a member runs, SIGSTOP suspends every member, and
 * SIGTERM and SIGKILL end every member, because a child started with `detached: true` has no console and its processes have no windows,
 * so the system delivers no request to end to them. A group
 * without a process refuses each signal with ESRCH. A pid that leads no job of this process is a group of itself, as the Go host treats
 * a process that leads no job.
 */
export function signalProcessGroup(pgid, signal) {
  if (!jobs.has(pgid)) {
    if (signal === "SIGSTOP") {
      if (!suspend(pgid)) throw noGroup(pgid);
      return;
    }
    process.kill(pgid, signal);
    return;
  }
  const members = groupMembers(pgid);
  if (members.length === 0) throw noGroup(pgid);
  if (signal === 0) return;
  if (signal === "SIGSTOP") {
    for (const pid of members) suspend(pid);
    return;
  }
  if (signal !== "SIGTERM" && signal !== "SIGKILL") throw new Error(`${signal} to process group ${pgid}: Windows ends a group only with SIGTERM or SIGKILL`);
  if (TerminateJobObject(jobs.get(pgid), ENDED_CODE) === 0) throw new Error(`TerminateJobObject(${pgid}) failed (error ${GetLastError()})`);
}
