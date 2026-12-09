// Runs a command of a Linux test target in a display session of its own (session.mjs): an Xvfb display and a session bus that the
// run starts, and ends after the command ended, also when the run receives SIGINT, SIGTERM or SIGHUP. xvfb-run is not used: it ends
// its server only in its EXIT trap, which sh does not run when a signal ends it, so its Xvfb server stays as a child of the init
// process. No handler of the run answers SIGKILL; the kernel then sends SIGTERM to the display, the bus and the Secret Service, whose
// parent death signal the session sets (boundToRun of session.mjs), and the services of the bus exit after the bus. Before it starts
// the display, the run judges the system packages of the Linux test targets (system-packages.mjs) and fails with each missing command
// and session bus service and its Debian package, and with each setting of the kernel that refuses the user namespaces of the
// read-only volume tests (docs/spec/verification.md#user-namespaces). The run creates its session folder `soksak-display-*` in the folder of the
// temporary folders of the runs (linux.mjs) and is the only process that removes it: the folder holds the X authority file, the
// keyring and the IBus files that the processes of the session read while the command runs, so a removal by another process ends
// the display and the services under the command. A run whose command or session failed first copies the logs of the session into
// a folder of its own under DISPLAY_RUN_EVIDENCE, by default target/display-run-evidence of the repository, so no session folder
// stays in the temporary folder after its run. The sockets of the session lie in the socket folder of the session, which the session
// creates and removes (sessionSocketFolder of session.mjs). A run that SIGKILL ends removes nothing; the process that ended it
// removes the session folder and its socket folder.
//
// Usage: node scripts/platform/linux/display-run.mjs <command> [<argument>...]
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, normalize } from 'node:path';
import { constants } from 'node:os';
import { pathToFileURL } from 'node:url';
import { describeEnd } from '../process.mjs';
import { processFolderRoot } from './linux.mjs';
import { openDisplaySession } from './session.mjs';
import { DECLARATION, missingSystemPackages, readDeclaration, refusedUserNamespaces } from './system-packages.mjs';
import { isProgram } from "../../program.mjs";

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

/** The folder of the logs of the failed runs: target/display-run-evidence of the repository. */
export const EVIDENCE = join(import.meta.dirname, '../../../target/display-run-evidence');

/**
 * Ends the session folder `folder` of a run, which only the run that created it calls. A run that failed first copies each log file
 * `*.log` of the folder into the folder `<evidence>/<name of folder>` and resolves with that folder; a run that passed resolves with
 * null. The session folder is removed in both cases. A copy that fails throws before the removal, so the logs stay in `folder`.
 */
export function endSessionFolder(folder, { failed, evidence }) {
  let kept = null;
  if (failed) {
    kept = join(evidence, basename(folder));
    mkdirSync(kept, { recursive: true });
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      if (entry.isFile() && entry.name.endsWith('.log')) copyFileSync(join(folder, entry.name), join(kept, entry.name));
    }
  }
  rmSync(folder, { recursive: true });
  return kept;
}

/**
 * The session folder of the file `file` of a session, such as the X authority file whose path the command of a run wrote, which a
 * test removes after the run ended. Throws unless `file` is a normalized absolute path of a file directly in a folder
 * `soksak-display-*` in the folder of the temporary folders of the runs: the folder of an empty or relative path, such as the output
 * of a run that failed before its command started, is the current folder or a folder in it, which no removal of a session may reach.
 */
export function sessionFolderOf(file) {
  const root = processFolderRoot();
  const folder = dirname(file);
  if (!isAbsolute(file) || normalize(file) !== file || dirname(folder) !== root || !basename(folder).startsWith('soksak-display-')) {
    throw new Error(`${JSON.stringify(file)} names no file of a session folder soksak-display-* in ${root}`);
  }
  return folder;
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

if (isProgram(import.meta.url)) {
  const [command, ...args] = process.argv.slice(2);
  if (command === undefined) {
    process.stderr.write('usage: display-run.mjs <command> [<argument>...]\n');
    process.exit(2);
  }
  let missing;
  try {
    missing = [...missingSystemPackages(readDeclaration(DECLARATION), process.env), ...refusedUserNamespaces('/proc')];
  } catch (error) {
    missing = [`cannot judge the system packages and the settings of the kernel: ${error.message}`];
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
  try {
    const kept = endSessionFolder(folder, { failed: failed || status !== 0, evidence: process.env.DISPLAY_RUN_EVIDENCE ?? EVIDENCE });
    if (kept !== null) process.stderr.write(`display-run: the logs of the display session ${folder} are in ${kept}\n`);
  } catch (error) {
    process.stderr.write(`display-run: cannot end the session folder ${folder}: ${error.message}\n`);
    if (status === 0) status = 1;
  }
  process.exit(status);
}
