// A folder whose entries no user can add or remove on macOS and Linux, for the tests of a removal that fails; platform/read-only-folder.mjs
// selects it there. The mode of the folder stops a user that the permissions of a file bind; a user that overrides them, such as uid 0 with CAP_DAC_OVERRIDE, adds and removes entries of any
// folder, so for that user the folder also gets the immutable attribute of the file system (`chattr +i`), which stops every user
// until it is cleared. A user that overrides the permissions and may not set the attribute cannot hold such a folder, and the lock
// fails with that requirement.
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, rmdirSync } from "node:fs";
import { join } from "node:path";

/** Runs `chattr flag folder` and throws an error that names the folder and the failure of the command. */
function changeAttribute(flag, folder) {
  const result = spawnSync("chattr", [flag, folder], { encoding: "utf8" });
  if (result.error) throw new Error(`chattr ${flag} ${folder} could not start: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`chattr ${flag} ${folder} exited with ${result.status ?? result.signal}: ${result.stderr.trim()}`);
}

/**
 * Gives folder the mode `mode`, which grants no write permission, and makes it immutable when the mode does not stop this process from
 * adding an entry: a probe entry tells which. Throws an error that states the requirement of the user when neither stops the process.
 */
export function lockFolder(folder, mode) {
  chmodSync(folder, mode);
  const probe = join(folder, "write-probe");
  try {
    mkdirSync(probe);
  } catch (error) {
    // The permissions of the folder bind this user, so the mode stops every removal of its entries.
    if (error.code === "EACCES") return;
    throw error;
  }
  rmdirSync(probe);
  try {
    changeAttribute("+i", folder);
  } catch (error) {
    throw new Error(`the user ${process.getuid()} overrides the permissions of ${folder}, and the test needs a user that the permissions `
      + `bind or that may set the immutable attribute of a folder: ${error.message}`);
  }
}

/** Clears what lockFolder set on folder and gives it the mode `mode`. An immutable folder refuses the mode until chattr clears it. */
export function unlockFolder(folder, mode) {
  try {
    chmodSync(folder, mode);
  } catch (error) {
    if (error.code !== "EPERM") throw error;
    changeAttribute("-i", folder);
    chmodSync(folder, mode);
  }
}
