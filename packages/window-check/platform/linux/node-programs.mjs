// The start of a Node program of a package manager on Linux (docs/spec/verification.md#node-programs): npm, npx and pnpm are
// executable scripts with an interpreter line, which Node starts by name through PATH.
import { accessSync, constants, statSync } from "node:fs";
import { join } from "node:path";

/** The `{file, args}` that starts the program `name` with `args`: the name, which Node finds in PATH. */
export function nodeProgramCommand(name, args) {
  return { file: name, args };
}

/** The `{file, args}` that starts the program file `file` with `args`: the file itself, which the system starts by its interpreter line. */
export function programCommand(file, args) {
  return { file, args };
}

/**
 * The program file of the program `name` in the folder `folder`, as the system finds a program in a folder of PATH, or null when the
 * folder holds none: the file `name` with an execute bit for the user.
 */
export function programInFolder(folder, name) {
  const file = join(folder, name);
  try {
    accessSync(file, constants.X_OK);
  } catch {
    // silent: a file that is missing or has no execute bit is no program, and the caller reports a program that no folder holds.
    return null;
  }
  return statSync(file).isFile() ? file : null;
}

/** The value of the variable `name` of the environment object `environment`: the system reads the name of a variable with its case. */
export function environmentValue(environment, name) {
  return environment[name];
}
