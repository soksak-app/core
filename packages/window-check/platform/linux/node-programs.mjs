// The start of a Node program of a package manager on Linux (docs/spec/verification.md#node-programs): npm, npx and pnpm are
// executable scripts with an interpreter line, which Node starts by name through PATH.

/** The `{file, args}` that starts the program `name` with `args`: the name, which Node finds in PATH. */
export function nodeProgramCommand(name, args) {
  return { file: name, args };
}

/** The file name of the executable program `name`: the name itself, as an executable has no suffix. */
export function executableName(name) {
  return name;
}

/** The `{file, args}` that starts the program file `file` with `args`: the file itself, which the system starts by its interpreter line. */
export function programCommand(file, args) {
  return { file, args };
}
