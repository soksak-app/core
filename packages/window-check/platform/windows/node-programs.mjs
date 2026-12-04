// The start of a Node program of a package manager on Windows (docs/spec/verification.md#node-programs). npm installs the
// programs npm, npx and pnpm on Windows as command scripts (`<name>.cmd`) beside the folder node_modules of their package, and Node
// starts no command script without a shell (CVE-2024-27980), so a start by the name of the program fails with ENOENT. The command
// starts the script that the package declares in its `bin` with the Node of the run, which is what the command script runs; a
// program that is an executable (`<name>.exe`) starts as it is.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path/win32";

// The package that holds each program that a command script of npm starts: npx comes with npm.
const PACKAGES = new Map([["npm", "npm"], ["npx", "npm"], ["pnpm", "pnpm"]]);

/**
 * The `{file, args}` that starts the program `name` with `args`: the first file of `name` with an extension of PATHEXT in a folder of
 * PATH, in their order, as the command interpreter finds it. `environment` holds PATH and PATHEXT.
 */
export function nodeProgramCommand(name, args, environment = process.env) {
  // default: an environment without PATHEXT or PATH names no extension or folder, so the program is not found, which is reported.
  const extensions = (environment.PATHEXT ?? "").split(";").filter(Boolean).map((extension) => extension.toLowerCase());
  // default: see PATHEXT above.
  const folders = (environment.PATH ?? "").split(";").filter(Boolean);
  for (const folder of folders) {
    for (const extension of extensions) {
      const file = join(folder, `${name}${extension}`);
      if (!existsSync(file)) continue;
      if (extension === ".exe" || extension === ".com") return { file, args };
      if (extension !== ".cmd" && extension !== ".bat") throw new Error(`${name}: ${file} is not a program that Node starts without a shell`);
      const pkg = PACKAGES.get(name);
      if (pkg === undefined) throw new Error(`${name}: ${file} is a command script of no known package`);
      const manifestFile = join(folder, "node_modules", pkg, "package.json");
      if (!existsSync(manifestFile)) throw new Error(`${name}: ${file} has no package ${pkg} beside it at ${manifestFile}`);
      const { bin } = JSON.parse(readFileSync(manifestFile, "utf8"));
      const script = typeof bin === "string" && pkg === name ? bin : bin?.[name];
      if (typeof script !== "string") throw new Error(`${name}: ${manifestFile} declares no bin ${name}`);
      return { file: process.execPath, args: [join(folder, "node_modules", pkg, script), ...args] };
    }
  }
  throw new Error(`${name} is not found in a folder of PATH`);
}
