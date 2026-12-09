// The git hooks of this repository run pnpm in the root of the checkout (#F918). pnpm takes a node_modules that is a symbolic
// link into another checkout for the install of that checkout and removes it for the install of this one, so every hook refuses
// that form with an error that names the link before it runs pnpm.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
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
  for (const name of ["check-text-limits.mjs", "check-doc-wording.mjs", "check-tests.mjs"]) writeFileSync(join(repository, "scripts", name), "");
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
