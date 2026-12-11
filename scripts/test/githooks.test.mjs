// The git hooks of this repository read the installed packages through node_modules, which may be the install of the checkout or a
// symbolic link to the install of another checkout (#F918, #F2151). The hooks run the kit check with node, not pnpm exec, because pnpm
// exec brings the install in line with the lockfile first and removes a linked install; a checkout with no install is told what to do.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** A worktree of HEAD whose node_modules folders link the install of the checkout of this test, by scripts/link-install.sh. */
function linkedWorktree(t, holder) {
  const repository = join(holder, "repository");
  t.after(() => spawnSync("git", ["-C", ROOT, "worktree", "remove", "--force", repository], { encoding: "utf8" }));
  execFileSync("git", ["-C", ROOT, "worktree", "add", "-q", "--detach", repository, "HEAD"]);
  for (const file of [".githooks/pre-commit", ".githooks/commit-msg", "scripts/link-install.sh"]) copyFileSync(join(ROOT, file), join(repository, file));
  execFileSync("sh", [join(repository, "scripts", "link-install.sh"), ROOT], { cwd: repository });
  return repository;
}

test("link-install links each node_modules of the other checkout of the same lockfile and a second run changes nothing", { timeout: 180_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = linkedWorktree(t, holder);
  assert.equal(readlinkSync(join(repository, "node_modules")), join(realpathSync(ROOT), "node_modules"));
  assert.equal(readlinkSync(join(repository, "packages", "workbench", "node_modules")), join(realpathSync(ROOT), "packages", "workbench", "node_modules"));
  const status = () => spawnSync("git", ["-C", repository, "status", "--porcelain", "--untracked-files=no"], { encoding: "utf8" }).stdout;
  const before = status();
  const again = spawnSync("sh", [join(repository, "scripts", "link-install.sh"), ROOT], { cwd: repository, encoding: "utf8" });
  assert.equal(again.status, 0, again.stderr);
  assert.equal(status(), before, "a second run changed tracked files");
  const other = join(holder, "other");
  mkdirSync(other);
  writeFileSync(join(other, "pnpm-lock.yaml"), "lockfileVersion: '9.0'\n");
  const refused = spawnSync("sh", [join(repository, "scripts", "link-install.sh"), other], { cwd: repository, encoding: "utf8" });
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /has another pnpm-lock.yaml/);
});

test("every git hook checks a checkout whose node_modules is a symbolic link to another install and leaves that install", { timeout: 180_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = linkedWorktree(t, holder);
  const target = realpathSync(join(ROOT, "node_modules"));
  const before = readdirSync(target).sort();
  const message = join(holder, "message");
  writeFileSync(message, "test(hooks): Check a linked install (#F918)\n\nThe hook reads the packages through the link.\n");
  const done = spawnSync("sh", [join(repository, ".githooks", "commit-msg"), message], { cwd: repository, encoding: "utf8" });
  assert.equal(done.status, 0, `the commit-msg hook refused a linked install: ${done.stderr}`);
  assert.equal(lstatSync(join(repository, "node_modules")).isSymbolicLink(), true, "the hook replaced the link");
  assert.deepEqual(readdirSync(target).sort(), before, "the hook changed the linked install");
});

test("every git hook names the install that a checkout without node_modules needs", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, "scripts"));
  for (const name of ["check-text-limits.mjs", "check-doc-wording.mjs", "check-tests.mjs", "check-module-names.mjs", "check-docs.mjs", "check-message-words.mjs"]) {
    writeFileSync(join(repository, "scripts", name), "");
  }
  const message = join(holder, "message");
  writeFileSync(message, "test(hooks): Name the install (#F918)\n");
  for (const [hook, args] of [["pre-commit", []], ["commit-msg", [message]]]) {
    const done = spawnSync("sh", [join(ROOT, ".githooks", hook), ...args], { cwd: repository, encoding: "utf8" });
    assert.notEqual(done.status, 0, `${hook} passes a checkout with no install`);
    assert.ok((done.stderr ?? "").includes(`${repository} has no install of the lockfile`), `${hook}: ${done.stderr}`);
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

test("no git hook runs at a push, so a push starts no check and no build", () => {
  assert.equal(existsSync(join(ROOT, ".githooks", "pre-push")), false, "a pre-push hook runs checks at a push (docs/spec/installation.md#release-checks)");
});

test("the pre-commit hook refuses a limit sentence of the specification without its entry in the list of text limits", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, "docs", "spec"), { recursive: true });
  symlinkSync(join(ROOT, "scripts"), join(repository, "scripts"));
  writeFileSync(join(repository, "docs", "spec", "a.md"), "A name has 1 to 40 characters.\n");
  writeFileSync(join(repository, "docs", "spec", "text-limits.json"), JSON.stringify({ limits: [] }));
  const done = spawnSync("sh", [join(ROOT, ".githooks", "pre-commit")], { cwd: repository, encoding: "utf8" });
  assert.notEqual(done.status, 0, "the hook passes a limit sentence without its entry");
  assert.ok((done.stderr ?? "").includes("a.md:1 states 40 without an entry of docs/spec/text-limits.json"), done.stderr);
});

test("the pre-commit hook refuses a figurative verb of a Markdown file", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, "docs", "spec"), { recursive: true });
  symlinkSync(join(ROOT, "scripts"), join(repository, "scripts"));
  writeFileSync(join(repository, "docs", "spec", "text-limits.json"), JSON.stringify({ limits: [] }));
  writeFileSync(join(repository, "docs", "a.md"), "The merge reaches an entry.\n");
  const done = spawnSync("sh", [join(ROOT, ".githooks", "pre-commit")], { cwd: repository, encoding: "utf8" });
  assert.notEqual(done.status, 0, "the hook passes a figurative verb");
  assert.ok((done.stderr ?? "").includes("docs/a.md:1: figurative verb reaches; state the literal action"), done.stderr);
});

// The pre-commit hook runs the test inventory (#F2058), so a test file without its lane fails the commit that adds it. The
// inventory reads the whole checkout and its scripts import the installed packages, so the test runs the hook of this working tree
// in a worktree of HEAD with its own install, which pnpm links from its store without a download and without install scripts.
test("the pre-commit hook refuses a test file without its lane in the test inventory", { timeout: 180_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  const repository = join(holder, "repository");
  t.after(() => {
    spawnSync("git", ["-C", ROOT, "worktree", "remove", "--force", repository], { encoding: "utf8" });
    rmSync(holder, { recursive: true, force: true });
  });
  execFileSync("git", ["-C", ROOT, "worktree", "add", "-q", "--detach", repository, "HEAD"]);
  execFileSync("pnpm", ["install", "--offline", "--frozen-lockfile", "--ignore-scripts"], { cwd: repository, stdio: "ignore" });
  copyFileSync(join(ROOT, ".githooks", "pre-commit"), join(repository, ".githooks", "pre-commit"));
  writeFileSync(join(repository, "scripts", "test", "laneless.test.mjs"), 'import test from "node:test";\ntest("x", () => {});\n');
  execFileSync("git", ["-C", repository, "add", "scripts/test/laneless.test.mjs"]);
  const done = spawnSync("sh", [join(ROOT, ".githooks", "pre-commit")], { cwd: repository, encoding: "utf8" });
  assert.ok((done.stderr ?? "").includes("- scripts/test/laneless.test.mjs [js-ts]: test is not claimed by the test inventory"),
    `the hook names no laneless test file, but answered ${JSON.stringify((done.stderr ?? "").slice(-2000))}`);
  assert.notEqual(done.status, 0, "the hook passes a test file without its lane");
});

// The commit gate and `make check-docs` judge a record by the same rules: the pre-commit hook runs scripts/check-docs.mjs of the
// checkout, with the figurative verbs and the specification ids of this repository, before the document check of the kit. A rule
// that only `make check-docs` held let a record that the rule refuses into a commit of one worktree and out of the commit of another.
test("the pre-commit hook runs the document check of the repository and refuses what it refuses", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, ".githooks"));
  execFileSync("cp", [join(ROOT, ".githooks", "pre-commit"), join(repository, ".githooks", "pre-commit")]);
  mkdirSync(join(repository, "scripts"));
  // The checks that the hook runs before the document check pass here, so the hook stops at the document check.
  for (const name of ["check-text-limits.mjs", "check-doc-wording.mjs", "check-tests.mjs", "check-module-names.mjs"]) writeFileSync(join(repository, "scripts", name), "");
  writeFileSync(join(repository, "scripts", "check-docs.mjs"), 'console.error("docs/a.md:1: figurative verb reaches; state the literal action");\nprocess.exit(1);\n');
  const done = spawnSync("sh", [join(repository, ".githooks", "pre-commit")], { cwd: repository, encoding: "utf8" });
  assert.equal(done.status, 1, `the hook passed: ${done.stdout}${done.stderr}`);
  assert.match(done.stderr, /figurative verb reaches/);
});

// A commit message is a record that stays like a document, so it takes the word rules of the documents: the commit-msg hook runs
// scripts/check-message-words.mjs of the checkout, which reads the message by auditFigurativeVerbs of scripts/checklist.mjs.
test("the commit-msg hook runs the word check of the repository and refuses what it refuses", { timeout: 20_000 }, (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-hooks-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const repository = join(holder, "repository");
  execFileSync("git", ["init", "-q", repository]);
  mkdirSync(join(repository, ".githooks"));
  execFileSync("cp", [join(ROOT, ".githooks", "commit-msg"), join(repository, ".githooks", "commit-msg")]);
  mkdirSync(join(repository, "scripts"));
  writeFileSync(join(repository, "scripts", "check-message-words.mjs"), 'console.error(`${process.argv[2]}:3: figurative verb reaches; state the literal action`);\nprocess.exit(1);\n');
  const message = join(holder, "message");
  writeFileSync(message, "test(scope): Subject (#F1987)\n\nThe step reaches every host.\n");
  const done = spawnSync("sh", [join(repository, ".githooks", "commit-msg"), message], { cwd: repository, encoding: "utf8" });
  assert.equal(done.status, 1, `the hook passed: ${done.stdout}${done.stderr}`);
  assert.match(done.stderr, /figurative verb reaches/);
});

test("the word check of a commit message refuses a figurative verb of the body and passes the comment lines of git", (t) => {
  const holder = mkdtempSync(join(tmpdir(), "soksak-message-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const message = join(holder, "COMMIT_EDITMSG");
  const check = (text) => {
    writeFileSync(message, text);
    return spawnSync("node", [join(ROOT, "scripts", "check-message-words.mjs"), message], { cwd: ROOT, encoding: "utf8" });
  };
  const refused = check("test(scope): Subject (#F1987)\n\nThe step reaches every host and `reach` is a name.\n");
  assert.equal(refused.status, 1);
  assert.equal(refused.stderr, `${message}:3: figurative verb reaches; state the literal action\n`);
  const passed = check("test(scope): Subject (#F1987)\n\nThe step gives every host its value.\n# Please enter the commit message; lines that reach git are kept.\n");
  assert.equal(passed.status, 0, passed.stderr);
});
