// Selects the platform operations of `sok-test-app` (docs/spec/plugins.md#window-checks-of-a-plugin). Each operation is named by its
// intent and returns platform-neutral values; how a platform performs it lives in the implementation of that platform beside this file,
// which the selector loads only when an operation runs for that platform. Importing this file therefore never depends on the
// operating system, and an operation that the selected platform does not implement rejects with PlatformOperationNotImplemented when
// it is called, never at import and never with a substitute result. An operation that runs a program takes `run(file, args)`, which
// resolves with the standard output of the program and bounds it.

/** The error of an operation that the selected platform does not implement: `<operation> is not implemented on <platform>`. */
export class PlatformOperationNotImplemented extends Error {
  constructor(operation, platform) {
    super(`${operation} is not implemented on ${platform}`);
    this.name = "PlatformOperationNotImplemented";
    this.operation = operation;
    this.platform = platform;
  }
}

const implementations = new Map([["darwin", () => import("./darwin.mjs")], ["linux", () => import("./linux.mjs")],
  ["win32", () => import("./windows.mjs")]]);
const releaseSystems = new Map([["darwin", "darwin"], ["linux", "linux"], ["win32", "windows"]]);
const releaseArchitectures = new Set(["arm64", "x64"]);

/** The implementation of `operation` on `platform`; a platform without it rejects with the named error. */
async function implementation(operation, platform) {
  const load = implementations.get(platform);
  const selected = load === undefined ? undefined : (await load())[operation];
  if (typeof selected !== "function") throw new PlatformOperationNotImplemented(operation, platform);
  return selected;
}

/** The operating system of the computer that runs the run, as Node names it; the default platform of every operation. */
export const runPlatform = () => process.platform;

/** The release platform `<system>-<arch>` of the computer that runs the run, which names the published application release files. */
export function releasePlatform({ platform = runPlatform(), arch = process.arch } = {}) {
  const system = releaseSystems.get(platform);
  if (system === undefined || !releaseArchitectures.has(arch)) throw new Error(`no release platform for ${platform}-${arch}`);
  return `${system}-${arch}`;
}

/**
 * The applications whose window holds a main page on the platform: the window checks of the main page and of a modal web view run on
 * these (mainPageApps of app.mjs).
 */
export async function mainPageApplications({ platform = runPlatform() } = {}) {
  return (await implementation("mainPageApplications", platform))();
}

/** The extension of the release file of an application: `zip` or `tar.gz` (docs/spec/installation.md#application-forms). */
export async function releaseExtension({ platform = runPlatform() } = {}) {
  return (await implementation("releaseExtension", platform))();
}

/** The path of the application that an application release extracted into `folder` holds. */
export async function applicationBundle(folder, { platform = runPlatform() } = {}) {
  return (await implementation("applicationBundle", platform))(folder);
}

/** The executables of the application `application` of `host`: `{application, sok}`. */
export async function applicationExecutables(application, host, { platform = runPlatform() } = {}) {
  return (await implementation("applicationExecutables", platform))(application, host);
}

/** Extracts the application release `release` into the new folder `folder`. */
export async function extractApplication(release, folder, { platform = runPlatform(), run } = {}) {
  return (await implementation("extractApplication", platform))(release, folder, run);
}

// The commands of the tools that one system provides (platform/<platform>/commands.mjs). A command table holds only functions that
// return data and reads nothing of the system, so the selector loads each table with this module, and a module that runs a tool
// takes its command synchronously on any computer, as a test of that module does.
const commandTables = new Map([["darwin", await import("./darwin/commands.mjs")]]);

/**
 * The program and the arguments, `[program, args]`, of the tool command `name` of the platform with the values `values`, which a
 * caller runs; a platform without that command fails with the named error (docs/spec/hosts.md#structure-checks).
 */
export function systemCommand(name, values, { platform = runPlatform() } = {}) {
  const command = commandTables.get(platform)?.[name];
  if (typeof command !== "function") throw new PlatformOperationNotImplemented(name, platform);
  return command(...values);
}

/**
 * The quit keys of the platform: `menu`, the key equivalent of the quit item of the application menu as host.menu writes it, and
 * `key`, the `{key, text, modifiers}` of the quit key that `sok input key` sends.
 */
export async function quitKeys({ platform = runPlatform() } = {}) {
  return (await implementation("quitKeys", platform))();
}

/** Resolves once no process holds the lock file `lock`; a lock still held after `seconds` rejects. */
export async function waitForLockRelease(lock, seconds, { platform = runPlatform(), run } = {}) {
  return (await implementation("waitForLockRelease", platform))(lock, seconds, run);
}

/** Every process of the system as `{pid, command}` records; `command` is the command line as one text. */
export async function listProcesses() {
  return processes({ command: true }).map(({ pid, command }) => ({ pid, command }));
}

// The process table is read synchronously by the group signals of the test runner, so its implementation is loaded once with this
// module; a platform without one rejects each read with the named error.
const processTables = new Map([["darwin", "./darwin/processes.mjs"], ["linux", "./linux/processes.mjs"],
  ["win32", "./windows/processes.mjs"]]);
const processTable = processTables.has(runPlatform()) ? await import(processTables.get(runPlatform())) : undefined;

/**
 * The processes of the system: `{pid, ppid, pgid, state, name}` with `state` `running`, `exiting` or `zombie`, `pgid` on Windows the leader of
 * the job that joinProcessGroup made for the group of the process or null, because Windows has no process groups, and `command`, `executable`, `residentKb`, `cpuSeconds`, `footprintBytes`, `peakFootprintBytes` and
 * `runnableSeconds` when `fields` names them (docs/spec/verification.md#process-table).
 */
export function processes(fields = {}) {
  if (processTable === undefined) throw new PlatformOperationNotImplemented("processes", runPlatform());
  return processTable.processes(fields);
}

/**
 * Starts a count of the CPU time on the performance cores of the processes `pids` and returns `{read, close}`: `read()` gives a Map
 * from each pid that lives and that this user may count to the seconds that it ran on a performance core since the start, and
 * `close()` ends the count (docs/spec/verification.md#process-table).
 */
export function countPerformanceCpuTime(pids) {
  if (processTable === undefined) throw new PlatformOperationNotImplemented("countPerformanceCpuTime", runPlatform());
  return processTable.countPerformanceCpuTime(pids);
}

// The process groups are joined and signaled synchronously by the test runner, so their implementation is loaded once with this module.
const processGroups = new Map([["darwin", "./darwin/process-group.mjs"], ["linux", "./linux/process-group.mjs"],
  ["win32", "./windows/process-group.mjs"]]);
const processGroup = processGroups.has(runPlatform()) ? await import(processGroups.get(runPlatform())) : undefined;

/** The kind of the process group of the platform: `process group`, or `job object` on Windows (docs/spec/verification.md#process-groups). */
export function processGroupKind() {
  if (processGroup === undefined) throw new PlatformOperationNotImplemented("processGroupKind", runPlatform());
  return processGroup.groupKind;
}

/** The spawn options that start a child as the leader of a process group (docs/spec/verification.md#process-groups). */
export function processGroupStartOptions() {
  if (processGroup === undefined) throw new PlatformOperationNotImplemented("processGroupStartOptions", runPlatform());
  return { ...processGroup.groupStartOptions };
}

/**
 * Makes the process pid, which the caller started with processGroupStartOptions in this turn of the event loop, the leader of a process group
 * that holds every process that it starts: on Windows a job object (docs/spec/verification.md#process-groups).
 */
export function joinProcessGroup(pid) {
  if (processGroup === undefined) throw new PlatformOperationNotImplemented("joinProcessGroup", runPlatform());
  processGroup.joinProcessGroup(pid);
}

/**
 * Sends `signal` to the process group pgid by the rule of kill(-pgid, signal): 0 asks whether a member runs, and a group without a
 * process refuses with ESRCH (docs/spec/verification.md#process-groups).
 */
export function signalProcessGroup(pgid, signal) {
  if (processGroup === undefined) throw new PlatformOperationNotImplemented("signalProcessGroup", runPlatform());
  processGroup.signalProcessGroup(pgid, signal);
}

// The start of the Node programs of a package manager is chosen synchronously by the callers that start them with execFileSync, so
// its implementation is loaded once with this module, as the process table is.
const nodePrograms = new Map([["darwin", "./darwin/node-programs.mjs"], ["linux", "./linux/node-programs.mjs"],
  ["win32", "./windows/node-programs.mjs"]]);
const nodeProgram = nodePrograms.has(runPlatform()) ? await import(nodePrograms.get(runPlatform())) : undefined;

/**
 * The `{file, args}` that starts the Node program `name` of a package manager (npm, npx or pnpm) with `args` through execFile or
 * spawn without a shell (docs/spec/verification.md#node-programs).
 */
export function nodeProgramCommand(name, args) {
  if (nodeProgram === undefined) throw new PlatformOperationNotImplemented("nodeProgramCommand", runPlatform());
  return nodeProgram.nodeProgramCommand(name, args);
}

/**
 * The value of the variable `name` of the environment object `environment` as the system reads it: on Windows without regard to the
 * case of the name, because a plain object made from process.env names the search path `Path` there, and with an error for two keys
 * of different case with different values; on macOS and Linux the key `name` (docs/spec/verification.md#node-programs).
 */
export function environmentValue(environment, name) {
  if (nodeProgram === undefined) throw new PlatformOperationNotImplemented("environmentValue", runPlatform());
  return nodeProgram.environmentValue(environment, name);
}

/**
 * The program file of the program `name` in the folder `folder`, as the system finds a program in a folder of PATH, or null when the
 * folder holds none: on macOS and Linux the file `name` with an execute bit, and on Windows the first file `name<extension>` with an
 * extension of PATHEXT of `environment`, as rustup installs `cargo.exe` (docs/spec/verification.md#node-programs).
 */
export function programInFolder(folder, name, environment = process.env) {
  if (nodeProgram === undefined) throw new PlatformOperationNotImplemented("programInFolder", runPlatform());
  return nodeProgram.programInFolder(folder, name, environment);
}

/**
 * The fields of `processes` that a sample of the use of memory and CPU of a process reads on the computer of the run: `residentKb` and
 * `cpuSeconds`, and on macOS also `peakFootprintBytes`, the lifetime peak of the footprint, which only the macOS kernel gives.
 */
export function usageFields() {
  if (processTable === undefined) throw new PlatformOperationNotImplemented("usageFields", runPlatform());
  return { ...processTable.USAGE_FIELDS };
}

/**
 * The `{file, args}` that starts the program file `file` (a path, or a name that PATH resolves) with `args` through execFile or spawn
 * without a shell: on Windows a file with the interpreter line of Node starts with the Node of the run (docs/spec/verification.md#node-programs).
 */
export function programCommand(file, args) {
  if (nodeProgram === undefined) throw new PlatformOperationNotImplemented("programCommand", runPlatform());
  return nodeProgram.programCommand(file, args);
}

/** The working directory of the process pid, or null when it ended. */
export function workingDirectory(pid) {
  if (processTable === undefined) throw new PlatformOperationNotImplemented("workingDirectory", runPlatform());
  return processTable.workingDirectory(pid);
}
