// Mechanically compares the public API surfaces of the two hosts (docs/spec/host-parity.md).
//
// Proposition 1 (public bindings) checks the set of host.call names that each frontend runtime accepts and whether each name is actually connected
// to the implementation of each host, and the host-call table of each native workbench of the workbench implementations table
// (docs/spec/hosts.md#workbench-implementations) with the page runtime of its language, through the reader of that language
// (docs/spec/host-parity.md#workbench-conformance). Proposition 2 (endpoint methods) compares the set of endpoint methods that each host declares
// per build flavor, and the diagnostic methods of each host with the diagnostic builds table of the endpoint specification. Proposition 3 (menu contract table) checks that the menu table of the host contract specification and the menu builder tables of both hosts are the same.
// Proposition 6 (platform callers) checks that a production source of each host outside src/platform calls every method of its
// platform interface from code that the product runs: a call inside a free function counts only when an entry point, an
// application source or another counting call reaches that function, so a function that only tests call does not keep a
// platform method called. Proposition 7 (framework port) checks that the Go and Rust framework ports have the same methods outside the
// rows P of the language table. The comparison of the actual menu bar belongs to the window check layer, and propositions 4 and 5 are the next
// extension. The view calls (docs/spec/host-parity.md#workbench-conformance, rule 5) compare the view-call router of each workbench of
// the implementations table with the view call names table of the native surfaces specification, through the reader of its language.
import { FRAMEWORK_TABLE, LANGUAGE_TABLE, allowedDifferenceTables } from './check-host-files.mjs';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tableCells } from './markdown-table.mjs';
import { globalKeysOf } from '../packages/workbench/settings-global.js';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { auditExemptions, repositoryExemptions } from './workbench-exemptions.mjs';
import { repositoryWorkbenches } from './workbench-implementations.mjs';

const ROOT = fileURLToPath(new URL('../', import.meta.url));

/** Converts a camel case method name to snake case. It is the normal form for comparing binding names. */
export const snake = (name) => name.replace(/([a-z0-9])([A-Z])/g, '$1_$2').replace(/([A-Z])([A-Z][a-z])/g, '$1_$2').toLowerCase();

/** Reads the set of host.call names from the call name tables of a runtime (COMMAND, METHOD). */
export function runtimeCalls(runtime, tableDeclaration, file) {
  const table = runtime.indexOf(tableDeclaration);
  if (table < 0) throw new Error(`${file} has no ${tableDeclaration} table`);
  const body = runtime.slice(table, runtime.indexOf('};', table));
  return new Set([...body.matchAll(/([a-z][a-zA-Z0-9]*):\s*"/g)].map((match) => snake(match[1])));
}

/**
 * The set of command names that the Rust `bindings!` block defines, also of a command that is generic over the runtime; the same macro
 * generates the registration. A command of `MAIN_REPLY_COMMANDS` runs outside that block, in the arm of its name in `main_reply`, so
 * it counts when both name it.
 */
export function rustHandlers(bindings) {
  const start = bindings.indexOf('\nbindings! {');
  if (start < 0) throw new Error('bindings.rs has no bindings! block');
  const handlers = new Set([...bindings.slice(start).matchAll(/#\[tauri::command[^\]]*\]\s*(?:async\s+)?fn ([a-z][a-z0-9_]*)(?:<[^>]*>)?\(/g)]
    .map((match) => match[1]));
  const listed = bindings.match(/const MAIN_REPLY_COMMANDS: &\[&str\] = &\[([^\]]*)\];/);
  const reply = bindings.search(/^fn main_reply\(/m);
  if (listed && reply >= 0) {
    const body = bindings.slice(reply, bindings.indexOf('\n}\n', reply) + 1 || undefined);
    const arms = new Set([...body.matchAll(/^\s+"([a-z][a-z0-9_]*)"\s*=>/gm)].map((match) => match[1]));
    for (const [, name] of listed[1].matchAll(/"([a-z][a-z0-9_]*)"/g)) if (arms.has(name)) handlers.add(name);
  }
  return handlers;
}

/**
 * The set of method names that the GPUI adapter answers: the arms of the match of its dispatch and each method that the
 * answer of a call takes before the dispatch (`wire.method == "..."`).
 */
export function gpuikitDispatch(bindings) {
  const start = bindings.search(/^fn dispatch\(/m);
  if (start < 0) throw new Error('the bindings of gpuikit have no dispatch function');
  const body = bindings.slice(start, bindings.indexOf('\n}\n', start) + 1 || undefined);
  return new Set([
    ...[...body.matchAll(/^\s+"([a-z][a-z0-9_]*)"\s*=>/gm)].map((match) => match[1]),
    ...[...bindings.matchAll(/wire\.method == "([a-z][a-z0-9_]*)"/g)].map((match) => match[1]),
  ]);
}

/** The set of exported method names of the bound Host struct over all Go host packages. */
export function goHostMethods(sources) {
  const methods = new Set();
  for (const [file, source] of Object.entries(sources)) {
    for (const match of source.matchAll(/^func \(h \*Host\) ([A-Z]\w*)\(/gm)) methods.add(snake(match[1]));
  }
  return methods;
}

/** The names of hostCalls of a Go workbench, each with the Host method that it calls. */
export function goHostCalls(source, file = 'host_calls.go') {
  const start = source.indexOf('func hostCalls(');
  if (start < 0) throw new Error(`${file} has no hostCalls table`);
  const table = source.slice(start, source.indexOf('\n}\n', start));
  const calls = new Map();
  for (const line of table.split('\n')) {
    const named = line.match(/^\t\t"(\w+)": /);
    if (!named) continue;
    // A row with a body names its handler in the body, on the line of the first h.<Method> after it.
    const body = table.slice(table.indexOf(line));
    const method = body.match(/\bh\.([A-Z]\w*)/);
    if (!method) throw new Error(`${file}: hostCalls ${named[1]} names no Host method`);
    calls.set(snake(named[1]), method[1]);
  }
  return calls;
}

/** The names of HOST_CALLS of a Rust workbench. A Rust row runs a closure, which names no method of a host type. */
export function rustHostCalls(source, file = 'host_calls.rs') {
  const declaration = 'pub static HOST_CALLS: &[(&str, HostCall)] = &[';
  const start = source.indexOf(declaration);
  if (start < 0) throw new Error(`${file} has no HOST_CALLS table`);
  const end = source.indexOf('\n];', start);
  if (end < 0) throw new Error(`${file}: the HOST_CALLS table does not end`);
  const calls = new Map();
  for (const [, name] of source.slice(start, end).matchAll(/^ {4}\("(\w+)",/gm)) calls.set(snake(name), null);
  return calls;
}

// The reader of the host-call table of each language of a native workbench of the implementations table: the file of the table in the
// package, its reader, the page application of the language host library that the table answers like, and its column in the framework
// table. A JavaScript workbench calls the host through the runtime of each of its applications, which proposition 1 compares.
export const HOST_CALL_TABLES = Object.freeze({
  Go: { file: 'src/host_calls.go', read: goHostCalls, reference: 'wailsv3', column: FRAMEWORK_TABLE.left },
  Rust: { file: 'src/host_calls.rs', read: rustHostCalls, reference: 'tauriv2', column: FRAMEWORK_TABLE.right },
});

/**
 * The host.call names of the rows B of the framework table of the host specification in the column column. A framework table without
 * the column is an error.
 */
export function callsOfRowsB(hostsMarkdown, column) {
  const rows = allowedDifferenceTables(hostsMarkdown).get(FRAMEWORK_TABLE.title);
  const calls = new Set();
  for (const [id, row] of rows) {
    if (!/^B\d+$/.test(id)) continue;
    if (row[column] === undefined) throw new Error(`the framework table of the host specification has no column ${column}`);
    for (const match of row[column].matchAll(/`(\w+)`/g)) calls.add(snake(match[1]));
  }
  return calls;
}

/**
 * Judges the host-call table of each native workbench against the page runtime of its language: each name of the table is a call of
 * that runtime or a call that the rows B list in the column of its application only, each call that the rows B list only for the
 * application is in the table, each call of the runtime is in the table unless the rows B list it in the column of the runtime only or
 * an open item of the workbench lists it under Host calls: (docs/spec/host-parity.md#workbench-conformance, rule 5), and a Go row names
 * a Host method. Returns the failures, each with the file of the table or of the checklist.
 */
export function auditWorkbenchHostCalls(workbenches, references, hostsSpec, exemptions = []) {
  const failures = [];
  for (const { file, workbench, language, application, source } of workbenches) {
    const reader = HOST_CALL_TABLES[language];
    const reference = references[reader.reference];
    const calls = reader.read(source, file);
    const referenceColumn = callsOfRowsB(hostsSpec, reader.column);
    const ownColumn = callsOfRowsB(hostsSpec, application);
    const absent = new Set([...referenceColumn].filter((name) => !ownColumn.has(name)));
    const only = new Set([...ownColumn].filter((name) => !referenceColumn.has(name)));
    for (const name of [...calls.keys()].filter((item) => !reference.calls.has(item) && !only.has(item)).sort()) {
      failures.push(`${file}: ${application} host.call(${name}) does not exist on ${reader.reference}`);
    }
    for (const name of [...only].sort()) {
      if (!calls.has(name)) failures.push(`${file}: host.call(${name}) is listed as only on ${application} and the table does not name it`);
      if (reference.calls.has(name)) failures.push(`${file}: host.call(${name}) is listed as only on ${application} and exists on ${reader.reference}`);
    }
    const gaps = new Map([...reference.calls].filter((item) => !calls.has(item) && !absent.has(item)).map((name) => [name, file]));
    failures.push(...auditExemptions({ workbench, key: 'hostCalls', what: `the host call of ${reader.reference}`, gaps, exemptions, normalize: snake }));
    for (const [name, method] of [...calls].sort()) {
      if (method !== null && !reference.methods.has(snake(method))) failures.push(`${file}: ${application} host.call(${name}) has no Host method`);
      if (absent.has(name)) failures.push(`${file}: ${application} host.call(${name}) is listed as absent on ${application}`);
    }
  }
  return failures;
}

// The document that holds the view call names table, the one list of the view calls that a workbench answers.
export const VIEW_CALLS_SPEC = 'docs/spec/native-surfaces.md';

/**
 * The view calls of the view call names table (docs/spec/native-surfaces.md#view-call-names). A document without the table, a row
 * whose first cell is not one code span, a call that two rows name and a table without a row are errors that name the file.
 */
export function specViewCalls(markdown, file = VIEW_CALLS_SPEC) {
  const lines = markdown.split('\n');
  const heading = lines.indexOf('### View call names');
  if (heading < 0) throw new Error(`${file} has no section View call names`);
  const header = lines.findIndex((line, index) => index > heading && line.startsWith('|'));
  if (header < 0 || lines[header] !== '| View call | Stated in |') {
    throw new Error(`${file} has no view call names table with the columns View call and Stated in`);
  }
  const calls = new Set();
  for (const line of lines.slice(header + 2)) {
    if (!line.startsWith('|')) break;
    const name = /^`([^`]+)`$/.exec(tableCells(line)[0] ?? '')?.[1];
    if (!name) throw new Error(`${file}: the view call names row ${line} names no call in one code span`);
    if (calls.has(name)) throw new Error(`${file}: the view call names table names ${name} twice`);
    calls.add(name);
  }
  if (calls.size === 0) throw new Error(`${file}: the view call names table has no row`);
  return calls;
}

/**
 * The groups of the branches of a switch body: a label line at indent opens a group, consecutive labels share the body that follows
 * them, and the body ends at the next label or default at indent. label matches the text of a label line after indent, with the quoted
 * names as group 1 and the text after the colon as group 2.
 */
function switchGroups(body, indent, label) {
  const groups = [];
  let open = null;
  for (const line of body.split('\n')) {
    const rest = line.startsWith(indent) && !/^\s/.test(line.slice(indent.length)) ? line.slice(indent.length) : null;
    const labels = rest === null ? null : label.exec(rest);
    if (labels) {
      const names = [...labels[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
      if (open && open.body.trim() === '') open.names.push(...names);
      else groups.push(open = { names, body: '' });
      open.body += `${labels[2]}\n`;
    } else if (rest !== null && /^default\b/.test(rest)) open = null;
    else if (open) open.body += `${line}\n`;
  }
  return groups;
}

/** The names of the groups whose body does not refuse the call (refuses(body)). */
function routesOf(groups, refuses) {
  return new Set(groups.filter(({ body }) => !refuses(body)).flatMap(({ names }) => names));
}

/**
 * The view calls that a JavaScript router routes: the cases of the switch (command) of its function run. A case whose body is one
 * throw refuses the call.
 */
export function javascriptViewRoutes(source, file) {
  const start = source.search(/^(?:async )?function run\(command\b/m);
  if (start < 0) throw new Error(`${file} has no function run(command, ...) of the view calls`);
  const body = source.slice(start, source.indexOf('\n}\n', start) + 1 || undefined);
  const match = /^( *)switch \(command\) \{$/m.exec(body);
  if (!match) throw new Error(`${file}: the function run has no switch (command)`);
  const groups = switchGroups(body.slice(match.index), `${match[1]}  `, /^case ("[^"]+"):(.*)$/);
  return routesOf(groups, (text) => /^\s*throw\b[^;]*;\s*$/.test(text));
}

/**
 * The view calls that a Go router routes: the cases of each switch call.Command of its source. A case whose body is one return of an
 * error refuses the call.
 */
export function goViewRoutes(source, file) {
  const groups = [];
  for (const match of source.matchAll(/^(\t*)switch call\.Command \{$/gm)) {
    const end = source.indexOf(`\n${match[1]}}\n`, match.index);
    groups.push(...switchGroups(source.slice(match.index, end < 0 ? undefined : end), match[1], /^case ((?:"[^"]+"(?:, )?)+):(.*)$/));
  }
  if (groups.length === 0) throw new Error(`${file} has no switch call.Command of the view calls`);
  return routesOf(groups, (text) => /^\s*return (?:fmt\.Errorf|errors\.New)\([^\n]*\)\s*$/.test(text));
}

/**
 * The view calls that a Rust router routes: the arms of the match command of its function route. An arm opens at a line of the indent
 * of the arms, a line that starts with | continues the pattern before it, and an arm that returns Route::Refused refuses the call.
 */
export function rustViewRoutes(source, file) {
  const start = source.search(/^pub fn route\(command: &str\) -> Route \{$/m);
  if (start < 0) throw new Error(`${file} has no function route(command: &str) -> Route of the view calls`);
  const body = source.slice(start, source.indexOf('\n}\n', start) + 1 || undefined);
  const match = /^( *)match command \{$/m.exec(body);
  if (!match) throw new Error(`${file}: the function route has no match command`);
  const indent = `${match[1]}    `;
  const arms = [];
  for (const line of body.slice(match.index).split('\n').slice(1)) {
    const rest = line.startsWith(indent) ? line.slice(indent.length) : null;
    if (rest !== null && rest !== '' && !/^[\s|}]/.test(rest)) arms.push(`${rest}\n`);
    else if (arms.length > 0) arms[arms.length - 1] += `${line}\n`;
  }
  return routesOf(arms.map((text) => {
    const arrow = text.indexOf('=>');
    // An arm of a pattern other than string literals, such as a guard, names no view call.
    const pattern = text.slice(0, arrow);
    const literals = /^\s*"[^"]+"(?:\s*\|\s*"[^"]+")*\s*$/.test(pattern);
    return { names: literals ? [...pattern.matchAll(/"([^"]+)"/g)].map((item) => item[1]) : [], body: text.slice(arrow) };
  }), (text) => text.includes('Route::Refused'));
}

// The reader of the view-call router of each language of the implementations table (docs/spec/native-surfaces.md#view-call-names): the
// file of a Go and a Rust router in its package; a JavaScript router is the module from which a source of the package imports
// answerViewCall.
export const VIEW_CALL_ROUTERS = Object.freeze({
  JavaScript: { read: javascriptViewRoutes },
  Go: { file: 'src/view_calls.go', read: goViewRoutes },
  Rust: { file: 'src/view_calls.rs', read: rustViewRoutes },
});

/** The module specifier from which a JavaScript source imports answerViewCall, or null when it imports none. */
export function answerViewCallImport(source) {
  return /^import \{[^}]*\banswerViewCall\b[^}]*\} from "([^"]+)";$/m.exec(source)?.[1] ?? null;
}

/**
 * The view-call router of each workbench of the implementations table, read through the reader of its language: its workbench, the
 * file of the router and the calls that it routes. routerOf(dir, language) gives the file of the router of a package relative to the
 * root, or null when the package holds none; a workbench whose packages hold no router or several routers is an error.
 */
export function workbenchViewRoutes(workbenches, routerOf, read) {
  return workbenches.map(({ name, packages, language }) => {
    const reader = VIEW_CALL_ROUTERS[language];
    if (!reader) throw new Error(`the workbench ${name} has the language ${language}, which no reader of view-call routers reads`);
    const files = [...new Set(packages.map((dir) => routerOf(dir, language)).filter(Boolean))];
    if (files.length !== 1) throw new Error(`the workbench ${name} has ${files.length} view-call routers in ${packages.join(', ')}, not one`);
    return { workbench: name, file: files[0], routes: reader.read(read(files[0]), files[0]) };
  });
}

/**
 * The file of the view-call router of the package dir of the repository at root, relative to root, or null: the file of the language
 * in the package, and for JavaScript the module that Node resolves from the package for the import of answerViewCall of a source of
 * the package outside node_modules and the test folders.
 */
export function repositoryViewRouter(root, dir, language) {
  const reader = VIEW_CALL_ROUTERS[language];
  if (reader.file) return existsSync(join(root, dir, reader.file)) ? `${dir}/${reader.file}` : null;
  const resolve = createRequire(join(root, dir, 'package.json')).resolve;
  const modules = new Set();
  const visit = (folder) => {
    for (const entry of readdirSync(join(root, folder), { withFileTypes: true })) {
      const path = `${folder}/${entry.name}`;
      if (entry.isDirectory()) {
        if (!['node_modules', 'test', 'tests'].includes(entry.name) && !entry.name.startsWith('.')) visit(path);
      } else if (/\.m?js$/.test(entry.name) && !/\.test\.m?js$/.test(entry.name)) {
        const specifier = answerViewCallImport(readFileSync(join(root, path), 'utf8'));
        if (specifier) modules.add(relative(root, specifier.startsWith('.') ? join(root, folder, specifier) : resolve(specifier)).split(sep).join('/'));
      }
    }
  };
  visit(dir);
  if (modules.size > 1) throw new Error(`${dir} imports answerViewCall from ${[...modules].join(', ')}, not one module`);
  return [...modules][0] ?? null;
}

/**
 * Judges the view-call router of each workbench against the view call names table (docs/spec/host-parity.md#workbench-conformance,
 * rule 5): a call that a router routes and the table lacks fails, and each row that a router does not route is a gap that an open item
 * of the workbench lists under View calls:. A core.* command runs as a command of the exposure and is no view call. Returns the
 * failures, each with the file of the router or of the checklist.
 */
export function auditWorkbenchViewCalls(routers, calls, exemptions = []) {
  const failures = [];
  for (const { workbench, file, routes } of routers) {
    for (const name of [...routes].filter((item) => !calls.has(item) && !item.startsWith('core.')).sort()) {
      failures.push(`${file}: ${workbench} routes the view call ${name}, which the view call names table of ${VIEW_CALLS_SPEC} does not state`);
    }
    const gaps = new Map([...calls].filter((name) => !routes.has(name)).map((name) => [name, file]));
    failures.push(...auditExemptions({ workbench, key: 'viewCalls', what: 'the view call', gaps, exemptions }));
  }
  return failures;
}

/** The set of method names that the Rust endpoint declares (per build flavor). */
export function rustEndpointMethods(source) {
  const collect = (name) => {
    const declaration = `const ${name}: &[&str] = &[`;
    const start = source.indexOf(declaration);
    if (start < 0) throw new Error(`endpoint.rs has no ${name} array`);
    const body = source.slice(start + declaration.length, source.indexOf('];', start));
    return new Set(body.split(/[\s,]+/).map((value) => value.replaceAll('"', '')).filter((value) => value.includes('.')));
  };
  const diagnostics = collect('DIAGNOSTICS');
  // The transcript methods of the diagnostic build are in the array by constant name, so they are taken from the constant declarations.
  const transcript = source.match(/const TRANSCRIPT: &str = "([a-z][a-z0-9_.]*)"/);
  if (transcript) diagnostics.add(transcript[1]);
  return { base: collect('METHODS'), diagnostics };
}

function goMapKeys(source, declaration) {
  const start = source.indexOf(declaration);
  if (start < 0) throw new Error(`source has no ${declaration}`);
  const body = source.slice(start, source.indexOf('\n}', start));
  return new Set([...body.matchAll(/"([a-z][a-z0-9_.]*)":/g)].map((match) => match[1]));
}

/** The set of method names that the Go endpoint declares (per build flavor). */
export function goEndpointMethods(endpoint, diagnosticsSource) {
  const assigned = (source) => [...source.matchAll(/^\s*diagnostic(Methods|Subscriptions)\["([a-z][a-z0-9_.-]*)"\] =/gm)]
    .map((match) => match[2]);
  const diagnosticOnly = new Set([
    ...assigned(diagnosticsSource),
    ...goMapKeys(endpoint, 'var diagnosticSubscriptions = map[string]subscriptionMethod{'),
  ]);
  const base = new Set([
    ...goMapKeys(endpoint, 'var endpointMethods = map[string]endpointMethod{'),
    ...goMapKeys(endpoint, 'var subscriptionMethods = map[string]subscriptionMethod{'),
    ...assigned(diagnosticsSource),
  ]);
  for (const name of diagnosticOnly) base.delete(name);
  return { base, diagnostics: diagnosticOnly };
}

/** Proposition 3: reads the menu table of the host contract specification. */
export function specMenuTables(specMarkdown) {
  const section = specMarkdown.slice(specMarkdown.indexOf('## Application menu'), specMarkdown.indexOf('## Contract cases'));
  if (!section) throw new Error('host contract spec has no Application menu section');
  const readTable = (header) => {
    const start = section.indexOf(header);
    if (start < 0) throw new Error(`Application menu section has no ${header.replace(/\|/g, '')} table`);
    const lines = section.slice(start, section.indexOf('\n\n', start)).split('\n');
    // A placeholder in parentheses (for example "(application name)") equals an empty value of the host table.
    const cells = (line) => tableCells(line).map((cell) => (/^\(.*\)$/.test(cell) ? "" : cell));
    return { header: cells(lines[0]), rows: lines.slice(2).map(cells) };
  };
  const menus = readTable('| id | ko | en | ja |');
  return {
    languages: menus.header.slice(1),
    menus: menus.rows,
    items: readTable('| menu | id | source | ko | en | ja | key |').rows,
  };
}

/** Proposition 3: reads the table of the Rust menu builder. */
export function rustMenuTables(source) {
  const rows = (name, width) => {
    const start = source.indexOf(`pub const ${name}: &[`);
    if (start < 0) throw new Error(`menu builder has no ${name} table`);
    const body = source.slice(start, source.indexOf('];', start));
    return [...body.matchAll(new RegExp(`\\(${Array.from({ length: width }, () => '"([^"]*)"').join(', ')}\\)`, 'g'))]
      .map((match) => match.slice(1));
  };
  return { menus: rows('MENUS', 4), items: rows('ITEMS', 7) };
}

/** Proposition 3: reads the table of the Go menu builder. */
export function goMenuTables(source) {
  const rows = (name, width) => {
    const start = source.indexOf(`var ${name} = []struct{`);
    if (start < 0) throw new Error(`menu builder has no ${name} table`);
    const body = source.slice(start, source.indexOf('\n}', start));
    return [...body.matchAll(new RegExp(`\\{${Array.from({ length: width }, () => '"([^"]*)"').join(', ')}\\}`, 'g'))]
      .map((match) => match.slice(1));
  };
  return { menus: rows('menuTable', 4), items: rows('itemTable', 7) };
}

/** Proposition 3: compares the specification table with the tables of the two host builders. */
export function auditMenuTables(spec, rust, go) {
  const failures = [];
  const compare = (name, expected, actual) => {
    if (JSON.stringify(expected) !== JSON.stringify(actual)) {
      failures.push(`menu ${name} table differs from the host contract spec`,
        `  spec: ${JSON.stringify(expected)}`,
        `  host: ${JSON.stringify(actual)}`);
    }
  };
  compare('menus', spec.menus, rust.menus);
  compare('items', spec.items, rust.items);
  compare('menus', spec.menus, go.menus);
  compare('items', spec.items, go.items);
  return failures;
}

/**
 * Proposition 5: reads the global keys of the copy of workbench.json that each language host library embeds and of the workbench declaration
 * (packages/workbench/workbench.json), which refuse them in project settings
 * (docs/spec/projects.md#persistence).
 */
export function globalKeys({ tauriv2DeclarationSource, wailsv3DeclarationSource, workbenchDeclarationSource }) {
  return {
    tauriv2: globalKeysOf(JSON.parse(tauriv2DeclarationSource)),
    wailsv3: globalKeysOf(JSON.parse(wailsv3DeclarationSource)),
    workbench: globalKeysOf(JSON.parse(workbenchDeclarationSource)),
  };
}

/** Proposition 5: each host refuses the global keys that the workbench refuses. */
export function auditGlobalKeys(keys) {
  const failures = [];
  const expected = JSON.stringify([...keys.workbench].sort());
  for (const host of ['tauriv2', 'wailsv3']) {
    const actual = JSON.stringify([...keys[host]].sort());
    if (actual !== expected) {
      failures.push(`${host} global keys ${actual} differ from the global keys of the workbench ${expected}`);
    }
  }
  return failures;
}

/**
 * Reads the endpoint methods that exist in one language only from the language table of the allowed differences of the host
 * specification (docs/spec/hosts.md). A row whose ID is E<number> declares endpoint methods; its Go and Rust cells list method
 * names in backticks or `none`.
 */
export function allowedEndpointMethods(hostsMarkdown) {
  const rows = allowedDifferenceTables(hostsMarkdown).get(LANGUAGE_TABLE.title);
  const allowed = { go: new Set(), rust: new Set() };
  for (const [id, row] of rows) {
    if (!/^E\d+$/.test(id)) continue;
    for (const [language, cell] of [['go', row[LANGUAGE_TABLE.left]], ['rust', row[LANGUAGE_TABLE.right]]]) {
      if (cell === 'none') continue;
      const names = [...(cell ?? '').matchAll(/`([a-z][a-z0-9_.]*)`/g)].map((match) => match[1]);
      if (names.length === 0) throw new Error(`hosts spec row ${id} has no method name or none in the ${language} cell: ${cell}`);
      for (const name of names) allowed[language].add(name);
    }
  }
  return allowed;
}

/**
 * Reads the methods of the diagnostic builds table of the endpoint specification (docs/spec/endpoint.md): each row whose
 * first cell is one method name in backticks.
 */
export function specDiagnosticMethods(endpointMarkdown) {
  const start = endpointMarkdown.indexOf('## Diagnostic builds');
  if (start < 0) throw new Error('endpoint spec has no Diagnostic builds section');
  const end = endpointMarkdown.indexOf('\n## ', start + 1);
  const section = endpointMarkdown.slice(start, end < 0 ? undefined : end);
  const methods = new Set();
  for (const line of section.split('\n')) {
    if (!line.startsWith('|')) continue;
    const name = /^`([a-z][a-z0-9_.-]*)`$/.exec(tableCells(line)[0] ?? '');
    if (name) methods.add(name[1]);
  }
  if (methods.size === 0) throw new Error('the Diagnostic builds section of the endpoint spec has no method row');
  return methods;
}

/** The method names of every trait that the Rust platform interface (src/platform/platform.rs) declares. */
export function rustPlatformMethods(source) {
  const methods = [];
  for (const trait of source.matchAll(/^pub trait (\w+)[^{\n]*\{\n([\s\S]*?)^\}/gm)) {
    for (const match of trait[2].matchAll(/^ {4}fn ([a-z_][a-z0-9_]*)/gm)) methods.push(match[1]);
  }
  return methods;
}

/** The method names of every interface that the Go platform interface (src/platform/platform.go) declares. */
export function goPlatformMethods(source) {
  const methods = [];
  for (const block of source.matchAll(/^type (\w+) interface \{\n([\s\S]*?)^\}/gm)) {
    for (const match of block[2].matchAll(/^\t([A-Z]\w*)\(/gm)) methods.push(match[1]);
  }
  return methods;
}

// The ports of the framework port (docs/spec/hosts.md#host-tree): the interfaces of src/framework.go and the traits of
// src/framework.rs of the language host libraries.
export const PORTS = ['Framework', 'Frontend'];

/** The method names of each port that the Go framework port (src/framework.go) declares, by port name. */
export function goPortMethods(source) {
  const ports = new Map();
  for (const port of PORTS) {
    const block = new RegExp(`^type ${port} interface \\{\\n([\\s\\S]*?)^\\}`, 'm').exec(source);
    if (!block) throw new Error(`framework.go has no ${port} interface`);
    ports.set(port, [...block[1].matchAll(/^\t([A-Z]\w*)\(/gm)].map((match) => match[1]));
  }
  return ports;
}

/** The method names of each port that the Rust framework port (src/framework.rs) declares, by port name. */
export function rustPortMethods(source) {
  const ports = new Map();
  for (const port of PORTS) {
    const block = new RegExp(`^pub trait ${port}\\b[^{\\n]*\\{\\n([\\s\\S]*?)^\\}`, 'm').exec(source);
    if (!block) throw new Error(`framework.rs has no ${port} trait`);
    ports.set(port, [...block[1].matchAll(/^ {4}fn ([a-z_][a-z0-9_]*)/gm)].map((match) => match[1]));
  }
  return ports;
}

/**
 * Reads the methods that only one language has from the rows P of the language table of the allowed differences of the host
 * specification (docs/spec/hosts.md): each cell lists `<port>.<method>` names in backticks, in the spelling of its language, or
 * none.
 */
export function allowedPortMethods(hostsMarkdown) {
  const rows = allowedDifferenceTables(hostsMarkdown).get(LANGUAGE_TABLE.title);
  const allowed = { go: new Map(), rust: new Map() };
  for (const [id, row] of rows) {
    if (!/^P\d+$/.test(id)) continue;
    for (const [language, cell] of [['go', row[LANGUAGE_TABLE.left]], ['rust', row[LANGUAGE_TABLE.right]]]) {
      if (cell === 'none') continue;
      const names = [...(cell ?? '').matchAll(/`(\w+)\.(\w+)`/g)].map((match) => `${match[1]}.${match[2]}`);
      if (names.length === 0) throw new Error(`hosts spec row ${id} has no port method or none in the ${language} cell: ${cell}`);
      for (const name of names) allowed[language].set(name, id);
    }
  }
  return allowed;
}

/**
 * Proposition 7 (framework port): each port has the same methods in both languages, a Go method and a Rust method being the same
 * when the snake case of the Go name is the Rust name. A method that one language has passes only when a row P lists it in the
 * cell of its language, and a row P that lists a method that the language does not have, or that both languages have, fails.
 */
export function auditPortMethods(go, rust, allowed) {
  const failures = [];
  for (const port of PORTS) {
    const goNames = go.get(port) ?? [];
    const rustNames = rust.get(port) ?? [];
    const rustSet = new Set(rustNames);
    const goSet = new Set(goNames.map(snake));
    for (const name of goNames.filter((method) => !rustSet.has(snake(method)) && !allowed.go.has(`${port}.${method}`))) {
      failures.push(`the Go ${port} port has ${name}, which the Rust ${port} port does not have (${snake(name)}) and no row P lists`);
    }
    for (const name of rustNames.filter((method) => !goSet.has(method) && !allowed.rust.has(`${port}.${method}`))) {
      failures.push(`the Rust ${port} port has ${name}, which the Go ${port} port does not have and no row P lists`);
    }
  }
  for (const [language, names, other, spelling] of [
    ['Go', go, rust, (method) => snake(method)],
    ['Rust', rust, go, (method) => method],
  ]) {
    for (const [name, id] of allowed[language.toLowerCase()]) {
      const [port, method] = name.split('.');
      if (!(names.get(port) ?? []).includes(method)) {
        failures.push(`row ${id} lists ${name}, which the ${language} framework port does not have`);
      } else if ((other.get(port) ?? []).some((item) => (language === 'Go' ? item : snake(item)) === spelling(method))) {
        failures.push(`row ${id} lists ${name}, which both framework ports have`);
      }
    }
  }
  return failures;
}

// A line whose first text is a line comment calls nothing; it becomes empty, so the lines keep their positions. A cgo `//export` line
// is a directive that makes C a caller of the function below it, and it stays.
const withoutCommentLines = (source) => source.split('\n')
  .map((line) => (line.trimStart().startsWith('//') && !line.startsWith('//export ') ? '' : line)).join('\n');

const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const RUST_FREE_FUNCTION = /^(?:pub(?:\([^)]*\))? )?(?:const )?(?:async )?(?:unsafe )?(?:extern "C" )?fn ([a-z_][a-z0-9_]*)/;
const GO_FUNCTION = /^func (\([^)]*\) )?([A-Za-z_]\w*)/;
const RUST_USE = /^\s*(?:pub(?:\([^)]*\))? )?use /;
const APPLICATION = 'application:';

/**
 * Returns the free function at the top level of a source that encloses line `at`, as {name, start, end, attributes}, or null when
 * the line lies in another context: a method, an impl, a module, a static or a package-level value. The sources are formatted by
 * rustfmt and gofmt, so a top-level item starts at the first column, a signature continues on lines that start with `)`, `where` or
 * `{`, and a function ends at the line `}`.
 */
function enclosingFreeFunction(language, lines, at) {
  for (let index = at; index >= 0; index -= 1) {
    const line = lines[index];
    if (line === '' || /^\s/.test(line) || /^(#\[|\)|where\b|\{|\/\/)/.test(line)) continue;
    if (line.startsWith('}')) return null;
    const match = language === 'rust' ? line.match(RUST_FREE_FUNCTION) : line.match(GO_FUNCTION);
    if (!match || (language === 'go' && match[1])) return null;
    const end = lines.findIndex((text, position) => position > index && text === '}');
    if (end >= 0 && end < at) return null;
    const attributes = [];
    for (let back = index - 1; back >= 0 && /^(#\[|\/\/export )/.test(lines[back]); back -= 1) attributes.push(lines[back]);
    return { name: language === 'rust' ? match[1] : match[2], start: index, end: end < 0 ? lines.length : end, attributes };
  }
  return null;
}

const directoryOf = (file) => (file.includes('/') ? file.slice(0, file.lastIndexOf('/')) : '');

/**
 * Judges the callers of the free functions of one host. A site that calls a function counts when it lies outside a free function
 * (in a method, an impl or a package-level value, which this audit does not resolve) or inside a live free function. A free function
 * is live when it is an entry point, `main`, Go `init`, a Rust `#[tauri::command]` or a cgo `//export` function, or when a counting
 * site outside its own body names it: in Rust as `<module>::name`, with `crate`, `self`, `super` or the crate name at the crate root,
 * or unqualified in its own file or a file whose `use` names it; in Go unqualified in its own package or as `<package>.Name`.
 */
function callerGraph(language, sources, scope) {
  const lines = Object.fromEntries(Object.entries(sources).map(([file, source]) => [file, source.split('\n')]));
  const packages = {};
  if (language === 'go') {
    for (const [file, source] of Object.entries(sources)) {
      const declared = source.match(/^package (\w+)/m);
      if (!declared) throw new Error(`${file} declares no package`);
      packages[directoryOf(file)] = declared[1];
    }
  }
  const references = new Map();
  const referencesOf = (file, name) => {
    const key = `${file}\n${name}`;
    if (references.has(key)) return references.get(key);
    const sites = [];
    const pattern = new RegExp(`(?:(\\w+)(?:::|\\.)|(\\.)|\\b)${escapeRegExp(name)}\\b`, 'g');
    const module = file.split('/').at(-1).replace(/\.rs$/, '');
    const roots = [scope.crate, ...(scope.adapterCrates ?? []).map((crate) => ({ root: `${APPLICATION}${crate.root}`, name: crate.name }))];
    const qualifiers = new Set([module, 'crate', 'self', 'super', ...roots.filter((crate) => file === crate?.root).map((crate) => crate.name)]);
    for (const [other, text] of Object.entries(lines)) {
      const imported = language === 'rust' && (other === file || [...sources[other].matchAll(/^\s*(?:pub(?:\([^)]*\))? )?use [^;]*;/gm)]
        .some((use) => use[0].includes(`${module}::`) && new RegExp(`\\b${escapeRegExp(name)}\\b`).test(use[0])));
      const samePackage = language === 'go' && directoryOf(other) === directoryOf(file);
      text.forEach((line, index) => {
        if (language === 'rust' && RUST_USE.test(line)) return;
        const definition = language === 'rust' ? line.match(RUST_FREE_FUNCTION) : line.match(GO_FUNCTION);
        for (const match of line.matchAll(pattern)) {
          if (other === file && definition && definition.at(-1) === name && !(language === 'go' && definition[1])) continue;
          if (match[2]) continue;
          const qualifier = match[1];
          const separator = qualifier ? line.slice(match.index + qualifier.length, match.index + qualifier.length + 2) : '';
          if (language === 'rust' ? (qualifier ? separator === '::' && qualifiers.has(qualifier) : imported)
            : (qualifier ? separator.startsWith('.') && qualifier === packages[directoryOf(file)] : samePackage)) {
            sites.push({ file: other, index });
          }
        }
      });
    }
    references.set(key, sites);
    return sites;
  };
  const live = new Map();
  const isLive = (file, fn, visiting) => {
    const key = `${file}\n${fn.name}`;
    if (live.has(key)) return live.get(key);
    if (fn.name === 'main' || (language === 'go' && fn.name === 'init')
      || fn.attributes.some((attribute) => attribute.startsWith('#[tauri::command') || attribute.startsWith('//export '))) {
      live.set(key, true);
      return true;
    }
    if (visiting.has(key)) return false;
    visiting.add(key);
    const result = referencesOf(file, fn.name)
      .filter((site) => site.file !== file || site.index < fn.start || site.index > fn.end)
      .some((site) => counts(site, visiting));
    visiting.delete(key);
    // A negative result computed while another function is in progress can depend on that function, so only a result that
    // depends on no function in progress is kept.
    if (result || visiting.size === 0) live.set(key, result);
    return result;
  };
  const counts = (site, visiting = new Set()) => {
    const fn = enclosingFreeFunction(language, lines[site.file], site.index);
    return !fn || isLive(site.file, fn, visiting);
  };
  return { lines, counts };
}

/**
 * Returns a failure for each platform method that no host source outside src/platform calls. A Rust method is called as
 * `.name(` or `::name(`; a Go method is called as `.Name(` or passed as the method value `.Name`. A call counts only when its site
 * counts by the rules of `callerGraph`, so a call in a free function that only tests reach is not a caller. The sources are the
 * production sources of the language host library outside src/platform, without test files; scope names the language, the
 * framework adapter and the applications that link the library ({path: source}) and, for Rust, the library crate ({root, name})
 * and the crates of the framework adapters (adapterCrates, each {root, name} with the root by its path in the repository).
 */
export function auditPlatformCallers(host, methods, sources, scope) {
  const all = Object.fromEntries([
    ...Object.entries(sources),
    ...Object.entries(scope.applications).map(([file, source]) => [`${APPLICATION}${file}`, source]),
  ].map(([file, source]) => [file, withoutCommentLines(source)]));
  const graph = callerGraph(scope.language, all, scope);
  return methods
    .filter((name) => {
      const pattern = new RegExp(`(\\.|::)${escapeRegExp(name)}\\b`);
      return !Object.entries(graph.lines).some(([file, lines]) =>
        lines.some((line, index) => pattern.test(line) && graph.counts({ file, index })));
    })
    .sort()
    .map((name) => `${host} platform method ${name} has no caller outside src/platform`);
}

// The configuration predicate of an item that only test builds compile: `test`, or `all(...)` with `test` as one of its terms.
const testOnlyConfiguration = (predicate) => predicate === 'test'
  || /^all\((.*)\)$/.test(predicate) && predicate.slice(4, -1).split(',').map((term) => term.trim()).includes('test');

/**
 * Removes each item of a Rust source that only test builds compile: the `#[cfg(test)]` or `#[cfg(all(test, ...))]` line, the
 * attributes that follow it and the item. The sources are formatted by rustfmt, so an item whose first line ends with `;` is that
 * line, and any other item ends at the line `}` or `};` at the indentation of its attribute.
 */
export function withoutRustTestItems(source) {
  const lines = source.split('\n');
  const kept = [];
  for (let index = 0; index < lines.length; index += 1) {
    const configuration = lines[index].match(/^(\s*)#\[cfg\((.*)\)\]\s*$/);
    if (!configuration || !testOnlyConfiguration(configuration[2].trim())) {
      kept.push(lines[index]);
      continue;
    }
    const [, indent] = configuration;
    let first = index + 1;
    while (first < lines.length && lines[first].trimStart().startsWith('#[')) first += 1;
    let last = first;
    if (!(lines[first] ?? '').trimEnd().endsWith(';')) {
      last = lines.findIndex((line, at) => at > first && (line === `${indent}}` || line === `${indent}};`));
      if (last < 0) throw new Error(`the ${lines[index].trim()} item at line ${index + 1} has no closing line at its indentation`);
    }
    index = last;
  }
  return kept.join('\n');
}

/**
 * Reads the product sources of a host: every file with the extension under directory, outside the platform folder, without test
 * files (names that end in `_test` before the extension). Returns the text of each file by its path relative to directory.
 */
export function hostProductSources(directory, extension) {
  const sources = {};
  for (const entry of readdirSync(directory, { recursive: true, withFileTypes: true })) {
    const file = relative(directory, join(entry.parentPath, entry.name)).split(sep).join('/');
    if (!entry.isFile() || !file.endsWith(extension) || file.endsWith(`_test${extension}`) || file.startsWith('platform/')) continue;
    sources[file] = readFileSync(join(directory, file), 'utf8');
  }
  return Object.fromEntries(Object.entries(sources).sort(([left], [right]) => left.localeCompare(right)));
}

/**
 * Judges propositions 1, 2, 3 and 6 on the injected sources and returns the list of failures. workbenchHostCalls holds the host-call
 * table of each native workbench of the implementations table: its file, workbench, language, application and source, and exemptions the
 * named exemptions of the checklist.
 */
export function auditHostParity({ tauriv2Runtime, tauriv2Bindings, gpuikitRuntime, gpuikitBindings, wailsv3Runtime, wailsv3HostSources, workbenchHostCalls, exemptions = [],
  tauriv2EndpointSource, wailsv3EndpointSource, wailsv3DiagnosticsSource,
  hostContractSpec, tauriv2MenuSource, wailsv3MenuSource, hostsSpec, endpointSpec,
  tauriv2DeclarationSource, wailsv3DeclarationSource, workbenchDeclarationSource,
  tauriv2PlatformSource, wailsv3PlatformSource, tauriv2ProductSources, wailsv3ProductSources,
  tauriv2ApplicationSources, goApplicationSources, tauriv2Crate, tauriv2AdapterCrate, gpuikitAdapterCrate, tauriv2PortSource, wailsv3PortSource }) {
  const failures = [];
  const tauriv2 = {
    calls: runtimeCalls(tauriv2Runtime, 'const COMMAND = {', 'tauriv2 runtime'),
    handlers: rustHandlers(tauriv2Bindings),
  };
  const wailsv3 = {
    calls: runtimeCalls(wailsv3Runtime, 'const METHOD = {', 'wailsv3 runtime'),
    methods: goHostMethods(wailsv3HostSources),
  };
  for (const name of [...tauriv2.calls].filter((item) => !wailsv3.calls.has(item)).sort()) {
    failures.push(`tauriv2 host.call(${name}) does not exist on wailsv3`);
  }
  for (const name of [...wailsv3.calls].filter((item) => !tauriv2.calls.has(item)).sort()) {
    failures.push(`wailsv3 host.call(${name}) does not exist on tauriv2`);
  }
  for (const name of [...tauriv2.calls].filter((item) => !tauriv2.handlers.has(item)).sort()) {
    failures.push(`tauriv2 host.call(${name}) has no registered handler`);
  }
  for (const name of [...wailsv3.calls].filter((item) => !wailsv3.methods.has(item)).sort()) {
    failures.push(`wailsv3 host.call(${name}) has no Host method`);
  }
  // gpuikit is the other Rust host, and its runtime accepts the host.call names of tauriv2 (F1136-5).
  const gpuikit = {
    calls: runtimeCalls(gpuikitRuntime, 'const COMMAND = {', 'gpuikit runtime'),
    dispatch: gpuikitDispatch(gpuikitBindings),
  };
  for (const name of [...tauriv2.calls].filter((item) => !gpuikit.calls.has(item)).sort()) {
    failures.push(`tauriv2 host.call(${name}) does not exist on gpuikit`);
  }
  for (const name of [...gpuikit.calls].filter((item) => !tauriv2.calls.has(item)).sort()) {
    failures.push(`gpuikit host.call(${name}) does not exist on tauriv2`);
  }
  for (const name of [...gpuikit.calls].filter((item) => !gpuikit.dispatch.has(item)).sort()) {
    failures.push(`gpuikit host.call(${name}) has no dispatch arm`);
  }
  failures.push(...auditWorkbenchHostCalls(workbenchHostCalls, { wailsv3, tauriv2: { calls: tauriv2.calls, methods: new Set() } }, hostsSpec, exemptions));
  const endpointT = rustEndpointMethods(tauriv2EndpointSource);
  const endpointW = goEndpointMethods(wailsv3EndpointSource, wailsv3DiagnosticsSource);
  const allowed = allowedEndpointMethods(hostsSpec);
  for (const [name, left, right] of [
    ['endpoint base methods', endpointT.base, endpointW.base],
    ['endpoint diagnostics methods', endpointT.diagnostics, endpointW.diagnostics],
  ]) {
    for (const method of [...left].filter((item) => !right.has(item) && !allowed.rust.has(item)).sort()) {
      failures.push(`tauriv2 ${name} has "${method}" that wailsv3 does not`);
    }
    for (const method of [...right].filter((item) => !left.has(item) && !allowed.go.has(item)).sort()) {
      failures.push(`wailsv3 ${name} has "${method}" that tauriv2 does not`);
    }
  }
  const documented = specDiagnosticMethods(endpointSpec);
  for (const [host, methods] of [['tauriv2', endpointT.diagnostics], ['wailsv3', endpointW.diagnostics]]) {
    for (const method of [...methods].filter((item) => !documented.has(item)).sort()) {
      failures.push(`${host} diagnostic method "${method}" is not in the diagnostic builds table of the endpoint specification`);
    }
  }
  for (const method of [...documented].filter((item) => !endpointT.diagnostics.has(item) && !endpointW.diagnostics.has(item)).sort()) {
    failures.push(`the diagnostic builds table of the endpoint specification lists "${method}", which no host declares`);
  }
  failures.push(...auditMenuTables(specMenuTables(hostContractSpec), rustMenuTables(tauriv2MenuSource),
    goMenuTables(wailsv3MenuSource)));
  failures.push(...auditGlobalKeys(globalKeys({ tauriv2DeclarationSource, wailsv3DeclarationSource, workbenchDeclarationSource })));
  const tauriv2Callers = Object.fromEntries(Object.entries(tauriv2ProductSources)
    .map(([file, source]) => [file, withoutRustTestItems(source)]));
  failures.push(...auditPlatformCallers('tauriv2', rustPlatformMethods(tauriv2PlatformSource), tauriv2Callers,
    { language: 'rust', crate: tauriv2Crate, adapterCrates: [tauriv2AdapterCrate, gpuikitAdapterCrate].filter(Boolean), applications: tauriv2ApplicationSources }));
  failures.push(...auditPlatformCallers('wailsv3', goPlatformMethods(wailsv3PlatformSource), wailsv3ProductSources,
    { language: 'go', applications: goApplicationSources }));
  failures.push(...auditPortMethods(goPortMethods(wailsv3PortSource), rustPortMethods(tauriv2PortSource), allowedPortMethods(hostsSpec)));
  return failures;
}

/**
 * Reads the library crate of a Cargo manifest: the source path of `[lib]` relative to `src/` and the crate name, which is the
 * package name with `-` replaced by `_`.
 */
export function libraryCrate(manifest, file) {
  const name = manifest.match(/^\[package\]\n(?:[^\[][^\n]*\n)*?name = "([^"]+)"/m)?.[1];
  const path = manifest.match(/^\[lib\]\n(?:[^\[][^\n]*\n)*?path = "src\/([^"]+)"/m)?.[1];
  if (!name || !path) throw new Error(`${file} declares no package name or no [lib] path under src/`);
  return { root: path, name: name.replaceAll('-', '_') };
}

/**
 * The host-call table of each workbench of the implementations table whose language has a reader of host-call tables, read through
 * read. A native workbench has one application, whose column of the framework table lists its own calls.
 */
export function nativeWorkbenchHostCalls(read, workbenches = repositoryWorkbenches(ROOT)) {
  return workbenches.filter(({ language }) => HOST_CALL_TABLES[language]).flatMap(({ name, packages, language, applications }) => {
    if (applications.length !== 1) throw new Error(`the native workbench ${name} names ${applications.length} applications, not one`);
    return packages.map((dir) => {
      const file = `${dir}/${HOST_CALL_TABLES[language].file}`;
      return { file, workbench: name, language, application: applications[0], source: read(file) };
    });
  });
}

/**
 * The failures of the applications of the window checks: APP_NAMES of packages/window-check/app.mjs names each application of the
 * workbench implementations table once and no other, so a window session without SOKSAK_APP covers every application that shows a
 * workbench (docs/spec/hosts.md#workbench-implementations).
 */
export function auditWindowCheckApplications(appNames, workbenches) {
  const failures = [];
  const source = 'APP_NAMES of packages/window-check/app.mjs';
  const shown = new Map(workbenches.flatMap(({ name, applications }) => applications.map((application) => [application, name])));
  for (const [application, workbench] of shown) {
    if (!appNames.includes(application)) failures.push(`${source} lacks the application ${application} of the workbench ${workbench} (docs/spec/hosts.md#workbench-implementations)`);
  }
  for (const [index, name] of appNames.entries()) {
    if (appNames.indexOf(name) !== index) failures.push(`${source} names ${name} twice`);
    else if (!shown.has(name)) failures.push(`${source} names ${name}, which no workbench of docs/spec/hosts.md#workbench-implementations shows`);
  }
  return failures;
}

if (process.argv[1] && process.argv[1].endsWith('check-hosts-same.mjs')) {
  const read = (path) => readFileSync(join(ROOT, path), 'utf8');
  // The sources of an application that links a host, by their path in the repository.
  const applicationSources = (directory, extension) => Object.fromEntries(
    Object.entries(hostProductSources(join(ROOT, directory), extension)).map(([file, source]) => [`${directory}/${file}`, source]));
  const wailsv3Sources = {};
  for (const file of readdirSync(join(ROOT, 'packages/host/go/src'))) {
    if (file.endsWith('.go') && !file.endsWith('_test.go')) {
      wailsv3Sources[file] = read(join('packages/host/go/src', file));
    }
  }
  const workbenchHostCalls = nativeWorkbenchHostCalls(read);
  const exemptions = repositoryExemptions(ROOT, repositoryWorkbenches(ROOT));
  const failures = auditHostParity({
    tauriv2Runtime: read('apps/tauriv2/runtime/index.js'),
    tauriv2Bindings: read('packages/host/tauriv2/src/bindings.rs'),
    gpuikitRuntime: read('apps/gpuikit/runtime/index.js'),
    gpuikitBindings: read('packages/host/gpuikit/src/platform/darwin/bindings.rs'),
    wailsv3Runtime: read('apps/wailsv3/runtime/index.js'),
    wailsv3HostSources: wailsv3Sources,
    workbenchHostCalls,
    exemptions,
    tauriv2EndpointSource: read('packages/host/rust/src/endpoint.rs'),
    wailsv3EndpointSource: read('packages/host/go/src/endpoint.go'),
    wailsv3DiagnosticsSource: read('packages/host/go/src/diagnostics.go'),
    hostContractSpec: read('docs/spec/host-contract.md'),
    tauriv2MenuSource: read('packages/host/rust/src/menu.rs'),
    wailsv3MenuSource: read('packages/host/go/src/menu.go'),
    hostsSpec: read('docs/spec/hosts.md'),
    endpointSpec: read('docs/spec/endpoint.md'),
    tauriv2DeclarationSource: read('packages/host/rust/src/workbench.json'),
    wailsv3DeclarationSource: read('packages/host/go/src/workbench.json'),
    workbenchDeclarationSource: read('packages/workbench/workbench.json'),
    tauriv2PlatformSource: read('packages/host/rust/src/platform/platform.rs'),
    wailsv3PlatformSource: read('packages/host/go/src/platform/platform.go'),
    tauriv2ProductSources: hostProductSources(join(ROOT, 'packages/host/rust/src'), '.rs'),
    wailsv3ProductSources: hostProductSources(join(ROOT, 'packages/host/go/src'), '.go'),
    // The Rust language host library serves the Tauri and the gpuikit framework adapters, as the Go library serves Wails and mygo.
    tauriv2ApplicationSources: {
      ...applicationSources('packages/host/tauriv2/src', '.rs'), ...applicationSources('apps/tauriv2/src', '.rs'),
      ...applicationSources('packages/host/gpuikit/src', '.rs'), ...applicationSources('apps/gpuikit/src', '.rs'),
    },
    goApplicationSources: {
      ...applicationSources('packages/host/wailsv3/src', '.go'), ...applicationSources('apps/wailsv3/src', '.go'),
      ...applicationSources('packages/host/mygo/src', '.go'), ...applicationSources('apps/mygo/src', '.go'),
    },
    tauriv2Crate: libraryCrate(read('packages/host/rust/Cargo.toml'), 'packages/host/rust/Cargo.toml'),
    tauriv2PortSource: read('packages/host/rust/src/framework.rs'),
    wailsv3PortSource: read('packages/host/go/src/framework.go'),
    tauriv2AdapterCrate: ((crate) => ({ ...crate, root: `packages/host/tauriv2/src/${crate.root}` }))(
      libraryCrate(read('packages/host/tauriv2/Cargo.toml'), 'packages/host/tauriv2/Cargo.toml')),
    gpuikitAdapterCrate: ((crate) => ({ ...crate, root: `packages/host/gpuikit/src/${crate.root}` }))(
      libraryCrate(read('packages/host/gpuikit/Cargo.toml'), 'packages/host/gpuikit/Cargo.toml')),
  });
  // The window checks run only locally, so this check reads their applications from the module that declares them.
  const { APP_NAMES } = await import('../packages/window-check/app.mjs');
  failures.push(...auditWindowCheckApplications(APP_NAMES, repositoryWorkbenches(ROOT)));
  failures.push(...auditWorkbenchViewCalls(
    workbenchViewRoutes(repositoryWorkbenches(ROOT), (dir, language) => repositoryViewRouter(ROOT, dir, language), read),
    specViewCalls(read(VIEW_CALLS_SPEC)), exemptions));
  for (const failure of failures) console.error(`FAIL: ${failure}`);
  if (failures.length > 0) {
    console.error(`host parity: ${failures.length} difference(s)`);
    process.exit(1);
  }
  console.log('Host parity passed: host.call names, handler wiring, endpoint method sets, the diagnostic builds table, menu tables, global keys and the methods of the framework ports are equal, every platform method has a caller, the window checks cover every application of the workbench implementations table, and each workbench routes each view call or lists it');
}
