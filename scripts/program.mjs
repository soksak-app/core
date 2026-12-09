// Whether a module is the program that node runs. A script of this folder runs its check only when it is the program, and node gives
// the path of the program as written (process.argv[1]): a relative path, or a symbolic link to the script, as the pre-commit hook of a
// worktree whose scripts folder is a link runs it. The real paths of both decide, so a script that runs through a link runs its check
// instead of ending at once with success.
import { realpathSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** isProgram returns whether the module of url, the import.meta.url of the caller, is the program that node runs. */
export function isProgram(url) {
  const program = process.argv[1];
  // default: node without a program file, such as an evaluated text, runs no script of this folder.
  if (program === undefined) return false;
  try {
    return realpathSync(resolve(program)) === realpathSync(fileURLToPath(url));
  } catch (error) {
    // default: a program path that names no file, such as an evaluated text, is no script of this folder.
    if (error.code === "ENOENT") return false;
    throw error;
  }
}
