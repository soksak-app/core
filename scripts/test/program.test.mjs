// A script of the scripts folder runs its check when node runs it through a symbolic link, as the pre-commit hook of a worktree whose
// scripts folder is a link does (scripts/program.mjs, #F2056).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const SCRIPTS = fileURLToPath(new URL("..", import.meta.url));

test("a check run through a symbolic link to the scripts folder runs and fails on its finding", (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-program-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  mkdirSync(join(repository, "docs", "spec"), { recursive: true });
  writeFileSync(join(repository, "docs", "spec", "a.md"), "A name has 1 to 40 characters.\n");
  writeFileSync(join(repository, "docs", "spec", "text-limits.json"), JSON.stringify({ limits: [] }));
  symlinkSync(SCRIPTS, join(holder, "scripts"));
  const done = spawnSync(process.execPath, [join(holder, "scripts", "check-text-limits.mjs"), repository], { encoding: "utf8" });
  assert.equal(done.status, 1, `the check through a link ended with ${done.status}: ${done.stdout}${done.stderr}`);
  assert.match(done.stderr, /a\.md:1 states 40 without an entry/);
});

test("a check run by a relative path runs it", (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-program-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  mkdirSync(join(holder, "docs", "spec"), { recursive: true });
  writeFileSync(join(holder, "docs", "spec", "a.md"), "A name has 1 to 40 characters.\n");
  writeFileSync(join(holder, "docs", "spec", "text-limits.json"), JSON.stringify({ limits: [] }));
  const done = spawnSync(process.execPath, ["check-text-limits.mjs", holder], { cwd: SCRIPTS, encoding: "utf8" });
  assert.equal(done.status, 1, `the check by a relative path ended with ${done.status}: ${done.stdout}${done.stderr}`);
});

test("a module that node does not run as the program runs no check when it is imported", () => {
  const done = spawnSync(process.execPath, ["--input-type=module", "-e", `import { isProgram } from ${JSON.stringify(join(SCRIPTS, "program.mjs"))}; process.stdout.write(String(isProgram(${JSON.stringify(new URL("../check-text-limits.mjs", import.meta.url).href)})));`], { encoding: "utf8" });
  assert.equal(done.stdout, "false", done.stderr);
});
