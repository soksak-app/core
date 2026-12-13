// Checks that the names of exposed entries match their declarations.
//
// Rules (AGENTS.md, docs/spec/exposure.md):
//   1. Every exposed name written in the sources (names in quotes, data-expose, data-command, bindings and runs)
//      is declared.
//   2. Every declared status and command is registered, and every declared element name is written as a value attached to an element.
// Whether an interactive element has a command and an element name is judged by the audit of the running workbench (core.workbench.audit,
// unbound of core.surface.document). It is not guessed from the shape of the source.
// Checks the workbenches (core) of the workbench implementations table (docs/spec/hosts.md#workbench-implementations), each with the
// reader of its language, so it names no workbench (docs/spec/host-parity.md#workbench-conformance). The rules of a web module are in
// exposure-check.js of plugin-api, and the listed core check of the registry runs that module on each plugin release.
// It also holds the copies of the workbench declarations equal to their source.
// --write rewrites core-exposure.json of plugin-api and the copies from the workbench declarations.
//
//   node scripts/check-exposure.mjs [--write]
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { auditExposure, sourceFiles } from "../packages/plugin-api/exposure-check.js";
import { urlPath } from "./url-path.mjs";
import { auditExemptions, repositoryExemptions } from "./workbench-exemptions.mjs";
import { HOSTS_SPEC, repositoryWorkbenches } from "./workbench-implementations.mjs";
import { isProgram } from "./program.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
const WORKBENCH = join(ROOT, "packages/workbench");
// A plugin repository reads the names of the core declarations from this file of plugin-api. It is created from the workbench declarations.
const CORE_EXPOSURE = join(ROOT, "packages/plugin-api/core-exposure.json");

// The workbench declarations. Their source is the package of the workbench row that holds them, and each other row of the workbench
// implementations table holds a byte-equal copy in src/ of each of its packages, because a Go embed and a Rust crate package read
// only files inside their package (docs/spec/host-parity.md#workbench-conformance, rules 1 and 6).
export const WORKBENCH_DECLARATIONS = Object.freeze(["exposure.json", "shortcuts.json", "workbench.json"]);
const DECLARATION_SOURCE = "packages/workbench";

// The copies that are no declaration copy of a workbench row: the tokens of workbench.json that each language host library reads, and
// the test data of the Go and Rust workbenches, of which F1798-4-1 moves the two files of the page workbench to docs/spec/cases.
const OTHER_COPIES = Object.freeze([
  { source: "packages/workbench/workbench.json", copy: "packages/host/go/src/workbench.json" },
  { source: "packages/workbench/workbench.json", copy: "packages/host/rust/src/workbench.json" },
  { source: "packages/plugin-api/contract/contributions.json", copy: "packages/workbench-mygo/tests/testdata/contributions.json" },
  { source: "packages/plugin-api/contract/contributions.json", copy: "packages/workbench-gpuikit/tests/testdata/contributions.json" },
  { source: "packages/workbench/test/settings-search-cases.json", copy: "packages/workbench-mygo/tests/testdata/settings-search-cases.json" },
  { source: "packages/workbench/test/fixtures/plugin-host-answer.json", copy: "packages/workbench-mygo/tests/testdata/plugin-host-answer.json" },
]);

/**
 * The copies of the declarations of another package, each held by the package that reads it: the copies that are no workbench
 * declaration, and the copy of each workbench declaration in src/ of each package of each row of the implementations table that does
 * not hold the source. A JavaScript row reads the declarations as modules of the source package, so a JavaScript row without it is an
 * error that names the table.
 */
export function declarationCopies(workbenches) {
  const copies = [...OTHER_COPIES];
  for (const { name, packages, language } of workbenches) {
    if (packages.includes(DECLARATION_SOURCE)) continue;
    if (language === "JavaScript") {
      throw new Error(`${HOSTS_SPEC}: the JavaScript workbench ${name} does not hold ${DECLARATION_SOURCE}, whose declarations a JavaScript package imports`);
    }
    for (const dir of packages) {
      for (const file of WORKBENCH_DECLARATIONS) copies.push({ source: `${DECLARATION_SOURCE}/${file}`, copy: `${dir}/src/${file}` });
    }
  }
  return copies;
}

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));

/** The status and command names of the workbench declarations. It is the content of core-exposure.json of plugin-api. */
export function coreExposureNames(exposes) {
  return {
    status: (exposes.status ?? []).map((e) => e.name),
    commands: (exposes.commands ?? []).map((e) => e.name),
  };
}

/** Names each copy whose bytes differ from its source. */
export function auditDeclarationCopies(copies, read) {
  return copies
    .filter(({ source, copy }) => read(copy) !== read(source))
    .map(({ source, copy }) => `${copy} differs from ${source}; run node scripts/check-exposure.mjs --write`);
}

// Lists the keys that repeat in one object of a JSON text, with the path of that object. JSON.parse cannot report them: it keeps the
// last value of a repeated key and no reviver sees the first one, so a duplicate would be dropped without an error. No maintained parser
// is a dependency of this repository, so the keys are read from the tokens of the text, after JSON.parse has validated it.
export function repeatedKeys(text) {
  JSON.parse(text);
  const found = [];
  const frames = [];
  let expectKey = false;
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (c === '"') {
      let j = i + 1;
      while (text[j] !== '"') j += text[j] === "\\" ? 2 : 1;
      const frame = frames.at(-1);
      if (frame?.kind === "object" && expectKey) {
        const key = JSON.parse(text.slice(i, j + 1));
        if (frame.keys.has(key)) found.push({ path: frame.path, key });
        frame.keys.add(key);
        frame.key = key;
        expectKey = false;
      }
      i = j;
    } else if (c === "{" || c === "[") {
      const parent = frames.at(-1);
      const path = !parent ? "" : parent.kind === "object" ? `${parent.path}/${parent.key}` : `${parent.path}/${parent.index}`;
      frames.push({ kind: c === "{" ? "object" : "array", path, keys: new Set(), key: "", index: 0 });
      expectKey = c === "{";
    } else if (c === "}" || c === "]") {
      frames.pop();
      expectKey = false;
    } else if (c === ",") {
      const frame = frames.at(-1);
      if (frame.kind === "object") expectKey = true;
      else frame.index += 1;
    } else if (c === ":") {
      expectKey = false;
    }
  }
  return found;
}

/** Names each repeated key of the files, with the file, the path of its object and the key. A text that is not JSON is named too. */
export function auditDuplicateKeys(files) {
  return files.flatMap(({ path, text }) => {
    try {
      return repeatedKeys(text).map(({ path: where, key }) => `${path}: ${where || "/"} repeats the key ${JSON.stringify(key)}`);
    } catch (error) {
      return [`${path}: is not valid JSON: ${error.message}`];
    }
  });
}

// The registrations and the bindings of the Go sources of a workbench, with the kind of each quoted name.
const WORKBENCH_NAME_USES = [
  { pattern: /\.Status\(\s*"([^"]+)"/g, kinds: [["status", "status"]] },
  // exec.Command runs a process of the system, which names a program and no command of the workbench.
  { pattern: /(?<!\bexec)\.Command\(\s*"([^"]+)"/g, kinds: [["commands", "command"]] },
  { pattern: /\.(?:Press|Control)\(\s*\w+,\s*"([^"]+)",\s*"([^"]+)"/g, kinds: [["element", "element name"], ["commands", "command"]] },
];

/** Names each status, command and element name that a Go source of a workbench passes and that exposes does not declare (rule 1). */
export function auditGoNames(exposes, sources) {
  const declared = (kind) => new Set(exposes[kind].map((entry) => entry.name));
  const errors = [];
  for (const { path, text } of sources) {
    text.split("\n").forEach((line, index) => {
      for (const { pattern, kinds } of WORKBENCH_NAME_USES) {
        for (const match of line.matchAll(pattern)) {
          kinds.forEach(([kind, label], position) => {
            const name = match[position + 1];
            if (!declared(kind).has(name)) errors.push(`${path}:${index + 1}: ${label} ${name} is not declared`);
          });
        }
      }
    });
  }
  return errors;
}

// The calls of a Go source of a workbench that register a status or a command. A registration through another call reports its
// name as not registered, so a new function of registration is added here.
const WORKBENCH_REGISTRATIONS = {
  status: /\.Status(?:OnSurface)?\(\s*"([^"]+)"/g,
  commands: /(?:\.Command(?:Later(?:OnSurface)?)?|\b(?:command|later|act|laterAct|laterCommand|windowAct|sectionCommand|change)(?:\[[^\]]*\])?)\(\s*(?:\w+,\s*)?"([^"]+)"/g,
};
// The entries that the view bridge registers in a surface document of a native workbench.
const BRIDGE_REGISTRATIONS = { status: /expose\.status\(\s*"([^"]+)"/g, commands: /expose\.command\(\s*"([^"]+)"/g };

/** The names of each kind that the view bridge sources register. */
function bridgeNames(bridges, kind) {
  const names = new Set();
  for (const text of bridges) for (const match of text.matchAll(BRIDGE_REGISTRATIONS[kind])) names.add(match[1]);
  return names;
}

/**
 * The gaps of rule 2 of a Go workbench: each status and command that exposes declares and that no Go source of the workbench package
 * where and no view bridge source registers, with where.
 */
export function goUnregistered(where, exposes, sources, bridges = []) {
  const gaps = new Map();
  for (const kind of ["status", "commands"]) {
    const names = bridgeNames(bridges, kind);
    for (const { text } of sources) for (const match of text.matchAll(WORKBENCH_REGISTRATIONS[kind])) names.add(match[1]);
    for (const { name } of exposes[kind]) if (!names.has(name)) gaps.set(name, where);
  }
  return gaps;
}

// A name of core that a Rust source matches as an arm of a match or as an alternative of its pattern.
const RUST_ARM = /"(core\.[a-z0-9-]+(?:\.[a-z0-9-]+)*)"(?=\s*(?:=>|\|))|\|\s*"(core\.[a-z0-9-]+(?:\.[a-z0-9-]+)*)"/g;
// The functions of a Rust workbench that read each registered status, read_surface_status for a status that a request reads on a
// surface; every other match on a name of core runs a command.
const RUST_STATUS_READERS = [/^fn read_status\(/m, /^fn read_surface_status\(/m];

/** The body of the function of a Rust source that starts at the match of signature, or an empty text when the source has none. */
function rustFunction(text, signature) {
  const start = text.search(signature);
  if (start < 0) return "";
  const end = text.indexOf("\n}\n", start);
  return text.slice(start, end < 0 ? undefined : end);
}

// A name of core in a row `Variant = "name"` of a command table, which a Rust workbench dispatches through the enum of the table
// (packages/workbench-gpuikit/src/commands.rs).
const RUST_TABLE_ROW = /\b[A-Z][A-Za-z0-9]* = "(core\.[a-z0-9-]+(?:\.[a-z0-9-]+)*)"/g;

const armNames = (text) => new Set([...text.matchAll(RUST_ARM)].map((match) => match[1] ?? match[2]));
const tableNames = (text) => [...text.matchAll(RUST_TABLE_ROW)].map((match) => match[1]);

/**
 * The gaps of rule 2 of a Rust workbench: each status that no arm of read_status or read_surface_status reads, each command that no
 * other arm runs and no row of a command table names, and each element name that no Rust source of the workbench package where
 * writes, unless a view bridge source registers the status or the command, with where.
 */
export function rustUnregistered(where, exposes, sources, bridges = []) {
  const statusReaders = sources.map(({ text }) => RUST_STATUS_READERS.map((signature) => rustFunction(text, signature)).filter(Boolean));
  const registered = {
    status: new Set([...bridgeNames(bridges, "status"), ...statusReaders.flat().flatMap((text) => [...armNames(text)])]),
    commands: new Set([...bridgeNames(bridges, "commands"),
      ...sources.flatMap(({ text }, index) => [...armNames(statusReaders[index].reduce((rest, reader) => rest.replace(reader, ""), text))]),
      ...sources.flatMap(({ text }) => tableNames(text))]),
    element: new Set(sources.flatMap(({ text }) => [...text.matchAll(RUST_CORE_NAME)].map((match) => match[1]))),
  };
  const gaps = new Map();
  for (const kind of ["status", "commands", "element"]) {
    for (const { name } of exposes[kind]) if (!registered[kind].has(name)) gaps.set(name, where);
  }
  return gaps;
}

// The finding of auditExposure for a declared name that a web workbench does not register or carry.
const WEB_GAP = /^(.*): (?:status|command|element) (\S+) is declared but (?:not registered|no element carries it)$/;

// A name of core in a Rust string literal. A Rust workbench passes exposed names through many calls and fields, and the binder refuses
// an undeclared one only when it draws it, so every name of core that a Rust source quotes is an exposed name, as in a web module.
const RUST_CORE_NAME = /"(core\.[a-z0-9-]+(?:\.[a-z0-9-]+)*)"/g;

/** Names each name of core that a Rust source of a workbench quotes and that exposes does not declare as any kind (rule 1). */
export function auditRustNames(exposes, sources) {
  const declared = new Set([...exposes.status, ...exposes.commands, ...exposes.element].map((entry) => entry.name));
  const errors = [];
  for (const { path, text } of sources) {
    text.split("\n").forEach((line, index) => {
      for (const [, name] of line.matchAll(RUST_CORE_NAME)) {
        if (!declared.has(name)) errors.push(`${path}:${index + 1}: ${name} is not declared`);
      }
    });
  }
  return errors;
}

const readSources = (dir, test) => [...sourceFiles(join(ROOT, dir), test)]
  .map((path) => ({ path: relative(ROOT, path), text: readFileSync(path, "utf8") }));

// The reader of each language of the implementations table. Each returns the findings of rule 1 for one row and the gaps of rule 2,
// each declared name that the row does not register, with the place that shows it.
const READERS = Object.freeze({
  JavaScript: ({ packages }, exposes, bridge) => {
    const findings = auditExposure({
      owner: "core",
      where: packages.join(", "),
      exposes,
      // Modal and layer frames are core: the view bridge draws them and registers their elements in view documents.
      sources: [...packages.flatMap((dir) => readSources(dir, (name) => /\.(js|html)$/.test(name) && !name.endsWith(".mjs"))),
        ...readSources("packages/plugin-api", (name) => ["modal-frame.js", "layer-frame.js"].includes(name))],
      // The core document entries are registered by the view bridge in the actual surface document.
      registrations: [bridge],
    });
    const gaps = new Map(findings.map((finding) => finding.match(WEB_GAP)).filter(Boolean).map(([, where, name]) => [name, where]));
    return { errors: findings.filter((finding) => !WEB_GAP.test(finding)), gaps };
  },
  Go: ({ packages }, exposes, bridge) => {
    const read = packages.map((dir) => ({ dir, sources: readSources(`${dir}/src`, (name) => name.endsWith(".go")) }));
    return {
      errors: read.flatMap(({ sources }) => auditGoNames(exposes, sources)),
      gaps: new Map(read.flatMap(({ dir, sources }) => [...goUnregistered(dir, exposes, sources, [bridge])])),
    };
  },
  Rust: ({ packages }, exposes, bridge) => {
    const read = packages.map((dir) => ({ dir, sources: readSources(`${dir}/src`, (name) => name.endsWith(".rs")) }));
    return {
      errors: read.flatMap(({ sources }) => auditRustNames(exposes, sources)),
      gaps: new Map(read.flatMap(({ dir, sources }) => [...rustUnregistered(dir, exposes, sources, [bridge])])),
    };
  },
});

/**
 * The element names of a region tree of docs/spec/regions, which the spec renderer of every workbench draws: each expose, and each part of
 * a kind of parts under its name, as the shown value and the options of a select.
 */
export function regionElements(node, parts) {
  if (Array.isArray(node)) return node.flatMap((item) => regionElements(item, parts));
  if (node === null || typeof node !== "object") return [];
  const own = typeof node.kind === "string" && typeof node.expose === "string"
    // default: a kind without parts draws its own element alone.
    ? [node.expose, ...(parts[node.kind] ?? []).filter((part) => part !== "suggest" || node.suggest !== undefined).map((part) => `${node.expose}.${part}`)] : [];
  return [...own, ...Object.values(node).flatMap((value) => regionElements(value, parts))];
}

/** Adds the element names of the regions, which names holds, to what each reader of readers finds, with a finding for an undeclared one. */
export function withRegions(readers, names, declared) {
  const undeclared = [...new Set(names)].filter((name) => !declared.has(name)).map((name) => `docs/spec/regions: element ${name} is not declared`);
  return Object.fromEntries(Object.entries(readers).map(([language, read]) => [language, (row) => {
    const { errors, gaps } = read(row);
    return { errors: [...errors, ...undeclared], gaps: new Map([...gaps].filter(([name]) => !names.includes(name))) };
  }]));
}

/**
 * The findings of rules 1 and 2 for each row of the implementations table, read through readers: the findings of rule 1, and each
 * gap of rule 2 that the exemptions do not list, with the exemption rules of workbench-exemptions.mjs (rule 5).
 */
export function auditWorkbenchExposure(workbenches, readers, exemptions) {
  return workbenches.flatMap((row) => {
    const { errors, gaps } = readers[row.language](row);
    return [...errors, ...auditExemptions({ workbench: row.name, key: "names", what: "the declared name", gaps, exemptions })];
  });
}

/** The findings of rules 1 and 2 of the exposure check for the workbenches of the repository, with the exemptions that its checklists list. */
export function repositoryWorkbenchExposure() {
  const workbenches = repositoryWorkbenches(ROOT);
  const coreExposes = readJson(join(WORKBENCH, "exposure.json")).exposes;
  const bridge = readFileSync(join(ROOT, "packages/plugin-api/view.js"), "utf8");
  const readers = Object.fromEntries(Object.entries(READERS).map(([language, read]) => [language, (row) => read(row, coreExposes, bridge)]));
  // The table of the parts is read as text: its module imports the page.
  const table = /^export const generatedSpecParts = Object\.freeze\((\{[\s\S]*?\n\})\);/m.exec(readFileSync(join(WORKBENCH, "spec-kinds.js"), "utf8"));
  if (table === null) throw new Error("packages/workbench/spec-kinds.js holds no generatedSpecParts");
  const parts = JSON.parse(table[1].replace(/,(\s*\})/g, "$1"));
  const regions = join(ROOT, "docs/spec/regions");
  const names = readdirSync(regions).flatMap((file) => regionElements(readJson(join(regions, file)), parts));
  return auditWorkbenchExposure(workbenches, withRegions(readers, names, new Set(coreExposes.element.map(({ name }) => name))), repositoryExemptions(ROOT, workbenches));
}

if (isProgram(import.meta.url)) {
  const coreExposes = readJson(join(WORKBENCH, "exposure.json")).exposes;
  const names = `${JSON.stringify(coreExposureNames(coreExposes), null, 2)}\n`;
  const workbenches = repositoryWorkbenches(ROOT);
  const copies = declarationCopies(workbenches);
  const errors = [];
  if (process.argv.includes("--write")) {
    writeFileSync(CORE_EXPOSURE, names);
    for (const { source, copy } of copies) writeFileSync(join(ROOT, copy), readFileSync(join(ROOT, source)));
  }
  if (readFileSync(CORE_EXPOSURE, "utf8") !== names) {
    errors.push("packages/plugin-api/core-exposure.json differs from packages/workbench/exposure.json; run node scripts/check-exposure.mjs --write");
  }
  errors.push(...auditDeclarationCopies(copies, (path) => readFileSync(join(ROOT, path), "utf8")));
  const jsonFiles = [...new Set(copies.flatMap(({ source, copy }) => [source, copy]))].filter((path) => path.endsWith(".json"));
  errors.push(...auditDuplicateKeys(jsonFiles.map((path) => ({ path, text: readFileSync(join(ROOT, path), "utf8") }))));
  errors.push(...repositoryWorkbenchExposure());

  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log("Exposure checks passed: core");
  }
}
