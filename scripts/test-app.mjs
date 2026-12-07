// Runs the end-to-end checks of core on this computer (docs/operations/examples.md#end-to-end-run):
//   node scripts/test-app.mjs --script <name> [--application <name>] [--without-plugins] [--native <target>] [--only <file>]...
//     [--defaults Name=Value]...
// The e2e targets of the Makefile build the three debug applications, and then run this script with the window-check script of their
// tier (`verify`, `test-app:activation`) and the native end-to-end target of that tier; `--application` runs one application of the three
// or gpuikit instead, and the window checks then cover that application (SOKSAK_APP). Each run opens the display and the session of its platform,
// makes a new configuration root under target/e2e, prepares the registry certificates in it and installs every plugin of the fixture
// registry of the core fixtures (`make build-fixture-registry`, target/fixture-registry) into the configuration of each application with
// the `sok` of that application (`--without-plugins` installs none), starts the applications with that root, runs the window checks and the native end-to-end target, quits the
// applications through the quit item of the application menu and the last one through the quit key, and fails when an application
// ends with another status than 0 or when a process of the root or of an application artifact remains. The display and the session,
// the application artifacts, the quit, the lock release wait, the native end-to-end tests, the process list and the crash reports are platform operations
// (scripts/platform/platform.js); a platform that does not implement one fails the step with the name of that operation. A passed
// run removes its root; a failed run keeps it with the logs of the applications, so a second run starts from the same state as the
// first. Each step prints `running`, then `passed` or `failed` with its elapsed time, or `skipped` with the failed step that skipped it.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { connectThroughSok } from '@soksak/client';
import { untilProcessEnd } from '@soksak/window-check/process-end.mjs';
import { untilFolderState } from '@soksak/window-check/folder-wait.mjs';
import { applicationArtifact, applicationExecutables, crashReports, listProcesses, openDisplaySession, quitApplication as requestQuit,
  removeEndedDisplaySession, runNativeTests, verifyApplicationArtifact, waitForLockRelease } from './platform/platform.js';
import { fixturePluginIds } from './fixture-registry.mjs';
import { programCommand } from '@soksak/window-check/platform/platform.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
/** The applications of a run without --application. */
const APPS = ['wailsv3', 'tauriv2', 'mygo'];
/**
 * The applications that --application may name: those of a run, and gpuikit, whose window checks run only when a run names it,
 * because the window checks of the three applications do not all hold for gpuikit yet.
 */
const SELECTABLE_APPS = [...APPS, 'gpuikit'];
/** The limit of a start step: the time that an application has to write endpoint.json. */
const START_LIMIT_MS = 60_000;
/** The limit of a services step: the time that a persistent service has to exit after its folder is removed. */
const SERVICE_END_LIMIT_MS = 30_000;
/** The time that a persistent service has to exit after its folder is removed, before the run sends it SIGTERM. */
const SERVICE_FOLDER_LIMIT_MS = 5_000;
/** The limit of a quit step: the time that an application has to exit after its quit item or its quit key. */
const QUIT_LIMIT_MS = 60_000;

const configDir = (configRoot, app) => join(configRoot, `soksak-check-${app}`);

/** A new configuration root of one run, `<root>/target/e2e/<time>-<random>`, which holds only runner.json. */
export function newConfigRoot(root) {
  const base = join(root, 'target', 'e2e');
  mkdirSync(base, { recursive: true });
  const folder = mkdtempSync(join(base, `${new Date().toISOString().replace(/[-:]/g, '').slice(0, 15)}-`));
  // The pid of the runner tells a later run whether this run still runs (endEndedRuns).
  writeFileSync(join(folder, 'runner.json'), JSON.stringify({ pid: process.pid }));
  return folder;
}

/**
 * Ends the persistent services of each earlier run under `base` whose runner no longer runs. A run that a signal ended without its
 * cleanup, such as SIGKILL of its group, leaves its services running with parent 1, because a service outlives its application and
 * exits when its folder is removed (docs/spec/persistent-services.md), and leaves what its display session placed outside its root;
 * this run removes the `services` folder of each configuration folder of such a run and what the display session of the `session`
 * folder of that run left (removeSession, removeEndedDisplaySession of the platform by default), and writes each removal. A runner runs while the process table lists its pid with `scripts/test-app.mjs` in
 * its arguments, so a pid that another program reuses ends the run. A root without runner.json names no runner and is refused.
 */
export async function endEndedRuns(base, current, write, processes = listProcesses, removeSession = removeEndedDisplaySession) {
  const table = await processes();
  for (const name of readdirSync(base)) {
    const folder = join(base, name);
    if (folder === current) continue;
    const file = join(folder, 'runner.json');
    if (!existsSync(file)) throw new Error(`${file} does not exist, so the run of ${folder} names no runner`);
    const { pid } = JSON.parse(readFileSync(file, 'utf8'));
    if (!Number.isInteger(pid) || pid <= 0) throw new Error(`${file}: pid is ${JSON.stringify(pid)}, not a process identifier`);
    if (table.some((row) => row.pid === pid && row.arguments.includes('scripts/test-app.mjs'))) continue;
    for (const config of readdirSync(folder)) {
      const services = join(folder, config, 'services');
      if (!existsSync(services)) continue;
      rmSync(services, { recursive: true });
      write(`removed ${services}: the runner ${pid} of its run no longer runs`);
    }
    for (const left of await removeSession(join(folder, 'session'))) write(`removed ${left}: the runner ${pid} of its run no longer runs`);
  }
}

/**
 * Reads the `Name=Value` entries of `--defaults` into an object. The name follows the rule of the hosts for a pair of the argument
 * domain (an identifier); an entry without `=`, with an empty value, or with a name given twice is an error.
 */
export function parseDefaults(entries) {
  const pairs = {};
  for (const entry of entries) {
    const at = entry.indexOf('=');
    const name = at < 0 ? entry : entry.slice(0, at), value = at < 0 ? '' : entry.slice(at + 1);
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) throw new Error(`--defaults ${entry}: the name is not an identifier`);
    if (value === '') throw new Error(`--defaults ${entry}: the value is empty`);
    if (Object.hasOwn(pairs, name)) throw new Error(`--defaults ${name} is given twice`);
    pairs[name] = value;
  }
  return pairs;
}

/**
 * The steps of a run. A step of the phase `prepare` that fails skips every later step except those of `cleanup`; a failed `check`
 * skips nothing. `session` opens the display and the session of the platform in `folder`, whose variables every later `run`, `start`
 * and `native` step gets, and `session-end` ends them after the applications and their services ended. `run` runs a command to its end, `verify` verifies that the application artifact is complete as its build signed it, `start` starts an application and ends when it writes endpoint.json, `native` runs
 * the native end-to-end tests `target` of the platform, `quit` quits a started application as a person does, through the quit item of
 * its menu (`by` `menu`) or through the quit key of the platform (`by` `key`), and `remaining` fails on a process whose executable or
 * arguments name the configuration root or an application artifact. `platform` selects the platform operations, the running
 * platform when it is not given; the plan carries it to each step that runs a platform operation and carries no detail of how a
 * platform performs that operation. The plan resolves the application executables of the platform, so a platform that does not
 * implement the application artifact fails before any step starts an application. `fixtures` are the plugin ids of the fixture
 * registry, which each application installs; they are read from e2e/fixtures of this checkout when not given. `defaults` are the
 * `Name=Value` entries of `--defaults`: each started application gets the pair `-Name Value` of the macOS argument domain
 * (docs/spec/hosts.md#application-arguments), so the value holds for that process alone, and the window checks read the entries as
 * the JSON object SOKSAK_DEFAULTS. `app` names the one application of the run, and the window checks then cover that application
 * through SOKSAK_APP; without it the run starts every application. `plugins` false starts the applications with no registry, no
 * plugin and no registry certificates, for a check that reads the start alone (`--without-plugins`): `--registry-ca` is optional and
 * serves only a download from the registry (docs/spec/hosts.md#application-arguments), so such a run passes none and starts each
 * application as a person starts it. After the quits, `collect logs` copies the output and the folder `logs` of each application
 * into `<root>/target/e2e-logs/<run>`, which stays whether the run passes or fails, and writes each record of level `error` of
 * their event logs.
 */
export async function e2ePlan({ root, configRoot, script, native, only, platform, app: selected, plugins = true, fixtures = fixturePluginIds(), defaults = [] }) {
  if (selected !== undefined && !SELECTABLE_APPS.includes(selected)) {
    throw new Error(`--application ${selected} is not one of ${SELECTABLE_APPS.join(', ')}`);
  }
  const apps = selected === undefined ? APPS : [selected];
  // `only` is one file selector or the list of a repeated --only, which scripts/node-tests.mjs widens to the files that hold any of them.
  const onlies = only === undefined ? [] : [only].flat();
  const defaultsPairs = parseDefaults(defaults);
  const env = { SOKSAK_CONFIG_ROOT: configRoot };
  const ca = join(configRoot, 'soksak-check-registry-tls', 'ca.pem');
  // The application artifact of each application: the debug build output of the checkout.
  const located = new Map();
  const executables = new Map();
  for (const app of apps) {
    const artifact = await applicationArtifact(join(root, 'target', 'debug'), app, { platform });
    located.set(app, artifact);
    executables.set(app, await applicationExecutables(artifact, app, { platform }));
  }
  const appBinary = (app) => executables.get(app).application;
  // The run installs the fixture registry that `make build-fixture-registry` of E2E_BUILD wrote.
  const registry = join(root, 'target', 'fixture-registry', 'index.json');
  return [
    { name: 'display session', phase: 'prepare', kind: 'session', folder: join(configRoot, 'session'), platform },
    ...(plugins ? [{ name: 'registry certificates', phase: 'prepare', kind: 'run', argv: ['make', 'create-test-certificates'], env }] : []),
    ...(plugins ? apps : []).flatMap((app) => {
      const { sok } = executables.get(app);
      const config = ['--config-dir', configDir(configRoot, app)];
      return [
        { name: `registry ${app}`, phase: 'prepare', kind: 'run', argv: [sok, 'registry', 'use', registry, ...config], env },
        ...fixtures.map((id) => ({
          name: `install ${id} ${app}`, phase: 'prepare', kind: 'run', argv: [sok, 'plugin', 'install', id, ...config], env,
        })),
      ];
    }),
    // Each application starts right after the verification of the signature of its artifact, so a run never starts an artifact that a
    // build left half written (docs/operations/examples.md#end-to-end-run).
    ...apps.flatMap((app) => [
      { name: `verify artifact ${app}`, phase: 'prepare', kind: 'verify', artifact: located.get(app), platform },
      {
        name: `start ${app}`, phase: 'prepare', kind: 'start', app, configDir: configDir(configRoot, app), output: join(configRoot, `${app}.out`),
        argv: [appBinary(app), '--config-dir', configDir(configRoot, app), ...(plugins ? ['--registry-ca', ca] : []), '--system-notifications', 'off',
          ...Object.entries(defaultsPairs).flatMap(([name, value]) => [`-${name}`, value])],
      },
    ]),
    {
      name: 'window checks', phase: 'check', kind: 'run',
      argv: ['node', 'scripts/node-tests.mjs', '--script', script, '--concurrency', '1', '--timeout', '600', ...onlies.flatMap((value) => ['--only', value])],
      env: {
        ...env,
        ...Object.fromEntries(apps.map((app) => [`SOKSAK_BINARY_${app.toUpperCase()}`, appBinary(app)])),
        ...(selected === undefined ? {} : { SOKSAK_APP: selected }),
        ...(plugins ? { SOKSAK_CANDIDATE_REGISTRY: pathToFileURL(registry).href } : {}),
        ...(defaults.length ? { SOKSAK_DEFAULTS: JSON.stringify(defaultsPairs) } : {}),
      },
    },
    ...(native === undefined ? [] : [{ name: 'native end-to-end tests', phase: 'check', kind: 'native', target: native, platform, env }]),
    // A person quits through the quit item of the application menu or through the quit key: each application ends by the item and the
    // last one by the key, and the run, the parent of each process, checks that it exits with status 0.
    ...apps.map((app, index) => ({
      name: `quit ${app}`, phase: 'cleanup', kind: 'quit', by: index === apps.length - 1 ? 'key' : 'menu', app, configDir: configDir(configRoot, app),
      sok: executables.get(app).sok, platform,
    })),
    { name: 'collect logs', phase: 'cleanup', kind: 'collect', folder: join(root, 'target', 'e2e-logs', basename(configRoot)),
      applications: apps.map((app) => ({ app, output: join(configRoot, `${app}.out`), configDir: configDir(configRoot, app) })) },
    // A persistent service exits when its folder is removed, or by SIGTERM (docs/spec/persistent-services.md), and a quit keeps the services,
    // so the run ends them before its audit of the processes.
    { name: 'persistent services end', phase: 'cleanup', kind: 'services', directories: apps.map((app) => join(configDir(configRoot, app), 'services')),
      sok: executables.get(apps[0]).sok, platform },
    { name: 'display session end', phase: 'cleanup', kind: 'session-end' },
    { name: 'remaining processes', phase: 'cleanup', kind: 'remaining', paths: [configRoot, ...apps.map((app) => located.get(app))], platform },
  ];
}

/**
 * The processes of `processes`, `{pid, ppid, executable, arguments}` records, whose executable or arguments name one of the paths,
 * except the process `self`, each as `<pid> <arguments>`.
 */
export function remainingProcesses(processes, paths, self = process.pid) {
  return processes.filter(({ pid, executable, arguments: line }) => pid !== self
    && paths.some((path) => (executable !== null && executable.includes(path)) || line.includes(path))).map(({ pid, arguments: line }) => `${pid} ${line}`);
}

/** The name of a main event log of a host, `host-<boot>.jsonl` (docs/spec/logging.md#files), which holds the levels error, warn and info. */
const EVENT_LOG = /^host-.+(?<!\.debug)\.jsonl$/;

/**
 * Copies the output `<app>.out` of each application of the step, which holds its output from its start, and the folder `logs` of its
 * configuration folder, which holds its event logs, its standard error and its stills (docs/spec/hosts.md#application-log), into
 * `<folder>/<app>`, and writes each record of level `error` of its event logs as `error <app>: <record>`. A file or folder that the
 * application did not write is named and not copied; a failed copy or a line that is no JSON record rejects with its reason.
 */
export function collectLogs(item, write) {
  for (const { app, output, configDir: config } of item.applications) {
    const target = join(item.folder, app);
    mkdirSync(target, { recursive: true });
    if (existsSync(output)) cpSync(output, join(target, basename(output)));
    else write(`${app} wrote no ${output}`);
    const logs = join(config, 'logs');
    if (!existsSync(logs)) {
      write(`${app} wrote no ${logs}`);
      continue;
    }
    cpSync(logs, join(target, 'logs'), { recursive: true });
    for (const name of readdirSync(logs).filter((entry) => EVENT_LOG.test(entry)).sort()) {
      for (const line of readFileSync(join(logs, name), 'utf8').split(/\r?\n/)) {
        if (line.trim() === '') continue;
        let record;
        try {
          record = JSON.parse(line);
        } catch (error) {
          throw new Error(`${join(logs, name)}: a line is no JSON record: ${error.message}`, { cause: error });
        }
        if (record.level === 'error') write(`error ${app}: ${line}`);
      }
    }
  }
  write(`kept the logs of the run in ${item.folder}`);
}

/** The end of a child: `{code, signal}` once it exits, also when it exited before the call. */
function exited(child) {
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve({ code: child.exitCode, signal: child.signalCode });
  return once(child, 'exit').then(([code, signal]) => ({ code, signal }));
}

const describeExit = ({ code, signal }) => (signal === null ? `code ${code}` : `signal ${signal}`);

/** Rejects with `message` after `ms`; the returned `clear` stops the timer. */
function limit(ms, message) {
  let timer;
  const promise = new Promise((resolve, reject) => { timer = setTimeout(() => reject(new Error(message)), ms); });
  return { promise, clear: () => clearTimeout(timer) };
}

/** An error that states that a signal interrupted the run; the run stops its checks and runs its cleanup steps. */
class Interrupted extends Error {}

/**
 * Starts the program of `argv` without a shell through programCommand, which starts a program file with the interpreter line of Node
 * on Windows too (docs/spec/verification.md#node-programs). A program that cannot be started is an error that names it.
 */
export function spawnProgram(argv, options) {
  let command;
  try {
    command = programCommand(argv[0], argv.slice(1));
  } catch (error) {
    throw new Error(`cannot start ${argv[0]}: ${error.message}`, { cause: error });
  }
  return spawn(command.file, command.args, options);
}

const interruptedBy = (signal) => new Interrupted(`interrupted by ${signal.reason}`);

/**
 * Runs a command with the variables `sessionEnv` of the display session and those of the step; an interrupt of the run ends the
 * command with SIGTERM and rejects with Interrupted.
 */
async function runCommand(item, interrupted, sessionEnv) {
  const child = spawnProgram(item.argv, { cwd: ROOT, env: { ...process.env, ...sessionEnv, ...item.env }, stdio: 'inherit' });
  const stop = () => child.kill('SIGTERM');
  interrupted?.addEventListener('abort', stop, { once: true });
  try {
    const [result] = await Promise.race([
      exited(child).then((end) => [end]),
      once(child, 'error').then(([error]) => { throw new Error(`cannot start ${item.argv[0]}: ${error.message}`); }),
    ]);
    if (interrupted?.aborted) throw interruptedBy(interrupted);
    if (result.code !== 0) throw new Error(`exited with ${describeExit(result)}`);
  } finally {
    interrupted?.removeEventListener('abort', stop);
  }
}

/**
 * Starts an application and resolves when its configuration folder holds endpoint.json. The folder is read once its change watch is
 * active and again at each change (untilFolderState), so a file written before the watch became active is found too. The wait ends
 * with an error when the application cannot start or exits first; a start that fails ends the process that it started and leaves
 * no started application, so the quit step of that application is skipped. The application gets the variables `sessionEnv` of the
 * display session.
 */
async function startApplication(item, children, sessionEnv) {
  mkdirSync(item.configDir, { recursive: true });
  const endpoint = join(item.configDir, 'endpoint.json');
  const output = openSync(item.output, 'a');
  const child = spawnProgram(item.argv, { cwd: ROOT, env: { ...process.env, ...sessionEnv }, stdio: ['ignore', output, output] });
  children.set(item.app, child);
  const ended = new AbortController();
  child.once('error', (error) => ended.abort(new Error(`cannot start ${item.argv[0]}: ${error.message}`)));
  exited(child).then((end) => ended.abort(new Error(`the application exited with ${describeExit(end)} before it wrote endpoint.json`)));
  // The folder wait has no time limit; the run bounds its start step with its own limit, which it gives the wait as an abort.
  const limit = AbortSignal.timeout(START_LIMIT_MS);
  try {
    try {
      await untilFolderState(item.configDir, () => (existsSync(endpoint) ? true : undefined), { signal: AbortSignal.any([ended.signal, limit]) });
    } catch (error) {
      if (limit.aborted && !ended.signal.aborted) throw new Error(`the application wrote no endpoint.json in ${START_LIMIT_MS / 1000}s`);
      throw error;
    }
  } catch (error) {
    // An application that did not start has no endpoint for a quit step: the start ends a process that still runs, and the quit
    // step of the application is skipped as for an application that was not started.
    if (child.exitCode === null && child.signalCode === null) {
      child.kill('SIGKILL');
      await exited(child);
    }
    children.delete(item.app);
    throw error;
  }
}

/**
 * Quits an application by its item and waits for its exit and its lock release. `limitMs` is the limit of the quit step; runPlan
 * passes QUIT_LIMIT_MS, and a test passes its own limit so that the expiry is observed without a mock clock. A quit that fails while
 * the started process still runs ends that process with SIGKILL and waits for its exit, because a process that a check started ends
 * when the check ends; the step still fails, and its failure names that end. A host that relaunches itself replaces its process: the
 * handle then names a process that already ended. The owner that process.lock names is the replacement, so the quit follows it: the
 * replacement is quit normally, as the handle would be, and the step fails with the reason of the first quit and the replacement's pid.
 * A replacement that does not quit is ended with SIGKILL, and the failure names it.
 * After an interrupt of the run (`interrupted` aborted), an application whose process has ended was ended by that interrupt: an
 * interrupt of the terminal signals the whole foreground group, the applications with it, and each quits by itself. Its exit status
 * is then the result of the quit, as for a quit that it received, and the step waits for no replacement.
 */
export async function quitApplication(item, children, since, write, connectClient = connectThroughSok, lockRelease = waitForLockRelease,
  limitMs = QUIT_LIMIT_MS, processes = listProcesses, interrupted = undefined) {
  if (typeof limitMs !== 'number' || !Number.isFinite(limitMs) || limitMs <= 0) throw new Error(`quitApplication needs a limit of more than 0 ms, not ${limitMs}`);
  const child = children.get(item.app);
  const endedByInterrupt = () => {
    if (!interrupted?.aborted || (child.exitCode === null && child.signalCode === null)) return false;
    const end = { code: child.exitCode, signal: child.signalCode };
    if (end.code !== 0) throw new Error(`the application ended with ${describeExit(end)} at the interrupt by ${interrupted.reason}`);
    write(`${item.app} ended with code 0 at the interrupt by ${interrupted.reason}`);
    return true;
  };
  if (endedByInterrupt()) return;
  try {
    await quitNormally(item, (pid) => (pid === child.pid ? exited(child) : processEnding(item.sok, pid, limitMs)),
      since, write, connectClient, lockRelease, limitMs);
  } catch (error) {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill('SIGKILL');
      await exited(child);
      throw new Error(`${error.message}; the application still ran and was ended with SIGKILL`);
    }
    // The application ended with its own status: that status is the result of the quit that it received.
    if (error.exitStatus === true) throw error;
    if (endedByInterrupt()) return;
    await followReplacement(item, child, error, { write, connectClient, lockRelease, since, limitMs, processes });
  }
}

/**
 * Follows the replacement of a handle that already ended. The owner pid of `<config-dir>/process.lock` is read with the folder watch
 * (docs/spec/endpoint.md), once the owner differs from the handle and endpoint.json exists; the wait is bounded by `limitMs`. The
 * owner is quit as the application is quit, and its end is read from the process table, because it is not a child of this run. The
 * step always fails with the reason of the first quit: a replacement that quit normally is named, and one that did not is ended with
 * SIGKILL and named, so no end of a replacement is silent.
 */
async function followReplacement(item, handle, failure, { write, connectClient, lockRelease, since, limitMs, processes }) {
  const { configDir } = item;
  if (typeof configDir !== 'string' || configDir.length === 0) throw new Error(`${failure.message}; quit ${item.app} has no configuration directory to follow`);
  const owner = await replacementOwner(configDir, handle.pid, limitMs, processes, item.platform);
  if (owner === null) throw new Error(`${failure.message}; process.lock of ${configDir} named no running replacement within ${limitMs / 1000}s`);
  write(`following the replacement ${owner.pid} of ${item.app} that process.lock names`);
  try {
    await quitNormally(item, (pid) => processEnding(item.sok, pid, limitMs), since, write, connectClient, lockRelease, limitMs);
  } catch (quitError) {
    let killed = false;
    try { process.kill(owner.pid, 'SIGKILL'); killed = true; }
    catch (killError) { if (killError.code !== 'ESRCH') throw killError; }
    throw new Error(`${failure.message}; the replacement ${owner.pid} named by process.lock did not quit (${quitError.message})` +
      (killed ? ` and was ended with SIGKILL` : ` and had already ended`));
  }
  throw new Error(`${failure.message}; the replacement ${owner.pid} named by process.lock quit normally`);
}

/**
 * The owner that `<config-dir>/process.lock` names once it differs from `handlePid`, endpoint.json exists and the owner is listed as
 * running, or null when `limitMs` expires first. The folder watch is the event source of the file, and the wait ends by the signal of
 * its limit.
 */
async function replacementOwner(configDir, handlePid, limitMs, processes, platform) {
  const lock = join(configDir, 'process.lock');
  const endpoint = join(configDir, 'endpoint.json');
  const aborted = new AbortController();
  const timer = setTimeout(() => aborted.abort(), limitMs);
  let pid;
  try {
    pid = await untilFolderState(configDir, () => {
      if (!existsSync(lock) || !existsSync(endpoint)) return undefined;
      const text = readFileSync(lock, 'utf8').trim();
      if (text === '') return undefined;
      const record = JSON.parse(text);
      if (!Number.isInteger(record?.pid) || record.pid <= 0) throw new Error(`${lock} names no owning pid: ${text}`);
      return record.pid === handlePid ? undefined : record.pid;
    }, { signal: aborted.signal });
  } catch (error) {
    if (aborted.signal.aborted) return null;
    throw error;
  } finally {
    clearTimeout(timer);
  }
  const listed = (await processes({ platform })).some((row) => row.pid === pid);
  if (!listed) throw new Error(`${join(configDir, 'process.lock')} names pid ${pid}, which is not running`);
  return { pid };
}

/**
 * The end of a process that is not a child of this run, which the operating system reports to `sok process wait` of the sok of
 * the application (docs/spec/cli.md). A process that is not a child has no wait status, so its exit status is not known and the end
 * stands for status 0; `limitMs` bounds a process that does not end.
 */
async function processEnding(sok, pid, limitMs) {
  await untilProcessEnd({ sok, pid, limitMs });
  return { code: 0, signal: null };
}

/** The failure of a quit whose application ended with its own exit status: that status is the result of the quit, so no replacement is followed. */
function exitStatusError(message) {
  return Object.assign(new Error(message), { exitStatus: true });
}

async function quitNormally(item, ending, since, write, connectClient, lockRelease, limitMs) {
  let client;
  let expired = false;
  const bound = limit(limitMs, `the normal quit did not complete in ${limitMs / 1000}s`);
  let action;
  try {
    action = await Promise.race([
      (async () => {
        const connected = await connectClient({ configDir: item.configDir, sok: item.sok });
        if (expired) {
          // Connection establishment is not cancellable. A late connection
          // belongs to the expired step and must never dispatch a new Quit.
          connected.close();
          throw new Error('the normal quit deadline expired before connection');
        }
        client = connected;
        // The process that answers this connection is the one that the quit reaches, so its end is the end of the quit: the handle
        // of the start step is not necessarily that process (a relaunched host answers from its replacement).
        const target = connected.endpoint?.pid;
        if (!Number.isInteger(target) || target <= 0) throw new Error(`the connection to ${item.configDir} names no process of ${item.app}`);
        const selected = await requestQuit(connected, item.by, { platform: item.platform });
        if (expired) throw new Error('the normal quit deadline expired before its response');
        connected.close();
        client = undefined;
        const end = await ending(target);
        if (end.code !== 0) {
          const ended = `the application ended with ${describeExit(end)}`;
          // A platform without crash reports names that operation in the failure, which keeps the exit status.
          let reports;
          try { reports = await crashReports(item.app, since, { platform: item.platform }); }
          catch (error) { throw exitStatusError(`${ended}; ${error.message}`); }
          for (const { report, fault } of reports) write(`crash ${report}: ${JSON.stringify(fault)}`);
          throw exitStatusError(ended);
        }
        return selected;
      })(),
      bound.promise,
    ]);
  } finally {
    expired = true;
    client?.close();
    client = undefined;
    bound.clear();
  }
  // Retain the existing lock-holder proof, including a replacement process
  // after relaunch. A timeout above is a failed Quit; the end of a process that still runs belongs to quitApplication.
  await lockReleased(item.configDir, action, item.platform, lockRelease, limitMs);
}

/**
 * Waits until no process holds `<config-dir>/process.lock` (docs/spec/endpoint.md). The started process is not always the owner:
 * diagnostics.host.relaunch replaces it with a new process. The lock release wait of the platform returns when the owner exits.
 */
async function lockReleased(configDir, action, platform, lockRelease, limitMs) {
  const lock = join(configDir, 'process.lock');
  if (!existsSync(lock)) return;
  if (!await lockRelease(lock, limitMs / 1000, { platform })) {
    throw new Error(`the process that holds ${lock} did not exit in ${limitMs / 1000}s after ${action}`);
  }
}

async function checkRemaining(item, processes) {
  const found = remainingProcesses(await processes({ platform: item.platform }), item.paths);
  if (found.length > 0) throw new Error(`${found.length} processes remain: ${found.join('; ')}`);
}

/**
 * Removes the services folders of the run, then ends each service of them that stays. A service exits when its folder is removed
 * (docs/spec/persistent-services.md); one that stays after `folderLimitMs` receives SIGTERM, the other exit that the spec declares,
 * and the step waits `limitMs` for its end. A service that stays after SIGTERM fails the step and is named by its pid. The step
 * finds the services by the folders of the run, which their command lines name.
 */
async function endServices(item, processes, limitMs, folderLimitMs) {
  const removed = [];
  for (const directory of item.directories) {
    if (!existsSync(directory)) continue;
    rmSync(directory, { recursive: true });
    removed.push(directory);
  }
  if (removed.length === 0) return;
  const named = ({ executable, arguments: line }) => removed.some((directory) => (executable !== null && executable.includes(directory)) || line.includes(directory));
  const stayed = await untilServicesEnd(item, processes, named, folderLimitMs);
  if (stayed.length === 0) return;
  for (const { pid } of stayed) {
    try {
      process.kill(pid, 'SIGTERM');
    } catch (error) {
      // ESRCH is the service that ended after the process list was read, which is the end the step waits for.
      if (error.code !== 'ESRCH') throw error;
    }
  }
  const remaining = await untilServicesEnd(item, processes, named, limitMs);
  if (remaining.length > 0) {
    throw new Error(`the persistent services did not exit in ${folderLimitMs / 1000}s after their folders were removed or in ${limitMs / 1000}s after SIGTERM: ${remaining.map(({ pid }) => pid).join(', ')}`);
  }
}

/**
 * Reads the process list once for the `named` processes and waits for the end of each with `sok process wait` (docs/spec/cli.md),
 * which the operating system answers with the exit event of the process: a service of this run is not a child of the runner, so it
 * has no wait status. Returns the named processes that did not end within `limitMs`.
 */
async function untilServicesEnd(item, processes, named, limitMs) {
  const running = (await processes({ platform: item.platform })).filter(named);
  const stayed = await Promise.all(running.map(async (row) => {
    try {
      await untilProcessEnd({ sok: item.sok, pid: row.pid, limitMs });
      return null;
    } catch (error) {
      if (error.code === 'ELIMIT') return row;
      throw error;
    }
  }));
  return stayed.filter((row) => row !== null);
}

/**
 * Runs the native end-to-end tests of the platform with the variables `sessionEnv` of the display session; an interrupt of the run
 * ends them and rejects with Interrupted.
 */
async function runNative(item, interrupted, sessionEnv) {
  try {
    await runNativeTests(item.target, { platform: item.platform, cwd: ROOT, env: { ...process.env, ...sessionEnv, ...item.env }, signal: interrupted });
  } catch (error) {
    if (interrupted?.aborted) throw interruptedBy(interrupted);
    throw error;
  }
  if (interrupted?.aborted) throw interruptedBy(interrupted);
}

/**
 * Runs the steps in order and returns the failures as `<step>: <reason>`. `children` holds the started applications by name, so a quit
 * step reaches the application of an earlier start step. An abort of `interrupted`, whose reason is the name of the signal, ends the
 * running command, skips the later steps that are not cleanup steps and runs the cleanup steps, so the applications and their services end.
 * `lockRelease` and `processes` are the lock release wait and the process list of the platform; a test passes its own readers.
 * `quitLimitMs` is the limit of each quit step (QUIT_LIMIT_MS by default); a test passes a shorter limit. `displaySession` opens the
 * display and the session of a `session` step (openDisplaySession of the platform by default); a test passes its own.
 */
export async function runPlan(steps, { write, children = new Map(), interrupted, outcome = () => {}, connectClient = connectThroughSok,
  lockRelease = waitForLockRelease, processes = listProcesses, quitLimitMs = QUIT_LIMIT_MS, serviceLimitMs = SERVICE_END_LIMIT_MS, serviceFolderLimitMs = SERVICE_FOLDER_LIMIT_MS,
  displaySession = openDisplaySession }) {
  const failures = [];
  const since = Date.now();
  let stopped = null;
  // The display session that a `session` step opened: its variables are given to every later command and application, and the
  // `session-end` step ends it.
  let session = null;
  for (const item of steps) {
    if (stopped !== null && item.phase !== 'cleanup') {
      write(`skipped ${item.name}: ${stopped} failed`);
      outcome({ name: item.name, status: 'skip' });
      continue;
    }
    if (item.kind === 'quit' && !children.has(item.app)) {
      write(`skipped ${item.name}: ${item.app} was not started`);
      outcome({ name: item.name, status: 'skip' });
      continue;
    }
    if (item.kind === 'session-end' && session === null) {
      write(`skipped ${item.name}: the display session was not opened`);
      outcome({ name: item.name, status: 'skip' });
      continue;
    }
    if (interrupted?.aborted && item.phase !== 'cleanup') {
      write(`skipped ${item.name}: interrupted by ${interrupted.reason}`);
      outcome({ name: item.name, status: 'skip' });
      continue;
    }
    write(`running ${item.name}`);
    const from = performance.now();
    try {
      // A cleanup step runs to its end after an interrupt, because it ends what the earlier steps started.
      if (item.kind === 'session') {
        mkdirSync(item.folder);
        session = await displaySession(item.folder, { platform: item.platform });
      } else if (item.kind === 'session-end') {
        const { end } = session;
        session = null;
        await end();
      } else if (item.kind === 'run') await runCommand(item, item.phase === 'cleanup' ? undefined : interrupted, session?.env);
      else if (item.kind === 'verify') await verifyApplicationArtifact(item.artifact, { platform: item.platform });
      else if (item.kind === 'start') await startApplication(item, children, session?.env);
      else if (item.kind === 'quit') await quitApplication(item, children, since, write, connectClient, lockRelease, quitLimitMs, processes, interrupted);
      else if (item.kind === 'native') await runNative(item, item.phase === 'cleanup' ? undefined : interrupted, session?.env);
      else if (item.kind === 'services') await endServices(item, processes, serviceLimitMs, serviceFolderLimitMs);
      else if (item.kind === 'collect') collectLogs(item, write);
      else if (item.kind === 'remaining') await checkRemaining(item, processes);
      else throw new Error(`unknown step kind ${JSON.stringify(item.kind)}`);
      if (interrupted?.aborted && item.phase !== 'cleanup') throw interruptedBy(interrupted);
      write(`passed ${item.name} ${((performance.now() - from) / 1000).toFixed(1)}s`);
      outcome({ name: item.name, status: 'pass' });
    } catch (error) {
      write(`failed ${item.name} ${((performance.now() - from) / 1000).toFixed(1)}s: ${error.message}`);
      failures.push(`${item.name}: ${error.message}`);
      outcome({ name: item.name, status: 'fail' });
      if (item.phase === 'prepare') stopped = item.name;
    }
  }
  return failures;
}

/**
 * Removes the configuration root of a passed run and keeps that of a failed run with its logs. A failed run removes the service folder
 * of each application, which holds only the endpoint and the lock of its persistent services, because a service exits when its folder
 * is removed (docs/spec/persistent-services.md) and a host that ended without host.quit did not shut its services down.
 */
export function finishRoot(configRoot, failures, write) {
  if (failures.length === 0) {
    rmSync(configRoot, { recursive: true });
    return;
  }
  for (const app of APPS) {
    const services = join(configDir(configRoot, app), 'services');
    if (!existsSync(services)) continue;
    rmSync(services, { recursive: true });
    write(`removed ${services}: the services of the run exit`);
  }
  write(`kept ${configRoot}: ${failures.length} step${failures.length === 1 ? '' : 's'} failed`);
}

async function main(argv) {
  const { values } = parseArgs({
    args: argv, strict: true, options: { script: { type: 'string' }, native: { type: 'string' }, only: { type: 'string', multiple: true },
      defaults: { type: 'string', multiple: true }, application: { type: 'string' }, 'without-plugins': { type: 'boolean' } },
  });
  if (values.script === undefined) throw new Error('--script names the window-check script of the run');
  const write = (line) => process.stdout.write(`${line}\n`);
  // Reference installation and later check commands share cancellation and clean up their own children.
  const interrupt = new AbortController();
  for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP']) {
    process.once(signal, () => {
      write(`received ${signal}: the run ends its checks and runs its cleanup`);
      interrupt.abort(signal);
    });
  }
  const configRoot = newConfigRoot(ROOT);
  write(`run ${configRoot}`);
  await endEndedRuns(join(ROOT, 'target', 'e2e'), configRoot, write);
  const failures = await runPlan(await e2ePlan({ root: ROOT, configRoot, script: values.script, native: values.native, only: values.only,
    app: values.application, plugins: values['without-plugins'] !== true, defaults: values.defaults ?? [] }), { write, interrupted: interrupt.signal });
  finishRoot(configRoot, failures, write);
  for (const failure of failures) write(`failure ${failure}`);
  return failures.length === 0 ? 0 : 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
