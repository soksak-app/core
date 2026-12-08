// The process identity library builds from a checkout without its build folder, as CI does. The checkout holds the Makefile of the
// repository, which declares the macOS minimum that the package reads when it builds alone, and make/platform/platform.mk, which
// selects the make file of the system of the package. The dry run of make lists the compiler
// and archiver commands of each system in the order of the Makefile on any system, as SYSTEM names it; the build with the real clang
// and ar runs in the system tier of each system (scripts/test/platform/<os>/system/process-identity-build.test.mjs), where the
// interfaces that the source compiles against exist.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const PACKAGE = "packages/process-identity";

/** The compiler and archiver commands of the dry run of `make build` for system in a clean checkout of the package. */
function buildPlan(t, system) {
  const checkout = mkdtempSync(join(tmpdir(), "soksak-process-identity-"));
  t.after(() => rmSync(checkout, { recursive: true, force: true }));
  cpSync(join(REPOSITORY, "Makefile"), join(checkout, "Makefile"));
  cpSync(join(REPOSITORY, "make/platform/platform.mk"), join(checkout, "make/platform/platform.mk"));
  const root = join(checkout, PACKAGE);
  cpSync(join(REPOSITORY, PACKAGE), root, { recursive: true, filter: (path) => !["build", "lib"].includes(basename(path)) });
  const plan = spawnSync("make", ["--dry-run", "build", `SYSTEM=${system}`], { cwd: root, encoding: "utf8" });
  assert.equal(plan.status, 0, `${plan.stdout}\n${plan.stderr}`);
  // The make of Windows ends each line of the dry run with \r\n.
  const commands = plan.stdout.trim().split(/\r?\n/).filter((line) => /^(?:clang|ar) /.test(line));
  assert.deepEqual(commands.map((line) => line.split(" ")[0]), ["clang", "ar"], plan.stdout);
  return commands;
}

test("the dry run of make build in a clean checkout lists the compiler and the archiver of the package", { timeout: 60000 }, (t) => {
  const commands = buildPlan(t, "Darwin");
  assert.match(commands[0], / -c src\/platform\/darwin\/process_identity\.m -o \S+\/packages\/process-identity\/build\/process_identity\.o$/);
});

test("the dry run of make build on Linux compiles the Linux source without the flags of macOS", { timeout: 60000 }, (t) => {
  const [compile] = buildPlan(t, "Linux");
  assert.match(compile, / -c src\/platform\/linux\/process_identity\.c -o \S+\/packages\/process-identity\/build\/process_identity\.o$/);
  assert.doesNotMatch(compile, /-arch|-mmacosx-version-min|-fmodules|-framework/);
});
