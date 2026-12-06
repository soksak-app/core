// The gate that every window check passes at its end (docs/operations/examples.md#window-checks): the records of level error or
// warn that the application wrote during the check, the notices of each window at its end, and the captures of each window that
// a person reviews. A check passes only when the logs show normal operation and the screen holds no notice that it did not declare.
import { copyFileSync, mkdirSync, appendFileSync, rmSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";
import { eventLine } from "./event-log.mjs";

/** The levels of the records that fail a check unless it declares them: a failure (`error`) and a loss or a degradation (`warn`). */
export const JUDGED_LEVELS = Object.freeze(["error", "warn"]);

const KINDS = Object.freeze(["error", "warning", "info", "success", "progress"]);

const reasonOf = (item, what) => {
  if (typeof item?.reason !== "string" || item.reason.trim().length < 8) {
    throw new Error(`${what} needs a reason of at least 8 characters that says why the check causes it, found ${JSON.stringify(item?.reason)}`);
  }
  return item.reason;
};

/**
 * Validates the declarations of records `{event, match?, reason}` of a check: `event` is the full name of the event of the catalog
 * (such as `workbench.call` or `host.record.warn`), or the list of the names under which the hosts store the same record, `match` a RegExp that the line of the record (eventLine) must hold, and `reason`
 * the text that says why the check causes the record. Returns them as frozen rows.
 */
export function recordDeclarations(list) {
  if (!Array.isArray(list) || list.length === 0) throw new Error("expectRecords needs a nonempty list of {event, match, reason}");
  return list.map((item) => {
    const names = Array.isArray(item?.event) ? item.event : [item?.event];
    if (names.length === 0 || !names.every((name) => typeof name === "string" && /^[a-z][a-z0-9_-]*(\.[a-z0-9_-]+)+$/.test(name))) {
      throw new Error(`expectRecords needs the full event name of the catalog, found ${JSON.stringify(item?.event)}`);
    }
    if (item.match !== undefined && !(item.match instanceof RegExp)) throw new Error(`expectRecords ${item.event}: match must be a RegExp`);
    for (const key of Object.keys(item)) {
      if (!["event", "match", "reason"].includes(key)) throw new Error(`expectRecords ${item.event}: unknown member ${key}`);
    }
    return Object.freeze({ event: names.join("|"), events: Object.freeze([...names]), match: item.match ?? null, reason: reasonOf(item, `expectRecords ${item.event}`) });
  });
}

/** Validates the declarations of notices `{kind, match?, reason}` of a check, as recordDeclarations does for records. */
export function noticeDeclarations(list) {
  if (!Array.isArray(list) || list.length === 0) throw new Error("expectNotices needs a nonempty list of {kind, match, reason}");
  return list.map((item) => {
    if (!KINDS.includes(item?.kind)) throw new Error(`expectNotices needs a kind of ${KINDS.join(", ")}, found ${JSON.stringify(item?.kind)}`);
    if (item.match !== undefined && !(item.match instanceof RegExp)) throw new Error(`expectNotices ${item.kind}: match must be a RegExp`);
    for (const key of Object.keys(item)) {
      if (!["kind", "match", "reason"].includes(key)) throw new Error(`expectNotices ${item.kind}: unknown member ${key}`);
    }
    return Object.freeze({ kind: item.kind, match: item.match ?? null, reason: reasonOf(item, `expectNotices ${item.kind}`) });
  });
}

const matches = (pattern, text) => {
  if (pattern === null) return true;
  pattern.lastIndex = 0;
  return pattern.test(text);
};

const describe = (declaration, name) => `${declaration[name]}${declaration.match === null ? "" : ` ${declaration.match}`} (${declaration.reason})`;

/**
 * The stall records of a host (docs/spec/logging.md, stalls). A host writes them when its main thread answers a heartbeat late
 * or a request stays open past a time, which is a reading of the clock and not an outcome of the check: the lateness grows with the
 * load of the machine. They are the evidence of a stall, so a check reports them and does not fail on them; the verdict of a check
 * comes from its own events, an answered request and a settled screen.
 */
export const STALL_RECORDS = Object.freeze(["host.stall", "host.stall.sampled", "host.stall.dump", "host.stall.settle"]);

/**
 * Judges the events that the application wrote during a check against its declarations. Every event of a judged level must match
 * a declaration of its event name, and every declaration must match an event of a judged level; a stall record (STALL_RECORDS) is
 * reported as a line and is never undeclared. Returns `{lines, undeclared, missing}`: the lines of the judged events, the lines that
 * no declaration holds, and the declarations that no event matched.
 */
export function judgeRecords(events, declarations) {
  const judged = events.filter((event) => JUDGED_LEVELS.includes(event.level));
  const found = new Set();
  const lines = [], undeclared = [];
  for (const event of judged) {
    const line = eventLine(event);
    lines.push(line);
    const holders = declarations.filter((item) => item.events.includes(event.event) && matches(item.match, line));
    for (const item of holders) found.add(item);
    if (holders.length === 0 && !STALL_RECORDS.includes(event.event)) undeclared.push(line);
  }
  return { lines, undeclared, missing: declarations.filter((item) => !found.has(item)).map((item) => describe(item, "event")) };
}

/** The line of a notice entry of `core.notices`: `<kind> <title>: <text>`. */
export function noticeLine(entry) {
  return `${entry.kind} ${entry.title}${entry.text ? `: ${entry.text}` : ""}`;
}

/**
 * Judges the notices that a window held at the end of a check against the declarations of the check: every entry must match a
 * declaration of its kind, and every declaration must match an entry. `entries` are the entries of `core.notices`, each with
 * `window`; returns `{undeclared, missing}` as judgeRecords does.
 */
export function judgeNotices(entries, declarations) {
  const found = new Set();
  const undeclared = [];
  for (const entry of entries) {
    const line = noticeLine(entry);
    const holders = declarations.filter((item) => item.kind === entry.kind && matches(item.match, line));
    for (const item of holders) found.add(item);
    if (holders.length === 0) undeclared.push(`${entry.window}: ${line}`);
  }
  return { undeclared, missing: declarations.filter((item) => !found.has(item)).map((item) => describe(item, "kind")) };
}

/** One path component of a capture name: the characters of `text` outside `[A-Za-z0-9-]` become `-`, at most 80 of them. */
export const slug = (text) => text.replace(/[^A-Za-z0-9-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 80) || "check";

let captureNumber = 0;

/**
 * Keeps the still PNG at `source` as evidence of a check in `<folder>/captures/`, removes the private still folder of the application
 * when `own` is true, and appends its row `{test, app, window, path, shows, when}` to `<folder>/captures.jsonl`, the index that a person
 * reads to review the screens of a run. Returns the kept path.
 */
export function keepCapture(folder, { source, test, app, window, shows, when, own }) {
  if (typeof folder !== "string" || !isAbsolute(folder)) throw new Error(`the captures of a check need an absolute evidence folder, found ${JSON.stringify(folder)}`);
  if (typeof shows !== "string" || shows === "") throw new Error(`the capture of ${test} needs the text of what it must show`);
  const directory = join(folder, "captures");
  mkdirSync(directory, { recursive: true });
  captureNumber += 1;
  const path = join(directory, `${process.pid}-${String(captureNumber).padStart(4, "0")}-${app}-${slug(test)}-${slug(window)}-${when}.png`);
  copyFileSync(source, path);
  if (own) rmSync(dirname(source), { recursive: true, force: true });
  appendFileSync(join(folder, "captures.jsonl"), `${JSON.stringify({ test, app, window, path, shows, when })}\n`);
  return path;
}
