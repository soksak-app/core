#!/usr/bin/env node
// Finds substitute values and swallowed errors in product code. AGENTS.md forbids substitute values, coercion, ignored results, and unreported errors.
// A place where a default is part of the contract states its reason on that line or in the comment line right above it, in the one marker
// form `(default|silent): <reason>` (the kit). A place found without a reason fails, and so does a comment that
// opens with a marker word in another form.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { markerErrors, reasonFor } from "@soksak/kit/events";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Product code. Tests, check tools, benchmarks, and generated output are excluded. */
// packages/window-check is the harness that checks a running app. It is check code that the app does not carry, so it is excluded from product
// code like e2e (moved from e2e in F25.1).
const PRODUCT = /^(packages\/(?!window-check\/)|apps\/)/;
const EXCLUDED = /(^|\/)(test|tests|testing|bench|dist|build|scripts|node_modules)\/|\.test\.|_test\.(go|rs|m)$|\.d\.(ts|mts|cts)$/;

/** The forms by language. They are searched in one line. */
const PATTERNS = {
  js: [
    ["nullish default", /\?\?(?!=)/],
    ["nullish assignment", /\?\?=/],
    ["or default", null],
    ["or assignment", /\|\|=/],
    ["optional call", /\?\.\(/],
    ["empty catch", /catch\s*(\([^)]*\))?\s*\{\s*\}/],
    ["swallowing catch", /\.catch\(\s*(?:\(\s*[^)]*\s*\)|[\w$]+)\s*=>\s*(?:\{\s*\}|null\b|undefined\b|false\b|\[\]|\{\s*return\s+(?:null|undefined|false|\[\])\s*;?\s*\})\s*,?\s*\)/],
  ],
  rs: [
    ["discarded result", /\blet _ =/],
    ["defaulting unwrap", /\.unwrap_or(_default|_else)?\(/],
    ["discarded error", /\.ok\(\)\s*;/],
  ],
  go: [
    ["discarded error", /\b_\s*=\s*[^\n;]+/],
    ["ignored second result", /,\s*_\s*:?=/],
    ["ignored leading result", null],
  ],
  m: [
    ["caught exception", /@catch/],
  ],
};

const language = (file) => {
  if (/\.(?:mjs|cjs|js|mts|cts|jsx|tsx|ts)$/.test(file)) return "js";
  if (file.endsWith(".rs")) return "rs";
  if (file.endsWith(".go")) return "go";
  if (/\.(m|mm)$/.test(file)) return "m";
  return null;
};

const COMMENT = /^\s*(\/\/|\*|\/\*)/;
const OR_OPERATOR = /\|\|(?![=])/g;

/**
 * The positions of a line that are text of a string literal: the characters between the quotes of a `'…'` or `"…"` string, and
 * the text of a template literal outside its `${…}` parts. A `||` there is a character of the text, not an operator.
 */
function stringText(line) {
  const text = new Set();
  const open = [];
  let quote = null;
  for (let index = 0; index < line.length; index += 1) {
    const char = line[index];
    if (quote !== null) {
      if (char === "\\") {
        text.add(index);
        text.add(index + 1);
        index += 1;
      } else if (char === quote) {
        quote = null;
      } else if (quote === "`" && char === "$" && line[index + 1] === "{") {
        open.push(0);
        quote = null;
        index += 1;
      } else {
        text.add(index);
      }
    } else if (char === "\"" || char === "'" || char === "`") {
      quote = char;
    } else if (open.length > 0 && char === "{") {
      open[open.length - 1] += 1;
    } else if (open.length > 0 && char === "}") {
      if (open[open.length - 1] === 0) {
        open.pop();
        quote = "`";
      } else {
        open[open.length - 1] -= 1;
      }
    }
  }
  return text;
}

/** A logical OR used as a value fallback. A boolean condition remains plain logic. */
function hasOrDefault(line) {
  const text = stringText(line);
  for (const match of line.matchAll(OR_OPERATOR)) {
    if (text.has(match.index)) continue;
    const before = line.slice(0, match.index);
    const after = line.slice(match.index + match[0].length).trimStart();
    // A `||` inside an expression that makes a condition or a boolean is not a fallback.
    // This audit targets value positions on purpose, not every logical OR.
    if (/\b(?:if|while|for)\s*\(/.test(before)) continue;
    if (/(?:===|!==|==|!=|<=|>=|(?<![=!<>])<(?![=])|(?<![=!<>])>(?![=]))/.test(line)) continue;
    if (/\bBoolean\s*\([^)]*$/.test(before) || /\breturn\s+!!/.test(before)) continue;
    if (/=>\s*[^;]*$/.test(before) && /\b(?:is|has|can)[A-Z]\w*\s*\(/.test(line)) continue;
    if (/^!/.test(after) || /!\s*$/.test(before)) continue;

    const assignment = before.match(/(?:^|[;{}])\s*(?:const|let|var)\s+([\w$.]+)\s*=\s*|(?:^|[;{}])\s*([\w$.]+)\s*=(?!=)\s*/);
    const assignedName = assignment?.[1] ?? assignment?.[2];
    if (assignedName && after.startsWith(assignedName) && !/[\w$]/.test(after[assignedName.length] ?? "")) continue;

    const valuePosition = assignedName !== undefined || /\breturn\s+[^;]*$/.test(before);
    const booleanName = /^(?:const|let|var)\s+(?:is|has|can)[A-Z_]/i.test(before.trim());
    const booleanCalls = /(?:^|\W)(?:is|has|can)[A-Z_]\w*\s*\([^)]*\)\s*$/.test(before) &&
      /^(?:is|has|can)[A-Z_]\w*\s*\(/.test(after);
    // A membership test of a Map, a Set or an array, `.has(…)` or `.includes(…)`, gives a boolean on both sides.
    const membership = /\.(?:has|includes)\s*\([^)]*\)\s*$/.test(before) && /^[\w$.]*\.(?:has|includes)\s*\(/.test(after);
    const literalFallback = /^(?:["'`]|-?\d|\[\]|\{\}|null\b|false\b|true\b|undefined\b)/.test(after);
    const namedFallback = /^(?:[\w$.]*)(?:fallback|default|empty|unknown|placeholder)[\w$]*/i.test(after);
    if (literalFallback || namedFallback || (valuePosition && !booleanName && !booleanCalls && !membership)) return true;
  }
  return false;
}

const LEADING = /(?:^|[^\w.])_\s*,\s*([A-Za-z][\w.]*(?:\s*,\s*[\w.]+)*)\s*:?=(?!=)\s*(.*)$/;

/**
 * A Go assignment that drops its leading result and keeps a later one. The forms that read presence or failure as they are drop no
 * value that the code should have used, so they are left out: a range loop that leaves the index out, a map lookup `m[k]`, a type
 * check `v.(T)`, a channel receive `<-ch`, and a call whose last kept result is an error (a name that ends in `err` or `Err`).
 */
function dropsLeadingResult(line) {
  const match = line.match(LEADING);
  if (!match) return false;
  const kept = match[1].split(",").map((name) => name.trim());
  const value = match[2].split(";")[0].replace(/\{\s*$/, "").trim();
  if (/^range\b/.test(value)) return false;
  if (/\]$/.test(value) || /\.\([\w.*\[\]]+\)$/.test(value) || /^<-/.test(value)) return false;
  return !/(?:^|[a-z])(?:err|Err)$/.test(kept[kept.length - 1]);
}

/** Returns every default and discarded error found in product code, with its documented reason. */
export function listFallbacks(files, read) {
  const found = [];
  for (const file of files) {
    const kind = language(file);
    if (!kind || !PRODUCT.test(file) || EXCLUDED.test(file)) continue;
    const source = read(file);
    const lines = source.split("\n");
    lines.forEach((line, index) => {
      if (COMMENT.test(line)) return;
      for (const [pattern, regex] of PATTERNS[kind]) {
        const continuation = pattern === "or default" && /^\s*\|\|/.test(line) && index > 0;
        const candidate = continuation ? `${lines[index - 1]} ${line}` : line;
        const matches = pattern === "or default" ? hasOrDefault(candidate)
          : pattern === "ignored leading result" ? dropsLeadingResult(line) : regex.test(line);
        const reasonIndex = continuation ? index - 1 : index;
        if (matches) found.push({ file, line: index + 1, pattern, code: line.trim(), reason: reasonFor(lines, reasonIndex) });
      }
    });
    if (kind === "js") {
      for (const match of source.matchAll(/catch\s*(?:\([^)]*\))?\s*\{\s*\}/g)) {
        const index = source.slice(0, match.index).split("\n").length - 1;
        if (found.some((item) => item.file === file && item.line === index + 1 && item.pattern === "empty catch")) continue;
        found.push({ file, line: index + 1, pattern: "empty catch", code: lines[index].trim(), reason: reasonFor(lines, index) });
      }
      for (const match of source.matchAll(/\.catch\(\s*(?:\(\s*[^)]*\s*\)|[\w$]+)\s*=>\s*\{\s*\}\s*,?\s*\)/gs)) {
        const index = source.slice(0, match.index).split("\n").length - 1;
        if (COMMENT.test(lines[index])) continue;
        if (found.some((item) => item.file === file && item.line === index + 1 && item.pattern === "swallowing catch")) continue;
        found.push({ file, line: index + 1, pattern: "swallowing catch", code: lines[index].trim(), reason: reasonFor(lines, index) });
      }
    }
  }
  return found;
}

/** Returns the places where no reason is written. */
export function findFallbacks(files, read) {
  return listFallbacks(files, read).filter((item) => item.reason === null);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const listOnly = process.argv.length === 3 && process.argv[2] === "--list";
  if (process.argv.length > 2 && !listOnly) {
    console.error("usage: node scripts/check-fallbacks.mjs [--list]");
    process.exit(2);
  }
  const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard"], { cwd: ROOT, encoding: "utf8" })
    .split("\n").filter(Boolean);
  const all = listFallbacks(files, (file) => readFileSync(join(ROOT, file), "utf8"));
  const unresolved = all.filter((item) => item.reason === null);
  const forms = files.flatMap((file) => (language(file) && PRODUCT.test(file) && !EXCLUDED.test(file) ? markerErrors(file, readFileSync(join(ROOT, file), "utf8")) : []));
  if (listOnly) {
    for (const item of all) {
      const reason = item.reason === null ? "UNJUSTIFIED" : `reason=${item.reason}`;
      console.log(`${item.file}:${item.line}: ${item.pattern} [${reason}] ${item.code}`);
    }
  }
  if (forms.length) {
    console.error(forms.join("\n"));
    console.error(`${forms.length} reason markers are not in the one form (default|silent): <reason>.`);
    process.exit(1);
  }
  if (unresolved.length) {
    if (!listOnly) console.error(unresolved.map((item) => `${item.file}:${item.line}: ${item.pattern} without a stated reason: ${item.code}`).join("\n"));
    console.error(`${unresolved.length} defaults or discarded errors have no stated reason. Replace each with an explicit error, ` +
      "or state on its line or in the comment above it why the default is part of the contract (default: … / silent: …).");
    process.exit(1);
  }
  console.log(`Fallback checks passed: ${all.length} occurrences listed; ${all.length - unresolved.length} have a stated contract reason.`);
}
