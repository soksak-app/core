// Checks the wording of the Markdown files of a repository that a reader takes literally: each figurative verb (F1036) of a tracked or
// untracked Markdown file fails. check-docs.mjs runs the same audit with its other checks, and the pre-commit hook runs this one, which
// reads only the Markdown files, so a commit cannot hold a figurative verb.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { auditFigurativeVerbs } from "./checklist.mjs";

/** wordingProblems returns the figurative verbs of the Markdown files of the repository root. */
export function wordingProblems(root) {
  const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0").filter((file) => file.endsWith(".md") && existsSync(join(root, file)));
  return [...new Set(files)].flatMap((file) => auditFigurativeVerbs(readFileSync(join(root, file), "utf8"), file));
}

// The script runs when it is the program, also when its path is a symbolic link to it.
if (realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  // The argument names the repository to check; the default is this repository.
  const root = process.argv[2] ?? fileURLToPath(new URL("..", import.meta.url));
  const problems = wordingProblems(root);
  if (problems.length > 0) {
    console.error(`Document wording checks failed: ${problems.length} problems:\n${problems.map((problem) => `  ${problem}`).join("\n")}`);
    process.exit(1);
  }
  console.log("Document wording checks passed.");
}
