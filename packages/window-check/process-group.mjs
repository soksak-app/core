// Signals the process group of a test or of a command and reads its members from the process table, by one rule for every caller:
// the command supervisor (scripts/test-command.mjs), the bounded command (packages/soksak/scripts/bounded.mjs), the test runner
// (scripts/test-runner.mjs) and the commands of the harness (test-app.mjs). The group is the one of the platform: a process group on
// macOS and Linux, and a job object on Windows, which has no process groups (docs/spec/verification.md#process-groups).
import { joinProcessGroup, processes, processGroupKind, processGroupStartOptions, signalProcessGroup } from "./platform/platform.mjs";

/**
 * The kind of the group of the platform: `process group`, whose members receive each signal and can handle or ignore it, or
 * `job object` on Windows, which ends its members without a signal. A test of a behavior that only signals give states its kind.
 */
export const groupKind = () => processGroupKind();

/** The spawn options that start a child as the leader of its group; the caller then joins the child with joinGroup. */
export const groupStartOptions = () => processGroupStartOptions();

/**
 * Makes the child that the caller started with groupStartOptions the leader of its group; the caller joins it in the turn of the event
 * loop of its start, before the program of the child can start a process. A child whose start failed has no pid and no group.
 */
export function joinGroup(child) {
  if (child.pid !== undefined) joinProcessGroup(child.pid);
}

// kill(-pgid, sig) of macOS returns EPERM when the group has no member that can receive the signal. A member that has ended but whose parent has not yet reaped it
// (a zombie) stays in the group until it is reaped, and a group that holds only zombies also receives this answer. So a rejected check
// reads the members of the group and their states from the process table and judges from them.
export function groupMembers(pgid) {
  return processes().filter((row) => row.pgid === pgid).map(({ pid, state }) => ({ pid, state }));
}

/** The processes of the system as pid, parent, group and state (docs/spec/verification.md#process-table). */
export function processTable() {
  return processes().map(({ pid, ppid, pgid, state }) => ({ pid, ppid, pgid, state }));
}

// A zombie has ended and waits to be reaped, and an exiting process has also ended its work.
export function hasEnded(state) {
  return state !== "running";
}

/** The members that can still run: a zombie or an exiting process has ended its work. */
export function runningMembers(pgid, members = groupMembers(pgid)) {
  return members.filter((member) => !hasEnded(member.state));
}

/**
 * Whether the process pid still runs, by the rule of the group: a process that is absent from the process table, a zombie or exiting has
 * ended. Signal 0 to the pid does not decide it, because the system answers it with success for a zombie that waits to be reaped.
 */
export function processRuns(pid, table = processTable) {
  const row = table().find((entry) => entry.pid === pid);
  return row !== undefined && !hasEnded(row.state);
}

/** Sends a signal to the process group pgid. The default is the group signal of the platform; a test passes its own sender. */
export const sendToGroup = (pgid, signal) => signalProcessGroup(pgid, signal);

export const named = (members) => members.map((member) => `pid ${member.pid} ${member.state}`).join("; ");

/**
 * Sends a signal to the group pgid. macOS refuses a group signal with EPERM when no member of the group can receive it, which is the case
 * when only zombies remain; such a group has nothing to end, so the refusal is not an error. A refusal while a member runs is an error,
 * and the error names the running members. Every other refusal is an error that names the signal and the group.
 */
export function signalGroup(pgid, signal, send = sendToGroup, members = groupMembers) {
  try { send(pgid, signal); } catch (error) {
    if (error.code === "ESRCH") return;
    error.message = `${signal} to process group ${pgid}: ${error.message}`;
    if (error.code !== "EPERM") throw error;
    const running = runningMembers(pgid, members(pgid));
    if (running.length === 0) return;
    error.message += `; running: ${named(running)}`;
    throw error;
  }
}

/**
 * Whether a member of the group pgid still runs. The probe is signal 0, and its refusal is judged by the rule of signalGroup: a group
 * that no longer exists or that holds only ended members runs nothing.
 */
export function groupRuns(pgid, send = sendToGroup, members = groupMembers) {
  try {
    send(pgid, 0);
    return true;
  } catch (error) {
    if (error.code === "ESRCH") return false;
    if (error.code !== "EPERM") throw error;
    return runningMembers(pgid, members(pgid)).length > 0;
  }
}

/**
 * Stops every process of the group of a test with SIGSTOP, so none of them runs while the leftovers are read. The stop comes before the
 * read, because the read takes seconds under load. A group that no longer exists has nothing to stop.
 */
export function stopGroup(pgid, send = sendToGroup, members = groupMembers) {
  signalGroup(pgid, "SIGSTOP", send, members);
}

/**
 * Sends SIGKILL to every process of the group pgid: the leftovers of a test, or a command group that did not end at SIGTERM
 * (terminateGroup). A group that no longer exists has nothing to end.
 */
export function killGroup(pgid, send = sendToGroup, members = groupMembers) {
  signalGroup(pgid, "SIGKILL", send, members);
}

/**
 * The time that a group has to end after SIGTERM before it gets SIGKILL. No event reports the end of a process that ignores SIGTERM
 * and is not a child of this process, so this bound ends the wait for it. The bound stops a command; it never judges a result. A
 * program removes its partial output, releases its locks and ends its children in milliseconds, and 5 s holds that work also at the
 * load of the preflight, which run beside the builds of both hosts.
 */
export const TERMINATION_GRACE_MS = 5000;

/**
 * Ends the group pgid of a command whose leader is a child of the caller, by the rule of a stop: SIGTERM to the group, so each member
 * can remove its partial output, release its locks and end its children. `exited` is the promise of the exit event of the leader, the
 * event of the stop. A group that still runs TERMINATION_GRACE_MS after the SIGTERM gets SIGKILL, reported as `grace`; `kill(reason)`
 * sends SIGKILL at once, for an event such as a second cancellation. At the exit of the leader the grace ends and the members that still
 * run and have not received a SIGKILL from this function get one, reported as `leader-exit`, because the program that started them ended
 * without them. A member that received a SIGKILL cannot ignore it, so it is not reported again, and no SIGKILL is sent when no other
 * member runs. Each SIGKILL is sent to the group, which also reaches a member that already received one, and calls
 * `report({ reason, running })` with the members that still ran and had not received a SIGKILL. The SIGTERM is sent before the function
 * returns, and a refusal of it throws. `ended` resolves after the exit of the leader and that last signal, and rejects with a refused
 * SIGKILL. `send` and `members` are the group signal and the process-table read of the module; a test passes its own to inject a fault.
 * The wait until the members that are not children of the caller are gone belongs to the caller, because no event reports their end.
 */
export function terminateGroup(pgid, { exited, report }, send = sendToGroup, members = groupMembers) {
  let killed = false;
  let leaderExited = false;
  // The pids that received a SIGKILL of this group. A later sweep neither signals nor reports a pid of this set.
  const signaled = new Set();
  const killRunning = (reason) => {
    if (!groupRuns(pgid, send, members)) return null;
    const running = runningMembers(pgid, members(pgid)).filter((member) => !signaled.has(member.pid));
    if (running.length === 0) return null;
    killGroup(pgid, send, members);
    for (const member of running) signaled.add(member.pid);
    return { reason, running };
  };
  const kill = (reason) => {
    if (killed || leaderExited) return;
    const record = killRunning(reason);
    killed = true;
    if (record) report(record);
  };
  if (!groupRuns(pgid, send, members)) return { ended: exited.then(() => {}), kill: () => {} };
  signalGroup(pgid, "SIGTERM", send, members);
  let refuse;
  const grace = setTimeout(() => {
    if (killed) return;
    try {
      const record = killRunning("grace");
      killed = true;
      if (record) report(record);
    } catch (error) {
      refuse(error);
    }
  }, TERMINATION_GRACE_MS);
  const ended = new Promise((resolve, reject) => {
    refuse = reject;
    exited.then(() => {
      clearTimeout(grace);
      leaderExited = true;
      const record = killRunning("leader-exit");
      if (record) report(record);
      resolve();
    }).catch(reject);
  });
  return { ended, kill };
}
