#!/usr/bin/env node
// Checks that every operation which a platform answers as not implemented has an open checklist item that builds it, and that
// the answer names its system. A platform implements each operation of its interface or answers `<operation> is not implemented
// on <os>`; an answer without an item leaves the operation missing with no work that adds it.
//
// The check reads the tracked sources of the packages, applications and scripts, with the support code of their tests and without
// the test files. Under `platform/<os>/` it takes each operation from a call of the helpers `unsupported("<operation>")` and
// `missing("<operation>")` and from a string that holds `<operation> is not implemented on <os>`. Elsewhere it takes only such a
// string that names no system, because code that runs on every system cannot answer for one system without naming it. An open item
// (`[ ]`, `[~]` or `[!]`) of docs/features.md builds an operation when it names the operation or the function that answers it in a
// code span and names the system of the platform.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

/** The name of each system of a platform folder in the checklist. */
const SYSTEMS = { darwin: "macos", linux: "linux", windows: "windows" };

/** The words by which an answer names a system. */
const SYSTEM_NAMES = ["darwin", "macos", "linux", "windows"];

/** The words that name a system in the text of an item. */
const SYSTEM_WORDS = { macos: /\bmacOS\b|\bdarwin\b/i, linux: /\bLinux\b/i, windows: /\bWindows\b/i };

const HELPER = /\b(?:unsupported|missing)\(\s*"([^"]+)"\s*\)/g;
// An answer states the operation before `is` or `are`, or states none, in which case its function names the operation.
const ANSWER = /"([^"]*?)\s*(?:\b(?:is|are) )?not implemented on ([a-z ]+?)(?:\\n)?"/g;
const FUNCTION = [/^\s*func (?:\([^)]*\) )?(\w+)\(/, /\bfn (\w+)\s*[<(]/, /^\s*(?:[\w*]+\s+)+\**(\w+)\s*\([^;]*\)\s*\{/];

/** The system of a file under `platform/<os>/`, or null. */
function systemOf(path) {
  const match = /(?:^|\/)platform\/(darwin|linux|windows)\//.exec(path);
  return match ? SYSTEMS[match[1]] : null;
}

/** The function that holds line index of lines: the nearest function declaration at or above it. */
function functionAt(lines, index) {
  for (let at = index; at >= 0 && at > index - 40; at--) {
    for (const pattern of FUNCTION) {
      const match = pattern.exec(lines[at]);
      if (match) return match[1];
    }
  }
  return null;
}

/** Whether a line holds only a comment. */
const commentLine = (line) => /^\s*(?:\/\/|\/\*|\*|#)/.test(line);

/** The operations that the source text of path answers as not implemented, each with its line, function and system, and whether
 * the answer names the system. */
export function unimplementedOperations(path, text) {
  // Code outside `platform/<os>/` runs on every system, so its answers are read only to find one that names no system.
  const system = systemOf(path);
  const lines = text.split("\n");
  const found = [];
  lines.forEach((line, index) => {
    if (commentLine(line)) return;
    // A helper declaration holds a placeholder in place of the operation, so it is not an operation.
    if (/\bfn (?:unsupported|missing)\b|\bfunc (?:unsupported|missing)\b|\bvoid unsupported\b/.test(line)) return;
    for (const match of system ? line.matchAll(HELPER) : []) {
      found.push({ file: path, line: index + 1, operation: match[1], function: functionAt(lines, index), system, named: true });
    }
    for (const match of line.matchAll(ANSWER)) {
      const word = match[2].trim();
      // Shared code that names a system answers for that system alone, which the check of that platform does not cover.
      if (!system && SYSTEM_NAMES.includes(word)) continue;
      const named = system !== null && (word === system || (system === "macos" && word === "darwin"));
      // An operation that is only a placeholder of a format is the body of a helper, which names no operation of its own.
      if (/^(?:\{\w*\}|%[sv])$/.test(match[1].trim())) continue;
      const owner = functionAt(lines, index);
      found.push({ file: path, line: index + 1, operation: match[1].trim() || owner, function: owner, system, named });
    }
  });
  return found;
}

/** The open items of the checklist text: the lines of the items whose state is waiting, active or held. */
function openItems(features) {
  return features.split("\n").filter((line) => /^\s*- \[[ ~!]\] /.test(line));
}

/** The code spans of the text of an item. */
const codeSpans = (item) => [...item.matchAll(/`([^`]+)`/g)].map((match) => match[1]);

/** The name of a function without the case and the underscores of its language, so that `PullNativeEvents` of Go and
 * `pull_native_events` of Rust name one operation, as the hosts of both languages implement each operation under the name of
 * their convention (docs/spec/verification.md#language-parity). */
const functionName = (name) => name.replace(/_/g, "").toLowerCase();

/** The findings for entries against the checklist text: an answer that names no system, and an operation that no open item of
 * its system names. */
export function missingItems(entries, features) {
  const items = openItems(features);
  const findings = [];
  for (const entry of entries) {
    const names = `\`${entry.operation}\`${entry.function ? ` (\`${entry.function}\`)` : ""}`;
    if (!entry.named) {
      findings.push(`${entry.file}:${entry.line}: ${names} answers that it is not implemented without naming ${entry.system ?? "its system"}`);
      continue;
    }
    const built = items.some(
      (item) =>
        SYSTEM_WORDS[entry.system].test(item) &&
        codeSpans(item).some((span) => span === entry.operation || (entry.function && functionName(span) === functionName(entry.function))),
    );
    if (!built) findings.push(`${entry.file}:${entry.line}: ${names} is not implemented on ${entry.system} and no open checklist item builds it`);
  }
  return findings;
}

/** The paths of paths that the check reads: the sources of the packages, applications and scripts, and the support code of
 * their tests, without the test files (`_test.<ext>`, `.test.js`, `.test.mjs`). An answer of the support code of a test under
 * `platform/<os>/` leaves a test that cannot run on that system, which is missing work as an operation of a host is, so an open
 * item builds it as well. */
export function checkedSources(paths) {
  return paths
    .filter((path) => /^(?:packages|apps|scripts)\//.test(path) && /\.(?:go|rs|c|m|mjs|js)$/.test(path))
    .filter((path) => !/_test\.\w+$|\.test\.m?js$|(?:^|\/)(?:node_modules|dist)\//.test(path));
}

function main() {
  const files = checkedSources(execFileSync("git", ["ls-files", "-z"], { cwd: ROOT, encoding: "utf8" }).split("\0"));
  const entries = files.flatMap((path) => unimplementedOperations(path, readFileSync(`${ROOT}${path}`, "utf8")));
  const findings = missingItems(entries, readFileSync(`${ROOT}docs/features.md`, "utf8"));
  if (findings.length > 0) {
    console.error(findings.join("\n"));
    console.error(`${findings.length} of ${entries.length} unimplemented operations have no open checklist item or name no system`);
    process.exitCode = 1;
    return;
  }
  console.log(`Unimplemented operation checks passed: ${entries.length} operations, each built by an open checklist item`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) main();
