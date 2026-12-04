// Runs a command of a Linux test target in a display session of its own (session.mjs): an Xvfb display and a session bus that the
// run starts, and ends after the command ended, also when the run receives SIGINT, SIGTERM or SIGHUP. xvfb-run is not used: it ends
// its server only in its EXIT trap, which sh does not run when a signal ends it, so its Xvfb server stays as a child of the init
// process. No handler of the run answers SIGKILL; the kernel then sends SIGTERM to the display, the bus and the Secret Service, whose
// parent death signal the session sets (boundToRun of session.mjs), and the services of the bus exit after the bus. Before it starts
// the display, the run judges the system packages of the Linux test targets (system-packages.mjs) and fails with each missing command
// and session bus service and its Debian package.
//
// Usage: node scripts/platform/linux/display-run.mjs <command> [<argument>...]
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { constants } from 'node:os';
import { pathToFileURL } from 'node:url';
import { describeEnd } from '../process.mjs';
import { processFolderRoot } from './linux.mjs';
import { openDisplaySession } from './session.mjs';
import { DECLARATION, missingSystemPackages, readDeclaration } from './system-packages.mjs';

/** The signals that end the command and then the session. */
export const ENDING_SIGNALS = ['SIGINT', 'SIGTERM', 'SIGHUP'];

/**
 * Opens a display session with `openSession`, starts `command` with `args` through `start` with the variables of the session, sends
 * each signal of ENDING_SIGNALS that `signals` emits to the command, and ends the session after the command ended. Resolves with
 * the exit status of the run: the status of the command, 128 plus the number of the signal that ended it, or 1 when the session did
 * not end cleanly after a command that succeeded; `write` receives the reason of each failure.
 */
export async function runInDisplay(command, args, { openSession, start, signals, write }) {
  const session = await openSession();
  let child;
  try {
    child = start(command, args, { stdio: 'inherit', env: { ...process.env, ...session.env } });
  } catch (error) {
    write(`cannot start ${command}: ${error.message}`);
    await endSession(session, write);
    return 1;
  }
  const forward = (signal) => child.kill(signal);
  for (const signal of ENDING_SIGNALS) signals.on(signal, forward);
  let code;
  let signal;
  try {
    // once rejects when the child emits `error`, which a command that cannot start emits instead of `exit`.
    [code, signal] = await once(child, 'exit');
  } catch (error) {
    write(`cannot start ${command}: ${error.message}`);
    code = 1;
    signal = null;
  } finally {
    for (const ending of ENDING_SIGNALS) signals.off(ending, forward);
  }
  const status = signal === null ? code : 128 + constants.signals[signal];
  if (signal !== null) write(`${command} ended with ${describeEnd({ code, signal })}`);
  const ended = await endSession(session, write);
  return status === 0 && !ended ? 1 : status;
}

/** Ends `session` and resolves with true, or writes the failure and resolves with false. */
async function endSession(session, write) {
  try {
    await session.end();
    return true;
  } catch (error) {
    write(`the display session did not end cleanly: ${error.message}`);
    return false;
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, ...args] = process.argv.slice(2);
  if (command === undefined) {
    process.stderr.write('usage: display-run.mjs <command> [<argument>...]\n');
    process.exit(2);
  }
  let missing;
  try {
    missing = missingSystemPackages(readDeclaration(DECLARATION), process.env);
  } catch (error) {
    missing = [`cannot judge the system packages: ${error.message}`];
  }
  if (missing.length > 0) {
    for (const line of missing) process.stderr.write(`display-run: ${line}\n`);
    process.exit(1);
  }
  const folder = mkdtempSync(join(processFolderRoot(), 'soksak-display-'));
  let failed = false;
  const write = (text) => {
    failed = true;
    process.stderr.write(`display-run: ${text}\n`);
  };
  // The handlers keep the run alive after a signal, so the command and the session end before the run exits.
  for (const signal of ENDING_SIGNALS) process.on(signal, () => {});
  let status;
  try {
    status = await runInDisplay(command, args, { openSession: () => openDisplaySession(folder), start: spawn, signals: process, write });
  } catch (error) {
    write(`cannot open the display session: ${error.message}`);
    status = 1;
  }
  if (failed || status !== 0) process.stderr.write(`display-run: the logs of the display session are in ${folder}\n`);
  else rmSync(folder, { recursive: true });
  process.exit(status);
}
