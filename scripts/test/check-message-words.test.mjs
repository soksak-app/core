// The word check of commit messages over a range (docs/spec/installation.md#release-checks): make check-commits, which CI and the
// preflight run on the commits since the previous release tag, reads each message of the range that descends from the commit that
// made the rule, so a commit that skipped the commit-msg hook is refused before a release, and no message before the rule is read.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SCRIPT = join(ROOT, "scripts", "check-message-words.mjs");

test("the range check reads the messages that descend from the base commit and refuses a figurative verb among them", (t) => {
  const repository = mkdtempSync(join(tmpdir(), "soksak-words-"));
  t.after(() => rmSync(repository, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { cwd: repository, encoding: "utf8" }).trim();
  const commit = (message) => { git("commit", "-q", "--allow-empty", "-m", message); return git("rev-parse", "HEAD"); };
  git("init", "-q", "-b", "main");
  const first = commit("test(a): Old (#F1)\n\nThe old step reaches the host.");
  git("branch", "side");
  const base = commit("fix(a): Rule (#F1)\n\nThe rule starts here.");
  commit("feat(a): Clean (#F1)\n\nThe step gives the host its value.");
  git("checkout", "-q", "side");
  commit("feat(a): Side (#F1)\n\nA side step drives the host.");
  git("checkout", "-q", "main");
  git("merge", "-q", "--no-ff", "-m", "chore(a): Merge the side (#F1)", "side");
  const late = commit("feat(a): Late (#F1)\n\nThe late step reaches the host.");
  const done = spawnSync("node", [SCRIPT, "--since", base, "--range", `${first}..HEAD`], { cwd: repository, encoding: "utf8" });
  assert.equal(done.status, 1, done.stdout + done.stderr);
  assert.equal(done.stderr, `${late.slice(0, 10)}:3: figurative verb reaches; state the literal action\n`,
    "the commit before the base and the side commit that does not descend from it are not read");
  const clean = spawnSync("node", [SCRIPT, "--since", base, "--range", `${first}..${late}~1`], { cwd: repository, encoding: "utf8" });
  assert.equal(clean.status, 0, clean.stderr);
});

test("make check-commits runs the range check, and the base commit of the script is the one that the release checks name", () => {
  const make = readFileSync(join(ROOT, "Makefile"), "utf8");
  const target = make.slice(make.indexOf("\ncheck-commits:"), make.indexOf("\n\n", make.indexOf("\ncheck-commits:")));
  assert.match(target, /node scripts\/check-message-words\.mjs --range \$\(RANGE\)/);
  const base = /const SINCE = "([0-9a-f]{40})";/.exec(readFileSync(SCRIPT, "utf8"))?.[1];
  assert.ok(base, "the script declares its base commit");
  for (const spec of ["docs/spec/installation.md", "docs/spec/installation.ko.md"]) {
    assert.ok(readFileSync(join(ROOT, spec), "utf8").includes(base.slice(0, 10)), `${spec} names the base commit ${base.slice(0, 10)}`);
  }
});
