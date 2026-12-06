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
import { readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { auditExposure, sourceFiles } from "../packages/plugin-api/exposure-check.js";
import { urlPath } from "./url-path.mjs";
import { HOSTS_SPEC, repositoryWorkbenches } from "./workbench-implementations.mjs";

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
// the test data of the Go workbench, of which F1798-4-1 moves the two files of the page workbench to docs/spec/cases.
const OTHER_COPIES = Object.freeze([
  { source: "packages/workbench/workbench.json", copy: "packages/host/go/src/workbench.json" },
  { source: "packages/workbench/workbench.json", copy: "packages/host/rust/src/workbench.json" },
  { source: "packages/plugin-api/contract/contributions.json", copy: "packages/workbench-mygo/tests/testdata/contributions.json" },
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
  { pattern: /\.Command\(\s*"([^"]+)"/g, kinds: [["commands", "command"]] },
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

/**
 * Names each status and command that exposes declares and that no Go source of the workbench package where and no view bridge source
 * registers (rule 2).
 */
export function auditGoRegistrations(where, exposes, sources, bridges = []) {
  const errors = [];
  for (const [kind, label] of [["status", "status"], ["commands", "command"]]) {
    const names = new Set();
    for (const { text } of sources) for (const match of text.matchAll(WORKBENCH_REGISTRATIONS[kind])) names.add(match[1]);
    for (const text of bridges) for (const match of text.matchAll(BRIDGE_REGISTRATIONS[kind])) names.add(match[1]);
    for (const { name } of exposes[kind]) {
      if (!names.has(name)) errors.push(`${where}: ${label} ${name} is declared and no Go source registers it`);
    }
  }
  return errors;
}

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

// The reader of each language of the implementations table. Each returns the findings of rules 1 and 2 for one row, and the rules
// that it does not judge for the row.
const READERS = Object.freeze({
  JavaScript: ({ packages }, exposes, bridge) => ({
    errors: auditExposure({
      owner: "core",
      where: packages.join(", "),
      exposes,
      // The frame of a modal is core: the view bridge draws it in the view of a modal and registers its elements there
      // (docs/spec/plugins.md#presentations).
      sources: [...packages.flatMap((dir) => readSources(dir, (name) => /\.(js|html)$/.test(name) && !name.endsWith(".mjs"))),
        ...readSources("packages/plugin-api", (name) => name === "modal-frame.js")],
      // The core document entries are registered by the view bridge in the actual surface document.
      registrations: [bridge],
    }),
    unjudged: [],
  }),
  Go: ({ packages }, exposes, bridge) => ({
    errors: packages.flatMap((dir) => {
      const sources = readSources(`${dir}/src`, (name) => name.endsWith(".go"));
      return [...auditGoNames(exposes, sources), ...auditGoRegistrations(dir, exposes, sources, [bridge])];
    }),
    unjudged: [],
  }),
  // Rule 2 is not judged for a Rust workbench: the workbench registers a part of the declared statuses and commands while F1798-1 is
  // open, and the conformance rules state no exemption for a declared name.
  Rust: ({ packages }, exposes) => ({
    errors: packages.flatMap((dir) => auditRustNames(exposes, readSources(`${dir}/src`, (name) => name.endsWith(".rs")))),
    unjudged: ["rule 2"],
  }),
});

if (process.argv[1]?.endsWith("check-exposure.mjs")) {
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
  const bridge = readFileSync(join(ROOT, "packages/plugin-api/view.js"), "utf8");
  const unjudged = [];
  for (const row of workbenches) {
    const result = READERS[row.language](row, coreExposes, bridge);
    errors.push(...result.errors);
    unjudged.push(...result.unjudged.map((rule) => `${rule} of ${row.name}`));
  }

  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log(`Exposure checks passed: core${unjudged.length ? `; not judged: ${unjudged.join(", ")}` : ""}`);
  }
}
