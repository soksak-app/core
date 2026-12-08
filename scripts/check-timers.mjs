#!/usr/bin/env node
// Finds the timers of product code and requires the reason of each (docs/spec/logging.md#timers). AGENTS.md allows a timer only when
// no event source exists, and the reason states which of the three cases the timer is: a delay that gathers or defers what follows a
// named event, a bound on the wait for a named event, or time itself as the input together with the event that it gives. A timer port,
// a function that other code calls to arm a timer, states that it is one, and each call of the port states its own reason.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Product code, as the fallback check reads it: tests, check tools, benchmarks and generated output are excluded. */
const PRODUCT = /^(packages\/(?!window-check\/)|native\/|apps\/)/;
const EXCLUDED = /(^|\/)(test|tests|testing|bench|benchmark|dist|build|scripts|node_modules)\/|\.test\.|_test\.(go|rs|m)$|\.d\.(ts|mts|cts)$/;

/** The calls that arm a timer of the platform, by language. Each is searched in one line of code without its comment. */
const TIMERS = {
  js: /\bset(?:Timeout|Interval)\s*\(/,
  go: /\btime\.(?:After|AfterFunc|NewTimer|NewTicker|Tick|Sleep)\s*\(/,
  rs: /\brecv_timeout\s*\(|\bthread::sleep\s*\(|\.wait_timeout(?:_while|_ms)?\s*\(|\btokio::time::(?:sleep|timeout|interval)\s*\(|\bSetTimer\s*\(/,
  m: /\bdispatch_after\s*\(|\b(?:scheduledTimer|timer)WithTimeInterval:|\bCFRunLoopTimerCreate\w*\s*\(/,
};

/**
 * The timer ports of the repository: the files that call a port and the form of its call. A call of a port arms a timer as a call of
 * the platform does, so it states its reason in the same form; the definition of the port states `timer port`.
 */
export const PORTS = [
  { name: "After of the mygo workbench", files: /^packages\/workbench-mygo\/src\//, call: /\.(?:After|after)\(/ },
  { name: "toast schedule of the shown errors", files: /^packages\/workbench-mygo\/src\/errors_screen\.go$/, call: /\be\.schedule\(/ },
  {
    name: "delay of the UI thread of Windows",
    files: /^packages\/host\/(?:go|rust)\/src\/platform\/windows\//,
    call: /\bq\.after\(|\((?:queue|inner)\.after\)\(|(?<!func |fn )\b(?:afterOnUIThread|after_on_ui_thread)\(/,
  },
  { name: "timer of the observe registry", files: /^native\/darwin\/src\//, call: /(?<![*\w])sp_observe_timer\s*\(/ },
  { name: "timer of the event batcher", files: /^packages\/plugin-api\/log-batch\.js$/, call: /(?<![\w.])timer\(/ },
];

/**
 * The reason of a timer opens its comment: `timer after|bound|clock <event>: <reason>`, or `timer port: <reason>` where a port arms
 * the timer of its caller. The reason has at least ten characters.
 */
const REASON = /^timer (?:(?:after|bound|clock) [^:\s][^:]*|port): .{10,}$/;
/** A comment that opens with the marker word in any other form fails, so a reason is never mistaken for prose or prose for a reason. */
const MARKER_WORD = /^timer(?:\s+(?:after|bound|clock|port)\b[^:]*)?:/i;

const language = (file) => {
  if (/\.(?:mjs|cjs|js|mts|cts|jsx|tsx|ts)$/.test(file) || file.endsWith(".html")) return "js";
  if (file.endsWith(".rs")) return "rs";
  if (file.endsWith(".go")) return "go";
  if (/\.(m|mm|h)$/.test(file)) return "m";
  return null;
};

const COMMENT_LINE = /^\s*(?:\/\/|\*|\/\*)/;

/** The text of a comment on the line: the part after `//`, or the text of a line inside a block comment. */
function commentOf(line) {
  const at = line.indexOf("//");
  if (at >= 0) return line.slice(at + 2).trim();
  const block = /^\s*(?:\/\*+|\*+)(.*?)(?:\*\/)?\s*$/.exec(line);
  return block ? block[1].trim() : null;
}

/** The code of a line without its `//` comment; a `//` inside a string literal of the line is rare in these calls and not separated. */
const codeOf = (line) => (COMMENT_LINE.test(line) ? "" : line.replace(/\/\/.*$/, ""));

/**
 * The kind of the reason of the call on line index (`after`, `bound`, `clock` or `port`), on the line itself or in the comment
 * lines directly above it, or null when none is stated. The window-source audit (scripts/check-app-tests.mjs) reads the reason of a
 * sleep with it, so both checks accept the same form.
 */
export function timerReasonAt(lines, index) {
  const kind = (text) => (text !== null && REASON.test(text) ? /^timer (\w+)/.exec(text)[1] : null);
  const own = kind(commentOf(lines[index]));
  if (own !== null) return own;
  for (let i = index - 1; i >= 0 && COMMENT_LINE.test(lines[i]); i -= 1) {
    const above = kind(commentOf(lines[i]));
    if (above !== null) return above;
  }
  return null;
}

/** Finds the timers without a reason and the malformed markers of the files. read(file) returns the text of a file. */
export function findTimers(files, read) {
  const found = [];
  for (const file of files) {
    if (!PRODUCT.test(file) || EXCLUDED.test(file)) continue;
    const kind = language(file);
    if (kind === null) continue;
    const ports = PORTS.filter((port) => port.files.test(file));
    const lines = read(file).split("\n");
    lines.forEach((line, index) => {
      const text = commentOf(line);
      if (text !== null && MARKER_WORD.test(text) && !REASON.test(text)) {
        found.push(`${file}:${index + 1}: timer marker without the form \`timer after|bound|clock <event>: <reason>\` or \`timer port: <reason>\`: ${line.trim()}`);
      }
      const code = codeOf(line);
      const timer = TIMERS[kind].test(code);
      const port = ports.find((candidate) => candidate.call.test(code));
      if ((timer || port) && timerReasonAt(lines, index) === null) {
        found.push(`${file}:${index + 1}: ${timer ? "timer" : `call of the ${port.name}`} without a stated reason: ${line.trim()}`);
      }
    });
  }
  return found;
}

function trackedFiles() {
  return execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length > 2) {
    console.error("usage: node scripts/check-timers.mjs");
    process.exit(2);
  }
  const found = findTimers(trackedFiles(), (file) => readFileSync(join(ROOT, file), "utf8"));
  if (found.length > 0) {
    for (const line of found) console.error(line);
    console.error(`${found.length} timers have no stated reason. State on the line or in the comment lines right above it why no event replaces the timer: timer after <event>: <reason>, timer bound <event>: <reason> or timer clock <event>: <reason> (docs/spec/logging.md#timers).`);
    process.exit(1);
  }
  console.log("Timer checks passed");
}
