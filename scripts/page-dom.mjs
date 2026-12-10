// The elements of the recorded page cases (F1987-27.90). A case of docs/spec/cases/page-wire records the calls between the page and its
// host and holds no element: the page draws while a test of packages/workbench/test plays the case in jsdom, and jsdom loads no
// stylesheet. So this module runs each of those tests with a module in the place of jsdom that reads every element
// that stands in a document when the page could draw it: the classes it carries, for the classes that no element ever carries, and the
// selectors of the stylesheets it matches, for scripts/style-oracle.mjs to cascade. A rule the page adopts as a constructed stylesheet
// stays out: jsdom adopts none.
//   node scripts/loose-rules.mjs --record   runs the tests and writes the record that --report and --apply read.
import { spawn } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { engaged, hasState, keysOf, pseudoOf, restful, tokensOf, withoutPseudo } from "./style-oracle.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
export const PAGE_DIR = "packages/workbench";
/** The module that stands in the place of jsdom for a test under the capture; scripts/page-dom.mjs writes it at its load. */
const SHIM = new URL(`${import.meta.url}?shim=jsdom`);
/** The selector table and the output a child reads: the preload is this module with SOK_PAGE_DOM set to that file. */
export const PAGE_DOM_INPUT = "SOK_PAGE_DOM";

/**
 * The files of the folder and of the folders below it, outside node_modules and behind no symbolic link: a link of a package manager
 * there leads into a cycle. Each path stands from the repository root.
 */
export function filesOf(dir, root) {
  const out = [];
  for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
    const path = `${dir}/${entry.name}`;
    if (entry.isDirectory() && entry.name !== "node_modules") out.push(...filesOf(path, root));
    else if (entry.isFile()) out.push(path);
  }
  return out;
}

/** The tests that play a recorded page case: each test file of the workbench that selects one. */
export function pageCaseTests(root = ROOT) {
  return filesOf(`${PAGE_DIR}/test`, root)
    .filter((path) => path.endsWith(".test.mjs") && /selectPageWire\(/.test(readFileSync(join(root, path), "utf8")))
    .sort();
}

/**
 * The selectors a record reads, each once: {id, text, keys, rest, on, pseudo}. rest is the selector as the page matches it in the
 * rest state, where no element is hovered, active or focused, and on the selector in the engaged state, where every element is; a
 * selector that names no state is the same in both. A selector of a pseudo element matches its originating element, under the name
 * of its pseudo element. keys is what an element must carry for the selector to match it.
 */
export function selectorTable(texts) {
  return [...new Set(texts)].map((text, id) => {
    const pseudo = pseudoOf(text);
    const state = hasState(text);
    const bare = pseudo === null ? text : withoutPseudo(text);
    return { id, text, keys: keysOf(text), pseudo, rest: state ? restful(bare) : bare, on: state ? engaged(bare) : null };
  });
}

/**
 * The candidates of an element: the ids of the selectors keyed by a token it carries and the ids of the selectors that every element
 * candidates, as {index, all}.
 */
export function indexSelectors(table) {
  const index = new Map();
  const all = new Set();
  for (const { id, keys } of table) {
    if (keys.length === 0) all.add(id);
    for (const key of keys) {
      if (!index.has(key)) index.set(key, new Set());
      index.get(key).add(id);
    }
  }
  return { index, all };
}

/** The attributes whose value a selector of the page reads; the others name the element only. */
const VALUED = /^(?:data-[\w-]+|aria-[\w-]+|hidden|disabled|open|role|type|title|draggable|contenteditable)$/;
/** The attributes that place an element or name it for a test, which no selector of the page reads by value. */
const NAMING = new Set(["style", "id", "class"]);

/**
 * The name of an element for a record: its type, its classes, its attributes and the names of the properties of its style attribute,
 * under those of its ancestors, so two elements that the page draws alike have one name. The values of the attributes that a
 * selector reads stand in the name; of the others only the presence.
 */
export function elementKey(element, depth = 12) {
  const parts = [];
  for (let at = element; at !== null && at.nodeType === 1 && parts.length < depth; at = at.parentElement) {
    let text = at.localName;
    for (const name of [...at.classList].sort()) text += `.${name}`;
    const attrs = at.getAttributeNames().filter((name) => !NAMING.has(name)).sort();
    const read = attrs.filter((name) => VALUED.test(name)).map((name) => `${name}="${at.getAttribute(name)}"`);
    const held = attrs.filter((name) => !VALUED.test(name)).map((name) => `[${name}]`);
    if (read.length + held.length > 0) text += `[${[...read, ...held].join(" ")}]`;
    const inline = (at.getAttribute("style") ?? "").split(";").map((declaration) => declaration.split(":")[0].trim()).filter(Boolean).sort();
    if (inline.length > 0) text += `{${inline.join(",")}}`;
    parts.push(text);
  }
  return parts.join(" < ");
}

/**
 * The sets of selectors that an element matches: {rest: [id], on: [id], "<state> <pseudo element>": [id]}; a set that is empty is
 * left out. unsupported collects each selector jsdom cannot match.
 */
export function matchesOf(element, table, { index, all }, unsupported = new Set()) {
  const out = {};
  const candidates = new Set(all);
  for (const token of tokensOf(element)) for (const id of index.get(token) ?? []) candidates.add(id);
  for (const id of candidates) {
    const entry = table[id];
    for (const [state, selector] of [["rest", entry.rest], ["on", entry.on]]) {
      if (selector === null) continue;
      let matched = false;
      try {
        matched = element.matches(selector);
      } catch {
        unsupported.add(entry.text);
        continue;
      }
      if (!matched) continue;
      const name = entry.pseudo === null ? state : `${state} ${entry.pseudo}`;
      (out[name] ??= []).push(id);
    }
  }
  return out;
}

// ---- the capture of a child ------------------------------------------------------------------------------------------------------------

/** The documents under watch of this process: {dirty, timer}. */
const watched = [];
let TABLE = null;
let INDEX = null;
const record = { classes: new Set(), contexts: new Map(), unsupported: new Set(), documents: 0 };
const keys = new WeakMap();

/** Reads an element and each of its ancestors: the classes it carries and the selectors it matches. */
function read(element) {
  for (const name of element.classList) record.classes.add(name);
  const sets = matchesOf(element, TABLE, INDEX, record.unsupported);
  if (Object.keys(sets).length === 0) return;
  let key = keys.get(element);
  if (key === undefined) keys.set(element, (key = elementKey(element)));
  const text = JSON.stringify(sets);
  if (!record.contexts.has(`${key}\u0000${text}`)) record.contexts.set(`${key}\u0000${text}`, [key, sets]);
}

/** Reads the elements a change touched: those that stand in a document, and the ancestors a change below can reach through :has(). */
function flush(entry) {
  entry.timer = null;
  const affected = new Set();
  for (const element of entry.dirty) {
    // An element that left the document before the page could draw it was never drawn.
    if (!element.isConnected) continue;
    for (let at = element; at !== null && at.nodeType === 1; at = at.parentElement) affected.add(at);
  }
  entry.dirty.clear();
  for (const element of affected) read(element);
}

/** Watches the document of a window: each element that stands in it when a task ends is read once per change. */
export function watch(window) {
  const entry = { dirty: new Set(), timer: null };
  watched.push(entry);
  record.documents += 1;
  const dirty = (element, below = false) => {
    keys.delete(element);
    // The classes of an element count from its creation, also when it leaves the document before the page could draw it.
    if (element.nodeType === 1) for (const name of element.classList) record.classes.add(name);
    entry.dirty.add(element);
    // The elements below an element whose attribute changed: a descendant selector names the ancestor.
    if (below && element.nodeType === 1) for (const each of element.querySelectorAll("*")) entry.dirty.add(each);
  };
  const schedule = () => {
    if (entry.timer === null) entry.timer = setTimeout(() => flush(entry), 0);
  };
  const observer = new window.MutationObserver((records) => {
    for (const each of records) {
      if (each.type === "childList") {
        for (const node of each.addedNodes) {
          if (node.nodeType !== 1) continue;
          dirty(node);
          for (const element of node.querySelectorAll("*")) dirty(element);
        }
        // A child that comes or goes moves the ones after it: the children of the holder and the holder itself, which :has() reads.
        if (each.target.nodeType === 1) {
          dirty(each.target);
          for (const child of each.target.children) dirty(child);
        }
      } else if (each.type === "attributes") {
        dirty(each.target, true);
        // A sibling combinator names the element before: the elements after this one match by it.
        for (let next = each.target.nextElementSibling; next !== null; next = next.nextElementSibling) dirty(next);
      } else if (each.type === "characterData" && each.target.parentElement !== null) dirty(each.target.parentElement);
    }
    schedule();
  });
  observer.observe(window.document, { subtree: true, childList: true, attributes: true, characterData: true });
  for (const element of window.document.querySelectorAll("*")) dirty(element);
  schedule();
}

/** The record of this process as JSON, written to the file of the variable of the environment SOK_PAGE_DOM_OUT. */
export function writeRecord() {
  for (const each of watched) {
    if (each.timer === null) continue;
    try {
      flush(each);
    } catch {
      // A document of a window that the test closed reads no more; what it held was read before.
    }
  }
  writeFileSync(process.env.SOK_PAGE_DOM_OUT, JSON.stringify({
    classes: [...record.classes].sort(),
    contexts: [...record.contexts.values()],
    unsupported: [...record.unsupported].sort(),
    documents: record.documents,
  }));
}

// The preload of a child: this module imported before the test, with the input file named.
if (process.env[PAGE_DOM_INPUT] !== undefined) {
  const { registerHooks } = await import("node:module");
  const input = JSON.parse(readFileSync(process.env[PAGE_DOM_INPUT], "utf8"));
  TABLE = selectorTable(input.selectors);
  INDEX = indexSelectors(TABLE);
  // The source of the module that stands in the place of jsdom for a test: jsdom under its JSDOM watched, and its other exports.
  const shim = (real) => [
    `import { JSDOM as Document } from ${JSON.stringify(real)};`,
    `export * from ${JSON.stringify(real)};`,
    `import { watch } from ${JSON.stringify(import.meta.url)};`,
    "export function JSDOM(...args) {",
    "  const dom = new Document(...args);",
    "  watch(dom.window);",
    "  return dom;",
    "}",
    "JSDOM.prototype = Document.prototype;",
    "Object.setPrototypeOf(JSDOM, Document);",
    "",
  ].join("\n");
  // The URL of jsdom as the test resolves it: a package of packages/workbench, which scripts/ cannot reach.
  let real = null;
  registerHooks({
    resolve(specifier, context, nextResolve) {
      // The import of jsdom of a test loads the module of the capture in its place.
      if (specifier !== "jsdom" || context.parentURL === SHIM.href) return nextResolve(specifier, context);
      // jsdom is a package of packages/workbench: a test of another folder, as a fixture, reaches it from there.
      real ??= nextResolve(specifier, { ...context, parentURL: pathToFileURL(join(ROOT, PAGE_DIR, "package.json")).href }).url;
      return { url: SHIM.href, format: "module", shortCircuit: true };
    },
    load(url, context, nextLoad) {
      if (url !== SHIM.href) return nextLoad(url, context);
      return { format: "module", source: shim(real), shortCircuit: true };
    },
  });
  process.on("exit", writeRecord);
}

// ---- the runs of the tests --------------------------------------------------------------------------------------------------------------

/** Runs one test file under the capture and reads its record; {record, code, tail} where code is the exit code of the test. */
function runTest(file, input, out, cwd) {
  return new Promise((resolve) => {
    // The marks of the test runner that runs this module, when it runs under one, reach no test of its own.
    const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^NODE_TEST_/.test(name)));
    Object.assign(env, { [PAGE_DOM_INPUT]: input, SOK_PAGE_DOM_OUT: out });
    const child = spawn(process.execPath, ["--import", pathToFileURL(fileURLToPath(import.meta.url)).href, "--experimental-test-module-mocks", file], { cwd, env, stdio: ["ignore", "pipe", "pipe"] });
    let tail = "";
    const keep = (chunk) => {
      tail = `${tail}${chunk}`.slice(-4000);
    };
    child.stdout.on("data", keep);
    child.stderr.on("data", keep);
    const timer = setTimeout(() => child.kill("SIGKILL"), 180_000);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      let captured = null;
      try {
        captured = JSON.parse(readFileSync(out, "utf8"));
      } catch {
        // A test that ends before it writes its record left none.
      }
      resolve({ record: captured, code, signal, tail });
    });
  });
}

/** Runs promises at most count at a time, in order. */
async function pooled(items, count, run) {
  const out = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(count, items.length) }, async () => {
    for (let at = next; at < items.length; at = next) {
      next += 1;
      out[at] = await run(items[at], at);
    }
  }));
  return out;
}

/**
 * The elements of the recorded page cases: runs each test that plays one, under the capture, and merges their records.
 * {selectors, tests?, out, concurrency?} names the selector texts every state of the stylesheets holds, the tests to run (the tests
 * that play a case by default, each a path from the repository root or an absolute one), the folder of the files of the run and how
 * many tests run at once. Returns {classes, contexts,
 * unsupported, documents, tests, failed}: contexts are [name, sets] in the order first read; failed names each test whose process
 * ended otherwise than with the code 0 and each test that wrote no record.
 */
export async function capturePageDom({ selectors, tests = pageCaseTests(), out = join(ROOT, "build/loose-rules/page-dom"), concurrency = 4 }) {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const input = join(out, "input.json");
  writeFileSync(input, JSON.stringify({ selectors, out: join(out, "record.json") }));
  const cwd = join(ROOT, PAGE_DIR);
  // Each test runs from the folder of its package, as its own test script runs it: a path from the repository root or an absolute one.
  const runs = await pooled(tests, concurrency, async (file, at) => ({ file, ...await runTest(isAbsolute(file) ? file : join(ROOT, file), input, join(out, `${at}.json`), cwd) }));
  const merged = { classes: new Set(), contexts: new Map(), unsupported: new Set(), documents: 0, tests: tests.length, failed: [] };
  for (const { file, record: each, code, signal, tail } of runs) {
    if (each === null || (code !== 0 && signal === null)) merged.failed.push({ file, code, signal, tail });
    if (each === null) continue;
    for (const name of each.classes) merged.classes.add(name);
    for (const [key, sets] of each.contexts) if (!merged.contexts.has(key)) merged.contexts.set(key, [key, sets]);
    for (const name of each.unsupported ?? []) merged.unsupported.add(name);
    merged.documents += each.documents ?? 0;
  }
  rmSync(out, { recursive: true, force: true });
  return { ...merged, classes: [...merged.classes].sort(), contexts: [...merged.contexts.values()], unsupported: [...merged.unsupported].sort() };
}
