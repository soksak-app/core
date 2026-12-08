// Connects to the local endpoint of a running example application, prepares its state and records drags.
//
// The checks do not launch the application. The application must already run with `--config-dir
// <tmpdir>/soksak-check-<app>`, and the harness connects through the endpoint.json of that folder. The specification is
// in docs/spec/endpoint.md and docs/spec/exposure.md.
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { appendFileSync, closeSync, existsSync, openSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { loadavg, tmpdir } from "node:os";
import { basename, dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { connectThroughSok, EndpointError } from "@soksak/client";
import { STALL_AFTER, announceStall, pageProcesses, plannedLength, sampleStall, stallDeadline } from "./stall-sample.mjs";
import { untilEndpoint } from "./endpoint-wait.mjs";
import { joinedFailure } from "./failure.mjs";
import { endWatches } from "./folder-wait.mjs";
import { readEvents, sessionEventBoot, sessionEventStart } from "./event-log.mjs";
import { judgeNotices, judgeRecords, keepCapture, noticeDeclarations, noticeLine, recordDeclarations } from "./run-gate.mjs";
import { exitEvidence } from "./host-exit.mjs";
import { eventLine as eventLineOf } from "./event-log.mjs";
import { frames as listFrames } from "./frame.mjs";
import { PROFILE_FILE, readStills, requireNoLostStills, stillCounts } from "./stills.mjs";
import { policyFile, policyOfSetting, readPolicy, requireStored, untilPolicy } from "./log-policy.mjs";
import { policyAllows } from "@soksak/log-contract";
import { readPasteboard, restorableItems, restoreFailure, writePasteboard } from "./pasteboard.mjs";
import { mainPageApplications } from "./platform/platform.mjs";

// The launch declares the application executables that are checked. SOKSAK_BINARY_WAILSV3, SOKSAK_BINARY_TAURIV2, SOKSAK_BINARY_MYGO
// and SOKSAK_BINARY_GPUIKIT hold the executable path inside the bundle of each application
// (docs/operations/examples.md#window-checks). The checks of core find these paths in the build output folder and pass them on; the
// checks of other repositories declare the build to check themselves.
const declared = (name) => {
  const variable = `SOKSAK_BINARY_${name.toUpperCase()}`;
  const path = process.env[variable];
  if (!path) throw new Error(`${variable} is not set; it names the executable of the ${name} application to check`);
  return path;
};

// The applications that SOKSAK_APP may name, and the set that a session covers when SOKSAK_APP is unset.
export const APP_NAMES = ["wailsv3", "tauriv2", "mygo", "gpuikit"];

/**
 * The applications that a window session covers. SOKSAK_APP names one application of APP_NAMES, or several separated by commas; when
 * it is unset, the session covers every application of APP_NAMES. An application of the set whose executable is missing fails the
 * check (open), and an application outside the set is not opened.
 */
export function requiredApps(env) {
  if (!env.SOKSAK_APP) return [...APP_NAMES];
  const names = env.SOKSAK_APP.split(",");
  for (const [index, name] of names.entries()) {
    if (!APP_NAMES.includes(name)) throw new Error(`unknown SOKSAK_APP: ${name}`);
    if (names.indexOf(name) !== index) throw new Error(`SOKSAK_APP names ${name} twice`);
  }
  return names;
}

/**
 * Whether the required set holds every application of APP_NAMES, so that a check that compares the hosts of the session
 * with each other is part of the session; it then compares every application of APPS. A session of one application
 * compares nothing.
 */
export function requiresAll(env) {
  const names = requiredApps(env);
  return APP_NAMES.every((name) => names.includes(name));
}

/**
 * The command line sok beside the executable `binary`, with the suffix of that executable: `sok` beside the executable of a bundle
 * or a Linux application folder, and `sok.exe` beside `sok-<host>.exe` of a Windows application folder
 * (docs/spec/installation.md#application-forms).
 */
export function siblingSok(binary) {
  return join(dirname(binary), `sok${extname(binary)}`);
}

/**
 * The command line sok through which a session sends the requests of a check to the application: the member sok of the
 * application, else the sok beside its executable, which is the sok of its bundle.
 */
export function sokOf(app) {
  return app.sok ?? siblingSok(app.binary);
}

/** The applications to check: the executable, the command line sok of its bundle and the configuration folder. */
export const APPS = Object.fromEntries(requiredApps(process.env).map((name) => [name, {
  name,
  // The executable is read when it is used. Without a declaration, the check that tests that application fails and
  // names the variable.
  get binary() { return declared(name); },
  // Every request of a check goes through the command line sok of the bundle of the executable (docs/spec/cli.md#session), the
  // sok whose methods and core version match the application.
  get sok() { return siblingSok(declared(name)); },
  // default: without an explicit configuration directory or isolated root from the launch, window checks use a
  // disposable temporary endpoint directory.
  configDir: process.env.SOKSAK_CONFIG_DIR ?? join(process.env.SOKSAK_CONFIG_ROOT ?? tmpdir(), `soksak-check-${name}`),
}]));

/**
 * The processes of the applications of the run: each application of APP_NAMES whose configuration folder in the root of the run
 * holds an endpoint, whether or not the session checks it. A run starts every application of its root without activation, so a
 * check of the window order leaves their windows out of the windows of the applications that a person uses.
 */
export function runProcesses(env = process.env) {
  const root = env.SOKSAK_CONFIG_ROOT ?? tmpdir();
  return APP_NAMES.map((name) => join(root, `soksak-check-${name}`, "endpoint.json")).filter((file) => existsSync(file))
    .map((file) => JSON.parse(readFileSync(file, "utf8")).pid);
}

/**
 * The applications of APPS that have a main page on the platform of the run: their host draws the workbench in a web page; the mygo
 * host draws it in native UI and has no main page (docs/spec/hosts.md#mygo-host), and a gpuikit window has one only on macOS. A window
 * check whose subject is the main page or a modal web view iterates this list; every other window check iterates Object.values(APPS).
 * The list is read from the platform when a caller asks for it, so a platform without the operation fails only that caller.
 */
export async function mainPageApps() {
  const names = await mainPageApplications();
  return Object.values(APPS).filter((app) => names.includes(app.name));
}

/** Verifies that the running endpoint is not older than the current build. */
export function assertEndpointUsesCurrentBuild(endpoint, resolvedBinary, binaryMtimeMs) {
  if (endpoint.executable !== resolvedBinary) {
    throw new Error(`process ${endpoint.pid} runs ${endpoint.executable}, not ${resolvedBinary}; restart the application from this checkout`);
  }
  const startedMs = Date.parse(endpoint.started);
  if (!Number.isFinite(startedMs)) {
    throw new Error(`process ${endpoint.pid} has invalid endpoint start time ${endpoint.started}`);
  }
  if (!Number.isFinite(binaryMtimeMs)) {
    throw new Error(`current build has invalid modification time ${binaryMtimeMs}`);
  }
  if (binaryMtimeMs > startedMs + 1000) {
    throw new Error(
      `process ${endpoint.pid} started at ${endpoint.started} before the current build ` +
      `mtime ${new Date(binaryMtimeMs).toISOString()}; restart the application from this checkout`,
    );
  }
}

/**
 * The sequential-run lock between check files. A second check run fails without waiting. The lock file holds the number
 * of the owning process; when that process does not exist, the lock is a remnant and is replaced.
 */
const LOCK = join(tmpdir(), "sok-check.lock");

function running(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
}

let locked = false;
const sessionTails = new Map();
/** Rejects at once a duplicate session of a Node test that operates the windows of the same application. */
export async function acquireWindowCheckSlot(appName) {
  if (sessionTails.has(appName)) {
    throw new Error(
      `an application window check is already active for ${appName}; ` +
      "run the e2e package with its declared --test-concurrency=1 entry point",
    );
  }
  const current = {};
  sessionTails.set(appName, current);
  let released = false;
  return () => {
    if (released) throw new Error(`window check slot for ${appName} was released twice`);
    released = true;
    if (sessionTails.get(appName) === current) sessionTails.delete(appName);
  };
}

function lock() {
  if (locked) return;
  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      const fd = openSync(LOCK, "wx");
      writeFileSync(fd, String(process.pid));
      closeSync(fd);
      locked = true;
      process.once("exit", () => {
        try {
          if (readFileSync(LOCK, "utf8") === String(process.pid)) unlinkSync(LOCK);
        } catch (error) {
          // When the lock file does not exist, another run has already removed it. Any other error is reported.
          if (error.code !== "ENOENT") throw error;
        }
      });
      return;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
      const owner = Number(readFileSync(LOCK, "utf8"));
      if (owner === process.pid) {
        locked = true;
        return;
      }
      if (Number.isInteger(owner) && owner > 0 && running(owner)) {
        throw new Error(`window checks are already running in process ${owner} (${LOCK}); nothing was measured`);
      }
      unlinkSync(LOCK);
    }
  }
  throw new Error(`could not take the window check lock ${LOCK}`);
}

/**
 * Connects to one application. An application outside the required set returns null without reading its executable. An
 * application of the required set whose executable does not exist fails with an error that names the executable. The
 * connection is closed when the check ends.
 *
 * Verifies that the process of endpoint.json is the executable of this repository, so that the check does not test an
 * application of another checkout or an earlier build.
 */
/** The record of an application whose document did not answer a request until the test runner ended the check, in its configuration
 * folder (F351). */
const unresponsivePath = (configDir) => join(configDir, "unresponsive.json");

/** The error of an application that has a record of a document that stopped replying, or null without the record. */
function unresponsiveError(app, consequence = "this request is not sent") {
  const path = unresponsivePath(app.configDir);
  if (!existsSync(path)) return null;
  const record = JSON.parse(readFileSync(path, "utf8"));
  return new Error(`${app.name} stopped replying in the check "${record.check}" at ${record.request}, so ${consequence}; ${record.error}`);
}

/**
 * The record of an application whose host process exited, in its configuration folder. The check that finds the exit fails with
 * it, and each later check of the application is reported as not run because of it: those checks cannot run, and starting the
 * application again would hide the exit.
 */
const exitedPath = (configDir) => join(configDir, "exited.json");

/** Whether process pid runs; a process of another user that runs refuses the signal with EPERM. */
function processRuns(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
}

/** The process of endpoint.json when it names one that no longer runs, or null. */
function exitedEndpointPid(configDir) {
  let endpoint;
  try {
    endpoint = JSON.parse(readFileSync(join(configDir, "endpoint.json"), "utf8"));
  } catch {
    return null;
  }
  return Number.isInteger(endpoint?.pid) && !processRuns(endpoint.pid) ? endpoint.pid : null;
}

/** Records that the host process pid of the application exited, as the check named check found, and returns the failure of that check. */
function hostExited(app, pid, check, how) {
  const evidence = exitEvidence(app.configDir, pid);
  writeFileSync(exitedPath(app.configDir), `${JSON.stringify({ check, pid, evidence })}\n`);
  return new Error(`${app.name} process ${pid} ${how}, and its later checks do not run; ${evidence}`);
}

/** The reason that a check of the application does not run, when an earlier check found its host process exited, or null. */
function exitedReason(app) {
  const path = exitedPath(app.configDir);
  if (!existsSync(path)) return null;
  const record = JSON.parse(readFileSync(path, "utf8"));
  return `not run: ${app.name} process ${record.pid} exited, found by the check "${record.check}"; ${record.evidence}`;
}

// A Node after-hook failure prevents later after hooks from running. Own all
// sessions of a test in one hook, and report failures only after every session
// has run its full audit and released its connection and window-check slot.
const sessionFinishes = new WeakMap();
function afterSession(t, finish, dispose) {
  let finishes = sessionFinishes.get(t);
  if (!finishes) {
    finishes = [];
    sessionFinishes.set(t, finishes);
    t.after(async () => {
      const failures = [];
      try {
        for (const completion of finishes) {
          try { await completion.finish(); } catch (error) {
            failures.push(error);
            t.diagnostic(`session cleanup failed: ${error.stack ?? error}`);
          }
        }
        // Disposal is a parent-owned second phase: every session has finished
        // its audit, end mark, stall drain and connection/slot release first.
        for (const completion of finishes) {
          try { completion.dispose(!t.passed || failures.length > 0); } catch (error) {
            failures.push(error);
            t.diagnostic(`session recording disposal failed: ${error.stack ?? error}`);
          }
        }
      } finally {
        sessionFinishes.delete(t);
      }
      if (failures.length === 1) throw failures[0];
      if (failures.length) throw joinedFailure(`${failures.length} session cleanups failed`, failures);
    });
  }
  finishes.push({ finish, dispose });
}

export async function open(t, app, { clipboard = false, inactive = false, pasteboard: pasteboardName = null, gate = true } = {}) {
  if (typeof inactive !== "boolean") throw new TypeError("inactive must be a boolean");
  // The end gate (run-gate.mjs) holds every window check. Only the tests of this harness, whose recorded endpoint cases have no
  // window, open a session without it; `make check-app-tests` refuses a window check that passes `gate`.
  if (typeof gate !== "boolean") throw new TypeError("gate must be a boolean");
  if (typeof clipboard !== "boolean") throw new TypeError("clipboard must be a boolean");
  if (pasteboardName !== null && typeof pasteboardName !== "string") throw new TypeError("pasteboard must be the name of a pasteboard or null");
  if (!requiredApps(process.env).includes(app.name)) return null;
  if (!existsSync(app.binary)) {
    throw new Error(
      `${app.binary} does not exist; ${app.name} is in the window check set, so the check fails. Build the application ` +
        "or select another one with SOKSAK_APP.",
    );
  }
  // An application whose document did not reply in an earlier check of this configuration fails the check at once (F351).
  const stopped = unresponsiveError(app, "this check does not run");
  if (stopped) throw stopped;
  // An application whose host process exited in an earlier check reports this check as not run because of that exit; the check
  // that found the exit failed with it.
  const notRun = exitedReason(app);
  if (notRun !== null) {
    if (typeof t.skip === "function") t.skip(notRun);
    throw new Error(notRun);
  }
  // A host process that exited between checks leaves endpoint.json naming it: this check finds the exit and fails with it.
  const exited = exitedEndpointPid(app.configDir);
  if (exited !== null) throw hostExited(app, exited, t.name, `exited before the check "${t.name}", so nothing was measured`);
  lock();
  const releaseSlot = await acquireWindowCheckSlot(app.name);
  let client;
  try {
    client = await connectThroughSok({ configDir: app.configDir, sok: sokOf(app) });
  } catch (error) {
    releaseSlot();
    throw new Error(
      `${app.name} is not running, so nothing was measured (${error.message}). These checks drive an ` +
        "application that is already open and never open one themselves: a window that opens takes " +
        `the screen and the keyboard from whoever is using the machine. Start it once with ` +
        `\`${app.binary} --config-dir "${app.configDir}" --registry-ca "${join(process.env.SOKSAK_CONFIG_ROOT ?? tmpdir(), "soksak-check-registry-tls", "ca.pem")}" --system-notifications off\` ` +
        "after make create-test-certificates, and run them again.",
    );
  }
  const session = new Session(app, client);
  // The record of an application that stops replying names the check (F351).
  session.check = t.name;
  // Register ownership before any preparation can fail. A rejected open finishes
  // immediately; the after hook observes that completed cleanup without releasing twice.
  let finished;
  const pendingDisposal = [];
  // The close ends the sok session of the client, and the slot is released after its process ended, so no sok of this check
  // runs into the next one.
  const finish = () => finished ??= finishSessionAudit(t, session, async () => {
    try {
      session.client.close();
      await session.client.stopped;
    } finally { releaseSlot(); }
  }, pendingDisposal);
  afterSession(t, finish, preserve => disposeSessionRecordings(t, pendingDisposal, preserve));
  try {
    // The cleanup reads the errors after this position and the recordings beside these, so both are taken before a check of
    // the endpoint can end the session.
    session.eventStart = sessionEventStart(app.configDir);
    // The errors of this session are the errors of the host of this boot and of the processes it started (files of earlier boots are not judged).
    session.eventBoot = sessionEventBoot(app.configDir, client.endpoint.pid);
    session.recordingsBefore = recordingFolders(app.configDir);
    if (clipboard) {
      const pasteboard = readPasteboard(pasteboardName);
      session.cleanup(() => {
        const { items, skipped } = restorableItems(pasteboard);
        for (const line of skipped) t.diagnostic(`${app.name}: pasteboard ${line}`);
        const written = writePasteboard(items, pasteboardName);
        const failure = restoreFailure(items, written, readPasteboard(pasteboardName));
        if (failure !== null) throw new Error(`${app.name}: the pasteboard after the check differs from before it: ${failure}`);
      });
    }
    // Reverse cleanup order releases presses before restoring clipboard; input-source
    // restoration is inserted at the beginning and therefore runs after both.
    session.cleanup(async () => {
      for (const line of await session.releasePresses()) t.diagnostic(line);
    });
    const { endpoint } = client;
    if (endpoint.application !== app.name) {
      throw new Error(`${app.configDir}/endpoint.json belongs to ${endpoint.application}, not ${app.name}`);
    }
    assertEndpointUsesCurrentBuild(endpoint, realpathSync(app.binary), statSync(app.binary).mtimeMs);
    if (inactive) {
      const baseline = await inactiveObservation(session);
      session.verifyInactive = async () => {
        const after = await inactiveObservation(session);
        if (after.pid !== baseline.pid || after.started !== baseline.started) throw new Error(`${app.name}: inactive endpoint boot changed`);
        if (after.count !== baseline.count) {
          throw new Error(`${app.name}: activation count changed from ${baseline.count} to ${after.count}; ${await session.foregroundChanges()}`);
        }
        t.diagnostic(`${app.name}: inactive proof pid=${after.pid} started=${after.started} activation count ${baseline.count}→${after.count}, registered=true active=false`);
      };
    }
    await session.markTest("start", t.name);
    session.gate.enabled = gate;
    if (gate) await session.gateStart();
    return session;
  } catch (error) {
    try { await finish(); } catch (cleanupError) {
      finished = Promise.resolve();
      throw joinedFailure("session preparation and cleanup failed", [error, cleanupError]);
    }
    throw error;
  }
}

// This opt-in proof observes only this application's registered native source.
// Reread endpoint.json: a cached connection identity cannot establish boot stability.
async function inactiveObservation(session) {
  const { readEndpoint } = await import("@soksak/client");
  const state = await session.get("host.window");
  const endpoint = await readEndpoint(session.app.configDir);
  const connected = session.client.endpoint;
  if (!Number.isInteger(endpoint.pid) || endpoint.pid <= 0 || typeof endpoint.started !== "string" ||
      !Number.isFinite(Date.parse(endpoint.started)) || endpoint.pid !== connected.pid || endpoint.started !== connected.started) {
    throw new Error(`${session.app.name}: inactive endpoint boot differs from its connection`);
  }
  const observation = state?.activationObservation;
  if (state?.active !== false) {
    throw new Error(`${session.app.name}: inactive proof requires active:false; ${await session.foregroundChanges()}`);
  }
  if (observation?.registered !== true) throw new Error(`${session.app.name}: activation observation is not registered`);
  const count = observation.count;
  if (typeof count !== "string" || !/^(0|[1-9][0-9]*)$/.test(count) || BigInt(count) > 18_446_744_073_709_551_615n) {
    throw new Error(`${session.app.name}: activation count must be a canonical uint64 decimal string`);
  }
  return { pid: endpoint.pid, started: endpoint.started, count };
}

/** The names of the recording folders under logs/captures of the configuration folder; none without the folder. */
export function recordingFolders(configDir) {
  const captures = join(configDir, "logs", "captures");
  if (!existsSync(captures)) return [];
  return readdirSync(captures, { withFileTypes: true }).filter((entry) => entry.isDirectory()).map((entry) => entry.name);
}

/**
 * Runs every cleanup of the session in reverse order of registration and then calls close. When one cleanup fails (for
 * example, when the application does not respond), the remaining cleanups still run and the failures are reported
 * together. node:test does not print an error that the after hook throws for a check whose body already failed, so each
 * failure is also reported as a diagnostic.
 */
export async function finishSession(t, session, close) {
  // Direct callers own a complete single-session scope and retain immediate
  // disposal semantics. open() instead gives its parent hook the disposal plan.
  return finishSessionAudit(t, session, close);
}

function disposeSessionRecordings(t, folders, preserve) {
  const failures = [];
  for (const folder of folders) {
    if (preserve || failures.length) {
      t.diagnostic(`kept recording: ${folder}`);
      continue;
    }
    try { rmSync(folder, { recursive: true, force: true }); } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
  }
  if (failures.length === 1) throw failures[0];
  if (failures.length) throw joinedFailure(`${failures.length} recording disposals failed`, failures);
}

async function finishSessionAudit(t, session, close, pendingDisposal) {
  const failures = [];
  try {
    // The record of an application that does not reply is written before the cleanups, so their requests fail at once (F351).
    try {
      await session.checkEnded(t);
    } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
    // The screen and the notices that the body of the check left are read before its cleanups restore the window (run-gate.mjs).
    try {
      if (session.gate?.enabled) await session.gateBodyEnd(t);
    } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
    for (const clean of session.cleanups.reverse()) {
      try {
        await clean();
      } catch (error) {
        failures.push(error);
        t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
      }
    }
    // The cleanups stop the recordings that the check left, so their notes are told after them.
    for (const note of session.recordingNotes) t.diagnostic(`recording: ${note}`);
    // The cleanups may start stall samples too, so the samples are awaited after them and before the error audit.
    await settleStallSamples(t, session);
    // The notices of every window after the cleanups join those that the body left; a notice that the check did not declare
    // fails it, and the center is cleared so the next check starts without notices (run-gate.mjs).
    try {
      if (session.gate?.enabled) await session.gateNotices(t);
    } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
    // Every record of level error or warn written to the logs of the application during the check (the host, the workbench, the
    // native library, the plugins and every sidecar of its configuration folder) is kept as a diagnostic, and a record that the
    // check did not declare fails the check, as does a declaration that no record matched. A reload clears the error display of a
    // document, so the log decides. The log is read after the cleanups so that it includes the records they cause.
    try {
      await gateRecords(t, session);
    } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
    // A folder watch that a wait of the check started ends with the check (folder-wait.mjs).
    for (const error of await endWatches()) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
    // Verify after the test's own cleanups, before any successful evidence deletion.
    // A failed proof enters the normal preservation/error path.
    if (session.verifyInactive) {
      try { await session.verifyInactive(); } catch (error) {
        failures.push(error);
        t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
      }
    }
    // A failed check keeps every recording that its cleanups left so the frames remain available for diagnosis. A
    // recording that the check did not track is no recording of the check, so a successful check that leaves one fails and
    // preserves it.
    const left = recordingFolders(session.app.configDir).filter((name) => !session.recordingsBefore.includes(name))
      .map((name) => join(session.app.configDir, "logs", "captures", name));
    const remaining = left.map((folder) => ({ folder, identity: realpathSync(folder) }));
    const untracked = remaining.filter(({ identity }) => !session.recordings.has(identity)).map(({ folder }) => folder);
    if (left.length && (!t.passed || failures.length || untracked.length)) {
      if (untracked.length && t.passed && failures.length === 0) {
        const error = new Error(`${session.app.name}: the check left ${untracked.length} untracked recording${untracked.length === 1 ? "" : "s"}: ` +
          `${untracked.join(", ")}; the recordings were preserved`);
        failures.push(error);
        t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
      }
      for (const folder of left) t.diagnostic(`kept recording: ${folder}`);
    } else if (pendingDisposal) {
      pendingDisposal.push(...left);
    } else {
      for (const folder of left) {
        try {
          rmSync(folder, { recursive: true, force: true });
        } catch (error) {
          failures.push(error);
          t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
        }
      }
    }
    // The end of the test is marked after the cleanups, error audit and recording check, so the range in the log holds
    // every record they cause. The result is fail when the body, a cleanup, the audit or recording check failed. A session whose
    // preparation failed before its start mark marks no end, because the audit of the run refuses an end without a start.
    try {
      if (session.testName === t.name) await session.markTest("end", t.name, t.passed && failures.length === 0 ? "pass" : "fail");
    } catch (error) {
      failures.push(error);
      t.diagnostic(`cleanup failed: ${error.stack ?? error}`);
    }
  } finally {
    // The end mark is a request that may start a stall sample, and a sample stores its dump through the connection, so
    // every sample ends before the connection is closed.
    await settleStallSamples(t, session);
    await close();
  }
  if (failures.length === 1) throw failures[0];
  if (failures.length) throw joinedFailure(`${failures.length} cleanup steps failed`, failures);
}

/**
 * Judges the records of level error and warn that every process of the configuration folder wrote during the check against
 * its declarations (expectRecords, and the patterns of expectError for records of level error). A session that open() returned
 * flushes the event log of the host first, because the writer stores records at its next batch.
 */
async function gateRecords(t, session) {
  if (session.gate?.enabled) {
    try {
      await session.flushLog();
    } catch (error) {
      t.diagnostic(`${session.app.name}: the event log was not flushed before the record audit: ${error.message}`);
    }
  }
  const { events } = readEvents(session.app.configDir, session.eventStart, session.eventBoot);
  const { lines } = judgeRecords(events, []);
  for (const line of lines) t.diagnostic(`application record: ${line}`);
  // A pattern of expectError declares a record of level error of any event, as the audit of the run reads it; a pattern that no
  // record of level error matched is missing, as a declaration of expectRecords is.
  const held = new Set();
  const legacy = events.filter((event) => {
    if (event.level !== "error") return true;
    const line = eventLineOf(event);
    const patterns = session.expectedErrors.filter((pattern) => { pattern.lastIndex = 0; return pattern.test(line); });
    for (const pattern of patterns) held.add(pattern);
    return patterns.length === 0;
  });
  const judged = judgeRecords(legacy, session.gate?.records ?? []);
  const undeclared = judged.undeclared;
  const missing = [...session.expectedErrors.filter((pattern) => !held.has(pattern) && !session.errorsMayBeAbsent?.has(pattern))
    .map((pattern) => `error ${pattern}${session.errorReasons?.has(pattern) ? ` (${session.errorReasons.get(pattern)})` : ""}`), ...judged.missing];
  const failed = [];
  if (undeclared.length) failed.push(`the application wrote ${undeclared.length} record${undeclared.length === 1 ? "" : "s"} of level error or warn that the check did not declare:`, ...undeclared);
  if (missing.length) failed.push(`${missing.length} declared record${missing.length === 1 ? "" : "s"} that the application did not write:`, ...missing);
  if (failed.length) throw new Error(`${session.app.name}: ${failed.join("\n")}`);
}

/**
 * Waits for every stall sample that the session holds, including a sample that starts while it waits, and reports each as a
 * diagnostic: the line of the recorded threads, or the reason why the host was not sampled. A sample is a record of the
 * check, as a recording is, so a sample that the machine or the sample tool does not finish leaves the result of the check
 * to what the check judges (docs/operations/examples.md#window-checks).
 */
async function settleStallSamples(t, session) {
  while (session.stallSamples.size) {
    const held = [...session.stallSamples];
    session.stallSamples.clear();
    for (const { line, error } of await Promise.all(held)) t.diagnostic(`stall sample: ${line ?? error.message}`);
  }
}


/** The connection to one application. A request targets one window. */
export class Session {
  /**
   * `options.stallAfter` is the delay after the planned length of a request when its stall is sampled (STALL_AFTER by default).
   */
  constructor(app, client, { stallAfter = STALL_AFTER } = {}) {
    if (typeof stallAfter !== "number" || !Number.isFinite(stallAfter) || stallAfter < 0) throw new Error("Session needs a stall delay of 0 or more ms");
    this.app = app;
    this.client = client;
    this.stallAfter = stallAfter;
    this.window = "main";
    this.cleanups = [];
    this.recordings = new Set();
    this.recordingNotes = [];
    this.inputSourceRestore = { original: null, capture: null, requester: this };
    // The location of the application log that the check starts reading and the format of the errors that the check
    // declares it causes. finishSession uses them.
    this.expectedErrors = [];
    this.errorReasons = new Map();
    this.errorsMayBeAbsent = new Set();
    // The declarations of the end gate of the check (run-gate.mjs): the records and the notices that the check causes on purpose,
    // the text of what the capture at its end must show, the notices that its body left, and whether the gate takes a still itself.
    // `enabled` is set by open() once the session is prepared, so every check that opens a session passes the gate.
    this.gate = { enabled: false, records: [], notices: [], shows: null, bodyNotices: [], before: new Map(), capturing: false };
    // The recording folders that existed when the session opened. finishSession judges a folder not in this set as a
    // recording that the check left.
    this.recordingsBefore = [];
    // The synthetic presses that stay open from the delivered down until the up of the same button is delivered. They
    // are found by window and button (docs/spec/exposure.md).
    this.presses = new Map();
    // The stall samples that requests of the session started after STALL_AFTER, each as a promise of {line} or {error}.
    // finishSession waits for each one and reports it, so no sample process outlives the check.
    this.stallSamples = new Set();
    // The start of each of those samples is announced as the event "started" with the text that names its request, so a check that
    // waits for a stall waits on the event.
    this.stalls = new EventEmitter();
    // The display time that presented() read last; the planned length of a stop of a recording counts from it.
    this.displayed = undefined;
    // The requests of the session that have no answer yet, by a key of each request, with the text that names it. checkEnded reads
    // them when the test runner ends the check (F351).
    this.unanswered = new Map();
    // The moment the session opened. step writes the time of each step from it.
    this.started = performance.now();
    // The waits of until that have not ended, each {name, message, seen, last}: the status, the text of the wait and the last
    // value that the status had. checkEnded names them when the test runner ends the check at its limit.
    this.waits = new Set();
  }

  /**
   * Records the application as not replying when the test runner ended the check at its limit while a request of the session had no
   * answer (F351). No request of the window ends by time (docs/spec/exposure.md: a command has no time limit), so that end of the check
   * is the event that shows a document that does not reply. The record names the check, the requests and the stall records that those
   * requests started, and each later request and check of the application fails at once with it. A check that ended in another way
   * leaves no record: a request that it left in flight can still be answered.
   */
  async checkEnded(t) {
    if (t.error?.failureType !== "testTimeoutFailure") return;
    // A wait has no time limit, so the end of the check at its limit is the event that shows a status that did not come.
    for (const wait of this.waits) {
      const last = wait.seen ? `the last value was ${JSON.stringify(wait.last)}` : "no value came";
      t.diagnostic?.(`${this.app.name}: the check ended at its limit while it waited for ${wait.name}: ${wait.message}; ${last}`);
    }
    if (this.unanswered.size === 0) return;
    const requests = [...this.unanswered.values()].join(", ");
    // Each sample ends by the end of its sample process, and a request pending after STALL_AFTER started it long before the limit.
    const records = (await Promise.all([...this.stallSamples])).map(({ line, error }) => line ?? error.message);
    const error = [`${requests} had no answer when the test runner ended the check: ${t.error.message}`, ...records].join("; ");
    writeFileSync(unresponsivePath(this.app.configDir), `${JSON.stringify({ check: this.check ?? t.name, request: requests, error })}\n`);
    t.diagnostic?.(`${this.app.name} does not reply, so its later checks fail at once: ${error}`);
  }

  /** Writes a step that the check starts with its time since the session opened, so a check that its test time limit
   * ends names the step that ran. */
  step(what) {
    process.stderr.write(`step ${this.app.name} +${((performance.now() - this.started) / 1000).toFixed(1)} s ${what}\n`);
  }

  /**
   * Quits the application through diagnostics.host.relaunch, which starts it again with the same executable and arguments,
   * connects to the new process once it has written its endpoint.json and waits until its page is ready
   * (docs/spec/endpoint.md#diagnostic-builds). The new process reads the files that the check left in the configuration
   * folder, such as the log policy.
   */
  async relaunch() {
    const previous = this.client.endpoint.pid;
    // The watch starts before the request, so an endpoint that the new process writes at once is not missed. The wait ends by
    // that endpoint and has no time limit: a process that no process replaces holds the check until the limit of the test.
    // The wait can end with an error while the request still awaits its answer, so its outcome is taken as a value at once and
    // judged after the answer; a rejected promise that no handler has taken is an unhandled rejection of the process.
    const next = untilEndpoint(this.app.configDir, previous).then((endpoint) => ({ endpoint }), (error) => ({ error }));
    this.step(`relaunch process ${previous}`);
    await this.request("diagnostics.host.relaunch");
    const outcome = await next;
    if (outcome.error) {
      // A process that exited and that no process replaced is an exit of the application, which ends its later checks too.
      if (processRuns(previous)) throw outcome.error;
      throw hostExited(this.app, previous, this.check ?? null,
        `exited in the check "${this.check}" and no process took its place (${outcome.error.message})`);
    }
    const { endpoint } = outcome;
    this.client.close();
    await this.client.stopped;
    this.client = await connectThroughSok({ configDir: this.app.configDir, sok: sokOf(this.app) });
    if (this.client.endpoint.pid !== endpoint.pid) {
      throw new Error(`${this.app.name}: the relaunch connected to process ${this.client.endpoint.pid}, not ${endpoint.pid}`);
    }
    this.step(`relaunched as process ${endpoint.pid}`);
    // The new process writes endpoint.json before its page loads, and the page answers the status and command requests of
    // the check and of its cleanups, so the relaunch ends when every window reports a ready page.
    await this.until("host.windows", (list) => list.length > 0 && list.every((w) => w.ready),
      `the page of process ${endpoint.pid} did not become ready`);
  }

  /** Cleanups to run before the connection is closed. They run in reverse order of registration. */
  cleanup(fn) {
    this.cleanups.push(fn);
  }

  /**
   * Registers steps as separate cleanups that run in the given order. Each step runs also when a step before it failed, and the
   * failures are reported together with those of the other cleanups, so a step that fails leaves no later restoration undone
   * for the checks that follow.
   */
  cleanupSteps(...steps) {
    for (const step of [...steps].reverse()) this.cleanup(step);
  }

  /** Registers a capture folder so the session removes it only after the whole check succeeds. */
  /**
   * Tells what `judge` throws about the recording in `frames` as a diagnostic of the check (finishSession) and returns
   * nothing: a recording is the log of a check, and a check that is not a check of the recording does not fail on it.
   */
  noteRecording(judge, frames) {
    try {
      judge();
    } catch (error) {
      this.recordingNotes.push(`${frames}: ${error.message}`);
    }
  }

  trackRecording(frames) {
    if (typeof frames !== "string" || frames === "") throw new Error("trackRecording requires a frame folder");
    const identity = realpathSync(frames);
    this.recordings.add(identity);
    return identity;
  }

  /**
   * The format of the error lines that this check causes on purpose and that are written to the application log, with the reason
   * why the check causes them. Those errors are not a failure of the check; a pattern that no error line of the check matched is,
   * unless `absent` says why the line may not be written (a race that the check cannot hold, such as a kill that meets no write).
   */
  expectError(pattern, reason, { absent } = {}) {
    if (!(pattern instanceof RegExp)) throw new Error("expectError needs a RegExp");
    if (absent !== undefined && (typeof absent !== "string" || absent.trim().length < 8)) {
      throw new Error(`expectError ${pattern}: absent must say in at least 8 characters why the line may not be written`);
    }
    if (typeof reason !== "string" || reason.trim().length < 8) {
      throw new Error(`expectError ${pattern} needs a reason of at least 8 characters that says why the check causes it, found ${JSON.stringify(reason)}`);
    }
    this.expectedErrors.push(pattern);
    this.errorReasons.set(pattern, reason);
    if (absent !== undefined) this.errorsMayBeAbsent.add(pattern);
    this.appendMark({ kind: "expect_error", pattern: pattern.source, flags: pattern.flags, reason });
  }

  /**
   * Declares the records of level error or warn that the check causes on purpose: each `{event, match, reason}` names the event of
   * the catalog, a RegExp that its line holds and why the check causes it. A record of these levels that no declaration holds fails
   * the check, and so does a declaration that no record of the check matched (run-gate.mjs).
   */
  expectRecords(list) {
    const declared = recordDeclarations(list);
    this.gate.records.push(...declared);
    for (const item of declared) for (const event of item.events) {
      this.appendMark({ kind: "expect_record", event, pattern: item.match?.source ?? "(?:)", flags: item.match?.flags ?? "", reason: item.reason });
    }
  }

  /**
   * Declares the notices that the check leaves on purpose in `core.notices` of a window: each `{kind, match, reason}`. A notice that
   * no declaration holds fails the check, and so does a declaration that no notice matched (run-gate.mjs).
   */
  expectNotices(list) {
    this.gate.notices.push(...noticeDeclarations(list));
  }

  /** States what the capture of each window at the end of the check must show, for the index of the captures of the run. */
  showsAtEnd(text) {
    if (typeof text !== "string" || text.trim() === "") throw new Error("showsAtEnd needs the text of what the screen must show");
    this.gate.shows = text;
  }

  /** The windows that the application lists now (`windows.list`), whose page is ready. */
  async gateWindows() {
    const list = await this.client.request("windows.list");
    return list.filter((item) => item.ready).map((item) => item.window);
  }

  /** The evidence folder of the run: SOKSAK_RUN_FOLDER, or the folder `evidence` of the configuration folder outside a run. */
  evidenceFolder() {
    return process.env.SOKSAK_RUN_FOLDER || join(this.app.configDir, "evidence");
  }

  /**
   * The notices that each window holds when the check starts. They belong to no check: the gate clears the center at the end of each
   * check, so only the start of the application or the time between two checks leaves one. An entry that the check does not change
   * is told as a diagnostic at its end and not judged; an entry that it adds or merges into is judged (gateNotices).
   */
  async gateStart() {
    for (const window of await this.gateWindows()) {
      const { entries } = await this.request("status.get", { window, name: "core.notices" });
      for (const entry of entries) this.gate.before.set(`${window}\0${entry.id}`, { ...entry, window });
    }
  }

  /**
   * The end of the body of the check: a still of each window kept in the evidence of the run with what it must show, and the
   * notices of each window, which gateNotices judges with those left after the cleanups.
   */
  async gateBodyEnd(t) {
    const failures = [];
    const test = this.check ?? t.name;
    const shows = this.gate.shows ?? `the screen that the check "${test}" leaves: no toast and no notice that it did not declare`;
    // A window that closed after the list holds no screen and no notice: its read fails only while the application still lists it.
    const failed = async (window, message, error) => {
      if (!(await this.gateWindows()).includes(window)) {
        t.diagnostic(`${this.app.name}: window ${window} closed before the end gate read it: ${error.message}`);
        return;
      }
      failures.push(new Error(`${this.app.name}: ${message}: ${error.message}`, { cause: error }));
    };
    for (const window of await this.gateWindows()) {
      try {
        this.gate.capturing = true;
        const { path } = await this.request("diagnostics.capture.still", { window });
        const kept = keepCapture(this.evidenceFolder(), { source: path, test, app: this.app.name, window, shows, when: "end", own: true });
        t.diagnostic(`capture ${this.app.name} ${window}: ${kept}`);
      } catch (error) {
        await failed(window, `the capture of window ${window} at the end of the check failed`, error);
      } finally {
        this.gate.capturing = false;
      }
      try {
        const { entries } = await this.request("status.get", { window, name: "core.notices" });
        this.gate.bodyNotices.push(...entries.map((entry) => ({ ...entry, window })));
      } catch (error) {
        await failed(window, `core.notices of window ${window} could not be read at the end of the check`, error);
      }
    }
    if (failures.length === 1) throw failures[0];
    if (failures.length) throw joinedFailure(`${failures.length} end-of-check reads failed`, failures);
  }

  /**
   * Judges the notices of the check: those that the body left and those that every window holds after the cleanups, each once by
   * window and id. A notice that the check did not declare and a declaration that no notice matched fail the check. The center of
   * each window is then cleared, so the next check starts without notices.
   */
  async gateNotices(t) {
    const seen = new Map(this.gate.bodyNotices.map((entry) => [`${entry.window}\0${entry.id}`, entry]));
    const windows = await this.gateWindows();
    for (const window of windows) {
      const { entries } = await this.request("status.get", { window, name: "core.notices" });
      for (const entry of entries) seen.set(`${window}\0${entry.id}`, { ...entry, window });
    }
    const unchanged = (key, entry) => {
      const before = this.gate.before.get(key);
      return before !== undefined && before.count === entry.count && before.at === entry.at && before.text === entry.text;
    };
    for (const [key, entry] of seen) {
      if (unchanged(key, entry)) t.diagnostic(`notice ${this.app.name} ${entry.window} from before the check: ${noticeLine(entry)}`);
    }
    const entries = [...seen].filter(([key, entry]) => !unchanged(key, entry)).map(([, entry]) => entry);
    for (const entry of entries) t.diagnostic(`notice ${this.app.name} ${entry.window}: ${noticeLine(entry)}`);
    for (const window of windows) await this.request("command.run", { window, name: "core.notices.clear-all", params: {} });
    const { undeclared, missing } = judgeNotices(entries, this.gate.notices);
    const lines = [];
    if (undeclared.length) lines.push(`${undeclared.length} notice${undeclared.length === 1 ? "" : "s"} that the check did not declare:`, ...undeclared);
    if (missing.length) lines.push(`${missing.length} declared notice${missing.length === 1 ? "" : "s"} that no window showed:`, ...missing);
    if (lines.length) throw new Error(`${this.app.name}: ${lines.join("\n")}`);
  }

  /**
   * Declares that the test causes the event `event` (the full name of the catalog) in the logs of the application. The
   * judgment of the test by the log fails with the missing name when the range of the test holds no such event.
   */
  expectEvent(event) {
    if (typeof event !== "string" || event === "") throw new Error(`expectEvent needs an event name, found ${JSON.stringify(event)}`);
    this.appendMark({ kind: "expect_event", event });
  }

  /**
   * Closes this window with the ordinary close action. When the document of the closing window disappears before it
   * answers the request, the code is 1003, which also means the window is closed.
   */
  async close() {
    const code = await failure(this.run("host.window.close"));
    if (code !== null && code !== 1003) throw new Error(`${this.app.name}: closing ${this.window} failed with ${code}`);
  }

  /** A session that targets another window. It uses the same connection. */
  on(window) {
    const other = new Session(this.app, this.client);
    other.cleanups = this.cleanups;
    other.inputSourceRestore = this.inputSourceRestore;
    other.recordings = this.recordings;
    other.recordingNotes = this.recordingNotes;
    other.expectedErrors = this.expectedErrors;
    other.errorReasons = this.errorReasons;
    other.errorsMayBeAbsent = this.errorsMayBeAbsent;
    other.gate = this.gate;
    other.testName = this.testName;
    other.presses = this.presses;
    other.stallSamples = this.stallSamples;
    other.stalls = this.stalls;
    other.unanswered = this.unanswered;
    other.started = this.started;
    // The waits of every window of the check are named when the test runner ends it at its limit (checkEnded).
    other.waits = this.waits;
    other.window = window;
    return other;
  }

  /**
   * Sends one request of the window. It ends by its answer or by the close of the connection; it has no time limit
   * (docs/spec/exposure.md: a command has no time limit). A request pending after STALL_AFTER records the host threads.
   */
  request(method, params = {}, ...rest) {
    if (rest.length > 0) throw new TypeError(`request ${method} takes no options: a request ends by its answer or the close of the connection`);
    const what = `${this.app.name} ${method} ${params.name ?? ""}`.trimEnd();
    // A request to an application that did not reply, such as a cleanup of the same check, fails at once (F351).
    const stopped = unresponsiveError(this.app);
    if (stopped) return Promise.reject(stopped);
    this.step(`${method} ${params.name ?? ""}`.trimEnd());
    // When the host does not answer, the check records at that moment the threads of this host and of its page process
    // in the logs of the configuration folder (F69).
    const sample = async () => {
      const records = await sampleStall({
        host: this.client.endpoint.pid, pages: await pageProcesses(this.client.endpoint.pid), directory: join(this.app.configDir, "logs"),
      });
      // The host stores the path of its dump as an event so that the dump is found from the log (docs/spec/logging.md#entrances).
      const stored = await announceStall((name, params) => this.client.request(name, params), this.window, records);
      return `${records.join(", ")}; ${stored}`;
    };
    // The error keeps the name of the failed request. The code stays unchanged.
    const key = {};
    this.unanswered.set(key, what);
    const answer = this.client.request(method, { window: this.window, ...params }).catch((error) => {
      if (error instanceof EndpointError) error.message = `${what}: ${error.message}`;
      throw error;
    }).finally(() => this.unanswered.delete(key));
    const pending = whilePending(answer, what, sample, (text) => this.step(text),
      (started) => {
        this.stallSamples.add(started.then((line) => ({ line }), (error) => ({ error })));
        this.stalls.emit("started", what);
      },
      plannedLength(method, params, this.displayed), this.stallAfter);
    // A still that the check takes to judge the screen is kept in the evidence of the run with the index of the captures, so a
    // person reviews what the check judged (run-gate.mjs). The check keeps its own still folder.
    if (method !== "diagnostics.capture.still" || !this.gate.enabled || this.gate.capturing) return pending;
    const window = params.window ?? this.window;
    return pending.then((reply) => {
      const test = this.check ?? this.testName ?? "check";
      keepCapture(this.evidenceFolder(), { source: reply.path, test, app: this.app.name, window,
        shows: `a still that the check "${test}" judges`, when: "judged", own: false });
      return reply;
    });
  }

  get(name, surface) {
    return this.request("status.get", surface === undefined ? { name } : { name, surface });
  }

  run(name, params = {}, surface, ...rest) {
    if (rest.length > 0) throw new TypeError(`run ${name} takes no options: a command ends by its answer or the close of the connection`);
    return this.request("command.run", surface === undefined ? { name, params } : { name, params, surface });
  }

  rect(name, index, surface) {
    return this.request("element.rect", compact({ name, index, surface }));
  }

  act(name, action, { index, value, event, surface } = {}) {
    return this.request("element.act", compact({ name, action, index, value, event, surface }));
  }

  async pointer(x, y, phase, options = {}) {
    // The host emulates the activation of activate: true and waits for the active state of the web views itself
    // (docs/spec/exposure.md#methods); the check asks the system for nothing.
    const button = options.button ?? "left";
    // Each named pointer holds its own press of each button (docs/spec/exposure.md#named-pointers).
    const named = options.pointer === undefined ? {} : { pointer: options.pointer };
    const key = JSON.stringify([this.window, options.pointer ?? "main", button]);
    const delivered = () => {
      if (phase === "down") this.presses.set(key, { window: this.window, ...named, x, y, button });
      if (phase === "up") this.presses.delete(key);
    };
    try {
      const result = await this.request("input.pointer", { x, y, phase, ...options });
      delivered();
      return result;
    } catch (error) {
      // 1005 means that the press or release was delivered but the notification that the document received it was late.
      // The press state of the window changed as delivered.
      if (error.code === 1005) delivered();
      // 1013 means that an action of a person ended the gesture and the host released its press (docs/spec/exposure.md#named-pointers).
      if (error.code === 1013) this.presses.delete(key);
      // Whether the rejected event was a press or a release decides whether an open press remains, so the error names
      // the step and the location.
      error.message = `input.pointer ${phase} of the ${button} button at ${x},${y} in ${this.window}: ${error.message}`;
      throw error;
    }
  }

  /**
   * Sends up at its position for each press that the session left open. A rejected release leaves the press open, and
   * unless it is ended the check cannot press in that window (1008). While a person holds a button, input.pointer
   * rejects a release with 1007, so the cleanup first waits by notification until host.buttons reports mask 0, then
   * sends the release and requires that it is delivered (docs/spec/exposure.md). It returns a line with the waited time
   * for each ended press, in milliseconds on `clock` (performance.now by default), and it reports the presses that it
   * could not end together.
   */
  async releasePresses({ clock = () => performance.now() } = {}) {
    const failures = [];
    const released = [];
    for (const { window, pointer, x, y, button } of [...this.presses.values()]) {
      const session = this.on(window);
      try {
        const began = clock();
        await session.until("host.buttons", (value) => value.mask === 0, "a mouse button stayed pressed");
        const waited = Math.round(clock() - began);
        await session.pointer(x, y, "up", pointer === undefined ? { button } : { button, pointer });
        const of = pointer === undefined ? "" : ` of pointer ${pointer}`;
        released.push(`released open press: ${button}${of} at ${x},${y} in ${window} after host.buttons reported mask 0 (waited ${waited}ms)`);
      } catch (error) {
        const of = pointer === undefined ? "" : ` of pointer ${pointer}`;
        failures.push(new Error(`the synthetic ${button} press${of} at ${x},${y} in ${window} stayed open: ${error.message}`));
      }
    }
    if (failures.length === 1) throw failures[0];
    if (failures.length) throw joinedFailure(`${failures.length} synthetic presses stayed open`, failures);
    return released;
  }

  /**
   * Runs `action` under the layout trace of the host (diagnostics.layout.trace) and returns `{result, layouts}`: what `action`
   * returned and the layout transactions from the start of the trace to the end of `action`, in milliseconds on the clock of
   * diagnostics.clock, the clock of the event records. The trace stops also when `action` fails; that failure is the failure of
   * the call, with the failure of the stop joined to it.
   */
  async traceLayouts(action) {
    await this.request("diagnostics.layout.trace", { on: true });
    let result;
    try {
      result = await action();
    } catch (error) {
      try {
        await this.request("diagnostics.layout.trace", { on: false });
      } catch (stopError) {
        throw joinedFailure("the action under the layout trace failed and the trace did not stop", [error, stopError]);
      }
      throw error;
    }
    const { layouts } = await this.request("diagnostics.layout.trace", { on: false });
    return { result, layouts };
  }

  /**
   * Starts a recording. A recording is the log of a check, and a check that is not a check of the recording does not fail on
   * it: a start, a stop or a cleanup stop that fails, what is wrong with the stills (requireStillsArtifact) and the stills that
   * the recording lost (requireNoLostStills) are told as a diagnostic of the check (noteRecording). A recording that did not
   * start has no frames, its stop answers null and keep writes nothing. The returned stop sends diagnostics.capture.stop once
   * and answers its result, or null when it fails; when stop fails, the host may already have ended the recording, so a second
   * stop is not sent. The cleanup sends stop only if none was sent. finishSession removes the folder of a check that passes and
   * keeps it with a check that fails: the folder is the evidence of the failure. Stop writes its whole reply to stop.json, and
   * keep(name, value) writes a value that the check judged, such as its displayed
   * states, to <name>.json. A check of the recording itself judges it with judge(), which throws what failed or is wrong with
   * the stills of the stopped recording and returns their rows.
   */
  async record(params = {}) {
    // A recording reads the pixels of the window, whatever the windows of other applications in front of it: the capture reads
    // the window itself, and the recording holds the covered drawing until it stops (holdCovered), so the image regions and the
    // document regions of a covered window draw as they do on the screen and the window keeps its place in the window order.
    // A recording of a new window (newWindow) reads a window that the application creates after the start answers, so it holds
    // nothing of the requesting window.
    let release = async () => {};
    let asked;
    let started;
    try {
      asked = recordingOf(params);
      if (params.newWindow !== true) {
        const end = await holdCovered(this);
        // The end of the hold belongs to the recording, so an end that fails is told with it.
        release = () => end().catch((error) => { this.recordingNotes.push(`the hold of the covered drawing did not end: ${error.message}`); });
        this.cleanup(release);
      }
      started = await this.request("diagnostics.capture.start", asked);
      this.trackRecording(started.frames);
    } catch (error) {
      await release();
      this.recordingNotes.push(`the recording did not start: ${error.message}`);
      return {
        frames: null,
        stop: async () => null,
        judge: () => { throw error; },
        keep: () => {},
      };
    }
    const { frames } = started;
    let sent = false;
    let window;
    let startError;
    let stopError;
    this.cleanup(async () => {
      if (sent) return;
      sent = true;
      let result;
      try {
        result = await this.request("diagnostics.capture.stop", { after: 0 });
      } catch (error) {
        this.recordingNotes.push(`${frames}: the stop of the recording that the check did not stop failed: ${error.message}`);
        return;
      }
      // A recording whose start named no recorded window was told at its start.
      if (startError) return;
      this.noteRecording(() => requireNoLostStills(requireStillsArtifact(result, frames, asked, 0, stoppedWindow(result)),
        "the recording that the check did not stop"), frames);
    });
    // The window that the start names is part of the log of the recording: a start that names no recorded window is told,
    // and judge() fails on it.
    try {
      window = recordedWindow(started, asked, "start");
    } catch (error) {
      startError = error;
      this.recordingNotes.push(`${frames}: ${error.message}`);
    }
    // A recording of a new window starts before the window is shown, so its stop names the window that it recorded.
    const stoppedWindow = (result) => asked.newWindow === true ? recordedWindow(result, asked, "stop") : window;
    let stopped;
    return {
      frames,
      stop: async (options = {}) => {
        if (sent) throw new Error(`the stop was already sent for the recording ${frames}`);
        sent = true;
        let result;
        try {
          result = await this.request("diagnostics.capture.stop", options);
        } catch (error) {
          stopError = error;
          this.recordingNotes.push(`${frames}: the stop of the recording failed: ${error.message}`);
          return null;
        } finally {
          await release();
        }
        stopped = { result, after: options.after ?? 0 };
        this.noteRecording(() => writeFileSync(join(frames, "stop.json"), JSON.stringify(result)), frames);
        if (!startError) this.noteRecording(() => requireNoLostStills(requireStillsArtifact(result, frames, asked, stopped.after,
          stoppedWindow(result)), "the recording"), frames);
        return result;
      },
      judge: () => {
        if (startError) throw startError;
        if (stopError) throw stopError;
        if (!stopped) throw new Error(`the recording ${frames} was not stopped, so its stills cannot be judged`);
        return requireStillsArtifact(stopped.result, frames, asked, stopped.after, stoppedWindow(stopped.result));
      },
      keep: (name, value) => {
        if (!/^[a-z][a-z-]*$/.test(name)) throw new Error(`a kept value needs a plain name, not ${JSON.stringify(name)}`);
        this.noteRecording(() => writeFileSync(join(frames, `${name}.json`), JSON.stringify(value)), frames);
      },
    };
  }

  /**
   * Marks the start or the end of the test `name` in the event log of the application (`diagnostics.test.mark`) and appends
   * `{run, app, name, kind, boot, seq, ts_us}` to marks.jsonl in SOKSAK_RUN_FOLDER, so a test is a range of positions
   * `(boot, seq)`. `result` (`pass`, `fail` or `skip`) belongs to the end mark. Returns the position `{boot, seq}`.
   * The single condition: without SOKSAK_RUN_ID the check does not run under a test runner that keeps a run, so nothing is
   * marked and null is returned.
   */
  async markTest(kind, name, result) {
    const run = process.env.SOKSAK_RUN_ID;
    if (!run) return null;
    const folder = process.env.SOKSAK_RUN_FOLDER;
    if (!folder) throw new Error("SOKSAK_RUN_ID is set but SOKSAK_RUN_FOLDER is not; the runner sets both");
    const position = await this.request("diagnostics.test.mark", result === undefined ? { kind, name, run } : { kind, name, run, result });
    if (kind === "start") this.testName = name;
    this.appendMark({ kind, name, boot: position.boot, seq: position.seq });
    return position;
  }

  /**
   * Appends a record of the test under the run to marks.jsonl: `{run, app, config, name, ...record, ts_us}`, where `config`
   * is the configuration folder of the application, so the audit of a run finds the logs of the applications it used from
   * the marks. A declaration (`expect_error`, `expect_event`) belongs to the test that started in this session. Nothing is
   * written without SOKSAK_RUN_ID (see markTest).
   */
  appendMark(record) {
    const run = process.env.SOKSAK_RUN_ID;
    if (!run) return;
    const folder = process.env.SOKSAK_RUN_FOLDER;
    if (!folder) throw new Error("SOKSAK_RUN_ID is set but SOKSAK_RUN_FOLDER is not; the runner sets both");
    const name = record.name ?? this.testName;
    if (name === undefined) throw new Error(`${this.app.name}: the ${record.kind} declaration comes before the start mark of the test`);
    const ts_us = Math.round((performance.timeOrigin + performance.now()) * 1000);
    appendFileSync(join(folder, "marks.jsonl"), `${JSON.stringify({ run, app: this.app.name, config: this.app.configDir, name, ...record, ts_us })}\n`);
  }

  /**
   * The activations and deactivations of the application that the host log of this process holds, as one text for the failure of
   * a check that needs the application in the background: when it became active and which application was frontmost before, and
   * when it resigned and which application took the front. The two events pass every gate (docs/spec/logging.md#policy), so a
   * person who switched applications is told apart from a defect of the application. The log is flushed first; a failure to flush
   * or read is named in the text instead of hiding the failure of the check.
   */
  async foregroundChanges() {
    try { await this.flushLog(); } catch (error) { return `the event log was not flushed: ${error.message}`; }
    let events;
    try { ({ events } = readEvents(this.app.configDir, {}, sessionEventBoot(this.app.configDir, this.client.endpoint.pid))); } catch (error) { return `the event log was not read: ${error.message}`; }
    const at = (event) => new Date(event.ts_us / 1000).toISOString();
    const app = (pid, bundle) => `${bundle || "no application"}${pid ? ` (pid ${pid})` : ""}`;
    const lines = events.filter((event) => event.event === "native.app.activated" || event.event === "native.app.deactivated").map((event) =>
      event.event === "native.app.activated"
        ? `became active at ${at(event)} while ${app(event.fields?.previous_pid, event.fields?.previous_bundle)} was frontmost`
        : `resigned active at ${at(event)} to ${app(event.fields?.frontmost_pid, event.fields?.frontmost_bundle)}`);
    if (lines.length === 0) return "the host log of this process holds no activation or deactivation of the application";
    return `the application ${lines.slice(-4).join(", then ")}`;
  }

  /** Waits until the records the application wrote so far are in its event log. */
  flushLog() {
    return this.request("diagnostics.log.flush");
  }

  key(key, phase, options = {}) {
    return this.request("input.key", { key, phase, ...options });
  }

  /**
   * One step of a composition, as the input method of the system gives it to the text input client of the key responder
   * (input.text): `mark` with the marked text, `insert` with the committed text, or `unmark`. `options` holds `selection` and
   * `replacement`, each `{start, length}` in UTF-16 code units.
   */
  text(phase, text, options = {}) {
    return this.request("input.text", { phase, ...(text === undefined ? {} : { text }), ...options });
  }

  /**
   * Orders the window of the session in front of every window of its level without activating the application
   * (host.window.raise). It is an entry for an AI that uses the application; no window check calls it, because a check measures
   * a covered window (docs/spec/exposure.md#order-of-a-window).
   */
  raise() {
    return this.run("host.window.raise", {});
  }

  /**
   * Orders the window of the session behind every window of its level without changing the active application
   * (host.window.lower). Like raise, no window check calls it.
   */
  lower() {
    return this.run("host.window.lower", {});
  }

  /** A native click with press and release. */
  async click(x, y) {
    await this.until("host.buttons", (value) => value.mask === 0, "a mouse button stayed pressed");
    await this.pointer(x, y, "down");
    await this.until("host.buttons", (value) => value.mask === 0, "a mouse button stayed pressed");
    await this.pointer(x, y, "up");
  }

  /**
   * In activation-tier checks, moves the window to the left or right of the pointer so that the system pointer is
   * outside the window. The key window of an active application receives the pointer position as a move, so a pointer
   * inside the window would interleave a move between the synthetic press and release. When the window fits on neither
   * side, the window width is reduced to fit the wider side.
   */
  async keepPointerOutside() {
    const window = await this.get("host.window");
    const { pointer } = window;
    // Windows gives no pointer position while another desktop, such as that of a screen saver, takes the input.
    if (pointer.unknown !== undefined) throw new Error(`${this.app.name}: the host knows no pointer position: ${pointer.unknown}`);
    const inside = (rect) => pointer.x >= rect.x && pointer.x < rect.x + rect.width &&
      pointer.y >= rect.y && pointer.y < rect.y + rect.height;
    if (!inside(window.frame)) return;
    const screen = (await this.get("host.screens")).find((item) => inside(item));
    if (!screen) throw new Error(`${this.app.name}: the pointer ${JSON.stringify(pointer)} is on no screen`);
    const area = screen.visible;
    const left = Math.floor(pointer.x - area.x);
    const right = Math.floor(area.x + area.width - pointer.x) - 1;
    const width = Math.min(window.frame.width, Math.max(left, right));
    if (width < window.frame.width) {
      await this.run("host.window.resize", { width, height: window.content.height });
      await this.until("host.window", (value) => value.frame.width === width,
        `the window did not narrow to ${width} points beside the pointer`);
    }
    const frame = (await this.get("host.window")).frame;
    const x = left >= frame.width ? area.x : area.x + area.width - frame.width;
    const candidate = { x, y: frame.y, width: frame.width, height: frame.height };
    await this.run("host.window.move", { x, y: frame.y });
    try {
      await this.until("host.window", (value) => value.frame.x === x && !(value.pointer.x >= value.frame.x &&
        value.pointer.x < value.frame.x + value.frame.width && value.pointer.y >= value.frame.y &&
        value.pointer.y < value.frame.y + value.frame.height), "the window did not move away from the pointer");
    } catch (error) {
      let actual;
      try {
        actual = await this.get("host.window");
      } catch (readError) {
        throw joinedFailure(`${this.app.name}: pointer-outside placement failed and final geometry could not be read`, [error, readError]);
      }
      const details = {
        initialPointer: pointer,
        screenVisible: area,
        candidate,
        actual: { frame: actual.frame, pointer: actual.pointer },
      };
      error.message = `${error.message}; keepPointerOutside=${JSON.stringify(details)}`;
      throw error;
    }
  }

  /**
   * Selects the keyboard input source of `role` (`latin`, `korean` or `japanese`, docs/spec/endpoint.md) and restores the earlier
   * input source when the check ends. The current input source decides the characters of native keys, so a check that types
   * English selects the `latin` role first. The earlier input source is restored by the `source` value that the endpoint reported
   * for it, which the check never reads, so a person's input source without a role is restored too. Selecting an input source does
   * not activate a window.
   */
  async selectInputSource(role) {
    const inputSourceRestore = this.inputSourceRestore;
    if (!inputSourceRestore.capture) {
      inputSourceRestore.capture = this.request("diagnostics.input.source").then(({ source }) => {
        inputSourceRestore.original = source;
        this.cleanups.unshift(() => inputSourceRestore.requester.request("diagnostics.input.source", {
          restore: inputSourceRestore.original,
        }));
      });
    }
    await inputSourceRestore.capture;
    const selected = await this.request("diagnostics.input.source", { select: role });
    if (selected.current !== role) throw new Error(`${this.app.name}: input source ${role} was not selected (current ${selected.current})`);
  }

  /** A native key with press and release. */
  async press(key, options = {}) {
    await this.key(key, "down", options);
    await this.key(key, "up", options);
  }

  /**
   * Waits by notification until the status satisfies the predicate and returns that status value. The predicate returns true or
   * false (client watch refuses any other answer). A wait on a status of a surface starts when the
   * surface has registered the status, because a view surface registers its exposure after its phase `ready`. The wait has no
   * time limit: it ends by the value, a failed answer, an error of the predicate or the close of the connection.
   */
  async until(name, predicate, message, options = {}) {
    if (Object.hasOwn(options, "timeout")) throw new TypeError(`until ${name} takes no timeout: a wait ends by its event or the close of the connection`);
    const { surface, ...rest } = options;
    if (Object.keys(rest).length > 0) throw new TypeError(`until ${name} has no option ${Object.keys(rest).join(", ")}`);
    if (surface !== undefined) await this.registered(surface, [`status ${name}`]);
    this.step(`until ${name}`);
    const wait = { name, message, seen: false, last: undefined };
    this.waits.add(wait);
    const seen = (value) => {
      wait.seen = true;
      wait.last = value;
      return predicate(value);
    };
    return this.client.watch(this.window, name, seen, { surface }).finally(() => this.waits.delete(wait)).catch((error) => {
      // When the watch or the first value request fails, the error names the status. The code stays unchanged.
      if (error instanceof EndpointError) error.message = `${this.app.name} status ${name}: ${error.message}`;
      // A watch that ended by the close of the connection or by an error of the predicate names what did not arrive.
      else error.message = `${this.app.name}: ${message} (${error.message})`;
      throw error;
    });
  }

  /**
   * Waits until the surface has registered every entry of `entries` (`status <name>`, `command <name>` or `element <name>`, as
   * `core.surfaces` lists them). The phase `ready` of a view surface means that the view declared its composition; the view
   * registers its exposure after that (docs/spec/native-surfaces.md), so a check that runs a command or reads a status of a
   * new view waits here.
   */
  registered(surface, entries, message = `surface ${surface} did not register ${entries.join(", ")}`) {
    return this.until("core.surfaces", (surfaces) => surfaces.some((item) =>
      item.surface === surface && entries.every((entry) => item.exposes.includes(entry))), message);
  }

  /**
   * Collects every change of the status, including the value at the start of the watch. stop() ends the watch and
   * returns the collected values.
   */
  async collect(name) {
    const values = [];
    const off = this.client.on("status.changed", (params) => {
      if (params?.window === this.window && params?.name === name && params?.surface === undefined) {
        values.push(params.value);
      }
    });
    await this.request("status.watch", { name });
    values.push(await this.get(name));
    return {
      values,
      stop: async () => {
        await this.request("status.unwatch", { name });
        off();
        return values;
      },
    };
  }

  /**
   * Waits until the main page and the visible application document show the current layout. The result is the display
   * time { displayed } of that screen.
   */
  async presented() {
    const presented = await this.run("host.window.presented");
    // The planned length of a stop of a recording counts from the display time that the session read last.
    this.displayed = presented.displayed;
    return presented;
  }

  /** Waits until host.windows reports count windows and the page of every window is ready. */
  windows(count, message) {
    return this.until("host.windows", (list) => list.length === count && list.every((w) => w.ready), message);
  }

  /** The visible surfaces; with plugin given, only the surfaces of that plugin. The entries of core.surfaces. */
  async surfaces(plugin) {
    const all = await this.get("core.surfaces");
    return all.filter((surface) => surface.visible && (plugin === undefined || surface.plugin === plugin));
  }

  /**
   * Collects the transcript lines that the workbench reports. stop() turns the transcript off and returns the collected
   * lines. The workbench sends each line as the record workbench.record.info, declared in `catalog`; a policy file of the configuration
   * folder that does not store that record is an error at once that names the record and the policy
   * (docs/spec/logging.md#policy), because a wait on the lines would end only at its deadline.
   */
  async transcript(catalog) {
    if (catalog === undefined) throw new Error("transcript: give the catalog that declares workbench.record.info, the record of the transcript lines");
    requireStored(readPolicy(this.app.configDir), catalog, ["workbench.record.info"], policyFile(this.app.configDir));
    const lines = [];
    const off = this.client.on("diagnostics.log", (params) => {
      if (params?.window === this.window) lines.push(params.line);
    });
    await this.request("diagnostics.transcript", { on: true });
    return {
      lines,
      /** Waits until a line satisfies the predicate. The wait ends by that line or by the close of the connection. */
      until: (predicate, message, ...rest) => new Promise((resolve, reject) => {
        if (rest.length > 0) throw new TypeError("transcript until takes no time limit: it ends by its line or the close of the connection");
        let settled = false;
        const end = () => {
          settled = true;
          offCheck();
        };
        const check = () => {
          if (settled || !predicate(lines)) return;
          end();
          resolve(lines);
        };
        const offCheck = this.client.on("diagnostics.log", () => queueMicrotask(check));
        this.client.ended.then((error) => {
          if (settled) return;
          end();
          reject(new Error(`${this.app.name}: ${message} before ${error.message}:\n${lines.join("\n")}`));
        });
        check();
      }),
      stop: async () => {
        off();
        await this.request("diagnostics.transcript", { on: false });
        return lines;
      },
    };
  }
}

function compact(object) {
  return Object.fromEntries(Object.entries(object).filter(([, value]) => value !== undefined));
}

/**
 * Returns the promise unchanged and records the host threads when it is still pending `after` (STALL_AFTER by default) after its
 * planned length `planned` (F69), the milliseconds that plannedLength gives the request; stallDue decides that sample. The record ends
 * no wait. A request still pending then starts the host and page samples in the same turn, so a stall keeps its stacks, and a request
 * that runs as planned, as a drag whose pace a check measures, is never sampled while it runs.
 * The sample goes on after the promise answers, so hold receives its promise, which resolves to the reported line or rejects
 * with the reason of the failed sample; the session waits for it. The line also goes to report.
 */
export function whilePending(promise, what, sample, report, hold, planned = 0, after = STALL_AFTER) {
  if (typeof report !== "function") throw new Error("whilePending needs a report function");
  if (typeof hold !== "function") throw new Error("whilePending needs a hold function");
  if (typeof planned !== "number" || !Number.isFinite(planned) || planned < 0) throw new Error("whilePending needs a planned length of 0 or more ms");
  if (typeof after !== "number" || !Number.isFinite(after) || after < 0) throw new Error("whilePending needs a stall delay of 0 or more ms");
  const started = performance.now();
  const stall = setTimeout(() => {
    hold(sample().then(
      (text) => {
        const line = stallLine(what, planned, after, { text });
        report(line);
        return line;
      },
      (error) => {
        const line = stallLine(what, planned, after, { error });
        report(line);
        throw new Error(line);
      },
    ));
  }, Math.max(0, stallDeadline(started, planned, after) - performance.now()));
  return promise.finally(() => clearTimeout(stall));
}

/**
 * The line of a stall of `what` with the planned length `planned` and the stall delay `after`: the threads that the sample recorded,
 * or the reason why the sample failed (`outcome` is {text} or {error}).
 */
export function stallLine(what, planned, after, outcome) {
  const pending = planned === 0 ? `${what} still pending after ${after} ms`
    : `${what} still pending ${after} ms after its planned ${planned} ms`;
  if (outcome.error) return `${pending}; sampling the host failed: ${outcome.error.message}`;
  return `${pending}; the host's threads at that moment: ${outcome.text}`;
}

/** Returns the code of the EndpointError when the request fails, and null when it succeeds. */
export async function failure(promise) {
  try {
    await promise;
    return null;
  } catch (error) {
    if (error instanceof EndpointError) return error.code;
    throw error;
  }
}

/** The content size that both hosts use for a new window. The checks start from this size. */
const START = { width: 1200, height: 760 };

/**
 * Puts the window into the start state of a check. It closes the other windows, restores the size and position of the
 * window, opens the test project with the settings in a new layout (diagnostics.fixture), starts the workbench again and
 * verifies that no display failure occurred in between. Waiting for the surfaces of the layout is done by the
 * preparation of the repository that knows those surfaces.
 *
 * `log` is the value of the setting `diagnostics.log` that the check declares (docs/spec/logging.md#policy); the default
 * `{}` is the default policy, which stores only `error`. `reads` names the records below `error` that the check reads, declared
 * in `catalog`; a record that the declared policy does not store is an error before the preparation changes anything. The
 * performance trace stores its events in the class `call` at the level `debug`, so with `performanceTrace` the policy stores
 * that class at least at `debug`. A check that does not measure stores the class `lifecycle` at least at `info`, so a failed check
 * keeps the open and the close of each sidecar session; a check with `measure` runs under the policy that it declares, which is the
 * default policy without `log`. The preparation waits until the policy file of the configuration folder holds the policy.
 */
export async function prepareFixture(s, { settings = {}, performanceTrace = TRACE, log = {}, reads = [], catalog, measure = false } = {}) {
  if (Object.hasOwn(settings, "diagnostics.log")) {
    throw new Error("prepareFixture: the check declares its log policy with log, not with the setting diagnostics.log");
  }
  const traced = performanceTrace && !policyAllows(policyOfSetting(log), "call", "debug") ? { ...log, call: "debug" } : log;
  // A failed check keeps the lifecycle of its processes: a sidecar writes the open and the close of each session in the class
  // lifecycle at the level info, and a session that a view lost leaves no other record of who closed it. A check that measures
  // runs under the policy that it declares, because the policy has one level per class for every writer and the stored events
  // are part of the cost it measures.
  const kept = measure || policyAllows(policyOfSetting(traced), "lifecycle", "info") ? traced : { ...traced, lifecycle: "info" };
  const policy = policyOfSetting(kept);
  requireStored(policy, catalog, reads, "the declaration of the check");
  for (const window of await s.get("host.windows")) {
    if (window.window !== s.window) await s.on(window.window).close();
  }
  // The application writes endpoint.json before its page loads, and the page answers core.settings, so the preparation reads
  // the settings after the page of the window is ready.
  await s.windows(1, "extra windows did not close");
  // Remember the values before the preparation changes the settings. A person also uses the check application, so the
  // values return when the check ends (F129).
  await keepCommonSettings(s);
  await s.run("host.window.maximize", { on: false });
  await s.run("host.window.resize", START);
  await s.until("host.window", (w) => w.content.width === START.width && w.content.height === START.height,
    "the window did not return to its start size");
  await place(s);
  // A display failure during the fixture replacement is not covered up and passed by the normal state of the next
  // document.
  const verification = await s.collect("core.verify");
  const presentationErrors = [];
  const offErrors = s.client.on("diagnostics.log", (params) => {
    if (params?.window === s.window && /^error workbench host (syncSurfaces|presentSurfaces) failed:/.test(params.line)) {
      presentationErrors.push(params.line);
    }
  });
  const initial = verification.values.length;
  let records;
  try {
    await s.request("diagnostics.fixture", { settings: { ...settings, "diagnostics.performance": performanceTrace, "diagnostics.log": kept } });
    await untilPolicy(s.app.configDir, policy, { ended: s.client.ended });
    await s.presented();
    if (presentationErrors.length) {
      throw new Error(`test preparation reported presentation errors before reload: ${JSON.stringify(presentationErrors)}; ` +
        `native state: ${JSON.stringify(await s.get("host.window"))}`);
    }
    const before = (await s.get("core.window.workbench")).start;
    await s.run("host.window.reload");
    await s.until("core.window.workbench", (workbench) => workbench.start !== before && workbench.readyState === "complete",
      "the workbench did not start again");
  } finally {
    offErrors();
    records = await verification.stop();
  }
  const failed = records.slice(initial).flatMap((value) => value?.rows ?? [])
    .filter((row) => row.name === "Surface presentation" && !row.ok);
  if (failed.length) throw new Error(`test preparation reported presentation errors: ${JSON.stringify(failed)}`);
  if (presentationErrors.length) throw new Error(`test preparation reported presentation errors: ${JSON.stringify(presentationErrors)}`);
}

/**
 * Remembers the current shared settings and restores the changed values when the check ends. A check that changes
 * shared settings calls this after its preparation. The check application is also used by people, so a value changed by
 * a check must not remain.
 */
export async function keepCommonSettings(s) {
  // The common values, not the effective ones: a value that the project of the check overrides is not a common value.
  const before = (await s.get("core.settings")).common;
  s.cleanup(async () => {
    const now = (await s.get("core.settings")).common;
    const patch = Object.fromEntries(Object.entries(before)
      .filter(([key, value]) => JSON.stringify(now[key]) !== JSON.stringify(value)));
    if (Object.keys(patch).length) await s.run("core.settings.set", { patch, scope: "common" });
  });
}

/**
 * The window position that is fixed for each check application, in the visible work area `area` of the main screen,
 * for a window of the frame `frame`. All four sit at the top edge of the area: wailsv3 at the left edge, tauriv2 at the
 * right edge, mygo horizontally centred, at `area.x + floor((area.width - frame.width) / 2)`, and gpuikit halfway between
 * mygo and tauriv2, at `area.x + floor(3 * (area.width - frame.width) / 4)`. The centre differs from
 * both edge positions whenever the window is narrower than the area, and it keeps the window inside the area as the two
 * edge positions do; it is rounded down so that, like the edge positions of an area and a frame in whole points, it is
 * a whole point. The window position of a check therefore does not depend on the position that an earlier check moved
 * it to. When the work area is narrower than the sum of two window widths, the windows overlap. Two
 * windows at the same position do not hide each other completely (the shadow of the window is visible, V5-86), and a
 * window of another application can cover a check window regardless of this position.
 */
export function windowPosition(name, area, frame) {
  const left = {
    wailsv3: area.x,
    tauriv2: area.x + area.width - frame.width,
    mygo: area.x + Math.floor((area.width - frame.width) / 2),
    gpuikit: area.x + Math.floor((3 * (area.width - frame.width)) / 4),
  };
  if (!Object.hasOwn(left, name)) throw new Error(`windowPosition: unknown application ${name}`);
  return { x: left[name], y: area.y };
}

/** Moves the window of the session to its windowPosition. Moving a window does not activate the application. */
async function place(s) {
  const [screen] = await s.get("host.screens");
  const { frame } = await s.get("host.window");
  const { x, y } = windowPosition(s.app.name, screen.visible, frame);
  if (frame.x === x && frame.y === y) return;
  await s.run("host.window.move", { x, y });
  await s.until("host.window", (w) => w.frame.x === x && w.frame.y === y, `the window did not move to its check frame ${x},${y}`);
}

// SOKSAK_PERFORMANCE_TRACE=1 turns the performance trace on in every check preparation to keep the order of
// registration losses. Other values are rejected.
export const TRACE = { undefined: false, "1": true }[process.env.SOKSAK_PERFORMANCE_TRACE];
if (TRACE === undefined) throw new Error(`SOKSAK_PERFORMANCE_TRACE must be unset or 1, not ${process.env.SOKSAK_PERFORMANCE_TRACE}`);

/**
 * One line of a diagnostic that tells the stop reply `stopped` of a recording: its folder, its stills and its longest gap, or that
 * the recording has no reply because it did not start or did not stop, which the recording diagnostics of the check tell.
 */
export function recordingSummary(stopped) {
  if (!stopped) return "no recording reply (the recording diagnostics tell why)";
  return `recording ${stopped.frames}: ${stopped.count} stills, ${stopped.missed} missed and ${stopped.late} late stills, ` +
    `longest gap ${stopped.longestGap}ms`;
}

/**
 * Runs a boundary drag with the host clock. Every drag answers `ticks`, the time of each step, and `layouts`, its layout
 * transactions, on the clock of diagnostics.clock. With capture, it also records the window and returns the frame folder. The
 * recording is the log of the drag: it is removed when the check passes and kept when the check fails.
 *
 * Fails when the drag does not run at the requested rate. A pass of a slow drag is not a pass, and a second drag that
 * runs at the rate would make the check pass by chance, so the first drag that is not paced fails the check.
 */
export async function drag(s, plan, { capture = false } = {}) {
  const result = await dragOnce(s, plan, capture);
  if (!paced(result)) {
    // The waits before the presses are not in took; they and the load of the machine tell a late host from a busy one.
    throw new Error(
      `the drag did not run at the rate it was asked to: it took ${result.took}ms for ${result.asked}ms, not between ` +
        `${Math.round(result.asked / MARGIN)}ms and ${Math.round(result.asked * MARGIN)}ms; pressWaits ` +
        `${JSON.stringify(result.pressWaits ?? null)}; ${handling(result.handled)}; ${delivering(result.deliveries)}; 1-minute load average ${loadavg()[0].toFixed(2)}. The steps come ` +
        "from the host, whose clock is not held wherever the window is. Nothing was measured: an unrendered area " +
        "shows itself at the speed a person drags at, and a slow drag passing is not a pass.",
    );
  }
  return result;
}

const MARGIN = 1.25;

/**
 * The time that the application spent handling the steps of a drag, from `handled`, the milliseconds of each step that the
 * reply of diagnostics.drag carries (docs/spec/endpoint.md): a slow drag whose steps took the time inside the application
 * differs from one whose host clock ran late.
 */
function handling(handled) {
  if (!Array.isArray(handled) || handled.length === 0) return "handled not reported";
  const sum = handled.reduce((total, ms) => total + ms, 0);
  return `handled ${Math.round(sum)}ms in ${handled.length} steps, the longest ${Math.round(Math.max(...handled))}ms`;
}

/**
 * The time that the window took to receive the inputs of a native drag, from `deliveries`, the milliseconds of the delivery
 * of each press, step and release that the reply of diagnostics.drag carries (docs/spec/endpoint.md): a slow drag whose
 * inputs waited for the window differs from one whose steps came late.
 */
function delivering(deliveries) {
  if (!deliveries) return "deliveries not reported";
  const part = (name, values) => {
    const sum = values.reduce((total, ms) => total + ms, 0);
    return `${name} in ${sum}ms, the longest ${values.length === 0 ? 0 : Math.max(...values)}ms`;
  };
  return `delivered ${part("presses", deliveries.press)}, ${part("steps", deliveries.step)}, ` +
    part("releases", deliveries.release);
}

const paced = ({ took, asked }) => took <= asked * MARGIN && took >= asked / MARGIN;

/** The most stills that one recording plans (docs/spec/endpoint.md, diagnostics.capture.start). */
const MOST_STILLS = 4096;

/**
 * The start arguments of a recording asked for with `params`: a recording without its own `gap` takes a still at each frame of
 * its window (docs/spec/endpoint.md, diagnostics.capture.start), so it follows the frames that the display delivers and assumes
 * no refresh rate, and it plans as many stills as a recording holds unless `params` asks for its own `seconds` or `frames`, so
 * it records until the check stops it. The judgments read the refresh period of each time from the display link of the
 * recording.
 */
function recordingOf(params) {
  const asked = { ...params };
  if (asked.seconds === undefined && asked.frames === undefined) asked.frames = MOST_STILLS;
  return asked;
}

/**
 * The number of stills that a recording started with `{gap, seconds}`, `{gap, frames}` or `{frames}` plans: `frames`, or one
 * still at each multiple of `gap` (ms) before the end of `seconds`.
 */
export function plannedStills({ gap, seconds, frames }) {
  return frames ?? Math.ceil(seconds * 1000 / gap);
}

/**
 * The window that a recording started with `asked` records, as the reply `reply` of its `which` (start, stop or drag) names it:
 * a window number for a recording of a window, and null for a recording of the display (`asked.display`), which takes every
 * window of the application on the display, and for the start of a recording of a new window (`asked.newWindow`), whose window
 * the application shows after the start.
 */
export function recordedWindow(reply, asked, which) {
  const { window } = reply;
  const none = asked.display === true ? "display" : asked.newWindow === true && which === "start" ? "new window" : null;
  if (none) {
    if (window !== null) {
      throw new Error(`the ${which} reply of a ${none} recording names the recorded window ${JSON.stringify(window)}, not null`);
    }
    return null;
  }
  if (!(Number.isSafeInteger(window) && window > 0)) {
    throw new Error(`the ${which} reply of a window recording names the recorded window ${window === undefined ? "undefined"
      : JSON.stringify(window)}, not a window number`);
  }
  return window;
}

/**
 * Checks the still recording that a stop reply `result` of the recording in `frames`, started with `asked` ({gap, seconds},
 * {gap, frames} or {frames}), recording the window `window` (recordedWindow) and stopped after the time `after` (ms), names: the
 * recorded window, each written still having taken it in a recording of a window, stills.jsonl in `frames`, with one row for each
 * planned still in the order of the plan, each taken at the gap asked for or, without a gap, at a frame of the window, a plan that
 * reaches `after` (a recording without a gap that did not request its last still plans on), the written and missed stills of the reply
 * making the plan, the written stills of the reply being the written rows, and the frame file of each written row. Returns the
 * rows (readStills).
 */
export function requireStillsArtifact(result, frames, asked, after, window) {
  const plan = plannedStills(asked);
  const expected = join(frames, "stills.jsonl");
  if (result.window !== window) {
    throw new Error(`the stop reply names the recorded window ${JSON.stringify(result.window)}, not the window ` +
      `${JSON.stringify(window)} that the recording records`);
  }
  if (plan > MOST_STILLS) {
    throw new Error(`the still recording ${expected} plans ${plan} stills, more than the ${MOST_STILLS} that a recording holds`);
  }
  if (result.stills !== expected) throw new Error(`the stop reply names the stills ${result.stills}, not ${expected}`);
  if (!existsSync(expected)) throw new Error(`the still recording ${expected} is missing`);
  const rows = readStills(expected);
  if (rows.length !== plan) throw new Error(`the still recording ${expected} has ${rows.length} rows for a plan of ${plan} stills`);
  const misplaced = rows.findIndex((row, index) => row.index !== index);
  if (misplaced >= 0) {
    throw new Error(`the still recording ${expected} has the row of still ${rows[misplaced].index} at the place of still ${misplaced}`);
  }
  const gap = asked.gap ?? null;
  const regapped = rows.find((row) => row.gap !== gap);
  if (regapped) {
    const paced = (value) => value === null ? "at each frame of the window" : `at a gap of ${value}ms`;
    throw new Error(`the still recording ${expected} took still ${regapped.index} ${paced(regapped.gap)}, not ` +
      `${paced(gap)} as the recording asked`);
  }
  // A recording stopped after a time that its plan does not reach took no still of the screens up to that time.
  if (rows.at(-1).planned !== null && rows.at(-1).planned < after) {
    throw new Error(`the still recording ${expected} planned its last still at ${rows.at(-1).planned.toFixed(1)}ms, before ` +
      `${after.toFixed(1)}ms, the time that it was stopped after`);
  }
  if (result.count + result.missed !== plan) {
    throw new Error(`the still recording ${expected} counts ${result.count} written and ${result.missed} missed stills for a ` +
      `plan of ${plan} stills`);
  }
  const written = rows.filter((row) => row.outcome === "written");
  if (written.length !== result.count) {
    throw new Error(`the still recording ${expected} counts ${result.count} written stills, and stills.jsonl has ` +
      `${written.length} written rows`);
  }
  const counts = stillCounts(expected);
  if (result.late !== counts.late) {
    throw new Error(`the still recording ${expected} counts ${result.late} late stills, and stills.jsonl has ${counts.late} late rows`);
  }
  if (result.longestGap !== counts.longestGap) {
    throw new Error(`the still recording ${expected} names the longest gap ${result.longestGap}ms, and the request times of its ` +
      `written stills have the longest gap ${counts.longestGap}ms`);
  }
  const untaken = window === null ? undefined : written.find((row) => !row.windows.includes(window));
  if (untaken) {
    throw new Error(`the still recording ${expected} took still ${untaken.index} of the windows ${JSON.stringify(untaken.windows)}, ` +
      `without the recorded window ${window}`);
  }
  const unwritten = written.find((row) => !existsSync(row.frame));
  if (unwritten) {
    throw new Error(`the still recording ${expected} has no ${unwritten.frame.slice(frames.length + 1)} for its written still ` +
      `${unwritten.index}`);
  }
  // The frame files are the frames of the written stills one to one: a frame of no written still is a still the rows do not tell.
  const named = new Set(written.map((row) => row.frame));
  const stray = listFrames(frames).find((path) => !named.has(path));
  if (stray) {
    throw new Error(`the still recording ${expected} has ${stray.slice(frames.length + 1)}, the frame file of no written still`);
  }
  // The bytes of a frame are those of the colour space of its still, whose ICC profile the first still in that space wrote into
  // the recording folder under the start of its SHA-256; a profile of no still is a colour space that the rows do not tell.
  const unprofiled = written.find((row) => !existsSync(row.colorProfile));
  if (unprofiled) {
    throw new Error(`the still recording ${expected} has no ${basename(unprofiled.colorProfile)} for its written still ` +
      `${unprofiled.index}`);
  }
  const profiles = new Set(rows.filter((row) => row.colorProfile !== null).map((row) => basename(row.colorProfile)));
  for (const name of readdirSync(frames).filter((name) => PROFILE_FILE.test(name)).sort()) {
    if (!profiles.has(name)) throw new Error(`the still recording ${expected} has ${name}, the colour profile of no still`);
    const digest = createHash("sha256").update(readFileSync(join(frames, name))).digest("hex").slice(0, 16);
    if (name !== `color-${digest}.icc`) {
      throw new Error(`the still recording ${expected} has ${name}, whose SHA-256 begins with ${digest}`);
    }
  }
  return rows;
}

/** The holds of the covered drawing, by the connection of a session and its window. */
const coveredHolds = new WeakMap();

/**
 * Holds the covered drawing of the window of session `s` (diagnostics.window.draw-covered): its image regions draw and its
 * document regions render while the window is occluded or minimized, and the window keeps reporting its occlusion
 * (docs/spec/native-surfaces.md#image-regions). The drawing is one state of the window, so every hold of it on one connection
 * shares it: the first hold turns it on and the last release turns it off, and a gesture that holds it for its own duration
 * does not end the drawing that a check holds for its whole run. Returns the release, which ends this hold once.
 */
export async function holdCovered(s) {
  let windows = coveredHolds.get(s.client);
  if (!windows) coveredHolds.set(s.client, windows = new Map());
  const window = s.window ?? "main";
  const held = windows.get(window) ?? 0;
  windows.set(window, held + 1);
  if (held === 0) {
    try {
      await s.request("diagnostics.window.draw-covered", { draw: true });
    } catch (error) {
      windows.set(window, windows.get(window) - 1);
      throw error;
    }
  }
  let released = false;
  return async () => {
    if (released) return;
    released = true;
    const left = windows.get(window) - 1;
    windows.set(window, left);
    if (left === 0) await s.request("diagnostics.window.draw-covered", { draw: false });
  };
}

async function dragOnce(s, plan, capture) {
  // The host emulates the drag inside the application, so the activation of the application is no condition of the drag; a
  // result that differs in an active window is a defect of the application, not a reason to refuse the measurement.
  // An inactive application shows a new window behind the frontmost window, where its image regions do not draw. The drag
  // holds the covered drawing for its duration, so the recording holds the regions; the window keeps its place and keeps
  // reporting its occlusion, and a covered drawing that the check holds stays on after the drag (holdCovered).
  const release = await holdCovered(s);
  try {
    return await dragDrawing(s, plan, capture);
  } finally {
    await release();
  }
}

async function dragDrawing(s, plan, capture) {
  // The recording of a drag is its log: a recording that cannot be planned, tracked or stopped and what is wrong with it are
  // told, and a check of the drag does not fail on them. A drag whose recording cannot be planned runs without one.
  let recording = null;
  if (capture) {
    try {
      recording = recordingOf({});
    } catch (error) {
      s.recordingNotes.push(`the recording of the drag did not start: ${error.message}`);
    }
  }
  const result = await s.request("diagnostics.drag", { ...plan, capture: recording ?? false });
  // The host answers the drag also when its recording failed, and tells what failed in captureError; a recording that did not
  // start has no frames and nothing to stop.
  if (result.captureError) s.recordingNotes.push(`the recording of the drag: ${result.captureError}`);
  if (!recording || !result.frames) return result;
  try {
    s.trackRecording(result.frames);
  } catch (error) {
    s.recordingNotes.push(`${result.frames}: the recording of the drag is not tracked: ${error.message}`);
  }
  // Records until the time when the last screen of the drag is displayed.
  const { displayed } = await s.presented();
  let stopped;
  try {
    stopped = await s.request("diagnostics.capture.stop", { after: displayed });
  } catch (error) {
    s.recordingNotes.push(`${result.frames}: the stop of the recording of the drag failed: ${error.message}`);
    return { ...result, displayed };
  }
  s.noteRecording(() => requireNoLostStills(requireStillsArtifact(stopped, result.frames, recording, displayed,
    recordedWindow(result, recording, "drag")), "the drag"), result.frames);
  return {
    ...result,
    stills: stopped.stills,
    displayed,
    count: stopped.count,
    missed: stopped.missed,
    late: stopped.late,
    longestGap: stopped.longestGap,
    frameDir: stopped.frames,
  };
}
