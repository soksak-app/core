// The start of a Node program of a package manager on Windows (docs/spec/verification.md#node-programs). npm installs the
// programs npm, npx and pnpm on Windows as command scripts (`<name>.cmd`) beside the folder node_modules of their package, and Node
// starts no command script without a shell (CVE-2024-27980), so a start by the name of the program fails with ENOENT. The command
// starts the script that the package declares in its `bin` with the Node of the run, which is what the command script runs; a
// program that is an executable (`<name>.exe`) starts as it is.
import { closeSync, existsSync, openSync, readFileSync, readSync, statSync } from "node:fs";
import { basename, extname, join } from "node:path/win32";

/**
 * The `{file, args}` that starts the program file `file` with `args`. Windows starts an executable (`.exe` or `.com`) and finds a name
 * without a folder in PATH, and it reads no interpreter line, so a file with the interpreter line of Node (`#!/usr/bin/env node` or a
 * path that ends in `node`), such as an npm bin script or a stand-in program of a test, starts with the Node of the run, as the shell of
 * the other systems starts it. Any other file is an error that names it and its first line.
 */
export function programCommand(file, args) {
  if (basename(file) === file || [".exe", ".com"].includes(extname(file).toLowerCase())) return { file, args };
  const head = Buffer.alloc(256);
  const descriptor = openSync(file, "r");
  let length;
  try {
    length = readSync(descriptor, head, 0, head.length, 0);
  } finally {
    closeSync(descriptor);
  }
  const line = head.subarray(0, length).toString("utf8").split(/\r?\n/)[0];
  const words = line.startsWith("#!") ? line.slice(2).trim().split(/\s+/) : [];
  const interpreter = words[0] === "/usr/bin/env" ? words[1] : words[0]?.split("/").at(-1);
  if (interpreter === "node" && words.length === (words[0] === "/usr/bin/env" ? 2 : 1)) return { file: process.execPath, args: [file, ...args] };
  throw new Error(`${file}: Windows starts no program file whose first line is ${JSON.stringify(line)}`);
}

/**
 * The value of the variable `name` of the environment object `environment`, as Windows reads it: the value of the key that equals
 * `name` without regard to case, or undefined. A plain object made from process.env names the search path `Path`. Two keys of different
 * case with different values are an error that names both, because the system would pass only one of them to a program.
 */
export function environmentValue(environment, name) {
  const wanted = name.toUpperCase();
  const keys = Object.keys(environment).filter((key) => key.toUpperCase() === wanted);
  const values = new Set(keys.map((key) => environment[key]));
  if (values.size > 1) throw new Error(`the environment holds the variable ${name} as ${keys.join(" and as ")} with different values`);
  return keys.length === 0 ? undefined : environment[keys[0]];
}

// The package that holds each program that a command script of npm starts: npx comes with npm.
const PACKAGES = new Map([["npm", "npm"], ["npx", "npm"], ["pnpm", "pnpm"]]);

/**
 * The program file of the program `name` in the folder `folder`, or null when the folder holds none: the first file `name<extension>`
 * with an extension of PATHEXT, in its order, as the command interpreter finds a program in a folder of PATH. Windows keeps no execute
 * bit, so a file without such an extension is no program. `environment` holds PATHEXT.
 */
export function programInFolder(folder, name, environment = process.env) {
  // default: an environment without PATHEXT names no extension, so the folder holds no program, which the caller reports.
  const extensions = (environmentValue(environment, "PATHEXT") ?? "").split(";").filter(Boolean).map((extension) => extension.toLowerCase());
  for (const extension of extensions) {
    const file = join(folder, `${name}${extension}`);
    if (statSync(file, { throwIfNoEntry: false })?.isFile()) return file;
  }
  return null;
}

/**
 * The `{file, args}` that starts the program `name` with `args`: the first file of `name` with an extension of PATHEXT in a folder of
 * PATH, in their order, as the command interpreter finds it (programInFolder). `environment` holds PATH and PATHEXT.
 */
export function nodeProgramCommand(name, args, environment = process.env) {
  // default: an environment without PATH names no folder, so the program is not found, which is reported.
  const folders = (environmentValue(environment, "PATH") ?? "").split(";").filter(Boolean);
  for (const folder of folders) {
    const file = programInFolder(folder, name, environment);
    if (file === null) continue;
    const extension = extname(file).toLowerCase();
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
  throw new Error(`${name} is not found in a folder of PATH`);
}
