// The parity facts of a workbench (docs/spec/host-parity.md#parity-facts): one JSON object of one schema for every language, which
// this module assembles from the raw facts of each source that the reader of its language gives from the syntax tree: acorn for
// JavaScript (facts-js.mjs), go/parser for Go (scripts/parity-go.go) and syn for Rust (scripts/rust-syntax --parity). The sources and
// their order follow from the package layout of the language, so a rerun on the same tree gives byte-identical facts.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { javascriptRawFacts } from "./facts-js.mjs";

export const FACTS_SCHEMA = 1;

// The folder of the shared case files.
export const CASES_FOLDER = "docs/spec/cases";

const compare = (left, right) => (left < right ? -1 : left > right ? 1 : 0);
const sortedSet = (items) => [...new Set(items)].sort(compare);

// The layout of the sources of a package of each language: the folders and files of the production sources, of the tests, and the
// file of the view-call router (JavaScript resolves its router from the import of answerViewCall).
const LAYOUTS = Object.freeze({
  JavaScript: {
    production: { folder: "", file: /\.(?:m?js|css|html)$/, skip: /\.test\.m?js$/, skipFolders: ["node_modules", "test", "tests", "dist", "scripts", "platform"] },
    tests: { folder: "test", file: /\.test\.m?js$/, skip: null, skipFolders: ["node_modules", "fixtures"] },
  },
  Go: {
    production: { folder: "src", file: /\.go$/, skip: /_test\.go$/, skipFolders: ["testdata"], flat: true },
    tests: { folder: "", file: /_test\.go$/, skip: null, skipFolders: ["testdata", "node_modules"], folders: ["src", "tests"] },
    router: "src/view_calls.go",
  },
  Rust: {
    production: { folder: "src", file: /\.rs$/, skip: /_test\.rs$/, skipFolders: [] },
    tests: { folder: "", file: /\.rs$/, skip: null, skipFolders: [], folders: ["src", "tests"] },
    router: "src/view_calls.rs",
  },
});

/** The files under folder of the repository at root that rule takes, relative to root, sorted. */
function filesUnder(root, folder, rule) {
  const files = [];
  const visit = (current) => {
    if (!existsSync(join(root, current))) return;
    for (const entry of readdirSync(join(root, current), { withFileTypes: true })) {
      const path = current ? `${current}/${entry.name}` : entry.name;
      if (entry.isDirectory()) {
        if (!rule.flat && !rule.skipFolders.includes(entry.name) && !entry.name.startsWith(".")) visit(path);
      } else if (rule.file.test(entry.name) && !(rule.skip && rule.skip.test(entry.name))) files.push(path);
    }
  };
  visit(folder);
  return files.sort(compare);
}

/**
 * The sources of a workbench of the implementations table, as {file, text, router, test} in sorted order: the production sources of
 * its packages, then its test sources. routerFile is the file of its view-call router, relative to root.
 */
export function workbenchSources(root, { packages, language }, routerFile) {
  const layout = LAYOUTS[language];
  const production = new Set();
  const tests = new Set();
  const at = (...parts) => parts.filter(Boolean).join("/");
  for (const dir of packages) {
    for (const file of filesUnder(root, at(dir, layout.production.folder), layout.production)) production.add(file);
    for (const folder of layout.tests.folders ?? [layout.tests.folder]) {
      for (const file of filesUnder(root, at(dir, folder), layout.tests)) tests.add(file);
    }
  }
  if (routerFile) production.add(routerFile);
  const read = (file) => readFileSync(join(root, file), "utf8");
  return [
    ...[...production].sort(compare).map((file) => ({ file, text: read(file), router: file === routerFile, test: false })),
    ...[...tests].sort(compare).map((file) => ({ file, text: read(file), router: false, test: true })),
  ];
}

/** The file of the view-call router of a Go or Rust package, relative to root, or null. */
export function nativeRouter(root, dir, language) {
  const file = LAYOUTS[language].router;
  return file && existsSync(join(root, dir, file)) ? `${dir}/${file}` : null;
}

/**
 * The raw facts of the sources of a language, one object for each source in its order. The Go and the Rust reader run as the tools of
 * the repository (go run, cargo run); run(command, args, input) runs one and returns its standard output.
 */
export function rawFacts(language, sources, run = runTool) {
  if (language === "JavaScript") return sources.map(javascriptRawFacts);
  const output = language === "Go"
    ? run("go", ["run", "scripts/parity-go.go"], JSON.stringify(sources))
    : run(process.env.CARGO ?? "cargo", ["run", "-q", "--locked", "-p", "soksak-rust-syntax", "--", "--parity"], JSON.stringify(sources));
  const facts = JSON.parse(output);
  if (!Array.isArray(facts) || facts.length !== sources.length) throw new Error(`the ${language} parity reader gave ${facts.length} results for ${sources.length} sources`);
  return facts;
}

const ROOT_OF_TOOLS = new URL("../../", import.meta.url);

/**
 * Runs a tool of the repository at the root of the repository with input on its standard input and returns its standard output. The
 * input is a file under target/parity-input that the tool reads to its end: a pipe that node writes during spawnSync can stall on
 * macOS while the tool waits for the rest, which held go run scripts/parity-go.go with the build lock for 38 minutes.
 */
export function runTool(command, args, input) {
  const folder = fileURLToPath(new URL("target/parity-input/", ROOT_OF_TOOLS));
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `${process.pid}-${createHash("sha256").update(input).digest("hex").slice(0, 16)}.json`);
  writeFileSync(file, input);
  const stdin = openSync(file, "r");
  try {
    return execFileSync(command, args, { cwd: ROOT_OF_TOOLS, encoding: "utf8", maxBuffer: 1 << 29, stdio: [stdin, "pipe", "inherit"] });
  } finally {
    closeSync(stdin);
    rmSync(file, { force: true });
  }
}

/** The generated block that holds each line of a text: a line with `generated:begin <name>` opens a block and `generated:end` ends it. */
export function generatedBlocks(text) {
  const blocks = [];
  let open = null;
  text.split("\n").forEach((line, index) => {
    const begin = /generated:begin ([A-Za-z0-9_.-]+)/.exec(line);
    if (begin) open = { name: begin[1], from: index + 1 };
    else if (open && /generated:end\b/.test(line)) {
      blocks.push({ ...open, to: index + 1 });
      open = null;
    }
  });
  return (line) => blocks.find(({ from, to }) => line > from && line < to)?.name ?? null;
}

// The text files that rule 2 of workbench conformance reads in a package: every source, test, fixture, declaration and document.
const TEXT_FILE = /\.(?:m?js|ts|css|html|go|rs|json|toml|md|txt|svg)$/;
const NOT_READ = new Set(["node_modules", "target", "dist", ".git"]);

/**
 * The mentions of other workbenches in the files of each workbench (rule 2 of workbench conformance): a package path of another row,
 * the folder name of such a package when it is not a bare word (workbench-<name>), and the words `<name> workbench` of another row,
 * as `<file> <other workbench>` with the workbench, for each file of the packages of the row in sorted order.
 */
export function workbenchMentions(root, workbenches) {
  const mentions = [];
  for (const row of workbenches) {
    const patterns = workbenches.filter((other) => other !== row).map((other) => ({
      other: other.name,
      pattern: new RegExp(`(?<![\\w-])(?:${[
        ...other.packages.flatMap((dir) => [dir, ...(dir.split("/").pop().includes("-") ? [dir.split("/").pop()] : [])]),
        `${other.name} workbench`,
      ].map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})(?![\\w-])`, "i"),
    }));
    const files = [];
    const visit = (folder) => {
      if (!existsSync(join(root, folder))) return;
      for (const entry of readdirSync(join(root, folder), { withFileTypes: true })) {
        const path = `${folder}/${entry.name}`;
        if (entry.isDirectory()) {
          if (!NOT_READ.has(entry.name)) visit(path);
        } else if (TEXT_FILE.test(entry.name)) files.push(path);
      }
    };
    for (const dir of row.packages) visit(dir);
    for (const file of files.sort(compare)) {
      const text = readFileSync(join(root, file), "utf8");
      for (const { other, pattern } of patterns) if (pattern.test(text)) mentions.push({ workbench: row.name, id: `${file} ${other}` });
    }
  }
  return mentions;
}

/** The case files of the repository at root: the names of the JSON files of docs/spec/cases, sorted. */
export function caseFiles(root) {
  if (!existsSync(join(root, CASES_FOLDER))) return [];
  return readdirSync(join(root, CASES_FOLDER)).filter((name) => name.endsWith(".json")).sort(compare);
}

/**
 * The facts of a workbench from the raw facts of its sources: the hash of each source, the view calls that its router routes and
 * refuses, the window events, the requests and the plugin.json members that it reads, the functions of its component files with a
 * listener outside a binder element, its drawing sites with the generated block that holds each, and the case files that each test
 * file names with the contract rows that it declares. A source that its reader refused is an error that names the source.
 */
export function workbenchFacts({ packages }, sources, raw, cases = []) {
  const facts = {
    schema: FACTS_SCHEMA,
    packages: [...packages],
    sources: {},
    viewCalls: { routed: [], refused: [] },
    events: { host: [], sidecar: [] },
    requests: [],
    members: [],
    listeners: [],
    drawing: [],
    caseReads: [],
  };
  const counts = new Map();
  const caseNames = new Map(cases.map((name) => [name, name]));
  sources.forEach((source, index) => {
    const result = raw[index];
    if (result.file !== source.file) throw new Error(`the parity reader answered ${result.file} for ${source.file}`);
    if (result.error) throw new Error(`${source.file}: the parity reader refused the source: ${result.error}`);
    facts.sources[source.file] = createHash("sha256").update(source.text).digest("hex");
    if (source.test) {
      const read = sortedSet(result.strings.map((value) => caseNames.get(basename(value))).filter(Boolean));
      for (const file of read) facts.caseReads.push({ test: source.file, file, contracts: sortedSet(result.contracts) });
      return;
    }
    facts.viewCalls.routed.push(...result.routed);
    facts.viewCalls.refused.push(...result.refused);
    facts.events.host.push(...result.hostEvents);
    facts.events.sidecar.push(...result.sidecarEvents);
    facts.requests.push(...result.requests);
    facts.members.push(...result.members);
    const name = basename(source.file);
    if (/^components[a-z_]*\.rs$/.test(name)) facts.listeners.push(...result.listeners.map(({ where }) => `${name} ${where}`));
    const generated = generatedBlocks(source.text);
    for (const { where, call, line } of [...result.drawing].sort((left, right) => left.line - right.line)) {
      const id = `${source.file} ${where} ${call}`;
      const count = (counts.get(id) ?? 0) + 1;
      counts.set(id, count);
      facts.drawing.push({ id: count === 1 ? id : `${id} #${count}`, generated: generated(line) });
    }
  });
  return sortFacts(facts);
}

/** The facts with every list as a sorted set and the sources, the drawing sites and the case reads in sorted order. */
export function sortFacts(facts) {
  return {
    schema: facts.schema,
    packages: [...facts.packages],
    sources: Object.fromEntries(Object.entries(facts.sources).sort(([left], [right]) => compare(left, right))),
    viewCalls: { routed: sortedSet(facts.viewCalls.routed), refused: sortedSet(facts.viewCalls.refused) },
    events: { host: sortedSet(facts.events.host), sidecar: sortedSet(facts.events.sidecar) },
    requests: sortedSet(facts.requests),
    members: sortedSet(facts.members),
    listeners: sortedSet(facts.listeners),
    drawing: [...facts.drawing].sort((left, right) => compare(left.id, right.id)),
    caseReads: [...facts.caseReads].sort((left, right) => compare(`${left.test} ${left.file}`, `${right.test} ${right.file}`)),
  };
}

/** The text of facts: JSON with two spaces and a final newline. */
export const factsText = (facts) => `${JSON.stringify(sortFacts(facts), null, 2)}\n`;
