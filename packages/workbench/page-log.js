// The records of a document of the workbench (docs/spec/diagnostics.md#forms, docs/spec/logging.md#writers). A failure and an
// observation of the workbench are the events `workbench.record.error` and `workbench.record.info` with the fields `where` and
// `text`. The document queues them without waiting and relays the records of one turn to the host in one batch through the call
// `log`; each event names the document in `start`. A document without the application host (the browser example) writes to its
// console.
import { LOG_LEVELS } from "@soksak/plugin-api";
import { clock, host } from "@soksak/runtime";
import { boundedJson, byteLength, cutBytes } from "@soksak/plugin-api/bounded-json.js";
import { callEvent, observeHostCalls } from "./host-calls.js";
import { createEventBatcher } from "@soksak/plugin-api/log-batch.js";
import { classOf } from "./event-classes.js";
import { logGate } from "./log-gate.js";
import { installOperationSink } from "./operations.js";
import { recordOf } from "./report-record.js";
import { pageIdentity } from "./page-identity.js";

// The console as the page had it before the capture: a failure to relay cannot be reported through the relay, and what it
// writes to the console must not become an event again.
// The writer to the console that does not pass through the capture: it is the method of the console when the capture starts, and
// until then the method of the console itself.
let rawError = (...args) => console.error(...args);
let rawInfo = (...args) => console.info(...args);
export const rawConsole = {
  error: (...args) => rawError(...args),
  info: (...args) => rawInfo(...args),
};

// The batcher of the page, made at its first use once the page has a host: the host is read then, not when this module is evaluated, so a
// module graph that a document evaluates before its host is set still relays its records (a test builds the page markup first).
let made = null;
function writer() {
  if (made === null && host) {
    const batcher = createEventBatcher({ call: (request) => host.call("log", request), report: (error) => rawConsole.error(error.message), now: clock.now, timer: clock.after, classify: classOf, gate: logGate, writer: { layer: "workbench", member: "start", identity: pageIdentity } });
    made = batcher;
  }
  return made;
}

// The longest place and text of a record in an event, in bytes; a longer one is cut on a character boundary and the event says
// `truncated` (docs/spec/logging.md#bounds).
const RECORD_WHERE_LIMIT = 1024;
const RECORD_TEXT_LIMIT = 8192;

/**
 * Stores a record of the page and returns a promise that ends when the batch that carries it was relayed. `level` is `error`
 * for a failure and `info` for a state without a failure; `line` is `<where>: <text>`, and a line without `: ` has the place
 * `workbench`.
 */
export function reportRecord(level, line) {
  const batcher = writer();
  if (!batcher) {
    (level === "error" ? rawConsole.error : rawConsole.info)(line);
    return Promise.resolve();
  }
  const record = recordOf(level, line);
  const where = cutBytes(record.where, RECORD_WHERE_LIMIT);
  const text = cutBytes(record.text, RECORD_TEXT_LIMIT);
  const fields = { where: where.text, text: text.text };
  if (where.truncated || text.truncated) fields.truncated = true;
  return batcher.emitAndWait(level, `workbench.record.${level}`, fields);
}


/**
 * Queues an event of a plugin or of the page with its level, name, fields and the correlation identifiers `cids` of its chain
 * (docs/spec/logging.md#operation-chains); nothing happens in a page without a host.
 */
export function emitEvent(level, event, fields, cids = undefined) {
  // events: forwarded
  writer()?.emit(level, event, fields, cids);
}

/**
 * Ends the sends that the queued events of the page still wait for. The close of the window of the page calls this before the
 * host call that ends it, so the first event of the operation of the close reaches the writer of the host before the page can
 * end (docs/spec/logging.md#operation-chains).
 */
export function flushEvents() {
  const batcher = writer();
  return batcher ? batcher.flush() : Promise.resolve();
}

/**
 * Sends the events and the counts that the batcher holds when the window of the page unloads or its visibility changes, so the
 * counts of the closed gate and of the lost events are not left in a page that is gone (docs/spec/logging.md#writers). The start of
 * the page gives its window; nothing is registered in a page without a host. A visibilitychange event bubbles from the document to
 * the window, so one listener on the window receives both triggers.
 */
export function flushOnUnload(target) {
  if (!writer()) return;
  for (const type of ["pagehide", "visibilitychange"]) {
    target.addEventListener(type, () => {
      flushEvents().catch((error) => rawConsole.error(error));
    });
  }
}

/**
 * Whether an event of the level is stored: every level is stored in a page with a host and none in a page without one. The policy
 * that selects levels by the class of the event arrives with the log policy of the writers (docs/spec/logging.md#classes-and-policy).
 */
export function eventEnabled(level) {
  if (!LOG_LEVELS.includes(level)) throw new TypeError(`event level ${JSON.stringify(level)} is not one of ${LOG_LEVELS.join(", ")}`);
  return writer() !== null;
}

/**
 * Whether an event of the level and the name is stored now, as the writers judge it, without counting it, so that a producer reads
 * costly fields before the event only while the event is stored; nothing is stored in a page without a host.
 */
export function eventAdmits(level, event) {
  if (!LOG_LEVELS.includes(level)) throw new TypeError(`event level ${JSON.stringify(level)} is not one of ${LOG_LEVELS.join(", ")}`);
  const batcher = writer();
  return batcher !== null && batcher.admits(level, event);
}

/**
 * Queues the event `workbench.start`, which marks the start of this document of the workbench in the timeline: a reload starts a
 * new document with a new clock, and the events that follow belong to it. `startedAt` is `performance.timeOrigin`.
 */
export function recordWorkbenchStart(location, startedAt) {
  emitEvent("info", "workbench.start", { started_at: startedAt, url: location.href });
}

// The calls of the log and of the performance switch are not recorded: a recorded `log` call would record itself. The queries
// of the debug timeline are not recorded either: the view asks in answer to the event that the writer announced after it wrote, so
// a recorded query would write the event that triggers the next query. The calls that draw and place a native
// modal are of the class `frame` (docs/spec/logging.md#classes-and-policy), which is stored as aggregates and not as one event per call;
// a view that follows the event file draws again for every row it appends, so recorded draws would feed it forever.
const UNRECORDED_CALLS = new Set(["log", "performance", "logQuery", "overlayUpdate", "overlayPlace"]);
// Every host call of the page is the event `workbench.call` at the level `debug`, and a refused call is at the level `warn`
// (docs/spec/logging.md#entrances). The callers report their own failures; the event does not fail a window check.
// The first event of an operation of the page (docs/spec/logging.md#operation-chains) is stored with the identifiers of the operation.
// Both sinks ask for the batcher at each event, so a page without a host stores nothing.
installOperationSink((event, fields, cids) => {
  // events: workbench.plugin.operation, workbench.project.operation, workbench.window.operation, workbench.settings.change, workbench.update.operation
  writer()?.emit("info", event, fields, cids);
});
observeHostCalls(({ name, args, micros, ok, error, code, cids: operation }) => {
  if (UNRECORDED_CALLS.has(name)) return;
  const batcher = writer();
  if (!batcher) return;
  // The gate is asked before the arguments are serialized: a call that the policy does not store costs one branch and is counted.
  if (!batcher.gate("call", ok ? "debug" : "warn")) return;
  const { level, event, fields, cids } = callEvent({ name, args, micros, ok, error, code, cids: operation });
  // events: workbench.call
  batcher.emit(level, event, fields, cids);
});

// The methods of the console and the level of the event that each one makes. A console is the output of code that does not
// use the entrance of the records, so `console.error` is stored at the level `warn`: it is in the log under its own event name
// `workbench.console.error` and it does not fail a window check, as it did not before it was recorded. The entrance for errors is
// `reportRecord`, and for a plugin `context.runtime.log.error`.
const CONSOLE_LEVELS = { error: "warn", warn: "warn", info: "info", log: "info", debug: "debug" };

// The longest text of a console call in an event, in bytes; a longer text is cut while it is built and the event says `truncated`
// (docs/spec/logging.md#bounds).
const CONSOLE_TEXT_LIMIT = 8192;

/** The text of the arguments of a console call, separated by a space, and whether it was cut at the bound. */
function consoleText(args) {
  const parts = [];
  let length = 0;
  for (const arg of args) {
    const room = CONSOLE_TEXT_LIMIT - length;
    let part;
    let cut = false;
    if (typeof arg === "string") ({ text: part, truncated: cut } = cutBytes(arg, room));
    else if (arg instanceof Error) ({ text: part, truncated: cut } = cutBytes(String(arg), room));
    else {
      try {
        ({ text: part, truncated: cut } = boundedJson(arg, room));
        // default: JSON has no text for undefined and for a function; the value is written as String shows it.
        if (part === undefined) ({ text: part, truncated: cut } = cutBytes(String(arg), room));
      } catch (error) {
        // A value that JSON cannot serialize (a cycle, a BigInt) is recorded as a marker with the reason of the failure.
        // String would write [object Object] for it, which hides the value.
        // default: an error that is not an Error carries its value as the text.
        ({ text: part, truncated: cut } = cutBytes(JSON.stringify({ unserializable: error?.message ?? String(error) }), room));
      }
    }
    parts.push(part);
    length += byteLength(part) + 1;
    if (cut || length >= CONSOLE_TEXT_LIMIT) return { text: parts.join(" "), truncated: cut || args.length > parts.length };
  }
  return { text: parts.join(" "), truncated: false };
}

const captured = new WeakSet();

/**
 * Records what the page writes to its console as the events `workbench.console.<method>` with the field `text`, and keeps the
 * console working: each method still runs. Calling it again for the same console changes nothing.
 */
export function captureConsole(target = console) {
  if (captured.has(target)) return;
  captured.add(target);
  for (const [method, level] of Object.entries(CONSOLE_LEVELS)) {
    const original = target[method]?.bind(target);
    if (!original) continue;
    if (target === console && method === "error") rawError = original;
    if (target === console && method === "info") rawInfo = original;
    target[method] = (...args) => {
      original(...args);
      const { text, truncated } = consoleText(args);
      emitEvent(level, `workbench.console.${method}`, truncated ? { text, truncated } : { text });
    };
  }
}
