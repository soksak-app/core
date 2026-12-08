// A folder whose entries no user can add or remove, for the tests of a removal that fails on Windows. Node gives the mode of a folder on
// Windows only as the read-only attribute, which stops no removal of an entry of a folder. The access list of the folder stops it: a
// removal of an entry needs the right DELETE of the entry or the right FILE_DELETE_CHILD of its folder, and an addition needs the right
// to add a file or a folder to the folder. So the lock denies everyone (S-1-1-0) the rights to add a file, to add a folder and to delete
// a child of the folder, and the right DELETE of each entry of the folder. A deny entry binds every user, an administrator too, until
// unlockFolder removes it. icacls is the tool of Windows that edits an access list.
import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, rmdirSync } from "node:fs";
import { join } from "node:path";

/** The security identifier of everyone, which the access entries of the lock name. */
const EVERYONE = "*S-1-1-0";

/** Runs `icacls path ...args` and throws an error that names the path and the failure of the command. */
function changeAccess(path, ...args) {
  const result = spawnSync("icacls", [path, ...args], { encoding: "utf8" });
  if (result.error) throw new Error(`icacls ${path} ${args.join(" ")} could not start: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`icacls ${path} ${args.join(" ")} exited with ${result.status ?? result.signal}: ${`${result.stdout}${result.stderr}`.trim()}`);
}

/**
 * Denies everyone the addition and the removal of an entry of folder, and throws an error that names the folder when a probe entry can
 * still be added. The mode that a caller passes for macOS and Linux has no meaning here and is not read.
 */
export function lockFolder(folder) {
  changeAccess(folder, "/deny", `${EVERYONE}:(WD,AD,DC)`);
  for (const entry of readdirSync(folder)) changeAccess(join(folder, entry), "/deny", `${EVERYONE}:(DE)`);
  const probe = join(folder, "write-probe");
  try {
    mkdirSync(probe);
  } catch (error) {
    if (error.code === "EPERM" || error.code === "EACCES") return;
    throw error;
  }
  rmdirSync(probe);
  throw new Error(`the access list of ${folder} does not stop this user from adding an entry`);
}

/** Removes the deny entries that lockFolder set on folder and on its entries. The mode that a caller passes is not read. */
export function unlockFolder(folder) {
  changeAccess(folder, "/remove:d", EVERYONE);
  for (const entry of readdirSync(folder)) changeAccess(join(folder, entry), "/remove:d", EVERYONE);
}
