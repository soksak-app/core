// The Linux operations of the end-to-end run (docs/operations/examples.md#end-to-end-run).
import { closeSync, openSync } from 'node:fs';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { quitThroughEndpoint } from '../endpoint-quit.mjs';
import { describeEnd, runProgram } from '../process.mjs';

/**
 * The quit key of Linux: Control+Q. The quit item of the application menu has the key equivalent `cmd+q`, which is Control+Q on a
 * host other than macOS (docs/spec/exposure.md).
 */
const QUIT_KEY = Object.freeze({ key: 'q', text: 'q', modifiers: ['control'] });

/**
 * Quits the application of the endpoint `client` as a person does: `menu` performs the Quit item of the application menu with
 * host.menu.select, and `key` sends Control+Q down and up to a window with input.key. Returns the name of the action for the
 * messages of the step.
 */
export async function quitApplication(client, by) {
  return quitThroughEndpoint(client, by, QUIT_KEY, 'Control+Q');
}

/** The status that flock(1) gives with `--conflict-exit-code` when `--wait` passes before it takes the lock. */
const LOCK_TIMEOUT_STATUS = 75;
/** The descriptor of the lock file in flock(1): the fourth entry of its standard input, output, error and the open file. */
const LOCK_DESCRIPTOR = 3;

/**
 * Resolves with true once no process holds the lock file `lock`, and with false when `seconds` pass first. flock(1) of util-linux
 * takes a shared flock(2) lock on the open file that the host holds exclusively for its life (docs/spec/endpoint.md), and the kernel
 * wakes it when the owner exits, so the wait needs no polling. The run opens the file and gives flock its descriptor, because flock
 * creates a lock file that it opens by name, and the host removes the file at its normal close; a file that no longer exists has no
 * holder.
 */
export async function waitForLockRelease(lock, seconds, { run = runProgram, open = openSync, close = closeSync } = {}) {
  let descriptor;
  try {
    descriptor = open(lock, 'r');
  } catch (error) {
    if (error.code === 'ENOENT') return true;
    throw new Error(`cannot open ${lock}: ${error.message}`);
  }
  let end;
  try {
    end = await run({ file: 'flock', args: ['--shared', '--wait', String(seconds), '--conflict-exit-code', String(LOCK_TIMEOUT_STATUS), String(LOCK_DESCRIPTOR)] },
      { stdio: ['ignore', 'ignore', 'ignore', descriptor] });
  } finally {
    close(descriptor);
  }
  if (end.code === 0) return true;
  if (end.code === LOCK_TIMEOUT_STATUS) return false;
  throw new Error(`flock ended with ${describeEnd(end)}`);
}

/**
 * Lists every process of the system as `{pid, ppid, executable, arguments}` records from the process table of window-check
 * (docs/spec/verification.md#process-table), which reads procfs. `executable` is the path that the process executes, or null for a
 * process without one or of another user, and `arguments` is the argument vector joined by spaces.
 */
export async function listProcesses() {
  return processes({ command: true, executable: true })
    .map(({ pid, ppid, executable, command }) => ({ pid, ppid, executable, arguments: command }));
}
