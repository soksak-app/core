// Builds a Windows application folder beside the folder and installs it, only when no process is executing from that folder
// (docs/spec/installation.md#application-forms). Preparation creates the staging folder `<parent>/.staging/<name>` anew, with the
// folder `frontend` of the pages of an application that reads its pages beside its executable; the build adds the executables;
// installation verifies the staging folder and puts it in the place of the folder. The make file of Windows runs this script, so a
// recipe changes no folder with a command of sh or of cmd.exe (make/platform/windows/windows.mk).
import { cpSync, existsSync, mkdirSync, readdirSync, realpathSync, renameSync, rmSync, statSync } from "node:fs";
import { basename, dirname, join, resolve, sep } from "node:path";
import { parseArgs } from "node:util";
import { processes } from "@soksak/window-check/platform/platform.mjs";

const APPLICATIONS = new Set(["gpuikit", "mygo", "tauriv2", "wailsv3"]);

/** The staging folder of `folder`: `<parent>/.staging/<name>`, on the file system of the folder, so a rename installs it. */
export function stagingFolder(folder) {
  const absolute = resolve(folder);
  return join(dirname(absolute), ".staging", basename(absolute));
}

/**
 * Throws with the PID of each process that executes from `folder`: a process whose executable, the absolute path that the system
 * reports for the executing file (docs/spec/verification.md#process-table), lies in the real path of the folder. Windows compares
 * paths without case.
 */
function refuseRunning(folder) {
  const absolute = resolve(folder);
  const prefix = `${existsSync(absolute) ? realpathSync.native(absolute) : absolute}${sep}`.toLowerCase();
  const active = processes({ executable: true }).filter(({ pid, executable }) =>
    pid !== process.pid && executable !== null && executable.toLowerCase().startsWith(prefix));
  if (active.length > 0) {
    const owners = active.map(({ pid }) => `PID ${pid}`).join(", ");
    throw new Error(`refusing to replace the application folder ${absolute}: process ${owners} is executing from it`);
  }
}

/**
 * Creates the staging folder of `folder` for `application` anew and returns its path, unless a process executes from `folder`.
 * `frontend`, when given, is the folder of the pages that the application reads beside its executable, which the staging folder
 * takes as `frontend`. The folder itself does not change. `platform` is the system that the folder is prepared on; a test passes it.
 */
export function prepareFolder(folder, application, { frontend, platform = process.platform } = {}) {
  if (platform !== "win32") throw new Error(`Windows application folder preparation is not implemented on ${platform}`);
  if (!APPLICATIONS.has(application)) throw new Error(`unknown application ${JSON.stringify(application)}`);
  if (frontend !== undefined && !(existsSync(frontend) && statSync(frontend).isDirectory())) {
    throw new Error(`the pages folder ${resolve(frontend)} is no folder`);
  }
  refuseRunning(folder);
  const staging = stagingFolder(folder);
  rmSync(staging, { recursive: true, force: true });
  mkdirSync(staging, { recursive: true });
  if (frontend !== undefined) cpSync(frontend, join(staging, "frontend"), { recursive: true, errorOnExist: true, force: false });
  return staging;
}

/** Rejects unless `path` is a regular file. */
function requireFile(path) {
  if (!existsSync(path) || !statSync(path).isFile()) throw new Error(`${path} is not a regular file`);
}

/**
 * Verifies that the application folder `folder` holds the executables that a start runs: exactly one executable `sok-<host>.exe`, the
 * only entry whose name begins with `sok-`, and the command line `sok.exe`. It throws with an error that names the folder and the
 * reason otherwise.
 */
export function verifyApplicationFolder(folder) {
  try {
    const executables = readdirSync(folder).filter((name) => name.startsWith("sok-"));
    if (executables.length !== 1 || !executables[0].endsWith(".exe")) {
      throw new Error(`the application folder holds ${JSON.stringify(executables)}, not one executable sok-<host>.exe`);
    }
    requireFile(join(folder, executables[0]));
    requireFile(join(folder, "sok.exe"));
  } catch (error) {
    throw new Error(`the application folder ${folder} does not verify: ${error.message}`);
  }
}

/**
 * Installs the staging folder of `folder` at `folder`, unless a process executes from `folder` or the staging folder does not
 * verify: it renames the earlier folder into the staging folder, renames the staging folder to `folder` and removes the earlier
 * folder. Node has no rename that exchanges two folders, so a start between the two renames finds no folder and fails; a start
 * never finds a partial folder.
 */
export function installFolder(folder, { platform = process.platform } = {}) {
  if (platform !== "win32") throw new Error(`Windows application folder installation is not implemented on ${platform}`);
  const absolute = resolve(folder);
  const staging = stagingFolder(folder);
  refuseRunning(folder);
  try {
    verifyApplicationFolder(staging);
  } catch (error) {
    throw new Error(`refusing to install ${staging} at ${absolute}: ${error.message}`);
  }
  const previous = `${staging}.previous`;
  rmSync(previous, { recursive: true, force: true });
  if (existsSync(absolute)) renameSync(absolute, previous);
  renameSync(staging, absolute);
  rmSync(previous, { recursive: true, force: true });
}

function main(args) {
  const { values, positionals } = parseArgs({
    args,
    options: { folder: { type: "string" }, app: { type: "string" }, frontend: { type: "string" }, install: { type: "boolean" } },
    allowPositionals: true,
    strict: true,
  });
  const usage = "usage: prepare-app-folder.mjs --folder PATH --app gpuikit|mygo|tauriv2|wailsv3 [--frontend PATH] | --install --folder PATH";
  if (positionals.length > 0 || !values.folder) throw new Error(usage);
  if (values.install) {
    if (values.app !== undefined || values.frontend !== undefined) throw new Error(usage);
    installFolder(values.folder);
    return;
  }
  if (!values.app) throw new Error(usage);
  prepareFolder(values.folder, values.app, { frontend: values.frontend });
}

if (import.meta.main) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  }
}
