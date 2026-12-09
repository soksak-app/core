// The git hooks of this repository run pnpm in the root of the checkout (#F918). pnpm takes a node_modules that is a symbolic
// link into another checkout for the install of that checkout and removes it for the install of this one, so every hook refuses
// that form with an error that names the link before it runs pnpm.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** A git repository whose node_modules is a symbolic link into another checkout, the form a worktree takes when its install is linked. */
function linkedRepository(holder) {
  const other = join(holder, "other-checkout");
  mkdirSync(other);
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  symlinkSync(other, join(repository, "node_modules"));
  return repository;
}

test("every git hook refuses a node_modules that is a symbolic link into another checkout before it runs pnpm", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = linkedRepository(holder);
  const message = join(holder, "message");
  writeFileSync(message, "test(scope): Subject (#F918)\n");
  for (const [hook, args] of [["pre-commit", []], ["commit-msg", [message]]]) {
    const done = spawnSync("sh", [join(ROOT, ".githooks", hook), ...args], { cwd: repository, encoding: "utf8" });
    assert.notEqual(done.status, 0, `${hook} passes a linked node_modules`);
    assert.ok((done.stderr ?? "").includes(`${repository}/node_modules is a symbolic link to`),
      `${hook} names the link, but answered ${JSON.stringify(done.stderr ?? done.stdout)}`);
  }
});

test("a hook of another checkout runs the hook of the checkout that it acts in, so each worktree checks with its own hooks", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, ".githooks"));
  const marker = join(holder, "ran");
  for (const hook of ["pre-commit", "commit-msg"]) {
    writeFileSync(join(repository, ".githooks", hook), `#!/bin/sh\necho ${hook} >> "${marker}"\n`, { mode: 0o755 });
  }
  const message = join(holder, "message");
  writeFileSync(message, "test(scope): Subject (#F1883)\n");
  for (const [hook, args] of [["pre-commit", []], ["commit-msg", [message]]]) {
    const done = spawnSync("sh", [join(ROOT, ".githooks", hook), ...args], { cwd: repository, encoding: "utf8", input: "" });
    assert.equal(done.status, 0, `${hook}: ${done.stderr}`);
  }
  assert.equal(readFileSync(marker, "utf8"), "pre-commit\ncommit-msg\n");
});

test("the commit-msg hook refuses a subject line over 60 characters before it runs pnpm", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  const subject = "feat(scripts): Judge a subject that runs past the limit (#F2107)";
  assert.equal(subject.length, 64);
  const message = join(holder, "message");
  writeFileSync(message, `# comment line\n${subject}\n\nBody.\n`);
  const done = spawnSync("sh", [join(ROOT, ".githooks", "commit-msg"), message], { cwd: repository, encoding: "utf8" });
  assert.notEqual(done.status, 0, "commit-msg passes a 64 character subject");
  assert.ok((done.stderr ?? "").includes(`subject line is 64 characters, above 60: ${subject}`),
    `commit-msg names the length, but answered ${JSON.stringify(done.stderr ?? done.stdout)}`);
});

test("no git hook runs at a push, so a push starts no check and no build", () => {
  assert.equal(existsSync(join(ROOT, ".githooks", "pre-push")), false, "a pre-push hook runs checks at a push (docs/spec/installation.md#release-checks)");
});
