// The start of the Node programs of a package manager on Windows (platform/windows/node-programs.mjs): a command script of npm is
// started as the bin script of its package with the Node of the run, and the npm of the Node installation answers its version.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { nodeProgramCommand } from "../../../../platform/platform.mjs";
import { nodeProgramCommand as windowsCommand, programCommand } from "../../../../platform/windows/node-programs.mjs";

/** A folder of PATH that holds the files `files`, `{ [path]: text }`. */
function folder(t, files) {
  const path = mkdtempSync(join(tmpdir(), "window-check-programs-"));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(join(path, file, ".."), { recursive: true });
    writeFileSync(join(path, file), text);
  }
  return path;
}

const PATHEXT = ".COM;.EXE;.BAT;.CMD";

test("a command script of npm starts the bin script of its package with the Node of the run", (t) => {
  const programs = folder(t, {
    "pnpm.cmd": "@ECHO off\n",
    "node_modules/pnpm/package.json": JSON.stringify({ name: "pnpm", bin: { pnpm: "bin/pnpm.cjs", pnpx: "bin/pnpx.cjs" } }),
    "npx.cmd": "@ECHO off\n",
    "node_modules/npm/package.json": JSON.stringify({ name: "npm", bin: { npm: "bin/npm-cli.js", npx: "bin/npx-cli.js" } }),
  });
  const environment = { PATH: `${join(programs, "missing")};${programs}`, PATHEXT };
  assert.deepEqual(windowsCommand("pnpm", ["pack"], environment),
    { file: process.execPath, args: [join(programs, "node_modules/pnpm/bin/pnpm.cjs"), "pack"] });
  assert.deepEqual(windowsCommand("npx", ["-v"], environment),
    { file: process.execPath, args: [join(programs, "node_modules/npm/bin/npx-cli.js"), "-v"] });
});

test("an executable starts as it is, and a missing program or package is named", (t) => {
  const programs = folder(t, { "pnpm.exe": "", "npm.cmd": "@ECHO off\n" });
  const environment = { PATH: programs, PATHEXT };
  assert.deepEqual(windowsCommand("pnpm", ["-v"], environment), { file: join(programs, "pnpm.exe"), args: ["-v"] });
  assert.throws(() => windowsCommand("npm", [], environment),
    new RegExp(`^Error: npm: .*npm\\.cmd has no package npm beside it at .*package\\.json$`));
  assert.throws(() => windowsCommand("npx", [], environment), /^Error: npx is not found in a folder of PATH$/);
});

test("the npm of the run starts without a shell and answers its version", () => {
  const { file, args } = nodeProgramCommand("npm", ["--version"]);
  assert.match(execFileSync(file, args, { encoding: "utf8" }).trim(), /^\d+\.\d+\.\d+/);
});

test("a program file with the interpreter line of Node starts with the Node of the run, and an executable or a name starts as it is", (t) => {
  const programs = folder(t, { "sok": "#!/usr/bin/env node\nprocess.exit(0);\n", "pack": "#!/usr/local/bin/node\n", "sok.exe": "",
    "shell": "#!/bin/sh\nexit 0\n", "plain": "text\n" });
  assert.deepEqual(programCommand(join(programs, "sok"), ["-v"]), { file: process.execPath, args: [join(programs, "sok"), "-v"] });
  assert.deepEqual(programCommand(join(programs, "pack"), []), { file: process.execPath, args: [join(programs, "pack")] });
  assert.deepEqual(programCommand(join(programs, "sok.exe"), ["-v"]), { file: join(programs, "sok.exe"), args: ["-v"] });
  assert.deepEqual(programCommand("make", ["-n"]), { file: "make", args: ["-n"] });
  assert.throws(() => programCommand(join(programs, "shell"), []), /shell: Windows starts no program file whose first line is "#!\/bin\/sh"$/);
  assert.throws(() => programCommand(join(programs, "plain"), []), /plain: Windows starts no program file whose first line is "text"$/);
});
