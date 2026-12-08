// The Linux implementation of the platform operations of platform/platform.mjs. The selector loads this module only when an operation runs
// for the platform `linux`. The release of a Linux application is the gzip tar of the application folder `soksak/`
// (docs/spec/installation.md#application-forms), which holds the executable of the application and `sok`.
import { mkdirSync } from "node:fs";
import { join } from "node:path/posix";
import { extract, list } from "tar";

/**
 * The Wails and the Tauri host show the workbench in a main page; a gpuikit window on Linux holds the composition window of the native
 * library and no main page (docs/spec/hosts.md#gpuikit-host).
 */
export function mainPageApplications() {
  return ["wailsv3", "tauriv2"];
}

/** The extension of the release file of an application: the gzip tar. */
export function releaseExtension() {
  return "tar.gz";
}

/** The application folder of a release extracted into `folder`. */
export function applicationBundle(folder) {
  return join(folder, "soksak");
}

/** The application and the command line `sok` of the application folder `application`. */
export function applicationExecutables(application, host) {
  return { application: join(application, `sok-${host}`), sok: join(application, "sok") };
}

/** The error of an entry of the release that the extraction does not accept, or null for a regular file or a folder inside the folder. */
function refusedEntry(entry) {
  const name = entry.path.replace(/\/$/, "");
  if (name === "" || name.startsWith("/") || `/${name}/`.includes("/../")) return `release entry ${entry.path} leaves the folder`;
  if (entry.type !== "File" && entry.type !== "Directory") return `release entry ${entry.path} is neither a regular file nor a folder`;
  return null;
}

/**
 * Extracts the release `release` into the new folder `folder` with node-tar, as `sok` extracts a release on Linux: it accepts only
 * regular files and folders whose names stay in the folder, and gives each file mode 0755 when its entry has an execute bit and
 * 0644 otherwise, and each folder 0755, whatever the umask. The entries are read once before any file is written, so a refused
 * release writes nothing. `strict` makes each warning of node-tar, such as a damaged header, an error.
 */
export async function extractApplication(release, folder) {
  let refused = null;
  await list({ file: release, strict: true, onReadEntry: (entry) => { refused ??= refusedEntry(entry); } });
  if (refused !== null) throw new Error(`${release}: ${refused}`);
  mkdirSync(folder, { recursive: true });
  await extract({
    file: release, cwd: folder, strict: true, chmod: true, processUmask: 0, umask: 0,
    filter: (path, entry) => {
      entry.mode = entry.type === "Directory" || (entry.mode & 0o111) !== 0 ? 0o755 : 0o644;
      return true;
    },
  });
}

/** The quit item of the application menu has the key equivalent `cmd+q`, which is Control+Q on Linux. */
export function quitKeys() {
  return { menu: "cmd+q", key: { key: "q", text: "q", modifiers: ["control"] } };
}

/**
 * flock(1) of util-linux takes a shared lock once no process holds the lock and runs `true`; a lock held after `seconds` ends it with
 * status 1.
 */
export async function waitForLockRelease(lock, seconds, run) {
  await run("flock", ["--shared", "--wait", String(seconds), lock, "true"]);
}
