// The page keydown reads the workbench rows of shortcuts.json through the dispatcher, and holds no key of a row of its own
// (docs/spec/exposure.md#keyboard-shortcuts). This file reads index.html as text and imports no module of the dispatch.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import shortcutFile from "../shortcuts.json" with { type: "json" };

const page = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const rows = shortcutFile.shortcuts.filter((row) => row.owner === "workbench");

/** The key literals that index.html compares with an event key or code, lower-cased. */
function pageKeyLiterals(source) {
  const keyPattern = /(?<!typeof\s+[\w$.]*)\.key(?:\.toLowerCase\(\))?\s*[!=]==?\s*["']([^"']+)["']/g;
  const codePattern = /\.code\s*[!=]==?\s*["']Key([A-Za-z])["']/g;
  return new Set([
    ...[...source.matchAll(keyPattern)].map((match) => match[1].toLowerCase()),
    ...[...source.matchAll(codePattern)].map((match) => match[1].toLowerCase()),
  ]);
}

test("the page keydown runs the shortcut table through the dispatcher", () => {
  const problems = [];
  if (!/import \{ shortcutDispatcher \} from "\.\/shortcut-dispatch\.js"/.test(page)) problems.push("index.html does not import the dispatcher");
  if (!/shortcutDispatcher\(shortcutFile\.shortcuts, shortcutConditions\)/.test(page)) problems.push("index.html does not run the table through the dispatcher");
  if (/sideShortcut\(/.test(page)) {
    const side = rows.filter((row) => ["cmd+b", "opt+cmd+b", "shift+cmd+j", "cmd+j"].includes(row.key)).map((row) => `${row.key} (${row.command})`);
    problems.push(`index.html reads the side rows ${side.join(", ")} through sideShortcut, a second copy of the table`);
  }
  assert.deepEqual(problems, [], problems.join("; "));
});

test("index.html compares no key literal of a workbench row of shortcuts.json", () => {
  const literals = pageKeyLiterals(page);
  const hardCoded = rows
    .filter((row) => literals.has(row.key.split("+").pop().toLowerCase()))
    .map((row) => `${row.key} (${row.command})`);
  assert.deepEqual(hardCoded, [], `index.html holds its own copy of these shortcut rows: ${hardCoded.join(", ")}`);
});
