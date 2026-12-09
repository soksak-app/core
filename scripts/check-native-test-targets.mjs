#!/usr/bin/env node
// Finds native tests that no make target runs. A test source `packages/native/tests/platform/darwin/<name>_test.m` of macOS or
// `packages/native/tests/platform/linux/<name>_test.c` of Linux is run when a native suite variable (NATIVE_TESTS,
// NATIVE_E2E_TESTS for the tests that need a display, or NATIVE_LINUX_TESTS) lists it or a recipe line names it, in
// packages/native/Makefile or in a make file of a system that it includes (packages/native/make/platform/<os>/<os>.mk); a test that
// neither names is built by no check and passes or fails unseen.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProgram } from "./program.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const TEST_SOURCE = /^packages\/native\/tests\/platform\/(?:darwin\/(\w+_test)\.m|linux\/(\w+_test)\.c)$/;
const TEST_NAME = /\b(\w+_test)\b/g;

/** The test names that the suite variable lists and the recipe lines of the makefile name. */
export function runTestNames(makefile) {
  const names = new Set();
  const lines = makefile.split("\n");
  for (let i = 0; i < lines.length; i++) {
    if (/^NATIVE_\w*TESTS\s*:?=/.test(lines[i])) {
      for (let j = i; j < lines.length; j++) {
        for (const match of lines[j].matchAll(TEST_NAME)) names.add(match[1]);
        if (!lines[j].endsWith("\\")) break;
      }
    } else if (lines[i].startsWith("\t")) {
      for (const match of lines[i].matchAll(TEST_NAME)) names.add(match[1]);
    }
  }
  return names;
}

/** The test sources among files whose test no make target runs. */
export function findUnrunTests(files, makefile) {
  const run = runTestNames(makefile);
  return files.filter((file) => {
    const match = TEST_SOURCE.exec(file);
    return match !== null && !run.has(match[1] ?? match[2]);
  });
}

if (isProgram(import.meta.url)) {
  const files = execFileSync("git", ["ls-files", "packages/native/tests/platform"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  const systems = readdirSync(join(ROOT, "packages/native/make/platform"));
  const makefiles = ["packages/native/Makefile", ...systems.map((os) => `packages/native/make/platform/${os}/${os}.mk`)];
  const found = findUnrunTests(files, makefiles.map((path) => readFileSync(join(ROOT, path), "utf8")).join("\n"));
  for (const file of found) console.error(`${file}: no make target runs ${basename(file).replace(/\.[mc]$/, "")}`);
  if (found.length) {
    console.error(`Native test target checks failed: ${found.length} tests that no target runs`);
    process.exit(1);
  }
  console.log("Native test target checks passed");
}
