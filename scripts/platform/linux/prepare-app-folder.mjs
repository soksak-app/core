// Builds a Linux application folder beside the folder and installs it, only when no process is executing from that folder
// (docs/spec/installation.md#application-forms). Preparation creates the staging folder `<parent>/.staging/<name>` anew with the
// file `version`, the shared object of packages/native and its web process extension; the build adds the executables and the pages; installation verifies
// the staging folder and puts it in the place of the folder.
import { copyFileSync, existsSync, mkdirSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { processes } from "@soksak/window-check/platform/platform.mjs";
import { RELEASE } from "../../check-versions.mjs";
import { NATIVE_LIBRARY, WEB_PROCESS_EXTENSION, verifyApplicationArtifact } from "./artifacts.mjs";

const APPLICATIONS = new Set(["gpuikit", "mygo", "tauriv2", "wailsv3"]);

/** The staging folder of `folder`: `<parent>/.staging/<name>`, on the file system of the folder, so a rename installs it. */
export function stagingFolder(folder) {
  const absolute = resolve(folder);
  return join(dirname(absolute), ".staging", basename(absolute));
}

/**
 * Throws with the PID of each process that executes from `folder`: a process whose executable, the absolute path that the system
 * reports for the executing file (docs/spec/verification.md#process-table), lies in the real path of the folder.
 */
function refuseRunning(folder) {
  const absolute = resolve(folder);
  const prefix = `${existsSync(absolute) ? realpathSync(absolute) : absolute}/`;
  const active = processes({ executable: true }).filter(({ pid, executable }) =>
    pid !== process.pid && executable !== null && executable.startsWith(prefix));
  if (active.length > 0) {
    const owners = active.map(({ pid }) => `PID ${pid}`).join(", ");
    throw new Error(`refusing to replace the application folder ${absolute}: process ${owners} is executing from it`);
  }
}

/**
 * Creates the staging folder of `folder` for `application` anew with the file `version`, which holds the core version of this
 * checkout and one newline, a copy of the shared object `library` of packages/native and a copy of its web process extension, which
 * lies at the same path relative to the folder of `library`, and returns its path, unless a process
 * executes from `folder`. The folder itself does not change. `platform` is the system that the folder is prepared on; a test
 * passes it.
 */
export function prepareFolder(folder, application, library, { platform = process.platform } = {}) {
  if (platform !== "linux") throw new Error(`Linux application folder preparation is not implemented on ${platform}`);
  if (!APPLICATIONS.has(application)) throw new Error(`unknown application ${JSON.stringify(application)}`);
  if (typeof library !== "string" || library === "") throw new Error("the application folder needs the path of the shared object of packages/native");
  refuseRunning(folder);
  const staging = stagingFolder(folder);
  rmSync(staging, { recursive: true, force: true });
  mkdirSync(staging, { recursive: true });
  writeFileSync(join(staging, "version"), `${RELEASE}\n`);
  copyFileSync(library, join(staging, NATIVE_LIBRARY));
  mkdirSync(dirname(join(staging, WEB_PROCESS_EXTENSION)));
  copyFileSync(join(dirname(library), WEB_PROCESS_EXTENSION), join(staging, WEB_PROCESS_EXTENSION));
  return staging;
}

/**
 * Installs the staging folder of `folder` at `folder`, unless a process executes from `folder` or the staging folder does not
 * verify: it renames the earlier folder into the staging folder, renames the staging folder to `folder` and removes the earlier
 * folder. Node has no rename that exchanges two folders, so a start between the two renames finds no folder and fails; a start
 * never finds a partial folder.
 */
export async function installFolder(folder, { platform = process.platform } = {}) {
  if (platform !== "linux") throw new Error(`Linux application folder installation is not implemented on ${platform}`);
  const absolute = resolve(folder);
  const staging = stagingFolder(folder);
  refuseRunning(folder);
  try {
    await verifyApplicationArtifact(staging);
  } catch (error) {
    throw new Error(`refusing to install ${staging} at ${absolute}: ${error.message}`);
  }
  const previous = `${staging}.previous`;
  rmSync(previous, { recursive: true, force: true });
  if (existsSync(absolute)) renameSync(absolute, previous);
  renameSync(staging, absolute);
  rmSync(previous, { recursive: true, force: true });
}

async function main(args) {
  const { values, positionals } = parseArgs({
    args,
    options: { folder: { type: "string" }, app: { type: "string" }, library: { type: "string" }, install: { type: "boolean" } },
    allowPositionals: true,
    strict: true,
  });
  const usage = "usage: prepare-app-folder.mjs --folder PATH --app gpuikit|mygo|tauriv2|wailsv3 --library LIBRARY | --install --folder PATH";
  if (positionals.length > 0 || !values.folder) throw new Error(usage);
  if (values.install) {
    if (values.app !== undefined || values.library !== undefined) throw new Error(usage);
    await installFolder(values.folder);
    return;
  }
  if (!values.app || !values.library) throw new Error(usage);
  prepareFolder(values.folder, values.app, values.library);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  });
}
