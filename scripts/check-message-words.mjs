// Checks the words of a commit message by the rules of the documents: a message stays as a record like a document, so a word that
// scripts/check-docs.mjs refuses in a document is refused in a message (auditFigurativeVerbs of scripts/checklist.mjs). The
// commit-msg hook runs it with the file of the message; a line that starts with # is a comment that git drops, and it is left out
// with its line number kept.
import { readFileSync } from "node:fs";
import { auditFigurativeVerbs } from "./checklist.mjs";

const [file] = process.argv.slice(2);
if (file === undefined) {
  console.error("usage: node scripts/check-message-words.mjs <message file>");
  process.exit(2);
}
const message = readFileSync(file, "utf8").split("\n").map((line) => (line.startsWith("#") ? "" : line)).join("\n");
const errors = auditFigurativeVerbs(message, file);
for (const error of errors) console.error(error);
process.exit(errors.length === 0 ? 0 : 1);
