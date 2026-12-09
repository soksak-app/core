// The runtime part of the parity check (docs/spec/host-parity.md#parity-facts, item 4): each application runs on an instance of a
// local stack, and the runner talks to it only through the sok of the stack (`<stack>/sok.sh <instance> session`, one JSON-RPC frame
// per line). For each application it reads the exposure of its first window, runs each command input of the shared case files with
// command.run, and records the shape of each answer, its error code and text, and whether the answer matches the result schema that
// the exposure declares. The findings compare the applications with each other and with the cases, sorted, one per line:
//
//   node scripts/check-parity-runtime.mjs --stack <dir> --app <label>=<instance>... --out <folder> [--cases <file>]...
//
// The stack starts each instance first (`APP=<bundle> <stack>/run.sh <instance>`); the runner starts and stops nothing. A run executes
// the commands of the cases on that instance, so it is meant for a disposable instance. Without --cases it reads
// docs/spec/cases/command-params.json. A finding is one of:
//   answer   <case>   the applications answer the input with different shapes or errors
//   case     <case>   <label>   the answer is not the error (or the run) that the case states
//   schema   <label>  <command>  an answer that does not match the declared result schema
//   input    <label>  <command>  a declared command that no case input runs
//   declared <label>  <command>  a case command that the exposure does not declare
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { matchesSchema } from "../packages/plugin-api/index.js";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DEFAULT_CASES = ["docs/spec/cases/command-params.json"];
const compare = (left, right) => (left < right ? -1 : left > right ? 1 : 0);

/** The command inputs of the case files: each case with a string command and object params, with the error that it states or null. */
export function commandInputs(files) {
  return files.flatMap(({ file, json }) => (json.cases ?? [])
    .filter((entry) => typeof entry.command === "string" && entry.params !== null && typeof entry.params === "object")
    .map((entry) => ({ file, name: entry.name ?? entry.id, command: entry.command, params: entry.params, error: entry.error ?? null })))
    .sort((left, right) => compare(`${left.file} ${left.name}`, `${right.file} ${right.name}`));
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

/** The record of one answer: the shape of the result or the error, and whether the result matches the declared result schema. */
export function answerRecord(input, reply, declared) {
  const record = { case: `${input.file} ${input.name}`, command: input.command };
  if (reply.error) return { ...record, error: { code: reply.error.code, message: reply.error.message } };
  const schema = declared.get(input.command)?.result;
  return { ...record, shape: shapeOf(reply.result), schema: schema === undefined ? "undeclared" : matchesSchema(schema, reply.result) ? "matches" : "fails" };
}

/** The sorted findings of the records of each application ({label, declared, records}) against each other and the case inputs. */
export function runtimeFindings(apps, inputs) {
  const findings = [];
  const summary = (record) => (record.error ? `error ${record.error.code} ${record.error.message}` : `result ${JSON.stringify(record.shape)}`);
  for (const input of inputs) {
    const key = `${input.file} ${input.name}`;
    const answers = apps.map(({ label, records }) => ({ label, record: records.find((record) => record.case === key) })).filter(({ record }) => record);
    if (new Set(answers.map(({ record }) => summary(record))).size > 1) {
      findings.push(`answer\t${key}\t${answers.map(({ label, record }) => `${label}: ${summary(record)}`).join("; ")}`);
    }
    for (const { label, record } of answers) {
      const stated = input.error === null ? "runs" : `error ${input.error}`;
      const answered = record.error ? `error ${record.error.message}` : "runs";
      if (stated !== answered) findings.push(`case\t${key}\t${label}\tstates ${stated}, answered ${answered}`);
    }
  }
  for (const { label, declared, records } of apps) {
    for (const record of records) if (record.schema === "fails") findings.push(`schema\t${label}\t${record.command}\t${record.case}`);
    const run = new Set(inputs.map(({ command }) => command));
    for (const name of declared.keys()) if (!run.has(name)) findings.push(`input\t${label}\t${name}`);
    for (const name of run) if (!declared.has(name)) findings.push(`declared\t${label}\t${name}`);
  }
  return [...new Set(findings)].sort(compare);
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

/** The first ready window: the answer of windows.list, or the first host.windows notification that lists a ready window. */
async function readyWindow(conversation) {
  const first = (await conversation.request("windows.list")).result ?? [];
  if (first.length === 0) throw new Error("the application lists no window");
  if (first[0].ready) return first[0].window;
  const window = first[0].window;
  const ready = new Promise((resolve) => {
    const stop = conversation.listen((frame) => {
      if (frame.method !== "status.changed" || frame.params?.name !== "host.windows") return;
      const entry = (frame.params.value ?? []).find((item) => item.window === window);
      if (entry?.ready) {
        stop();
        resolve(window);
      }
    });
  });
  await conversation.request("status.watch", { window, name: "host.windows" });
  // The page may have become ready between windows.list and the watch, so the list is read once more after the watch started.
  const again = (await conversation.request("windows.list")).result ?? [];
  if (again.find((item) => item.window === window)?.ready) return window;
  return ready;
}

/** The records of one application: its declared commands and the answer to each input. */
async function applicationRecords(stack, label, instance, inputs) {
  const conversation = session(stack, instance);
  try {
    const window = await readyWindow(conversation);
    const exposure = await conversation.request("exposure.list", { window });
    if (exposure.error) throw new Error(`${label}: exposure.list answered ${exposure.error.code} ${exposure.error.message}`);
    const declared = declaredCommands(exposure.result);
    const records = [];
    for (const input of inputs) {
      records.push(answerRecord(input, await conversation.request("command.run", { window, name: input.command, params: input.params }), declared));
    }
    return { label, declared, exposure: exposure.result, records };
  } finally {
    await conversation.close();
  }
}

if (process.argv[1]?.endsWith("check-parity-runtime.mjs")) {
  const args = process.argv.slice(2);
  const values = (name) => args.flatMap((arg, index) => (arg === name ? [args[index + 1]] : []));
  const [stack] = values("--stack");
  const [out] = values("--out");
  const apps = values("--app").map((pair) => pair.split("="));
  if (!stack || !out || apps.length === 0 || apps.some((pair) => pair.length !== 2)) {
    console.error("usage: node scripts/check-parity-runtime.mjs --stack <dir> --app <label>=<instance>... --out <folder> [--cases <file>]...");
    process.exit(2);
  }
  const caseFiles = (values("--cases").length > 0 ? values("--cases") : DEFAULT_CASES);
  const inputs = commandInputs(caseFiles.map((file) => ({ file, json: JSON.parse(readFileSync(join(ROOT, file), "utf8")) })));
  const results = [];
  for (const [label, instance] of apps) results.push(await applicationRecords(stack, label, instance, inputs));
  mkdirSync(out, { recursive: true });
  for (const { label, exposure, records } of results) {
    writeFileSync(join(out, `${label}.json`), `${JSON.stringify({ exposure, records }, null, 2)}\n`);
  }
  const findings = runtimeFindings(results, inputs);
  writeFileSync(join(out, "findings.tsv"), `${["kind\tsubject\tdetail", ...findings].join("\n")}\n`);
  for (const finding of findings) console.error(`FAIL: ${finding}`);
  if (findings.length > 0) {
    console.error(`runtime parity: ${findings.length} finding(s)`);
    process.exit(1);
  }
  console.error(`Runtime parity passed for ${results.map(({ label }) => label).join(", ")}`);
}
