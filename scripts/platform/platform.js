// Selects the platform operations of the verification scripts. Each operation is named by its intent and returns platform-neutral
// values; how a platform performs it lives in the implementation of that platform (scripts/platform/<platform>/), which the selector
// loads only when an operation runs for that platform. Importing this file therefore never depends on the operating system, and an
// operation that the selected platform does not implement rejects with PlatformOperationNotImplemented when it is called, never at
// import and never with a substitute result.

/** The error of an operation that the selected platform does not implement: `<operation> is not implemented on <platform>`. */
export class PlatformOperationNotImplemented extends Error {
  constructor(operation, platform) {
    super(`${operation} is not implemented on ${platform}`);
    this.name = 'PlatformOperationNotImplemented';
    this.operation = operation;
    this.platform = platform;
  }
}

const implementations = new Map([
  ['darwin', () => import('./darwin/darwin.mjs')],
  ['linux', () => import('./linux/linux.mjs')],
  ['win32', () => import('./windows/windows.mjs')],
]);
const releaseSystems = new Map([['darwin', 'darwin'], ['linux', 'linux'], ['win32', 'windows']]);
const releaseArchitectures = new Set(['arm64', 'x64']);

/** The implementation of `operation` on `platform`; a platform without it rejects with the named error. */
async function implementation(operation, platform) {
  const load = implementations.get(platform);
  const selected = load === undefined ? undefined : (await load())[operation];
  if (typeof selected !== 'function') throw new PlatformOperationNotImplemented(operation, platform);
  return selected;
}

// The commands of the tools that one system provides (scripts/platform/<platform>/commands.mjs). A command table holds only functions
// that return data and reads nothing of the system, so the selector loads each table with this module, and a script that runs a tool
// takes its command synchronously on any computer, as a test of that script does.
const commandTables = new Map([['darwin', await import('./darwin/commands.mjs')]]);

/**
 * The program and the arguments, `[program, args]`, of the tool command `name` of the platform with the values `values`, which a
 * caller runs; a platform without that command fails with the named error (docs/spec/hosts.md#structure-checks).
 */
export function systemCommand(name, values, { platform = process.platform } = {}) {
  const command = commandTables.get(platform)?.[name];
  if (typeof command !== 'function') throw new PlatformOperationNotImplemented(name, platform);
  return command(...values);
}

/** The system that runs the script, as a value of process.platform: `darwin`, `linux` or `win32`. */
export function currentSystem({ platform = process.platform } = {}) {
  return platform;
}

// The modules that the audit of the build environment (scripts/check-tools.mjs) reads before the install of the dependencies: each
// imports only modules of Node, so the selector loads them apart from the implementation of the platform, which imports packages of
// the workspace. The start of a Node program of a package manager is the one of the window checks (docs/spec/verification.md#node-programs).
const hostModules = new Map([
  ['darwin', () => import('./darwin/host.mjs')],
  ['linux', () => import('./linux/host.mjs')],
  ['win32', () => import('./windows/host.mjs')],
]);
const nodeProgramModules = new Map([
  ['darwin', () => import('../../packages/window-check/platform/darwin/node-programs.mjs')],
  ['linux', () => import('../../packages/window-check/platform/linux/node-programs.mjs')],
  ['win32', () => import('../../packages/window-check/platform/windows/node-programs.mjs')],
]);

/**
 * The processor of the computer as a value of process.arch, `arm64` or `x64`, also when Node runs translated for another processor,
 * or null for a processor that the build does not support.
 */
export async function hostArchitecture({ platform = process.platform } = {}) {
  const load = hostModules.get(platform);
  if (load === undefined) throw new PlatformOperationNotImplemented('hostArchitecture', platform);
  return (await load()).hostArchitecture();
}

/**
 * The `{file, args}` that starts the Node program `name` of a package manager (npm, npx or pnpm) with `args` through execFile or spawn
 * without a shell, before the dependencies of the workspace are installed.
 */
export async function nodeProgramCommand(name, args, { platform = process.platform } = {}) {
  const load = nodeProgramModules.get(platform);
  if (load === undefined) throw new PlatformOperationNotImplemented('nodeProgramCommand', platform);
  return (await load()).nodeProgramCommand(name, args);
}

/** Metadata uses the runtime key that selects a sidecar release; it does not require live process lookup. */
export function releasePlatform({ platform = process.platform, arch = process.arch } = {}) {
  const os = releaseSystems.get(platform);
  if (!os || !releaseArchitectures.has(arch)) throw new Error(`sidecar release platform unavailable on ${platform}-${arch}`);
  return `${os}-${arch}`;
}

/** The registry key of the core release of `app` on the declared platform, `<platform>-<host>` (docs/spec/installation.md). */
export function releaseKey(app, { platform = process.platform, arch = process.arch } = {}) {
  return `${releasePlatform({ platform, arch })}-${app}`;
}

/**
 * The folder that holds the temporary folders of the processes of a test run (docs/operations/examples.md#temporary-folders). The
 * host tests place unix sockets in their temporary folder, and a socket path holds at most 103 bytes
 * (`endpoint.socket.path-over-limit` of docs/spec/host-contract.md), so the platform chooses a folder that leaves the sockets room.
 */
export async function processFolderRoot({ platform = process.platform } = {}) {
  return (await implementation('processFolderRoot', platform))();
}

/**
 * The function `folder => variables` that gives the environment variables of the temporary folder `folder` of a process of a test run,
 * the variables that the libraries of the platform read for the temporary folder (docs/operations/examples.md#temporary-folders). It
 * resolves to a synchronous function, so a caller that starts a process takes the variables in the turn of the start, as the test
 * runner starts its first processes in the turn that calls it.
 */
export async function temporaryFolderVariables({ platform = process.platform } = {}) {
  return implementation('temporaryFolderVariables', platform);
}

/**
 * The program file of the declared executable `path`, which names the program without the extension of Windows
 * (docs/spec/sidecars.md#executable-file): the path itself on macOS and Linux and the path with `.exe` on Windows.
 */
export async function programFile(path, { platform = process.platform } = {}) {
  return (await implementation('programFile', platform))(path);
}

/**
 * Whether `path` is a regular file that the platform runs as a program: one with an execute bit for the user on macOS and Linux, and
 * one whose extension `PATHEXT` names on Windows, as `ExecutableFile` of the Go platform of sok judges it.
 */
export async function executableFile(path, { platform = process.platform } = {}) {
  return (await implementation('executableFile', platform))(path);
}

/** The path of the declared application artifact of `app` in the build output `folder` (for example `<target>/debug`). */
export async function applicationArtifact(folder, app, { platform = process.platform } = {}) {
  return (await implementation('applicationArtifact', platform))(folder, app);
}

/**
 * Verifies that the declared application artifact `artifact` is complete as its build signed it, and rejects with an error
 * that names the artifact and the reason otherwise, so a run never starts an artifact that a build left half written
 * (docs/operations/examples.md#end-to-end-run). The text of the error belongs to the platform module.
 */
export async function verifyApplicationArtifact(artifact, { platform = process.platform } = {}) {
  return (await implementation('verifyApplicationArtifact', platform))(artifact);
}

/** The executables of the declared application artifact `artifact` of `app`: `{application, sok}`. */
export async function applicationExecutables(artifact, app, { platform = process.platform } = {}) {
  return (await implementation('applicationExecutables', platform))(artifact, app);
}

/**
 * Asks the application of the endpoint `client` to quit as a person does: `by` `menu` through the quit item of its menu, `by` `key`
 * through the quit key of the platform. Resolves with the name of the action once the application accepted the request.
 */
export async function quitApplication(client, by, { platform = process.platform } = {}) {
  if (by !== 'menu' && by !== 'key') throw new Error(`unknown quit path ${JSON.stringify(by)}`);
  return (await implementation('quitApplication', platform))(client, by);
}

/**
 * Opens the running application whose executable is `executable` through the application launcher of the system as a person does,
 * which activates it. Resolves once the launcher accepted the request.
 */
export async function openApplication(executable, { platform = process.platform } = {}) {
  return (await implementation('openApplication', platform))(executable);
}

/**
 * Opens the display and the session that the applications and the window checks of a run use, with the files of the platform in the
 * new folder `folder`. Resolves with `{env, end}`: `env` holds the variables that each started application and each command of the run
 * gets, and `end()` ends what the operation started and rejects with the reason when an end fails or a process of it remains.
 */
export async function openDisplaySession(folder, { platform = process.platform } = {}) {
  return (await implementation('openDisplaySession', platform))(folder);
}

/**
 * Removes what the display session of a run left outside its folder `folder` when the run ended without calling its `end`, such as a
 * run that SIGKILL ended, and resolves with the removed paths; a session that ended or never opened left nothing.
 */
export async function removeEndedDisplaySession(folder, { platform = process.platform } = {}) {
  return (await implementation('removeEndedDisplaySession', platform))(folder);
}

/** Resolves with true once no process holds the lock file `lock`, and with false when `seconds` pass first. */
export async function waitForLockRelease(lock, seconds, { platform = process.platform } = {}) {
  return (await implementation('waitForLockRelease', platform))(lock, seconds);
}

/** Every process of the system as `{pid, ppid, executable, arguments}` records; `arguments` is the command line as one text. */
export async function listProcesses({ platform = process.platform } = {}) {
  return (await implementation('listProcesses', platform))();
}

/**
 * Runs the native end-to-end tests `target` of the platform's native library from the checkout `cwd` with `env`, with their output
 * on the output of the run. Resolves when they pass; an abort of `signal` ends them.
 */
export async function runNativeTests(target, { platform = process.platform, cwd, env, signal } = {}) {
  return (await implementation('runNativeTests', platform))(target, { cwd, env, signal });
}

/** The crash reports that the system wrote for `app` since `since` (ms), as `{report, fault}` records. */
export async function crashReports(app, since, { platform = process.platform, ...options } = {}) {
  return (await implementation('crashReports', platform))(app, since, options);
}

/** The running services that the system started for the process `pid`, as `{pid, label}`; a failed listing rejects with the reason. */
export async function processServices(pid, { platform = process.platform } = {}) {
  return (await implementation('processServices', platform))(pid);
}

/**
 * The file lock wait of the live process `pid` whose thread stacks are in `file` (processStacks): null when no thread waits for a
 * lock of a file, else `{file}` with the holder of its lock as `{holder: {pid, command}}` or `{holderError}`, or `{fileError}` when the
 * file is not found; a failed reading rejects with the reason.
 */
export async function processLockWait(pid, file, { platform = process.platform } = {}) {
  return (await implementation('processLockWait', platform))(pid, file);
}

/** Writes the thread stacks of the live process `pid` to `file` and resolves with `file`; a failed record rejects with the reason. */
export async function processStacks(pid, file, { platform = process.platform } = {}) {
  return (await implementation('processStacks', platform))(pid, file);
}

/**
 * The JSON AST, as text, that the compiler of the native library of the platform dumps for the translation unit `file` of the
 * folder `cwd`, with the `-D` flags `defines` and the include folders `includes`: an Objective-C unit with the Apple frameworks on
 * macOS and a C unit with the toolkit headers of the Linux library on Linux. With `filter`, the text holds only the declarations
 * whose name contains `filter`, each a JSON object of its own, also those of the system headers (clang `-ast-dump-filter`).
 */
/**
 * The native layer whose C code the main-thread audit of scripts/check-host-files.mjs reads on `platform`: `darwin`, `linux`, or
 * null on a system whose hosts have no native layer (docs/spec/hosts.md, main thread of the hosts).
 */
export async function mainThreadLayer({ platform = process.platform } = {}) {
  return (await implementation('mainThreadLayer', platform))();
}

export async function nativeSyntaxTree(file, { platform = process.platform, cwd, defines = [], includes = [], filter } = {}) {
  return (await implementation('nativeSyntaxTree', platform))(file, { cwd, defines, includes, filter });
}

/** Reads the executable the kernel associates with the live PID. */
export async function processExecutable(pid, { platform = process.platform, ...options } = {}) {
  return (await implementation('processExecutable', platform))(pid, options);
}

/**
 * The memory state of the system as one line, for the observation of a test process that a signal ended
 * (docs/operations/examples.md#signal-ends).
 */
export async function memoryState({ platform = process.platform } = {}) {
  return (await implementation('memoryState', platform))();
}

/**
 * The lines of the kernel log of the system from `sinceMs` (ms since the epoch) to now that can name the end of the process `pid` by
 * a signal: a line that names the pid, a memory kill or a code signing kill (docs/operations/examples.md#signal-ends).
 */
export async function kernelLog({ sinceMs, pid }, { platform = process.platform } = {}) {
  return (await implementation('kernelLog', platform))({ sinceMs, pid });
}

/** The command line that shows the whole kernel log of the system from `sinceMs` (ms since the epoch) on, for a person to run. */
export async function kernelLogCommand(sinceMs, { platform = process.platform } = {}) {
  return (await implementation('kernelLogCommand', platform))(sinceMs);
}
