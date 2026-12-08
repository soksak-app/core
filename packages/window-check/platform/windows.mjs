// The Windows implementation of the platform operations of platform/platform.mjs. The selector loads this module only when an operation
// runs for the platform `win32`. The release of a Windows application is the zip of the application folder `soksak/`
// (docs/spec/installation.md#application-forms), which the file explorer of Windows opens without another program, and which holds
// the executable of the application and `sok.exe`.
import { createWriteStream, mkdirSync } from "node:fs";
// The folders are folders of the system that runs the operation, so a test of the Windows release runs on every system.
import { dirname, join } from "node:path";
import { pipeline } from "node:stream/promises";
import yauzl from "yauzl";

/**
 * The Wails and the Tauri host show the workbench in a main page; a gpuikit window on Windows holds the composition window of the
 * native library and no main page (docs/spec/hosts.md#gpuikit-host).
 */
export function mainPageApplications() {
  return ["wailsv3", "tauriv2"];
}

/** The extension of the release file of an application: the zip of the application folder. */
export function releaseExtension() {
  return "zip";
}

/** The application folder of a release extracted into `folder`. */
export function applicationBundle(folder) {
  return join(folder, "soksak");
}

/** The application and the command line `sok` of the application folder `application`, executables of Windows with the suffix `.exe`. */
export function applicationExecutables(application, host) {
  return { application: join(application, `sok-${host}.exe`), sok: join(application, "sok.exe") };
}

// The zip format: bit 11 of the general purpose flags marks a name in UTF-8, a creator system 3 is Unix, whose external attributes hold
// the file mode in their upper 16 bits, and the attribute 0x400 of a creator of Windows marks a reparse point, such as a symbolic link.
const UTF8_NAME = 0x800;
const UNIX_CREATOR = 3;
const FILE_TYPE = 0o170000;
const REGULAR_FILE = 0o100000;
const FOLDER = 0o040000;
const REPARSE_POINT = 0x400;
const utf8 = new TextDecoder("utf-8", { fatal: true });

/** The name of a zip entry: UTF-8 when its flag says so, and otherwise only ASCII, which every code page of a zip writer keeps. */
function entryName(entry) {
  const bytes = entry.fileName;
  if ((entry.generalPurposeBitFlag & UTF8_NAME) !== 0) {
    try {
      return { name: utf8.decode(bytes) };
    } catch {
      return { refused: `release entry ${bytes.toString("latin1")} is named with bytes that are not UTF-8` };
    }
  }
  if (bytes.some((byte) => byte >= 0x80)) return { refused: `release entry ${bytes.toString("latin1")} is named outside ASCII without the UTF-8 flag` };
  return { name: bytes.toString("ascii") };
}

/** The error of an entry of the release that the extraction does not accept, or null for a regular file or a folder inside the folder. */
function refusedEntry(path, entry) {
  const name = path.replace(/\/$/, "");
  // A backslash and a colon name another place on Windows: a separator, and a volume name such as `C:` or a stream of a file.
  if (name === "" || name.startsWith("/") || name.includes("\\") || name.includes(":") || `/${name}/`.includes("/../")) {
    return `release entry ${path} leaves the folder`;
  }
  const kind = (entry.externalFileAttributes >>> 16) & FILE_TYPE;
  const other = (entry.versionMadeBy >> 8) === UNIX_CREATOR ? kind !== 0 && kind !== REGULAR_FILE && kind !== FOLDER
    : (entry.externalFileAttributes & REPARSE_POINT) !== 0;
  if (other) return `release entry ${path} is neither a regular file nor a folder`;
  if (entry.isEncrypted()) return `release entry ${path} is encrypted`;
  return null;
}

/** Opens the zip `file` with yauzl, reading its entries one at a time and keeping their names as bytes. */
const openZip = (file) => new Promise((resolve, reject) => {
  yauzl.open(file, { lazyEntries: true, decodeStrings: false, autoClose: false }, (error, zip) => (error ? reject(error) : resolve(zip)));
});

/** The entries of `zip`, read to its end. */
const zipEntries = (zip) => new Promise((resolve, reject) => {
  const entries = [];
  zip.on("entry", (entry) => { entries.push(entry); zip.readEntry(); });
  zip.on("end", () => resolve(entries));
  zip.on("error", reject);
  zip.readEntry();
});

/** The contents of `entry` of `zip`, which yauzl checks against the sizes and the CRC of the entry. */
const entryContents = (zip, entry) => new Promise((resolve, reject) => {
  zip.openReadStream(entry, (error, stream) => (error ? reject(error) : resolve(stream)));
});

/**
 * Extracts the release `release` into the new folder `folder` with yauzl, a maintained zip reader, as the release of Linux is extracted:
 * it accepts only regular files and folders whose names stay in the folder. Windows keeps no file modes, so the files take the access of
 * the folder. The entries are read once before any file is written, so a refused release writes nothing; a file that a second entry of
 * the same name would write again is an error.
 */
export async function extractApplication(release, folder) {
  const zip = await openZip(release);
  try {
    const entries = [];
    for (const entry of await zipEntries(zip)) {
      const { name, refused } = entryName(entry);
      const error = refused ?? refusedEntry(name, entry);
      if (error !== null) throw new Error(`${release}: ${error}`);
      entries.push({ name, entry });
    }
    mkdirSync(folder, { recursive: true });
    for (const { name, entry } of entries) {
      const path = join(folder, ...name.replace(/\/$/, "").split("/"));
      if (name.endsWith("/")) {
        mkdirSync(path, { recursive: true });
        continue;
      }
      mkdirSync(dirname(path), { recursive: true });
      await pipeline(await entryContents(zip, entry), createWriteStream(path, { flags: "wx" }));
    }
  } finally {
    zip.close();
  }
}

/** The quit item of the application menu has the key equivalent `cmd+q`, which the hosts map to Control+Q on Windows. */
export function quitKeys() {
  return { menu: "cmd+q", key: { key: "q", text: "q", modifiers: ["control"] } };
}

/**
 * Takes a shared lock of the byte that the hosts lock once no process holds it, through LockFileEx of the system (windows/lock.mjs);
 * a lock held after `seconds` rejects. Windows has no program that waits for such a lock, so the wait runs no program.
 */
export async function waitForLockRelease(lock, seconds) {
  const { waitForLockRelease: wait } = await import("./windows/lock.mjs");
  await wait(lock, seconds);
}
