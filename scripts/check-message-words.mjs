// Checks the words of commit messages by the rules of the documents: a message stays as a record like a document, so a word that
// scripts/check-docs.mjs refuses in a document is refused in a message (auditFigurativeVerbs of scripts/checklist.mjs).
//
//   node scripts/check-message-words.mjs <message file>
//   node scripts/check-message-words.mjs [--since <commit>] --range <revision range>...
//
// The commit-msg hook runs the first form with the file of the message; a line that starts with # is a comment that git drops, and
// it is left out with its line number kept. make check-commits runs the second form on the commits since the previous release tag
// (docs/spec/installation.md#release-checks), so a commit that skipped the hook is refused before a release. It reads each commit
// of the ranges that descends from the base commit, the commit that made the rule; a message before the rule is not read.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { auditFigurativeVerbs } from "./checklist.mjs";

/** The commit that made the word rule of messages, 2026-12-09; docs/spec/installation.md names it. */
const SINCE = "66c3b5f89f72ca0ce5352220495510967c531b90";

const git = (...args) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 1 << 28 });

/** The errors of a message, by the line of the message, under the name where. */
const messageErrors = (text, where) => auditFigurativeVerbs(text.split("\n").map((line) => (line.startsWith("#") ? "" : line)).join("\n"), where);

/** The errors of each commit of ranges that descends from since, oldest first. */
function rangeErrors(ranges, since) {
  git("cat-file", "-e", `${since}^{commit}`);
  const descendants = new Set(git("rev-list", "--ancestry-path", ...ranges.map((range) => `${since}..${range.split("..").pop() || "HEAD"}`)).split("\n").filter(Boolean));
  const errors = [];
  for (const commit of git("rev-list", "--reverse", ...ranges).split("\n").filter(Boolean)) {
    if (!descendants.has(commit)) continue;
    errors.push(...messageErrors(git("log", "-1", "--format=%B", commit), commit.slice(0, 10)));
  }
  return errors;
}

const args = process.argv.slice(2);
let since = SINCE;
const ranges = [];
let file;
let range = false;
// Each argument after --range is a revision range, as make check-commits passes the ranges of RANGE.
for (let at = 0; at < args.length; at += 1) {
  if (args[at] === "--since") since = args[++at];
  else if (args[at] === "--range") range = true;
  else if (range) ranges.push(args[at]);
  else file = args[at];
}
if ((file === undefined) === (ranges.length === 0) || since === undefined) {
  console.error("usage: node scripts/check-message-words.mjs <message file> | [--since <commit>] --range <revision range>...");
  process.exit(2);
}
const errors = file === undefined ? rangeErrors(ranges, since) : messageErrors(readFileSync(file, "utf8"), file);
for (const error of errors) console.error(error);
process.exit(errors.length === 0 ? 0 : 1);
