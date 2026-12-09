// The runtime part of the parity check (docs/spec/host-parity.md#parity-facts, item 4). Each case of the runtime cases table
// (docs/spec/host-contract.md#runtime-cases) is a list of steps that run in order on the first window of one application:
//   fixture  diagnostics.fixture with the members of the step, a fresh project
//   run      command.run of a command with its params and optional surface
//   get      status.get of a status with its optional surface
//   until    status.watch of a status until its value matches the value of the step
//   view     a view call with its params, made by the view of the fixture plugin viewprobe (e2e/fixtures/viewcall-probe) through its
//            declared command viewprobe.call {call, params}, which answers {answer, refused}
//   log      log.query with the query of the step over the records since the start of the case, oldest first; the step states with
//            `order` the records that appear in that order, each matched against a row as an expected value, other rows between them
//   restart  diagnostics.sidecar.disconnect of the sidecar that the step names: the host loses its connection to the persistent
//            service and revives it as after any lost connection
//   occlude  host.window.minimize {minimized} of the window, with the boolean of the step: a minimized window is off the screen
// A step states its answer (error and code, an error "$text:<part>" for a refusal that holds the part, or result; value for get and
// until), and a step with `as` names its answer for the texts
// "$<name>.<path>" of the steps after it. Each application runs on an instance of a local stack, labelled by its workbench, and the
// runner talks to it only through the sok of the stack (`<stack>/sok.sh <instance> session`, one JSON-RPC frame per line):
//
//   node scripts/check-parity-runtime.mjs --static
//   node scripts/check-parity-runtime.mjs --stack <dir> --app <workbench>=<instance>... --out <folder> [--until-ms <ms>] [--case <name>]...
//
// --static reads no application: it joins the case files with the rows of the table and the declared commands of core with the steps.
// A run starts and stops nothing: the stack starts each instance first (`APP=<bundle> <stack>/run.sh <instance>`). It executes the
// commands of the cases, so it is meant for a disposable instance. Its findings are the gaps of each labelled workbench, a case of
// which a step answers otherwise than it states and a command whose answer is outside its declared result schema, which the open
// items of that workbench list under Runtime: (docs/spec/host-parity.md#workbench-conformance, rule 5).
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { matchesSchema } from "../packages/plugin-api/index.js";
import { tableCells } from "./markdown-table.mjs";
import { auditExemptions, repositoryExemptions } from "./workbench-exemptions.mjs";
import { contractFailures, unroutedText } from "./generate-contract.mjs";
import { repositoryWorkbenches } from "./workbench-implementations.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const compare = (left, right) => (left < right ? -1 : left > right ? 1 : 0);
// The document of the runtime cases table, the list of the commands that no step runs yet, and the declarations of core.
export const RUNTIME_SPEC = "docs/spec/host-contract.md";
export const UNRUN = "docs/spec/cases/runtime/unrun.json";
const CORE_EXPOSURE = "packages/workbench/exposure.json";
// The fixture plugin whose view makes the view calls, its readiness status and its command.
export const PROBE = Object.freeze({ plugin: "viewprobe", ready: "viewprobe.ready", command: "viewprobe.call" });
// The kinds of a step: the member that names each kind, and the member that holds what it states.
const KINDS = Object.freeze(["fixture", "run", "get", "until", "view", "log", "restart", "occlude"]);
// The bound of an until step, the last resort that ends a run whose application never reports the value.
const UNTIL_MS = 30000;

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const NAME = /^\$([A-Za-z][\w-]*)((?:\.[^.]+)*)$/;
// The texts of an expected value that name no answer.
const TOKENS = new Set(["$absent", "$any", "$some"]);
const isName = (value) => typeof value === "string" && !TOKENS.has(value) && !value.startsWith("$text:") && NAME.test(value);

/** The names of answers that a value refers to with "$<name>.<path>" texts, at any depth. */
function referredNames(value) {
  if (typeof value === "string") return isName(value) ? [NAME.exec(value)[1]] : [];
  if (Array.isArray(value)) return value.flatMap(referredNames);
  if (isObject(value)) return Object.values(value).flatMap(referredNames);
  return [];
}

/**
 * The cases of a case file, each {name, steps} with the steps in order as {kind, name, params, surface, as, error, code, expect}. A
 * case with command and params and no steps is the one step run. A step of another number of kinds than one, and a step that names
 * an answer that no step before it names, are errors that name the file, the case and the step.
 */
export function caseSteps(file, json) {
  const cases = [];
  for (const entry of json.cases ?? []) {
    const name = entry.name ?? entry.id;
    if (typeof name !== "string") throw new Error(`${file}: a case has no name`);
    let raw = entry.steps;
    if (raw === undefined) {
      if (typeof entry.command !== "string" || !isObject(entry.params)) continue;
      raw = [{ run: entry.command, params: entry.params, error: entry.error ?? null }];
    }
    const named = new Set();
    const steps = raw.map((step, index) => {
      const at = `${file}: step ${index + 1} of ${name}`;
      const kinds = KINDS.filter((kind) => Object.hasOwn(step, kind));
      if (kinds.length !== 1) throw new Error(`${at} has ${kinds.length} kinds, not one`);
      for (const referred of referredNames([step.params, step.surface, step.result, step.value, step[kinds[0]]])) {
        if (!named.has(referred)) throw new Error(`${file}: step ${index + 1} of ${name} names the answer ${referred}, which no step before it names`);
      }
      if (typeof step.as === "string") named.add(step.as);
      const [kind] = kinds;
      if (kind === "log" && (!isObject(step.log) || !Array.isArray(step.order) || step.order.length === 0)) {
        throw new Error(`${at} is a log step without a query object and a non-empty order`);
      }
      if (kind === "restart" && (typeof step.restart !== "string" || step.restart === "")) throw new Error(`${at} restarts no sidecar`);
      if (kind === "occlude" && typeof step.occlude !== "boolean") throw new Error(`${at} occludes with no boolean`);
      const params = kind === "fixture" ? step.fixture : kind === "log" ? step.log : kind === "occlude" ? { minimized: step.occlude }
        : Object.hasOwn(step, "params") ? step.params : {};
      return {
        kind, name: kind === "fixture" || kind === "log" || kind === "occlude" ? null : step[kind], params,
        surface: step.surface ?? null, as: step.as ?? null, error: step.error ?? null, code: step.code ?? null,
        expect: kind === "get" || kind === "until" ? step.value : kind === "log" ? step.order : step.result,
        ...(kind === "view" ? { routes: step.routes === true } : {}),
      };
    });
    cases.push({ file, name, steps });
  }
  return cases;
}

/**
 * Whether an answer matches an expected value: by members for an object, with "$absent" and "$any", a text that holds the part after
 * "$text:", item by item for an array, and
 * for an array that starts with "$some" by an item of the answer for each of its other items.
 */
export function matches(expected, actual) {
  if (expected === "$any") return actual !== undefined;
  if (typeof expected === "string" && expected.startsWith("$text:")) return typeof actual === "string" && actual.includes(expected.slice(6));
  if (Array.isArray(expected) && expected[0] === "$some") {
    return Array.isArray(actual) && expected.slice(1).every((item) => actual.some((value) => matches(item, value)));
  }
  if (Array.isArray(expected)) return Array.isArray(actual) && actual.length === expected.length && expected.every((item, index) => matches(item, actual[index]));
  if (isObject(expected)) {
    if (!isObject(actual)) return false;
    return Object.entries(expected).every(([key, value]) => (value === "$absent" ? !Object.hasOwn(actual, key) : Object.hasOwn(actual, key) && matches(value, actual[key])));
  }
  return expected === actual;
}

/** The value with each text "$<name>.<path>" replaced by the value at that path of the named answer. */
export function resolveNames(value, names) {
  if (isName(value)) {
    const [, name, path] = NAME.exec(value);
    if (!names.has(name)) return value;
    return path.split(".").filter(Boolean).reduce((at, key) => (at === null || at === undefined ? at : at[key]), names.get(name));
  }
  if (Array.isArray(value)) return value.map((item) => resolveNames(item, names));
  if (isObject(value)) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, resolveNames(item, names)]));
  return value;
}

/**
 * Whether the expected rows appear among the rows in their order, each matched by an expected value, with other rows between them.
 */
export function inOrder(expected, rows) {
  let next = 0;
  for (const row of rows) if (next < expected.length && matches(expected[next], row)) next += 1;
  return next === expected.length;
}

/** The answer of a step as one reply: a view call answers the refusal of the view as its error. */
function stepAnswer(step, reply) {
  if (reply.error || step.kind !== "view") return reply;
  const { answer = null, refused = null } = reply.result ?? {};
  return refused === null ? { result: answer } : { error: { code: null, message: refused } };
}

/** The text of an answer: its error with its code, or its result. */
const answerText = (reply) => (reply.error
  ? `error ${reply.error.code === null || reply.error.code === undefined ? "" : `${reply.error.code} `}${reply.error.message}`
  : `result ${JSON.stringify(reply.result ?? null)}`);

/** How the answer of a step differs from what the step states, or null when it is the stated answer. */
export function stepFailure(step, reply) {
  const answer = stepAnswer(step, reply);
  if (step.routes) {
    // A routing step states only that the workbench routes the call: any answer or refusal but the one of an unrouted call.
    return answer.error && answer.error.message === unroutedText(step.name) ? `states routed, answered ${answerText(answer)}` : null;
  }
  if (step.error !== null) {
    const stated = `error ${step.code === null ? "" : `${step.code} `}${step.error}`;
    // A refusal stated as "$text:<part>" matches a refusal whose text holds the part, for a text that names an identifier of the run.
    const text = step.error.startsWith("$text:") ? (message) => message.includes(step.error.slice(6)) : (message) => message === step.error;
    const same = answer.error && text(answer.error.message) && (step.code === null || answer.error.code === step.code);
    return same ? null : `states ${stated}, answered ${answerText(answer)}`;
  }
  if (step.kind === "log") {
    if (answer.error) return `states log order ${JSON.stringify(step.expect)}, answered ${answerText(answer)}`;
    const rows = answer.result?.rows ?? [];
    return inOrder(step.expect, rows) ? null
      : `states log order ${JSON.stringify(step.expect)}, answered events ${JSON.stringify(rows.map(({ event }) => event))}`;
  }
  if (answer.error) return `states ${step.expect === undefined ? "a result" : `result ${JSON.stringify(step.expect)}`}, answered ${answerText(answer)}`;
  if (step.expect !== undefined && !matches(step.expect, answer.result)) return `states result ${JSON.stringify(step.expect)}, answered ${answerText(answer)}`;
  return null;
}

/** The rows of the runtime cases table: each case with the case files that its Files cell names. */
export function runtimeCaseRows(markdown, file = RUNTIME_SPEC) {
  const text = `\n${markdown}`;
  const start = text.indexOf("\n## Runtime cases\n");
  if (start < 0) throw new Error(`${file} has no section Runtime cases`);
  const next = text.indexOf("\n## ", start + 1);
  const rows = new Map();
  for (const line of text.slice(start, next < 0 ? undefined : next).split("\n")) {
    if (!line.startsWith("| `")) continue;
    const [first, files] = tableCells(line);
    const name = /^`([^`]+)`$/.exec(first)?.[1];
    if (!name) throw new Error(`${file}: the runtime case row ${line.slice(0, 80)} names no case in one code span`);
    if (rows.has(name)) throw new Error(`${file}: the runtime cases table names ${name} twice`);
    rows.set(name, [...(files ?? "").matchAll(/`([^`]+)`/g)].map((match) => match[1]));
  }
  return rows;
}

/**
 * The static findings, sorted: a case that is no row naming its file, a row that names no case of its files, and a declared command
 * of core that no step runs and unrun does not list, or that a step runs and unrun lists.
 */
export function staticFindings({ files, rows, commands, unrun }) {
  const findings = [];
  const cases = new Map();
  for (const { file, cases: own } of files) for (const entry of own) cases.set(`${file} ${entry.name}`, entry);
  // A row whose case ends in .* names every case of its files whose name starts with the part before the *.
  const covers = (row, name) => (row.endsWith(".*") ? name.startsWith(row.slice(0, -1)) : row === name);
  for (const { file, cases: own } of files) {
    for (const { name } of own) {
      if (![...rows].some(([row, named]) => covers(row, name) && named.includes(file))) findings.push(`case\t${file} ${name}\tis no row of the runtime cases table that names its file`);
    }
  }
  for (const [row, named] of rows) {
    if (![...cases.values()].some(({ file, name }) => named.includes(file) && covers(row, name))) findings.push(`row\t${row}\tnames no case of ${named.join(", ")}`);
  }
  const run = new Set([...cases.values()].flatMap(({ steps }) => steps.filter(({ kind }) => kind === "run").map(({ name }) => name)));
  for (const command of commands) {
    const listed = Object.hasOwn(unrun, command);
    if (run.has(command) && listed) findings.push(`unrun\t${command}\tis run by a step and listed in ${UNRUN}`);
    if (!run.has(command) && !listed) findings.push(`unrun\t${command}\tis run by no step and not listed in ${UNRUN}`);
  }
  return [...new Set(findings)].sort(compare);
}

/** The shape of a JSON value: its type, the sorted members of an object with their shapes, and the shapes of the items of an array. */
export function shapeOf(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return [...new Set(value.map((item) => JSON.stringify(shapeOf(item))))].sort(compare).map((text) => JSON.parse(text));
  if (typeof value === "object") return Object.fromEntries(Object.keys(value).sort(compare).map((key) => [key, shapeOf(value[key])]));
  return typeof value;
}

/** The declared commands of an exposure.list answer, by name. */
export function declaredCommands(exposure) {
  const commands = exposure?.commands ?? [];
  const entries = Array.isArray(commands) ? commands : Object.entries(commands).map(([name, entry]) => ({ name, ...entry }));
  return new Map(entries.map((entry) => [entry.name, entry]));
}

/**
 * The gaps of each labelled workbench, as sorted lines `<workbench>\t<id>\t<detail>`, and the failures of the audit of those gaps
 * against the open items that list them under Runtime:. apps holds {label, declared, records}, each record {case, steps} with the
 * recorded steps {kind, name, reply} in order, which may end before the last step of the case when a step could not be sent.
 */
export function runtimeFindings(apps, cases, exemptions) {
  const lines = [];
  const failures = [];
  const byName = new Map(cases.map((entry) => [entry.name, entry]));
  for (const { label, declared, records } of apps) {
    const gaps = new Map();
    for (const record of records) {
      const entry = byName.get(record.case);
      if (!entry) continue;
      entry.steps.forEach((step, index) => {
        const recorded = record.steps[index];
        if (gaps.has(record.case)) return;
        const failure = recorded ? stepFailure(Object.hasOwn(recorded, "expect") ? { ...step, expect: recorded.expect } : step, recorded.reply) : "was not sent";
        if (failure !== null) {
          gaps.set(record.case, entry.file);
          lines.push(`${label}\t${record.case}\tstep ${index + 1} ${step.kind}${step.name === null ? "" : ` ${step.name}`}: ${failure}`);
        }
        if (recorded && step.kind === "run" && !recorded.reply.error) {
          const schema = declared.get(step.name)?.result;
          if (schema !== undefined && !matchesSchema(schema, recorded.reply.result ?? null) && !gaps.has(`schema ${step.name}`)) {
            gaps.set(`schema ${step.name}`, entry.file);
            lines.push(`${label}\tschema ${step.name}\t${record.case}`);
          }
        }
      });
    }
    failures.push(...auditExemptions({
      workbench: label, key: "runtime", what: "the runtime case", gaps, exemptions,
      lacks: (id) => (id.startsWith("schema ") ? `answers ${id.slice("schema ".length)} outside its declared result schema` : `answers the runtime case ${id} otherwise than it states`),
    }));
  }
  return { gaps: [...new Set(lines)].sort(compare), failures };
}

/** One endpoint conversation through `<stack>/sok.sh <instance> session`: request(method, params) answers the reply frame. */
function session(stack, instance) {
  const child = spawn(join(stack, "sok.sh"), [instance, "session"], { stdio: ["pipe", "pipe", "inherit"] });
  const pending = new Map();
  const listeners = new Set();
  let next = 1;
  let ended = null;
  const ends = new Promise((resolve) => child.on("exit", (code) => {
    ended = new Error(`sok session of ${instance} ended with ${code}`);
    for (const { reject } of pending.values()) reject(ended);
    resolve();
  }));
  createInterface({ input: child.stdout }).on("line", (line) => {
    const frame = JSON.parse(line);
    if (frame.id !== undefined && pending.has(frame.id)) {
      pending.get(frame.id).resolve(frame);
      pending.delete(frame.id);
    } else for (const listener of listeners) listener(frame);
  });
  return {
    request(method, params) {
      if (ended) return Promise.reject(ended);
      const id = next++;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, ...(params === undefined ? {} : { params }) })}\n`);
      });
    },
    listen(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    async close() {
      child.stdin.end();
      await ends;
    },
  };
}

/**
 * Watches a status until its value matches expected, by its status.changed notifications; the bound is the last resort that ends the
 * wait of an application that never reports the value, and the answer is then the error `until <status> did not match`.
 */
async function untilValue(conversation, window, name, surface, expected, bound, test = (value) => matches(expected, value)) {
  const target = { window, name, ...(surface === null ? {} : { surface }) };
  let stop = () => {};
  let timer;
  const reached = new Promise((resolve) => {
    stop = conversation.listen((frame) => {
      const params = frame.params ?? {};
      if (frame.method !== "status.changed" || params.window !== window || params.name !== name || (params.surface ?? null) !== surface) return;
      if (test(params.value)) resolve({ result: params.value });
    });
    timer = setTimeout(() => resolve({ error: { code: null, message: `until ${name} did not match` } }), bound);
  });
  try {
    const watched = await conversation.request("status.watch", target);
    if (watched.error) return watched;
    const now = await conversation.request("status.get", target);
    if (!now.error && test(now.result)) return now;
    return await reached;
  } finally {
    clearTimeout(timer);
    stop();
    await conversation.request("status.unwatch", target).catch(() => null);
  }
}

/** The first ready window: the answer of windows.list, or the first host.windows notification that lists a ready window. */
async function readyWindow(conversation, bound) {
  const first = (await conversation.request("windows.list")).result ?? [];
  if (first.length === 0) throw new Error("the application lists no window");
  if (first[0].ready) return first[0].window;
  const window = first[0].window;
  const answer = await untilValue(conversation, window, "host.windows", null, null, bound,
    (value) => Array.isArray(value) && value.some((item) => item.window === window && item.ready === true));
  if (answer.error) throw new Error(`window ${window} did not become ready: ${answer.error.message}`);
  return window;
}

/** The tab of the probe in the first card of core.grid that holds a pane, once its status viewprobe.ready is true. */
async function probeTab(conversation, window, bound) {
  const grid = await conversation.request("status.get", { window, name: "core.grid" });
  const card = (grid.result?.cards ?? []).find((item) => item.pane !== null && item.pane !== undefined);
  if (!card) return { error: { code: null, message: "core.grid has no card with a pane for the probe" } };
  const added = await conversation.request("command.run", { window, name: "core.card.add-tab", params: { card: card.id, plugin: PROBE.plugin } });
  if (added.error) return added;
  const ready = await untilValue(conversation, window, PROBE.ready, added.result.tab, true, bound);
  return ready.error ? ready : { tab: added.result.tab };
}

/** Sends one step and answers its reply; a log step reads the records from the start of its case, `since` in microseconds. */
async function sendStep(conversation, window, step, names, probe, bound, since) {
  const params = resolveNames(step.params, names);
  const surface = resolveNames(step.surface, names);
  switch (step.kind) {
    case "fixture": return conversation.request("diagnostics.fixture", { window, ...params });
    case "run": return conversation.request("command.run", { window, name: step.name, params, ...(surface === null ? {} : { surface }) });
    case "get": return conversation.request("status.get", { window, name: step.name, ...(surface === null ? {} : { surface }) });
    case "until": return untilValue(conversation, window, step.name, surface, resolveNames(step.expect, names), bound);
    case "log": return conversation.request("log.query", { channel: "all", limit: 5000, ...params, from_us: since, order: "asc" });
    case "restart": return conversation.request("diagnostics.sidecar.disconnect", { window, sidecar: step.name });
    case "occlude": return conversation.request("command.run", { window, name: "host.window.minimize", params });
    case "view": {
      if (probe.tab === undefined) {
        const opened = await probeTab(conversation, window, bound);
        if (opened.error) return opened;
        probe.tab = opened.tab;
      }
      return conversation.request("command.run", { window, name: PROBE.command, params: { call: step.name, params }, surface: probe.tab });
    }
    default: throw new Error(`unknown step kind ${step.kind}`);
  }
}

/** The records of one application: its declared commands and the recorded steps of each case. */
async function applicationRecords(stack, label, instance, cases, bound) {
  const conversation = session(stack, instance);
  try {
    const window = await readyWindow(conversation, bound);
    const exposure = await conversation.request("exposure.list", { window });
    if (exposure.error) throw new Error(`${label}: exposure.list answered ${exposure.error.code} ${exposure.error.message}`);
    const records = [];
    for (const entry of cases) {
      const names = new Map();
      const probe = {};
      const steps = [];
      // The records of the case start here: the host stamps them with the clock of this machine in microseconds.
      const since = Date.now() * 1000;
      for (const step of entry.steps) {
        const reply = await sendStep(conversation, window, step, names, probe, bound, since);
        // The expected value of the step with the answers that it names, so the findings judge the recorded value against it.
        const expect = resolveNames(step.expect, names);
        steps.push({ kind: step.kind, name: step.name, expect, reply: { ...(reply.error ? { error: reply.error } : { result: reply.result ?? null }) } });
        if (step.as !== null && !reply.error) names.set(step.as, stepAnswer(step, reply).result);
        if (stepFailure({ ...step, expect }, reply) !== null) break;
      }
      if (probe.tab !== undefined) await conversation.request("command.run", { window, name: "core.tab.close", params: { tab: probe.tab } });
      records.push({ case: entry.name, steps });
    }
    return { label, declared: declaredCommands(exposure.result), exposure: exposure.result, records };
  } finally {
    await conversation.close();
  }
}

/** The case files that the rows of the runtime cases table name, each with its cases. */
export function repositoryCaseFiles(root = ROOT) {
  const rows = runtimeCaseRows(readFileSync(join(root, RUNTIME_SPEC), "utf8"));
  const names = [...new Set([...rows.values()].flat())].sort(compare);
  return { rows, files: names.map((file) => ({ file, cases: caseSteps(file, JSON.parse(readFileSync(join(root, file), "utf8"))) })) };
}

/** The static findings of the repository. */
export function repositoryStaticFindings(root = ROOT) {
  const { rows, files } = repositoryCaseFiles(root);
  const commands = JSON.parse(readFileSync(join(root, CORE_EXPOSURE), "utf8")).exposes.commands.map(({ name }) => name);
  const unrun = JSON.parse(readFileSync(join(root, UNRUN), "utf8")).commands;
  return [...staticFindings({ files, rows, commands, unrun }), ...contractFailures(root).map((text) => `generated\t${text}`)].sort(compare);
}

if (process.argv[1]?.endsWith("check-parity-runtime.mjs")) {
  const args = process.argv.slice(2);
  const values = (name) => args.flatMap((arg, index) => (arg === name ? [args[index + 1]] : []));
  if (args.includes("--static")) {
    const findings = repositoryStaticFindings();
    for (const finding of findings) console.error(`FAIL: ${finding}`);
    if (findings.length > 0) {
      console.error(`runtime cases: ${findings.length} finding(s)`);
      process.exit(1);
    }
    console.error("Runtime cases passed: each case is a row, each row a case, and each command of core is run by a step or listed unrun");
    process.exit(0);
  }
  const [stack] = values("--stack");
  const [out] = values("--out");
  const apps = values("--app").map((pair) => pair.split("="));
  const bound = Number(values("--until-ms")[0] ?? UNTIL_MS);
  if (!stack || !out || apps.length === 0 || apps.some((pair) => pair.length !== 2) || !(bound > 0)) {
    console.error("usage: node scripts/check-parity-runtime.mjs --static | --stack <dir> --app <workbench>=<instance>... --out <folder> [--until-ms <ms>] [--case <name>]...");
    process.exit(2);
  }
  const workbenches = repositoryWorkbenches(ROOT);
  for (const [label] of apps) if (!workbenches.some(({ name }) => name === label)) throw new Error(`--app ${label} is no workbench of the implementations table`);
  const only = new Set(values("--case"));
  const cases = repositoryCaseFiles().files.flatMap(({ cases: own }) => own).filter(({ name }) => only.size === 0 || only.has(name));
  const results = [];
  for (const [label, instance] of apps) results.push(await applicationRecords(stack, label, instance, cases, bound));
  mkdirSync(out, { recursive: true });
  for (const { label, exposure, records } of results) writeFileSync(join(out, `${label}.json`), `${JSON.stringify({ exposure, records }, null, 2)}\n`);
  // A run of some cases judges only their gaps, so the listed ids of other cases are not judged as stale.
  const exemptions = repositoryExemptions(ROOT, workbenches).map((exemption) => ({
    ...exemption, lists: { ...exemption.lists, runtime: (exemption.lists.runtime ?? []).filter((id) => only.size === 0 || only.has(id) || id.startsWith("schema ")) },
  }));
  const { gaps, failures } = runtimeFindings(results, cases, exemptions);
  writeFileSync(join(out, "gaps.tsv"), `${["workbench\tid\tdetail", ...gaps].join("\n")}\n`);
  for (const failure of failures) console.error(`FAIL: ${failure}`);
  if (failures.length > 0) {
    console.error(`runtime parity: ${failures.length} failure(s); the gaps are in ${join(out, "gaps.tsv")}`);
    process.exit(1);
  }
  console.error(`Runtime parity passed for ${results.map(({ label }) => label).join(", ")}: every gap is listed by an open item`);
}
