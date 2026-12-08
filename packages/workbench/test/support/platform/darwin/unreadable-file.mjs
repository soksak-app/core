// A file that no user of macOS can read, for the tests of a read that fails: the mode 0o000, which a read refuses with EACCES.
import { chmodSync } from "node:fs";

/** The code of the error of a read of a locked file. */
export const UNREADABLE_CODE = "EACCES";

/** Takes the read of file from every user. */
export function lockFile(file) {
  chmodSync(file, 0o000);
}

/** Gives the read of file back, with the mode of a plain file. */
export function unlockFile(file) {
  chmodSync(file, 0o644);
}
