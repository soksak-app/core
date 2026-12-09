// The host call table (docs/spec/host-calls.json): the one list of the host calls, with the arguments that each call sends by name,
// the shape of its answer and the sets that grant it. The script writes every list of host call names from the table, each in its
// generated block `generated:begin hostCalls <list>` .. `generated:end hostCalls <list>`, and checks the bindings of every host against
// the table: the arguments and the answer of each Tauri command, of each arm of the GPUI dispatch and of each Go Host method, and the
// arguments that the argument tables of the runtimes send. `node scripts/host-calls.mjs` checks; `--write` writes the blocks.
// The script reads and writes files only; it compiles nothing.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProgram } from "./program.mjs";

export const HOST_CALLS_TABLE = "docs/spec/host-calls.json";
const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The snake case name of a camel case name, the form of a Rust command name. */
export const snake = (name) => name.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z])([A-Z][a-z])/g, "$1_$2").toLowerCase();
/** The Pascal case name of a camel case name, the form of a Go Host method. */
export const pascal = (name) => name.charAt(0).toUpperCase() + name.slice(1);

// The kinds of an answer. A host answers `null` for a call without a value; `nullable` adds null to the kinds of a value.
export const ANSWERS = ["null", "bool", "text", "number", "list", "object"];
// The sets that grant a call: `main`, the calls of the main page (the call tables of every runtime); `surface`, the calls that a
// document of a surface sends itself; `native`, the names that a view may send through runtime.native.call, which the Go host checks
// before the call runs; `region`, `bridge` and `plugin`, the region calls, the view bridge calls and the calls that plugin code may
// send through its native handle (packages/plugin-api/view-answer.js).
export const GRANTS = ["main", "surface", "native", "region", "bridge", "plugin"];

/**
 * The rows of the host call table, the text of path. Each row is {name, arguments, answer, grants} with an optional `command`, the Rust
 * command when it is not the snake case name, `nullable`, and `host: false` for a name that the view page answers itself. Any other
 * form is an error that names the file and the row.
 */
export function hostCallTable(text, path = HOST_CALLS_TABLE) {
  const table = JSON.parse(text);
  if (!Array.isArray(table?.calls) || table.calls.length === 0) throw new Error(`${path}: the table holds no calls`);
  const seen = new Set();
  for (const row of table.calls) {
    const where = `${path}: row ${JSON.stringify(row?.name)}`;
    const keys = Object.keys(row ?? {});
    const unknown = keys.filter((key) => !["name", "command", "arguments", "answer", "nullable", "host", "grants"].includes(key));
    if (unknown.length) throw new Error(`${where} holds the unknown fields ${unknown.join(", ")}`);
    if (typeof row.name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(row.name)) throw new Error(`${where}: the name is no camel case name`);
    if (seen.has(row.name)) throw new Error(`${where}: the name is twice in the table`);
    seen.add(row.name);
    if (row.command !== undefined && !/^[a-z][a-z0-9_]*$/.test(row.command)) throw new Error(`${where}: the command is no snake case name`);
    if (!Array.isArray(row.arguments) || row.arguments.some((name) => typeof name !== "string" || !/^[a-z]\w*$/.test(name))) {
      throw new Error(`${where}: the arguments are no list of names`);
    }
    if (!ANSWERS.includes(row.answer)) throw new Error(`${where}: the answer is none of ${ANSWERS.join(", ")}`);
    if (row.nullable !== undefined && (row.nullable !== true || row.answer === "null")) throw new Error(`${where}: nullable is true on a value only`);
    if (row.host !== undefined && row.host !== false) throw new Error(`${where}: host is false or absent`);
    if (!Array.isArray(row.grants) || row.grants.some((grant) => !GRANTS.includes(grant)) || new Set(row.grants).size !== row.grants.length) {
      throw new Error(`${where}: the grants are no list of ${GRANTS.join(", ")}`);
    }
  }
  return table.calls;
}

/** The Rust command of a row. */
export const commandOf = (row) => row.command ?? snake(row.name);
const granted = (rows, grant) => rows.filter((row) => row.grants.includes(grant));

// The generated blocks: the file, the list and the lines of the list from the rows. Each line is one name in the form of the file.
export const BLOCKS = [
  { file: "apps/tauriv2/runtime/index.js", list: "main", lines: (rows) => granted(rows, "main").map((row) => `  ${row.name}: "${commandOf(row)}",`) },
  { file: "apps/gpuikit/runtime/index.js", list: "main", lines: (rows) => granted(rows, "main").map((row) => `  ${row.name}: "${commandOf(row)}",`) },
  { file: "apps/wailsv3/runtime/index.js", list: "main", lines: (rows) => granted(rows, "main").map((row) => `  ${row.name}: "${pascal(row.name)}",`) },
  { file: "apps/wailsv3/runtime/index.js", list: "surface", lines: (rows) => granted(rows, "surface").map((row) => `  ${row.name}: "${pascal(row.name)}",`) },
  { file: "packages/host/tauriv2/src/bindings.rs", list: "surface", lines: (rows) => granted(rows, "surface").map((row) => `    "${commandOf(row)}",`) },
  { file: "packages/host/go/src/documents.go", list: "native", lines: (rows) => granted(rows, "native").map((row) => `\t"${row.name}",`) },
  { file: "packages/plugin-api/view-answer.js", list: "region", lines: (rows) => granted(rows, "region").map((row) => `  "${row.name}",`) },
  { file: "packages/plugin-api/view-answer.js", list: "bridge", lines: (rows) => granted(rows, "bridge").map((row) => `  "${row.name}",`) },
  { file: "packages/plugin-api/view-answer.js", list: "plugin", lines: (rows) => granted(rows, "plugin").map((row) => `  "${row.name}",`) },
];

/** The text of a file with the block of list replaced by lines. A file without the block, or with two, is an error. */
export function replaceBlock(text, file, list, lines) {
  const begin = `generated:begin hostCalls ${list}`;
  const end = `generated:end hostCalls ${list}`;
  const all = text.split("\n");
  const starts = all.flatMap((line, index) => (line.trim().endsWith(begin) ? [index] : []));
  const ends = all.flatMap((line, index) => (line.trim().endsWith(end) ? [index] : []));
  if (starts.length !== 1 || ends.length !== 1 || ends[0] < starts[0]) {
    throw new Error(`${file}: no one generated block hostCalls ${list}; mark its place with a ${begin} line and a ${end} line`);
  }
  return [...all.slice(0, starts[0] + 1), ...lines, ...all.slice(ends[0])].join("\n");
}

/** The texts of the files of the generated blocks for rows, by file, from read. */
export function blockOutputs(rows, read) {
  const outputs = new Map();
  for (const { file, list, lines } of BLOCKS) outputs.set(file, replaceBlock(outputs.get(file) ?? read(file), file, list, lines(rows)));
  return outputs;
}

/** The body of the object literal that starts at declaration in source, up to its closing line `};`. */
function objectBody(source, declaration, file) {
  const start = source.indexOf(declaration);
  if (start < 0) throw new Error(`${file} has no ${declaration}`);
  return source.slice(start + declaration.length, source.indexOf("\n};", start));
}

/** The keys of the top level of the object literal that starts at index open of text, the index of its `{`. */
function literalKeys(text, open) {
  const keys = new Set();
  let depth = 0;
  let expectKey = true;
  for (let index = open; index < text.length; index += 1) {
    const char = text[index];
    if ("{([".includes(char)) {
      depth += 1;
      if (depth === 1) expectKey = true;
      continue;
    }
    if ("})]".includes(char)) {
      depth -= 1;
      if (depth === 0) return keys;
      continue;
    }
    if (depth !== 1) continue;
    if (char === ",") expectKey = true;
    else if (expectKey && /[A-Za-z_]/.test(char)) {
      const key = /^[A-Za-z_]\w*/.exec(text.slice(index))[0];
      keys.add(key);
      index += key.length - 1;
      expectKey = false;
    } else if (expectKey && char === ".") expectKey = false;
  }
  return keys;
}

/**
 * The argument names that each entry of the ARG table of a runtime sends: the keys of each object literal that its arrow returns,
 * with `({...})` after the arrow, `return {...}` or the branches of a conditional.
 */
export function runtimeArguments(source, file) {
  const body = objectBody(source, "const ARG = {", file);
  const entries = new Map();
  const starts = [...body.matchAll(/(?:^|[\n,]\s*)([a-z][A-Za-z0-9]*): (?=\(|[a-z]\w* =>)/g)];
  starts.forEach((match, index) => {
    const text = body.slice(match.index + match[0].length, starts[index + 1]?.index ?? body.length);
    const after = text.slice(text.indexOf("=>") + 2).trimStart();
    entries.set(match[1], [...resultKeys(after)].sort());
  });
  return entries;
}

/**
 * The keys of the object literals that the arrow body body returns: the literal of an expression body, inside its parentheses or a
 * branch of its conditional, and the literal after each `return` of a block body.
 */
function resultKeys(body) {
  const keys = new Set();
  const take = (text, open) => {
    for (const key of literalKeys(text, open)) keys.add(key);
  };
  if (body.startsWith("{")) {
    for (const literal of body.matchAll(/return \{/g)) take(body, literal.index + literal[0].length - 1);
    return keys;
  }
  const opened = [];
  for (let index = 0; index < body.length; index += 1) {
    const char = body[index];
    if (char === "{" && (opened.length === 0 || (opened.length === 1 && opened[0] === "("))) {
      take(body, index);
      let depth = 0;
      for (; index < body.length; index += 1) {
        if (body[index] === "{") depth += 1;
        if (body[index] === "}" && --depth === 0) break;
      }
      continue;
    }
    if ("([{".includes(char)) opened.push(char);
    else if (")]}".includes(char)) {
      if (opened.length === 0) break;
      opened.pop();
      if (opened.length === 0) break;
    } else if (opened.length === 0 && char === ",") break;
  }
  return keys;
}


/** The kind of an answer of a Rust return type `Result<T, String>`: [kind, nullable], with `any` for a JSON value. */
export function rustAnswer(type) {
  const inner = type.replace(/\s+/g, " ").replace(/^Result<\s*/, "").replace(/,\s*String\s*>$/, "").trim();
  const option = /^Option<(.*)>$/.exec(inner);
  const kind = (text) => {
    if (text === "()") return "null";
    if (text === "bool") return "bool";
    if (text === "String") return "text";
    if (/^(f64|f32|u64|i64|u32|i32|usize)$/.test(text)) return "number";
    if (/^Vec</.test(text)) return "list";
    if (/(^|::)(Value|Box<RawValue>|RawValue)$/.test(text)) return "any";
    return "object";
  };
  return option ? [kind(option[1]), true] : [kind(inner), false];
}

/**
 * The kind of an answer of a Go return list, `error` or `(T, error)`, with `any` for a JSON value. A pointer answers null when it is
 * nil, so it is the nullable form; goNullable tells it.
 */
export const goNullable = (results) => /^\(\s*\*/.test(results.trim());
export function goAnswer(results) {
  const type = results.replace(/^\(/, "").replace(/,\s*error\)$/, "").trim();
  if (type === "error" || type === "") return "null";
  const bare = type.replace(/^\*/, "");
  if (bare === "bool") return "bool";
  if (bare === "string") return "text";
  if (/^(float64|float32|int|int64|uint64)$/.test(bare)) return "number";
  if (/^\[\]/.test(bare) && bare !== "[]byte") return "list";
  if (/^(any|json\.RawMessage|\[\]byte)$/.test(bare)) return "any";
  return "object";
}

const fits = (kind, answer) => kind === answer || (kind === "any" && answer !== "null");

/** The Tauri commands of the `bindings!` block: name -> {arguments, answer: [kind, nullable]}. */
export function tauriCommands(bindings) {
  const start = bindings.indexOf("\nbindings! {");
  if (start < 0) throw new Error("packages/host/tauriv2/src/bindings.rs has no bindings! block");
  const commands = new Map();
  const pattern = /#\[tauri::command[^\]]*\]\s*(?:async\s+)?fn ([a-z][a-z0-9_]*)(?:<[^>]*>)?\(([\s\S]*?)\)\s*->\s*([^{]*?)\s*\{/g;
  for (const [, name, params, type] of bindings.slice(start).matchAll(pattern)) {
    commands.set(name, { arguments: [...params.matchAll(/(\w+):\s*Argument</g)].map((match) => match[1]).sort(), answer: rustAnswer(type) });
  }
  return commands;
}

/** The arms of the dispatch of the GPUI adapter: method -> {arguments, answersNull}. */
export function gpuikitArms(bindings) {
  const start = bindings.search(/^fn dispatch\(/m);
  if (start < 0) throw new Error("the bindings of gpuikit have no dispatch function");
  const body = bindings.slice(start, bindings.indexOf("\n}\n", start));
  const arms = [...body.matchAll(/^ {8}"([a-z][a-z0-9_]*)" => \{$/gm)];
  const result = new Map();
  arms.forEach((arm, index) => {
    const text = body.slice(arm.index, arms[index + 1]?.index ?? body.length);
    const lines = text.split("\n").map((line) => line.trim()).filter((line) => line && !line.startsWith("//"));
    const close = lines.lastIndexOf("}");
    result.set(arm[1], {
      arguments: [...new Set([...text.matchAll(/argument\(method, "(\w+)"/g)].map((match) => match[1]))].sort(),
      answersNull: lines[close - 1] === "Value::Null",
    });
  });
  return result;
}

/** The exported methods of the Go Host over sources: method -> {count, answer}, count the parameters after the context. */
export function goHostMethods(sources) {
  const methods = new Map();
  for (const source of sources) {
    for (const [, name, params, results] of source.matchAll(/^func \(h \*Host\) ([A-Z]\w*)\(([^)]*)\)\s*(.*?)\s*\{$/gm)) {
      const names = params.split(",").map((param) => param.trim().split(" ")[0]).filter((param) => param && param !== "ctx");
      methods.set(name, { count: names.length, answer: goAnswer(results), nullable: goNullable(results) });
    }
  }
  return methods;
}

/** The failures of the bindings and the argument tables against rows, from the sources of the repository. */
export function bindingFailures(rows, sources) {
  const failures = [];
  const tauri = tauriCommands(sources.tauriBindings);
  const gpuikit = gpuikitArms(sources.gpuikitBindings);
  const go = goHostMethods(sources.goHost);
  const mainReply = [.../const MAIN_REPLY_COMMANDS: &\[&str\] = &\[([^\]]*)\];/.exec(sources.tauriBindings)?.[1].matchAll(/"(\w+)"/g) ?? []].map((match) => match[1]);
  const runtimes = Object.entries(sources.runtimes).map(([file, text]) => [file, runtimeArguments(text, file)]);
  const list = (names) => names.join(", ") || "none";
  for (const row of rows) {
    if (row.host === false) continue;
    const want = [...row.arguments].sort();
    const command = commandOf(row);
    const rust = tauri.get(command);
    if (!rust && mainReply.includes(command)) {
      // A command of MAIN_REPLY_COMMANDS runs in main_reply, outside the bindings! block, so its signature is not read here.
    } else if (!rust) failures.push(`packages/host/tauriv2/src/bindings.rs: host call ${row.name} has no command ${command}`);
    else {
      if (list(rust.arguments) !== list(want)) failures.push(`packages/host/tauriv2/src/bindings.rs: ${command} takes ${list(rust.arguments)}, where the table sends ${list(want)}`);
      const [kind, nullable] = rust.answer;
      if (!fits(kind, row.answer)) failures.push(`packages/host/tauriv2/src/bindings.rs: ${command} answers ${kind}, where the table answers ${row.answer}`);
      if (nullable !== (row.nullable === true)) failures.push(`packages/host/tauriv2/src/bindings.rs: ${command} answers ${nullable ? "" : "no "}null, where the table answers ${row.nullable ? "" : "no "}null`);
    }
    const arm = gpuikit.get(command);
    if (arm) {
      if (list(arm.arguments) !== list(want)) failures.push(`packages/host/gpuikit/src/platform/darwin/bindings.rs: ${command} takes ${list(arm.arguments)}, where the table sends ${list(want)}`);
      if (arm.answersNull !== (row.answer === "null")) failures.push(`packages/host/gpuikit/src/platform/darwin/bindings.rs: ${command} answers ${arm.answersNull ? "null" : "a value"}, where the table answers ${row.answer}`);
    }
    if (!row.grants.includes("main")) continue;
    const method = go.get(pascal(row.name));
    if (!method) failures.push(`packages/host/go/src: host call ${row.name} has no Host method ${pascal(row.name)}`);
    else {
      // The Wails runtime sends the arguments of a call as one value, except the calls whose arguments it spreads, so a Go method
      // takes no argument exactly when the table sends none.
      if ((method.count === 0) !== (want.length === 0)) failures.push(`packages/host/go/src: Host.${pascal(row.name)} takes ${method.count} arguments, where the table sends ${want.length}`);
      if (!fits(method.answer, row.answer)) failures.push(`packages/host/go/src: Host.${pascal(row.name)} answers ${method.answer}, where the table answers ${row.answer}`);
      // A JSON value carries null as a value, so only a typed answer tells its nullability.
      if (method.answer !== "any" && method.answer !== "null" && method.nullable !== (row.nullable === true)) {
        failures.push(`packages/host/go/src: Host.${pascal(row.name)} answers ${method.nullable ? "" : "no "}null, where the table answers ${row.nullable ? "" : "no "}null`);
      }
    }
    for (const [file, entries] of runtimes) {
      const sent = entries.get(row.name);
      if (!sent) failures.push(`${file}: the ARG table has no entry ${row.name}`);
      else if (list(sent) !== list(want)) failures.push(`${file}: ARG ${row.name} sends ${list(sent)}, where the table sends ${list(want)}`);
    }
  }
  const names = new Set(granted(rows, "main").map((row) => row.name));
  for (const [file, entries] of runtimes) {
    for (const name of entries.keys()) if (!names.has(name)) failures.push(`${file}: the ARG table has ${name}, which no main row of ${HOST_CALLS_TABLE} names`);
  }
  return failures;
}

/** The methods of the cases of the switch of runNative, the calls that the Go host serves to the document of a surface. */
export function goNativeMethods(bindings) {
  const start = bindings.indexOf("\nfunc runNative(");
  if (start < 0) throw new Error("packages/host/go/src/bindings.go has no runNative");
  const body = bindings.slice(start, bindings.indexOf("\n}\n", start));
  return [...body.matchAll(/^\tcase ("[^\n]*"):$/gm)].flatMap((match) => [...match[1].matchAll(/"(\w+)"/g)].map((name) => name[1]));
}

/** The names of the surface wire of a Rust runtime, the keys of the entries of its surfaceWire function. */
export function runtimeSurfaceWire(source, file) {
  const start = source.indexOf("function surfaceWire(");
  if (start < 0) throw new Error(`${file} has no surfaceWire`);
  const body = source.slice(start, source.indexOf("\n}\n", start));
  return [...body.matchAll(/^ {4}(?:\["|request\(")([a-z]\w*)"/gm)].map((match) => match[1]);
}

/**
 * The failures of the surface wire against the rows of the set surface: the calls that the surface runtime of each Rust host sends and
 * the calls that the Go host serves to the document of a surface are those rows, no more and no fewer, so a surface document of every
 * host sends and is served the same calls.
 */
export function surfaceWireFailures(rows, sources) {
  const want = granted(rows, "surface").map((row) => row.name).sort();
  const failures = [];
  const compare = (where, have) => {
    const extra = have.filter((name) => !want.includes(name));
    const missing = want.filter((name) => !have.includes(name));
    if (extra.length) failures.push(`${where} has ${extra.join(", ")}, which no surface row of ${HOST_CALLS_TABLE} names`);
    if (missing.length) failures.push(`${where} lacks ${missing.join(", ")} of the surface rows of ${HOST_CALLS_TABLE}`);
  };
  const lower = (name) => name.charAt(0).toLowerCase() + name.slice(1);
  compare("packages/host/go/src/bindings.go: runNative", goNativeMethods(sources.goBindings).map(lower).sort());
  for (const [file, text] of Object.entries(sources.runtimes)) compare(`${file}: surfaceWire`, runtimeSurfaceWire(text, file).sort());
  return failures;
}

/** The sources that the checks read from root. */
export function repositorySources(root = ROOT) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  const goDir = "packages/host/go/src";
  return {
    read,
    table: read(HOST_CALLS_TABLE),
    tauriBindings: read("packages/host/tauriv2/src/bindings.rs"),
    gpuikitBindings: read("packages/host/gpuikit/src/platform/darwin/bindings.rs"),
    goBindings: read(`${goDir}/bindings.go`),
    goHost: readdirSync(join(root, goDir)).filter((file) => file.endsWith(".go") && !file.endsWith("_test.go")).map((file) => read(`${goDir}/${file}`)),
    runtimes: Object.fromEntries(["apps/tauriv2/runtime/index.js", "apps/gpuikit/runtime/index.js"].map((file) => [file, read(file)])),
  };
}

/** The failures of the repository at root: the generated blocks that differ from the table, and the bindings. */
export function hostCallFailures(root = ROOT) {
  const sources = repositorySources(root);
  const rows = hostCallTable(sources.table);
  const failures = [];
  for (const [file, text] of blockOutputs(rows, sources.read)) {
    if (text !== sources.read(file)) failures.push(`${file}: a generated block hostCalls differs from ${HOST_CALLS_TABLE}; run node scripts/host-calls.mjs --write`);
  }
  return [...failures, ...bindingFailures(rows, sources), ...surfaceWireFailures(rows, sources)];
}

if (isProgram(import.meta.url)) {
  if (process.argv.includes("--write")) {
    const sources = repositorySources();
    for (const [file, text] of blockOutputs(hostCallTable(sources.table), sources.read)) writeFileSync(join(ROOT, file), text);
  }
  const failures = hostCallFailures();
  for (const failure of failures) console.error(failure);
  if (failures.length) process.exit(1);
  console.log(`Host call checks passed: ${hostCallTable(readFileSync(join(ROOT, HOST_CALLS_TABLE), "utf8")).length} calls of ${HOST_CALLS_TABLE}`);
}
