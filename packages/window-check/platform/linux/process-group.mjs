// The process group of a test or a command on this system (docs/spec/verification.md#process-groups): a child started with
// `detached: true` leads a process group of its own, and kill(-pgid, signal) signals every member of it.

/** The kind of the group: the process group of the system, whose members receive each signal and can handle it. */
export const groupKind = "process group";

/** The spawn options that start a child as the leader of a new process group. */
export const groupStartOptions = { detached: true };

/** The started process pid already leads its group, because its start with `detached: true` made the group. */
export function joinProcessGroup() {}

/** Sends `signal` to the process group pgid through kill(-pgid, signal). */
export function signalProcessGroup(pgid, signal) {
  process.kill(-pgid, signal);
}
