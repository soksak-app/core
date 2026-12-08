// Runs a list of tests as separate processes in a bounded pool and reports what runs, for how long and how it ended
// (docs/operations/examples.md#test-parity). The runner has no limit for a test file: each test of a file carries its own limit
// (node:test `timeout`, or the per-test default that the harness passes to node --test). An item may declare `timeoutMs` for a
// command that has no per-test limit, such as a build; no such limit is above 10 minutes. The exit limit (`exitLimitMs`) bounds only the
// exit of a test file process after its tests ended, when no test runs.
import { spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { StringDecoder } from 'node:string_decoder';
// The process table reader of the command supervisor: a process group is read from the table, because kill(-pgid, 0) on macOS
// also answers for a group that holds only zombies (test-command.mjs).
import { processes, usageFields } from '@soksak/window-check/platform/platform.mjs';
import { groupKind, groupStartOptions, hasEnded, joinGroup, killGroup, processTable, runningMembers, sendToGroup, stopGroup } from '@soksak/window-check/process-group.mjs';
import { EVENT_PREFIX } from './test-event-reporter.mjs';
import { createNodeTestEvidence } from './node-test-evidence.mjs';
import { linkerWarnings } from './macos-minimum.mjs';
import { processFolderRoot, processLockWait, processServices, processStacks, temporaryFolderVariables } from './platform/platform.js';
import { processWarnings } from './node-warnings.mjs';
import { SIGNAL_LOG_VARIABLE, signalEnds, signalRecorder } from './signal-observation.mjs';
import { temporaryFolder } from './temporary-folder.mjs';

// The folder of the temporary folders of the processes of a run, which the platform chooses (scripts/platform/platform.js). It is
// read when the module loads, so a run starts its first processes in the turn that calls runTests.
const PROCESS_FOLDER_ROOT = await processFolderRoot();
// The function that gives the variables of the temporary folder of a process on the platform (scripts/platform/platform.js), read when
// the module loads for the same reason: a run takes the variables of each process in the turn that starts it.
const PROCESS_FOLDER_VARIABLES = await temporaryFolderVariables();

/** The longest limit a test may have. A test that needs more is reported with its reason first. */
export const MAX_TEST_TIMEOUT_MS = 600_000;

const seconds = (ms) => (ms / 1000).toFixed(3);
/**
 * The time that a test process with `stacksAtLimit` has after its limit to write its stacks and exit, before the runner ends its group.
 * A Go test binary with `-test.timeout` of the limit panics at that limit, writes the stacks of every goroutine and exits with status 2;
 * the write takes milliseconds.
 */
export const STACK_LIMIT_MS = 10_000;
/** The entry of a process folder that the runner creates as the home of the process; the runner removes it with the folder. */
const HOME_ENTRY = 'home';

/**
 * The environment of a test process beside its temporary folder (docs/operations/examples.md#temporary-folders). The window checks keep
 * their configuration folders `soksak-check-*` across runs in the temporary folder of the runner, so a process gets that folder as
 * `SOKSAK_CONFIG_ROOT` when the runner has none. pnpm turns on the compile cache of node, which writes `node-compile-cache` to the
 * temporary folder; a test process keeps no cache beyond its end, so the cache is off. CFFIXED_USER_HOME moves the Caches folder of Core
 * Foundation, where WebKit keeps the cache of a process without a bundle identifier, so the process gets a home in its folder and the
 * person's cache folder is not written.
 */
/**
 * The variables of git that name a repository, its index or its work tree (`git rev-parse --local-env-vars`). A git hook runs its
 * commands with them set to the repository that it acts in, so a test started from a hook would run git init, commit or checkout of its
 * temporary folder in that repository (#F1885). A test process gets none of them, and a git command of the test acts in its own folder.
 */
const GIT_REPOSITORY_VARIABLES = ['GIT_ALTERNATE_OBJECT_DIRECTORIES', 'GIT_CONFIG', 'GIT_CONFIG_PARAMETERS', 'GIT_CONFIG_COUNT', 'GIT_OBJECT_DIRECTORY',
  'GIT_DIR', 'GIT_WORK_TREE', 'GIT_IMPLICIT_WORK_TREE', 'GIT_GRAFT_FILE', 'GIT_INDEX_FILE', 'GIT_NO_REPLACE_OBJECTS', 'GIT_REPLACE_REF_BASE',
  'GIT_PREFIX', 'GIT_SHALLOW_FILE', 'GIT_COMMON_DIR'];
const withoutRepository = (env) => Object.fromEntries(Object.entries(env).filter(([name]) => !GIT_REPOSITORY_VARIABLES.includes(name)
  && !/^GIT_CONFIG_(KEY|VALUE)_\d+$/.test(name)));

function temporaryEnv(folder) {
  const home = join(folder, HOME_ENTRY);
  mkdirSync(home, { mode: 0o700 });
  return { SOKSAK_CONFIG_ROOT: process.env.SOKSAK_CONFIG_ROOT ?? tmpdir(), NODE_DISABLE_COMPILE_CACHE: '1', CFFIXED_USER_HOME: home };
}

/**
 * Removes the temporary folder of a test process after its group ended and returns its result. A process that passed and left an entry
 * there fails with the names of the entries, because a check removes what it writes to the temporary folder; a process that failed or was
 * killed skipped its own removal, and the runner removes what it left. A removal that fails fails the process.
 */
function endTemporary(folder, result) {
  let left;
  try {
    left = readdirSync(folder).filter((entry) => entry !== HOME_ENTRY).sort();
    rmSync(folder, { recursive: true });
  } catch (error) {
    // The entries that the folder still holds name the process that wrote into it while the runner removed it.
    let held;
    try {
      held = `it holds ${readdirSync(folder, { recursive: true }).sort().join(', ')}`;
    } catch (listing) {
      held = `its entries cannot be read: ${listing.message}`;
    }
    const removal = `could not remove its temporary folder: ${error.message}; ${held}`;
    return { ...result, status: 'fail', detail: result.detail ? `${result.detail}; ${removal}` : removal };
  }
  if (result.status !== 'pass' || left.length === 0) return result;
  return { ...result, status: 'fail', detail: `left in its temporary folder: ${left.join(', ')}` };
}

/** The wall clock in microseconds, the unit of `ts_us` in the event logs, so a test window compares with the records. */
const nowUs = () => Math.round((performance.timeOrigin + performance.now()) * 1000);

function validate(options) {
  if (!options || typeof options !== 'object') throw new TypeError('options is required');
  const { tests, concurrency } = options;
  if (options.processTable !== undefined && typeof options.processTable !== 'function') throw new TypeError('processTable must be a function that returns the process table');
  if (!Array.isArray(tests) || tests.length === 0) throw new TypeError('there are no tests to run');
  if (!Number.isInteger(concurrency) || concurrency < 1) throw new TypeError('concurrency must be a positive integer');
  if (typeof options.write !== 'function') throw new TypeError('write must be a function');
  const names = new Set();
  // The tests that a run counts are the tests that its processes ran, which only a process that reports its test events knows, so a run
  // counts either the tests of every process or none (runTests).
  const reporting = tests[0].eventLimitMs !== undefined;
  for (const item of tests) {
    if (typeof item.name !== 'string' || item.name === '') throw new TypeError('a test needs a name');
    if (names.has(item.name)) throw new TypeError(`the test ${item.name} is listed twice`);
    names.add(item.name);
    if (typeof item.command !== 'string' || !Array.isArray(item.args)) throw new TypeError(`${item.name}: command and args are required`);
    if (item.nodeTestFile !== undefined && (typeof item.nodeTestFile !== 'string' || item.nodeTestFile.length === 0)) {
      throw new TypeError(`${item.name}: nodeTestFile must name the file whose test evidence is required`);
    }
    // The runner applies no run-wide or file-wide limit (AGENTS.md Verification). A declared limit is checked; an absent one means
    // that the process has no limit of the runner.
    if (item.timeoutMs !== undefined && (!Number.isInteger(item.timeoutMs) || item.timeoutMs < 1 || item.timeoutMs > MAX_TEST_TIMEOUT_MS)) {
      throw new TypeError(`${item.name}: timeoutMs must be an integer from 1 through ${MAX_TEST_TIMEOUT_MS}`);
    }
    // The build of a test (runTests): the command that prepares what the test runs, with a limit of its own.
    if (item.build !== undefined) {
      const { build } = item;
      if (!build || typeof build !== 'object' || typeof build.command !== 'string' || build.command === ''
        || !Array.isArray(build.args) || build.args.some((arg) => typeof arg !== 'string')) {
        throw new TypeError(`${item.name}: build needs a command and args`);
      }
      if (!Number.isInteger(build.timeoutMs) || build.timeoutMs < 1 || build.timeoutMs > MAX_TEST_TIMEOUT_MS) {
        throw new TypeError(`${item.name}: build.timeoutMs must be an integer from 1 through ${MAX_TEST_TIMEOUT_MS}`);
      }
    }
    // A process that writes its stacks and exits at its own limit (runOne), such as a Go test binary with -test.timeout of the limit.
    if (item.stacksAtLimit !== undefined && (item.stacksAtLimit !== true || item.timeoutMs === undefined)) {
      throw new TypeError(`${item.name}: stacksAtLimit must be true and needs timeoutMs`);
    }
    // A process whose stacks and the stacks of its services are kept at its limit (runOne), such as a native check that waits for a web
    // content process. The samples are kept in the folder of the run.
    if (item.samplesAtLimit !== undefined) {
      if (item.samplesAtLimit !== true || item.timeoutMs === undefined || item.stacksAtLimit !== undefined) {
        throw new TypeError(`${item.name}: samplesAtLimit must be true, needs timeoutMs and excludes stacksAtLimit`);
      }
      if (!options.run) throw new TypeError(`${item.name}: samplesAtLimit needs the folder of a run, which keeps the samples of the process`);
    }
    // The event watchdog of a process that reports its test events (runOne). A process without the field has no watchdog.
    if (item.eventLimitMs !== undefined && (!Number.isInteger(item.eventLimitMs) || item.eventLimitMs < 1 || item.eventLimitMs > MAX_TEST_TIMEOUT_MS)) {
      throw new TypeError(`${item.name}: eventLimitMs must be an integer from 1 through ${MAX_TEST_TIMEOUT_MS}`);
    }
    if ((item.eventLimitMs !== undefined) !== reporting) {
      throw new TypeError(`${item.name}: every test of a run reports its test events (eventLimitMs) or none does`);
    }
    // The exit limit of a process after its tests ended (runOne). The samples that it takes are kept in the folder of the run.
    if (item.exitLimitMs !== undefined) {
      if (!Number.isInteger(item.exitLimitMs) || item.exitLimitMs < 1 || item.exitLimitMs > MAX_TEST_TIMEOUT_MS) {
        throw new TypeError(`${item.name}: exitLimitMs must be an integer from 1 through ${MAX_TEST_TIMEOUT_MS}`);
      }
      if (!options.run) throw new TypeError(`${item.name}: exitLimitMs needs the folder of a run, which keeps the samples of the process`);
    }
  }
}

/**
 * The executable name of the telemetry process of the MSVC linker, which link.exe starts for the whole session of the user and a link of
 * a test can start in its group. It is no leftover of the test, and nothing but its name separates it from one
 * (docs/spec/verification.md#process-groups).
 */
const LINKER_TELEMETRY = 'vctip.exe';

/**
 * The processes of the group of a test that still run, except `leader`, as `pid <n> <command>` names: `leftovers`, and `telemetry`, the
 * telemetry processes of the MSVC linker, which are no leftovers. A test process that ends while a process it started keeps running (an
 * open timer, a listener, a child) leaves that process in the group, so the group names it.
 */
function leftoverNames(pgid, leader, escaped, table) {
  const inGroup = runningMembers(pgid, table.filter((row) => row.pgid === pgid));
  const members = [...inGroup.filter((member) => member.pid !== leader), ...escaped.map((pid) => ({ pid }))];
  if (members.length === 0) return { leftovers: [], telemetry: [] };
  const wanted = new Set(members.map((member) => member.pid));
  const rows = new Map(processes({ command: true }).filter((row) => wanted.has(row.pid)).map((row) => [row.pid, row]));
  const named = (member) => `pid ${member.pid} ${rows.get(member.pid)?.command ?? '(ended while it was named)'}`;
  const isTelemetry = (member) => rows.get(member.pid)?.name.toLowerCase() === LINKER_TELEMETRY;
  return {
    leftovers: members.filter((member) => !isTelemetry(member)).map(named),
    telemetry: members.filter(isTelemetry).map((member) => `${named(member)} (the telemetry process of the MSVC linker, no leftover)`),
  };
}

/**
 * Stops the running descendants of the members of group pgid that run in another group, and adds each to `stopped`. A test process can
 * start a process in a group of its own, as `runTests` does for each test, and ending the group alone leaves that process with parent 1.
 * A descendant is found through its parent, so the members are stopped first and the descendants are stopped before the parents end;
 * the table is read again until a read finds no running descendant that is not stopped, so a descendant cannot start another unseen.
 * It returns the last table, which lists the members of the group for their names.
 */
function stopEscapedDescendants(pgid, stopped, readTable) {
  for (;;) {
    const table = readTable();
    const tree = new Set(table.filter((row) => row.pgid === pgid).map((row) => row.pid));
    const fresh = [];
    for (let grew = true; grew;) {
      grew = false;
      for (const row of table) {
        if (tree.has(row.pid) || !tree.has(row.ppid)) continue;
        tree.add(row.pid);
        grew = true;
        if (row.pgid !== pgid && !hasEnded(row.state) && !stopped.has(row.pid)) fresh.push(row.pid);
      }
    }
    if (fresh.length === 0) return table;
    for (const pid of fresh) {
      try { process.kill(pid, 'SIGSTOP'); } catch (error) { if (error.code !== 'ESRCH') throw error; continue; }
      stopped.add(pid);
    }
  }
}

/**
 * Ends the group of a test in the order stop, list, kill: the stop comes first, so no process of the group runs while the process table is
 * read, which takes seconds under load. The descendants that run in another group are stopped, named and ended with the group. It returns
 * the leftovers except `leader`; a telemetry process of the MSVC linker is ended and named in the announcement, and is no leftover. The kill follows the list even when the list fails, so a failed list never leaves the group stopped; the
 * error of the list is thrown after the kill, and a failed kill names it too. A group without a process has nothing to end, and its end
 * reads no process table: a test process that exits and leaves nothing is the common end of a test. macOS refuses the check with EPERM
 * for a group that holds only zombies, which the table then shows as ended. `announce(leftovers)` is called before the kill when the kill
 * ends a running process: the leader, or a leftover that the list named (docs/operations/examples.md#signal-ends). It returns
 * `{leftovers, leaderKilled}`, where `leaderKilled` says that the list found the stopped leader running, so the kill ended it.
 *
 * Only a process group has descendants outside it. A job object, the group on Windows, holds every descendant of its members, and
 * Windows keeps the parent pid of a process after that parent ended and gives the pid to a new process, so a search by parent there
 * would stop and end a process that is no descendant of the test (docs/spec/verification.md#process-groups).
 */
function endGroup(pgid, leader, readTable, announce = () => {}) {
  try { sendToGroup(pgid, 0); } catch (error) {
    if (error.code === 'ESRCH') return { leftovers: [], leaderKilled: false };
    if (error.code !== 'EPERM') throw error;
  }
  stopGroup(pgid);
  let leftovers;
  let telemetry = [];
  let leaderKilled = false;
  let listError = null;
  const escaped = new Set();
  try {
    const table = groupKind() === 'process group' ? stopEscapedDescendants(pgid, escaped, readTable) : readTable();
    ({ leftovers, telemetry } = leftoverNames(pgid, leader, [...escaped], table));
    leaderKilled = leader !== null && table.some((row) => row.pid === leader && row.pgid === pgid && !hasEnded(row.state));
  } catch (error) { listError = error; }
  if (leader !== null || (leftovers?.length ?? 0) > 0 || telemetry.length > 0 || listError) {
    announce(leftovers ? [...leftovers, ...telemetry] : [`the processes of the group, which could not be listed: ${listError.message}`]);
  }
  try {
    killGroup(pgid);
    for (const pid of escaped) {
      try { process.kill(pid, 'SIGKILL'); } catch (error) { if (error.code !== 'ESRCH') throw error; }
    }
  } catch (error) {
    if (listError) error.message = `${error.message}; the list before the kill failed: ${listError.message}`;
    throw error;
  }
  if (listError) throw listError;
  return { leftovers, leaderKilled };
}

/**
 * Runs one test process and resolves with its status, elapsed time and output. The test process runs in a group of its own, so the
 * processes it starts belong to the group. When the test process exits, a process that remains in the group is a leftover: the group is
 * ended and the test fails with the names of the leftovers. When the item declares a limit, the group is ended at that limit, and the
 * timeout names the leftovers other than the test process.
 */
/**
 * The state of the event watchdog at the instant `at`, in milliseconds of performance.now(). The watchdog was armed at `armedAt`, the
 * start of the process or its last test event, and `lastEvent` names that event. It has passed when `limitMs` has elapsed since
 * `armedAt`: then `reason` is the stop reason; otherwise `remainingMs` is the time left.
 */
export function eventWatchdog({ armedAt, lastEvent, limitMs, at }) {
  const elapsed = at - armedAt;
  if (elapsed < limitMs) return { passed: false, remainingMs: limitMs - elapsed };
  return { passed: true, reason: `no test event for ${limitMs} ms, the largest limit of a test; last event: ${lastEvent}` };
}

function runOne(item, limitMs, env, outputPath, { stacks, services, locks, processTable: readTable, signals, usage: usages }, { path: temporary, variables }) {
  return new Promise((resolve) => {
    const started = performance.now();
    const startedMs = Date.now();
    const chunks = [];
    const child = spawn(item.command, item.args, {
      // The record of the signal ends belongs to this run, so a runner that a test starts does not write into it.
      cwd: item.cwd, env: withoutRepository({ ...process.env, [SIGNAL_LOG_VARIABLE]: undefined, ...temporaryEnv(temporary), ...env, ...item.env, ...variables }),
      ...groupStartOptions(), stdio: ['ignore', 'pipe', 'pipe'],
    });
    joinGroup(child);
    // The samples of the use of memory and CPU of the process, which the record of its end by a signal names.
    const usage = child.pid === undefined ? null : usages.track(child.pid, started);
    // Each kill of the group is announced with its reason, its limit and the elapsed time before it is sent (signalRecorder).
    const announce = (reason, deadlineMs) => (targets) => signals.announceKill({
      name: item.name, pgid: child.pid, reason, limitMs: deadlineMs, elapsedMs: performance.now() - started,
      targets: [`the test process ${child.pid}`, ...targets],
    });
    // The limit that ended the group, with the time of the stop and the reason; the leftovers are named when the group is ended.
    let limit = null;
    let exitLeftovers = [];
    // A failure to end the group is kept and reported in the result of the test.
    let groupError = null;
    // Whether the kill of the runner ended the test process while it ran (endGroup).
    let leaderKilled = false;
    // Ends the group with the test process at a limit and keeps the leftovers that the timeout names.
    const endWithLeader = (reason, deadlineMs) => {
      try {
        const ended = endGroup(child.pid, child.pid, readTable, announce(reason, deadlineMs));
        limit.leftovers = ended.leftovers;
        leaderKilled = ended.leaderKilled;
      } catch (error) { groupError = error; }
    };
    // The event watchdog of a process with `eventLimitMs` (AGENTS.md Verification: a test file that reports its events). Every test
    // event of the process re-arms it, and the start of the process arms it, so a file whose events stop for the limit holds a test that
    // blocks the event loop, which the test's own limit cannot end. The last event names the test that the stop follows.
    let lastEvent = 'none';
    let eventError = null;
    let watchdog = null;
    // The sampling and the end of a process that did not exit after its tests ended; the result waits for it.
    let ending = null;
    // Whether the runner took the exit of the process.
    let exited = false;
    // Each limit of the runner decides only after the runner took the events that were pending when the limit passed. A runner whose
    // own process stalled past a limit runs its expired timers before it reads the exit and the output that wait for it, and it would
    // end a process that had already ended, or whose event re-armed the limit, and report its own stall as the timeout of the test.
    const limits = new Set();
    const atLimit = (decide, ms) => {
      const handle = setTimeout(() => setImmediate(() => { if (limits.delete(handle) && !exited) decide(); }), ms);
      limits.add(handle);
      return handle;
    };
    const clearLimit = (handle) => {
      clearTimeout(handle);
      limits.delete(handle);
    };
    const endAtLimit = (reason, deadlineMs) => {
      if (limit !== null) return;
      limit = { elapsedMs: performance.now() - started, reason, deadlineMs, leftovers: [] };
      clearLimit(watchdog);
      if (item.samplesAtLimit) ending = sampleAtLimit();
      else {
        endWithLeader(reason, deadlineMs);
      }
    };
    // A process with `samplesAtLimit` waits at its limit for another process, such as a native check for the reply of its web content
    // process, which the system starts outside the group in a service of the process. The group is stopped, the stacks of each member
    // and of each service of a member are kept with sample, and the state of each service is read, so the failure names where the
    // check and the process it waits for stand; the group is ended after that.
    const sampleAtLimit = async () => {
      const samples = [];
      const found = [];
      const errors = [];
      const held = [];
      const kept = new Set();
      // A process whose sample shows a thread in flock(2) names the file it waits for and the process that holds its lock, and the
      // holder is sampled too, also when it is outside the group, so the failure names who keeps the lock and where it stands.
      const keep = async (pid, name) => {
        if (kept.has(pid)) return;
        kept.add(pid);
        const file = join(dirname(outputPath), `${basename(outputPath, '.log')}.limit-${name}.sample.txt`);
        let sample;
        try { sample = await stacks(pid, file); samples.push(sample); } catch (error) { errors.push(error.message); return; }
        let wait;
        try { wait = await locks(pid, sample); } catch (error) { errors.push(`the lock wait of process ${pid} could not be read: ${error.message}`); return; }
        if (wait === null) return;
        if (wait.fileError !== undefined) { held.push(`pid ${pid} waits in flock: ${wait.fileError}`); return; }
        if (wait.holder === undefined) { held.push(`pid ${pid} waits in flock for ${wait.file}: ${wait.holderError}`); return; }
        const state = new Map(readTable().map((row) => [row.pid, row.state])).get(wait.holder.pid) ?? 'absent';
        held.push(`pid ${pid} waits in flock for ${wait.file} held by pid ${wait.holder.pid} ${wait.holder.command} state ${state}`);
        await keep(wait.holder.pid, `${name}-holder-${wait.holder.pid}`);
      };
      try {
        stopGroup(child.pid);
        for (const member of runningMembers(child.pid)) {
          await keep(member.pid, String(member.pid));
          let listed = [];
          try { listed = await services(member.pid); } catch (error) { errors.push(error.message); }
          const table = listed.length > 0 ? new Map(readTable().map((row) => [row.pid, row.state])) : new Map();
          for (const service of listed) {
            found.push(`pid ${service.pid} ${service.label} state ${table.get(service.pid) ?? 'absent'}`);
            await keep(service.pid, `${member.pid}-${service.pid}`);
          }
        }
      } catch (error) { errors.push(`the process group ${child.pid} could not be read: ${error.message}`); }
      const failed = errors.length > 0 ? `; sample errors: ${errors.join('; ')}` : '';
      limit.reason = `${limit.reason}; samples: ${samples.length > 0 ? samples.join(', ') : 'none'}; services: ${found.length > 0 ? found.join(', ') : 'none'}; locks: ${held.length > 0 ? held.join(', ') : 'none'}${failed}`;
      endWithLeader(limit.reason, limit.deadlineMs);
    };
    // The instant that the watchdog was last armed at: the arm at the start of the process, or the event that re-armed it. A timer that
    // fires before the limit has passed re-arms for the time left, so the limit is never judged by the timer alone.
    let armedAt = performance.now();
    const arm = () => {
      if (item.eventLimitMs === undefined) return;
      clearLimit(watchdog);
      armedAt = performance.now();
      const check = () => {
        const state = eventWatchdog({ armedAt, lastEvent, limitMs: item.eventLimitMs, at: performance.now() });
        if (state.passed) endAtLimit(state.reason, item.eventLimitMs);
        else watchdog = atLimit(check, state.remainingMs);
      };
      watchdog = atLimit(check, item.eventLimitMs);
    };
    // The exit limit of a process with `exitLimitMs`: `test:summary` is the last event of the tests of a file, so the process only exits
    // after it, and no test limit applies to that exit. A process that does not exit within the limit waits in its shutdown, which a
    // deadlock of the runtime at exit can cause; its stacks are kept with sample before its group is ended, so the failure names
    // where it waits. An event after the summary (the events of the test runner process after its file process exited) re-arms the
    // event watchdog.
    const endAfterTests = () => {
      if (limit !== null) return;
      limit = { elapsedMs: performance.now() - started, status: 'fail', reason: '', leftovers: [] };
      ending = (async () => {
        const samples = [];
        const errors = [];
        try {
          for (const member of runningMembers(child.pid)) {
            const file = join(dirname(outputPath), `${basename(outputPath, '.log')}.exit-${member.pid}.sample.txt`);
            try { samples.push(await stacks(member.pid, file)); } catch (error) { errors.push(error.message); }
          }
        } catch (error) { errors.push(`the process group ${child.pid} could not be read: ${error.message}`); }
        const failed = errors.length > 0 ? `; sample errors: ${errors.join('; ')}` : '';
        limit.reason = `the file process did not exit within ${seconds(item.exitLimitMs)}s after its tests ended; last event: ${lastEvent}; samples: ${samples.length > 0 ? samples.join(', ') : 'none'}${failed}`;
        endWithLeader(limit.reason, item.exitLimitMs);
      })();
    };
    const armExit = () => {
      clearLimit(watchdog);
      watchdog = atLimit(endAfterTests, item.exitLimitMs);
    };
    // At the limit the group is stopped first, and the elapsed time is taken at that stop, so a slow listing of the leftovers does not
    // move the time of the timeout.
    // A process without a declared limit has no timer; its tests end by their own limits.
    // A process with `stacksAtLimit` ends itself at its own limit with its stacks and a failure status, and its failing exit after the
    // limit is its timeout (the exit handler); a passing exit came before that limit, whenever the runner takes it. The runner sends it
    // no signal: a SIGQUIT that arrives while a Go test binary panics at its -test.timeout ends the Go runtime with `fatal error:
    // semasleep on Darwin signal stack` and no stacks. Its timer only ends a process that did not end itself within STACK_LIMIT_MS
    // after the limit.
    const timer = limitMs === undefined ? null : item.stacksAtLimit
      ? atLimit(() => endAtLimit(`exceeded ${seconds(limitMs)}s and did not end itself with its stacks within ${seconds(STACK_LIMIT_MS)}s; it was killed`, limitMs + STACK_LIMIT_MS), limitMs + STACK_LIMIT_MS)
      : atLimit(() => endAtLimit(`exceeded ${seconds(limitMs)}s and was killed`, limitMs), limitMs);
    arm();
    // The tests of a process that reports its test events, by `nesting` and name: `queued` holds the tests enqueued and not yet
    // dequeued, `running` the tests dequeued and not yet complete, each with its count. node --test reports no result, error or
    // cancellation for a test whose file process ended while it ran, so a test left in `running` when the process ends has no result.
    // `fileExit` is the exit code and signal that node --test sets on the result of a file whose process failed.
    const queued = new Map();
    const running = new Map();
    let fileExit = null;
    // The tests that the process ran: the summary of each file counts its started tests, of which the skipped ones did not run.
    let ran = 0;
    // The evidence of a node test file (`nodeTestFile`): its own summary and the skipped or todo tests that the process completed.
    const testEvidence = item.nodeTestFile === undefined ? null : createNodeTestEvidence([item.nodeTestFile]);
    const count = (tests, key, step) => {
      const left = (tests.get(key) ?? 0) + step;
      if (left === 0) tests.delete(key);
      else tests.set(key, left);
    };
    const track = (event) => {
      testEvidence?.track(event);
      const key = `${event.nesting}\0${event.name}`;
      if (event.type === 'test:enqueue') count(queued, key, 1);
      else if (event.type === 'test:dequeue') {
        if (queued.has(key)) count(queued, key, -1);
        count(running, key, 1);
      } else if (event.type === 'test:complete') {
        if (running.has(key)) count(running, key, -1);
        if (Object.hasOwn(event, 'exitCode')) fileExit = { exitCode: event.exitCode, signal: event.signal };
      } else if (event.type === 'test:summary' && Object.hasOwn(event, 'file')) {
        const { tests, skipped } = event.counts ?? {};
        if (!Number.isInteger(tests) || !Number.isInteger(skipped)) throw new Error(`the summary of ${event.file} has no counts of tests and skipped tests`);
        ran += tests - skipped;
      }
    };
    // The standard error carries the event lines of the reporter and the TAP form of the tests. A line is read when it is complete.
    const decoder = new StringDecoder('utf8');
    let pending = '';
    child.stderr.on('data', (chunk) => {
      pending += decoder.write(chunk);
      for (let end = pending.indexOf('\n'); end !== -1; end = pending.indexOf('\n')) {
        const line = pending.slice(0, end);
        pending = pending.slice(end + 1);
        if (!line.startsWith(EVENT_PREFIX)) continue;
        try {
          const event = JSON.parse(line.slice(EVENT_PREFIX.length));
          lastEvent = event.name === '' ? event.type : `${event.type} ${event.name}`;
          track(event);
          if (event.type === 'test:summary' && item.exitLimitMs !== undefined) armExit();
          else arm();
        } catch (error) {
          // The line is kept in the output of the file, and the file fails with the reason; the reporter writes only well-formed lines.
          eventError ??= new Error(`the test event line ${JSON.stringify(line)} cannot be read: ${error.message}`);
        }
      }
    });
    child.once('exit', (code) => {
      exited = true;
      clearLimit(watchdog);
      // A process with `stacksAtLimit` that fails after its limit ended itself at that limit, whose clock starts after the runner's; the
      // processes that remain in its group are ended now.
      if (limit === null && item.stacksAtLimit && code !== 0 && performance.now() - started >= limitMs) {
        clearLimit(timer);
        endAtLimit(`exceeded ${seconds(limitMs)}s and ended itself with its stacks`, limitMs);
      }
      if (limit !== null) return;
      try {
        ({ leftovers: exitLeftovers } = endGroup(child.pid, null, readTable, announce('the test process exited and left these processes running in its group', undefined)));
      } catch (error) { groupError = error; }
    });
    // A file of the run receives the output as it arrives, so a run that stops leaves the output of the test it stopped in.
    const keep = (chunk) => {
      chunks.push(chunk);
      if (outputPath) appendFileSync(outputPath, chunk);
    };
    child.stdout.on('data', keep);
    child.stderr.on('data', keep);
    // The result of a process that reports its test events carries the tests that it ran (`tests`), which the summaries of its files count;
    // a file that ended before its summary counts none.
    const reporting = item.eventLimitMs !== undefined;
    let finished = false;
    const finish = (result) => {
      if (finished) return;
      finished = true;
      const ended = endTemporary(temporary, result);
      resolve(reporting ? { ...ended, tests: ran } : ended);
    };
    child.once('error', (error) => {
      if (usage) usages.untrack(child.pid);
      clearLimit(timer);
      clearLimit(watchdog);
      finish({ status: 'fail', elapsedMs: performance.now() - started, output: error.message, detail: `could not start: ${error.message}` });
    });
    child.once('close', async (code, signal) => {
      clearLimit(timer);
      clearLimit(watchdog);
      await ending;
      const elapsedMs = performance.now() - started;
      const endedMs = Date.now();
      if (usage) usages.untrack(child.pid);
      // The event lines are the reporter's record for the runner, so they are not part of the output of the test.
      const output = Buffer.concat(chunks).toString('utf8').split('\n').filter((line) => !line.startsWith(EVENT_PREFIX)).join('\n');
      // The record of each process that a signal ended (docs/operations/examples.md#signal-ends): the test process, the file process
      // of node --test that its test events name, and each program that the test names with a SOKSAK-SIGNAL-END line.
      // A job object, the group on Windows, ends its members without a signal: TerminateJobObject gives each the exit code 1, so the test
      // process that the kill of the runner ended while it ran is recorded with SIGKILL, the signal that the kill stands for.
      const ender = signal ?? (leaderKilled && groupKind() === 'job object' ? 'SIGKILL' : null);
      const ends = [];
      if (ender !== null) ends.push({ pid: child.pid, signal: ender, command: [item.command, ...item.args].join(' '), startedMs, endedMs, usage });
      else if (fileExit?.signal) ends.push({ pid: null, signal: fileExit.signal, command: 'a file process of the test', startedMs, endedMs, usage: null });
      for (const end of signalEnds(output)) {
        if (end.error) ends.push({ pid: null, signal: 'unknown', command: `an unreadable SOKSAK-SIGNAL-END line (${end.error}): ${end.line}`, startedMs, endedMs, usage: null });
        else {
          ends.push({ pid: end.pid, signal: end.signal, command: end.command, startedMs: end.started_us / 1000, endedMs: end.ended_us / 1000,
            usage: end.usage });
        }
      }
      for (const end of ends) await signals.observe({ name: item.name, pgid: child.pid, ...end });
      const evidenceErrors = testEvidence?.result().errors ?? [];
      const linkerFailures = linkerWarnings(output).failures;
      const nodeWarnings = processWarnings(output);
      if (groupError) {
        finish({ status: 'fail', elapsedMs: limit ? limit.elapsedMs : elapsedMs, output, detail: `could not end the process group: ${groupError.message}` });
      } else if (limit !== null) {
        const left = limit.leftovers.length > 0 ? `; left running: ${limit.leftovers.join('; ')}` : '';
        finish({ status: limit.status ?? 'timeout', elapsedMs: limit.elapsedMs, output, detail: `${limit.reason}${left}` });
      } else if (eventError !== null) finish({ status: 'fail', elapsedMs, output, detail: eventError.message });
      else if (running.size > 0) {
        const names = (tests) => [...tests.keys()].map((key) => key.slice(key.indexOf('\0') + 1)).join(', ');
        const end = fileExit === null ? (code === null ? `signal ${signal}` : `exit ${code}`)
          : (fileExit.signal === null ? `exit ${fileExit.exitCode}` : `signal ${fileExit.signal}`);
        const left = exitLeftovers.length > 0 ? `; left running after exit: ${exitLeftovers.join('; ')}` : '';
        const waiting = queued.size > 0 ? `; queued without a start: ${names(queued)}` : '';
        finish({ status: 'fail', elapsedMs, output, detail: `the test process ended by ${end} while a test ran; started without a result: ${names(running)}${waiting}${left}` });
      } else if (exitLeftovers.length > 0) finish({ status: 'fail', elapsedMs, output, detail: `left running after exit: ${exitLeftovers.join('; ')}` });
      // A node test file passes only on its own successful summary with at least one passed test and no skipped, todo, failed or
      // cancelled test (node-test-evidence.mjs): a skipped or todo test is a test that did not run.
      else if (code === 0 && evidenceErrors.length > 0) finish({ status: 'fail', elapsedMs, output, detail: evidenceErrors.join('; ') });
      // A build or test whose output holds a linker warning of an object built for a newer macOS version than the link compiled or linked
      // for another version than the declared minimum (macos-minimum.mjs).
      else if (code === 0 && linkerFailures.length > 0) finish({ status: 'fail', elapsedMs, output, detail: linkerFailures.join('; ') });
      // A process whose output holds a process warning of node (node-warnings.mjs).
      else if (code === 0 && nodeWarnings.length > 0) finish({ status: 'fail', elapsedMs, output, detail: nodeWarnings.join('; ') });
      // A process that reports its test events and ran no test passes, and its detail says so.
      else if (code === 0) finish({ status: 'pass', elapsedMs, output, detail: reporting && ran === 0 ? 'no test ran' : '' });
      else finish({ status: 'fail', elapsedMs, output, detail: code === null ? `signal ${signal}` : `exit ${code}` });
    });
  });
}

/**
 * The file of the record of the signal ends and the kills of a run: `signalLog` when given, else the file that SOKSAK_SIGNAL_LOG names,
 * else `signal-ends.log` in the folder of the run, else none.
 */
function signalLogFile(options) {
  if (options.signalLog !== undefined) return options.signalLog;
  if (process.env[SIGNAL_LOG_VARIABLE]) return process.env[SIGNAL_LOG_VARIABLE];
  return options.run ? join(options.run.folder, 'signal-ends.log') : undefined;
}

/** The interval of the samples of the use of memory and CPU of the running test processes. */
export const SAMPLE_MS = 1000;

/**
 * The rows of the process table with the sizes and the CPU time that the samples read, the usage fields of the platform; the lifetime
 * peak of the footprint is a figure of the macOS kernel only.
 */
const sampleProcesses = () => processes(usageFields());

/**
 * The samples of the use of memory and CPU of the running test processes, which the record of a process that a signal ended names
 * (docs/operations/examples.md#signal-ends). One read of the process table every `intervalMs` serves every running process, and only
 * while one runs: for each process the peak of its lifetime footprint and of its resident size, the peak resident size of its group
 * and its CPU time at the last sample. `track(pid, started)` returns the usage of the process, which the samples update until
 * `untrack(pid)`.
 */
export function usageSampler({ sample, intervalMs }) {
  const tracked = new Map();
  let timer = null;
  const read = () => {
    let rows;
    try { rows = sample(); } catch (error) {
      for (const usage of tracked.values()) usage.error ??= error.message;
      return;
    }
    const groups = new Map();
    for (const row of rows) {
      if (tracked.has(row.pgid) && row.residentKb !== undefined) groups.set(row.pgid, (groups.get(row.pgid) ?? 0) + row.residentKb);
    }
    const now = performance.now();
    for (const [pid, usage] of tracked) {
      const row = rows.find((entry) => entry.pid === pid);
      if (row === undefined) continue;
      usage.samples += 1;
      usage.lastSampleMs = now - usage.started;
      const peak = (key, value) => { if (value !== undefined) usage[key] = Math.max(usage[key] ?? 0, value); };
      peak('peakFootprintBytes', row.peakFootprintBytes);
      peak('peakResidentKb', row.residentKb);
      peak('peakGroupResidentKb', groups.get(pid));
      if (row.cpuSeconds !== undefined) usage.cpuSeconds = row.cpuSeconds;
    }
  };
  return {
    track(pid, started) {
      const usage = { source: 'samples', samples: 0, intervalMs, started };
      tracked.set(pid, usage);
      timer ??= setInterval(read, intervalMs);
      return usage;
    },
    untrack(pid) {
      tracked.delete(pid);
      if (tracked.size === 0 && timer !== null) {
        clearInterval(timer);
        timer = null;
      }
    },
    stop() {
      tracked.clear();
      if (timer !== null) clearInterval(timer);
      timer = null;
    },
  };
}

/**
 * Runs `tests` (`{name, command, args, cwd?, env?, timeoutMs?, build?, stacksAtLimit?, samplesAtLimit?, eventLimitMs?, exitLimitMs?}`) with at most
 * `concurrency` processes at once. `build` (`{command, args, timeoutMs}`) runs before the test in the same folder and environment, in a
 * process of its own under its own limit, between the lines `BUILD <name>` and `BUILT <name>`; a build that fails or exceeds its limit
 * is the result of the test, whose detail says that the test did not run. `stacksAtLimit` declares a process that writes its stacks and exits at its own limit of `timeoutMs`; its exit
 * after that limit is its timeout, and its group is ended at that exit or STACK_LIMIT_MS after the limit.
 * `eventLimitMs` is the event watchdog of a process that reports its test events (scripts/test-event-reporter.mjs), and `exitLimitMs`
 * the limit of its exit after its `test:summary` event, which needs `run`. `nodeTestFile`, when given, requires that file's own
 * successful, nonempty test summary and refuses skipped or todo cases; command-only items do not carry it. `write(line)`
 * receives one line per event: `RUN`, `PASS`, `FAIL`, `TIME`, a `RUNNING` line every `heartbeatMs` that names the tests in
 * flight with their running time, the `SLOWEST` tests, and the `TOTAL`. Resolves with `{results, slowest, passed}`; a result is
 * `{status, elapsedMs, output, detail}` with the status `pass`, `fail` or `timeout`. The processes of a run either all report their test
 * events or none does. A result of a process that reports them also has `tests`, the tests that its files ran, its `PASS` line says
 * `no test ran` when it ran none, and the `TOTAL` counts the tests that ran in the files. `passed` is true when every process passed and,
 * in a run whose processes report their test events, a test ran; otherwise the line `FAIL no test ran in the <n> files of the run` says so.
 * `processTable` (a function that returns the rows of window-check `processTable()`) replaces the read of the process table that ends
 * a process group; a test passes its own reader, and the default is the process table of the system.
 * `run` (`{id, folder}`), when given, passes the identifier and the folder to each
 * test as `SOKSAK_RUN_ID` and the folder as `SOKSAK_RUN_FOLDER`, stores the output of every test in the folder, and keeps `manifest.json` there with each test, its status,
 * its start and its end in microseconds; the manifest is rewritten when a test starts and when it ends.
 * Each process, a build too, runs with a folder of its own as `TMPDIR`, and on Windows also as `TEMP` and `TMP`, which the runner
 * removes when the group of the process ended, also when the process failed or was killed; a process that passed and left an entry
 * there fails with `left in its temporary folder:` and the names of the entries.
 * `stacks(pid, file)`, when given, records the thread stacks of a process that did not exit at its exit limit or that reached its
 * limit with `samplesAtLimit`, `services(pid)`, when given, lists the running services of a process as `{pid, label}`, and
 * `locks(pid, sample)`, when given, reads the flock(2) wait of a sampled process from its sample as null, `{fileError}`, or `{file}` with
 * `{holder: {pid, command}}` or `{holderError}`; the defaults are the operations of the platform (scripts/platform/platform.js).
 * Each kill of a process group by the runner is announced before it is sent with a line `KILL <name> group <pgid> with SIGKILL:` that
 * names the reason, the limit and the elapsed time, and each process that a signal ended, the test process or a program that the test
 * names with a `SOKSAK-SIGNAL-END` line, is recorded with `SIGNAL <name>:` and its detail (scripts/signal-observation.mjs,
 * docs/operations/examples.md#signal-ends). Those lines also go to `signalLog`, which defaults to the file that SOKSAK_SIGNAL_LOG names
 * or to `signal-ends.log` in the folder of the run. `sample()` (default: the process table with sizes and CPU times) is read every
 * `sampleMs` (default SAMPLE_MS) while a process runs, and `signalProbes` (`{memory, processes, kernel, kernelCommand}`) replaces the readings of the
 * system of a record.
 */
export async function runTests(options) {
  validate(options);
  const { tests, concurrency, write } = options;
  const heartbeatMs = options.heartbeatMs ?? 10_000;
  const slowCount = options.slowCount ?? 10;
  const usage = usageSampler({ sample: options.sample ?? sampleProcesses, intervalMs: options.sampleMs ?? SAMPLE_MS });
  const recorders = { stacks: options.stacks ?? processStacks, services: options.services ?? processServices,
    locks: options.locks ?? processLockWait,
    processTable: options.processTable ?? processTable, usage,
    signals: signalRecorder({ write, probes: options.signalProbes, file: signalLogFile(options) }) };
  const begun = performance.now();
  const running = new Map();
  const results = new Map();
  const queue = [...tests];
  const run = options.run;
  const manifest = run ? { schema: 1, run: run.id, started_us: nowUs(), finished_us: null, tests: [] } : null;
  if (run) mkdirSync(run.folder, { recursive: true });
  const saveManifest = () => {
    const path = join(run.folder, 'manifest.json');
    writeFileSync(`${path}.tmp`, `${JSON.stringify(manifest, null, 2)}\n`);
    renameSync(`${path}.tmp`, path);
  };
  // The temporary folders of the processes of the run: one folder of the run, which is removed when the run ends or is ended by a signal
  // (temporary-folder.mjs), and in it a folder of each process, which the process receives in the variables of the temporary folder of
  // the platform (temporaryFolderVariables) and which is removed when its group ended (endTemporary). Both have mode 0700.
  const temporary = temporaryFolder('soksak-', PROCESS_FOLDER_ROOT);
  let processes = 0;
  const processFolder = () => {
    processes += 1;
    const folder = join(temporary.path, String(processes));
    mkdirSync(folder, { mode: 0o700 });
    return { path: folder, variables: PROCESS_FOLDER_VARIABLES(folder) };
  };
  const beat = setInterval(() => {
    if (running.size === 0) return;
    const flight = [...running].map(([name, since]) => `${name} ${seconds(performance.now() - since)}s`).join(', ');
    write(`RUNNING ${running.size} test${running.size === 1 ? '' : 's'}, ${seconds(performance.now() - begun)}s since the start: ${flight}`);
  }, heartbeatMs);
  const worker = async () => {
    for (let item = queue.shift(); item; item = queue.shift()) {
      running.set(item.name, performance.now());
      const limit = item.timeoutMs;
      let entry = null;
      if (run) {
        const output = `${String(manifest.tests.length + 1).padStart(3, '0')}-${item.name.replace(/[^A-Za-z0-9._-]/g, '_')}.log`;
        entry = { name: item.name, status: 'running', started_us: nowUs(), ended_us: null, elapsed_ms: null, detail: '', output };
        manifest.tests.push(entry);
        writeFileSync(join(run.folder, output), '');
        saveManifest();
      }
      const env = run ? { SOKSAK_RUN_ID: run.id, SOKSAK_RUN_FOLDER: run.folder } : {};
      const outputPath = entry && join(run.folder, entry.output);
      // The build of a test runs first, in a process of its own under its own limit, so the limit of the test measures only the test
      // and a cold cache of what the test runs does not fail it. A build that does not pass is the result of the test, which does not run.
      let result = null;
      if (item.build) {
        write(`BUILD ${item.name} (limit ${seconds(item.build.timeoutMs)}s)`);
        const built = await runOne({ name: item.name, command: item.build.command, args: item.build.args, cwd: item.cwd, env: item.env },
          item.build.timeoutMs, env, outputPath, recorders, processFolder());
        const ended = `${seconds(built.elapsedMs)}s${built.detail ? ` ${built.detail}` : ''}`;
        if (entry) {
          entry.build = { status: built.status, elapsed_ms: Math.round(built.elapsedMs), detail: built.detail };
          saveManifest();
        }
        if (built.status === 'pass') write(`BUILT ${item.name} ${ended}`);
        else {
          result = { status: built.status, elapsedMs: built.elapsedMs, output: built.output, detail: `the build ended ${ended}; the test did not run`,
            ...(item.eventLimitMs === undefined ? {} : { tests: 0 }) };
        }
        running.set(item.name, performance.now());
      }
      if (result === null) {
        write(`RUN  ${item.name} (${running.size} running, ${limit === undefined ? 'no runner limit' : `limit ${seconds(limit)}s`})`);
        result = await runOne(item, limit, env, outputPath, recorders, processFolder());
      }
      running.delete(item.name);
      if (entry) {
        Object.assign(entry, { status: result.status, ended_us: nowUs(), elapsed_ms: Math.round(result.elapsedMs), detail: result.detail });
        saveManifest();
      }
      results.set(item.name, result);
      const label = { pass: 'PASS', fail: 'FAIL', timeout: 'TIME' }[result.status];
      write(`${label} ${item.name} ${seconds(result.elapsedMs)}s${result.detail ? ` ${result.detail}` : ''}`);
      if (result.status !== 'pass') for (const line of result.output.split('\n')) if (line !== '') write(`  ${line}`);
    }
  };
  try {
    await Promise.all(Array.from({ length: Math.min(concurrency, tests.length) }, worker));
  } finally {
    clearInterval(beat);
    usage.stop();
    temporary.remove();
  }
  if (run) {
    manifest.finished_us = nowUs();
    saveManifest();
  }
  const slowest = [...results].map(([name, result]) => ({ name, elapsedMs: result.elapsedMs }))
    .sort((a, b) => b.elapsedMs - a.elapsedMs).slice(0, slowCount);
  write(`SLOWEST ${slowest.map((item) => `${item.name} ${seconds(item.elapsedMs)}s`).join(', ')}`);
  const count = (status) => [...results.values()].filter((result) => result.status === status).length;
  const statuses = `${count('pass')} pass, ${count('fail')} fail, ${count('timeout')} timeout in ${seconds(performance.now() - begun)}s`;
  let passed = count('pass') === results.size;
  if (tests[0].eventLimitMs === undefined) write(`TOTAL ${results.size} tests: ${statuses}`);
  else {
    // The processes of the run report their test events, so each is a file whose tests the total counts.
    const plural = (number, noun) => `${number} ${noun}${number === 1 ? '' : 's'}`;
    const ran = [...results.values()].reduce((sum, result) => sum + result.tests, 0);
    write(`TOTAL ${plural(ran, 'test')} ran in ${plural(results.size, 'file')}: ${statuses}`);
    if (ran === 0) {
      write(`FAIL no test ran in the ${plural(results.size, 'file')} of the run`);
      passed = false;
    }
  }
  return { results, slowest, passed };
}
