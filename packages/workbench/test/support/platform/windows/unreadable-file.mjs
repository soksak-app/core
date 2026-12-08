// A file that no user of Windows can read, for the tests of a read that fails. The mode that Node sets on Windows is the read-only
// attribute, which stops no read; the access list of the file stops it. The lock denies everyone (S-1-1-0) the read of the data of the
// file, which binds every user, an administrator too, until unlockFile removes the entry, and a read is refused with EPERM. icacls is the
// tool of Windows that edits an access list.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

/** The security identifier of everyone, which the access entry of the lock names. */
const EVERYONE = "*S-1-1-0";

/** The code of the error of a read of a locked file. */
export const UNREADABLE_CODE = "EPERM";

/** Runs `icacls path ...args` and throws an error that names the path and the failure of the command. */
function changeAccess(path, ...args) {
  const result = spawnSync("icacls", [path, ...args], { encoding: "utf8" });
  if (result.error) throw new Error(`icacls ${path} ${args.join(" ")} could not start: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`icacls ${path} ${args.join(" ")} exited with ${result.status ?? result.signal}: ${`${result.stdout}${result.stderr}`.trim()}`);
}

/** Denies everyone the read of the data of file, and throws an error that names the file when it can still be read. */
export function lockFile(file) {
  changeAccess(file, "/deny", `${EVERYONE}:(RD)`);
  try {
    readFileSync(file);
  } catch (error) {
    if (error.code === UNREADABLE_CODE) return;
    throw error;
  }
  throw new Error(`the access list of ${file} does not stop this user from reading it`);
}

/** Removes the deny entry that lockFile set on file. */
export function unlockFile(file) {
  changeAccess(file, "/remove:d", EVERYONE);
}
