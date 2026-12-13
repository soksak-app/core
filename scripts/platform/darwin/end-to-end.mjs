// The macOS operations of the end-to-end run (docs/operations/examples.md#end-to-end-run).
import { existsSync, readdirSync, readFileSync, statSync, watch } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { crashFault } from '../../crash-fault.mjs';
import { quitThroughEndpoint } from '../endpoint-quit.mjs';
import { describeEnd, runProgram } from '../process.mjs';

/** The quit key of macOS: Command+Q, the key equivalent of the Quit item of the application menu. */
const QUIT_KEY = Object.freeze({ key: 'q', text: 'q', modifiers: ['command'] });

/**
 * Quits the application of the endpoint `client` as a person does: `menu` performs the Quit item of the application menu with
 * host.menu.select, and `key` sends Command+Q down and up to a window with input.key. Returns the name of the action for the
 * messages of the step.
 */
export async function quitApplication(client, by) {
  return quitThroughEndpoint(client, by, QUIT_KEY, 'Command+Q');
}

/**
 * The display and the session of a run on macOS: the applications of the run draw on the window server of the login session of the
 * person who runs the checks and connect to its session services, which the run neither starts nor ends, so the run gets no variables and
 * has nothing to end.
 */
export async function openDisplaySession() {
  return { env: {}, end: async () => {} };
}

/** The display session of a run on macOS creates nothing (openDisplaySession), so a run that ended without its end left nothing to remove. */
export async function removeEndedDisplaySession() {
  return [];
}

/** Runs the target `target` of the native library in packages/native to its end; another status than 0 rejects. */
export async function runNativeTests(target, { cwd, env, signal } = {}) {
  const end = await runProgram({ file: 'make', args: ['-C', 'packages/native', target] }, { cwd, env, stdio: 'inherit', signal });
  if (end.code !== 0) throw new Error(`exited with ${describeEnd(end)}`);
}

/** The status of lockf(1) when `-t` passes before it takes the lock: EX_TEMPFAIL of sysexits(3). */
const LOCK_TIMEOUT_STATUS = 75;

/**
 * Resolves with true once no process holds the lock file `lock`, and with false when `seconds` pass first. lockf(1) takes the
 * flock(2) lock that the host holds for its life, and the kernel wakes it when the owner exits, so the wait needs no polling.
 */
export async function waitForLockRelease(lock, seconds, { run = runProgram } = {}) {
  const end = await run({ file: 'lockf', args: ['-s', '-t', String(seconds), lock, 'true'] });
  if (end.code === 0) return true;
  if (end.code === LOCK_TIMEOUT_STATUS) return false;
  throw new Error(`lockf ended with ${describeEnd(end)}`);
}

/**
 * Lists every process of the system as `{pid, ppid, executable, arguments}` records from the process table of window-check
 * (docs/spec/verification.md#process-table). `executable` is the path that the process executes, or null for a process without one,
 * and `arguments` is the argument vector joined by spaces.
 */
export async function listProcesses() {
  return processes({ command: true, executable: true })
    .map(({ pid, ppid, executable, command }) => ({ pid, ppid, executable, arguments: command }));
}

/**
 * The .ips reports that the system wrote for `app` into ~/Library/Logs/DiagnosticReports since `since` (ms), as `{report, fault}`
 * records: the file of the report and the fault that names its address.
 */
export function crashReports(app, since, { folder = join(homedir(), 'Library', 'Logs', 'DiagnosticReports') } = {}) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .filter((name) => name.startsWith(`sok-${app}-`) && name.endsWith('.ips'))
    .map((name) => join(folder, name))
    .filter((file) => statSync(file).mtimeMs >= since)
    .map((file) => ({ report: file, fault: crashFault(readFileSync(file, 'utf8'), file) }));
}

/** The process that the crash report `text` is about, or null while the system has not written the whole report. */
function reportPid(text) {
  try { return JSON.parse(text.slice(text.indexOf('\n') + 1)).pid ?? null; } catch { return null; }
}

/**
 * The file of the .ips report of the process `pid` of `app` since `since` (ms). The system writes it after the process ended, 37
 * seconds later in one case, so the call looks at each change of the folder. A process that quit by itself gets no report and no
 * event says so: `limitMs` is the last resort that ends the wait with null.
 */
export function crashReportOf(app, pid, since, { folder = join(homedir(), 'Library', 'Logs', 'DiagnosticReports'), limitMs = 90_000 } = {}) {
  const find = () => readdirSync(folder)
    .filter((name) => name.startsWith(`sok-${app}-`) && name.endsWith('.ips'))
    .map((name) => join(folder, name))
    .find((file) => statSync(file).mtimeMs >= since && reportPid(readFileSync(file, 'utf8')) === pid) ?? null;
  if (!existsSync(folder)) return Promise.resolve(null);
  return new Promise((resolve, reject) => {
    let limit;
    const end = (settle, value) => { clearTimeout(limit); watcher.close(); settle(value); };
    const look = () => {
      try {
        const file = find();
        if (file !== null) end(resolve, file);
      } catch (error) { end(reject, error); }
    };
    const watcher = watch(folder, look);
    watcher.on('error', (error) => end(reject, error));
    limit = setTimeout(() => end(resolve, null), limitMs);
    look();
  });
}

/**
 * Opens the running application whose executable is `executable` through Launch Services as a person does, which activates it:
 * `open -a` with the bundle that holds the executable.
 */
export async function openApplication(executable, { run = runProgram } = {}) {
  const end = executable.indexOf('.app/');
  if (end < 0) throw new Error(`the executable ${executable} is not inside an application bundle`);
  const opened = await run({ file: 'open', args: ['-a', executable.slice(0, end + '.app'.length)] });
  if (opened.code !== 0) throw new Error(`open ended with ${describeEnd(opened)}`);
}
