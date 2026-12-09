// Checks that the file structures of the language host libraries, the framework adapters, the command lines and the native
// applications are the same.
//
// .go and .rs files are compared by the path without the extension, and other files are compared by the path as it is.
// A file that exists on only one side passes only when a row of the allowed differences of docs/spec/hosts.md lists it: the rows
// of the table of the pair whose ID starts with the letter of the pair. The pairs are the rows of the language parity table of
// docs/spec/verification.md. The two files of a module of a Go and Rust pair build under the same condition: in every build, in
// diagnostic builds only or in builds without diagnostics only.
//
//   node scripts/check-host-files.mjs
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parse as parseToml } from "smol-toml";
import { currentSystem, mainThreadLayer, nativeSyntaxTree, PlatformOperationNotImplemented } from "./platform/platform.js";
import { HOST_API, hostApiFunctions } from "./host-api-declaration.mjs";
import { readRust } from "./check-components.mjs";
import { tableCells } from "./markdown-table.mjs";
import { hostsOfPackage, parseContractCases, WORKBENCH_HOST_CALL_TESTS } from "./test-hosts.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

// The two tables of the allowed differences: the language table compares the packages of the two languages, and the framework table
// compares the packages of the frameworks. Each names the columns of the left and the right package of its pairs.
export const LANGUAGE_TABLE = { title: "Language table", left: "Go", right: "Rust" };
export const FRAMEWORK_TABLE = { title: "Framework table", left: "Wails", right: "Tauri" };

/**
 * Returns the pairs of the language parity table of the verification specification (docs/spec/verification.md#language-parity):
 * for each row, the left and the right package, the table of the allowed differences with the columns of the two packages, and the
 * letter of the rows of the pair. A missing section or table, another header, an unknown table and a malformed cell are errors.
 */
export function languagePairs(verificationMarkdown) {
  const start = verificationMarkdown.indexOf("## Language parity\n");
  if (start < 0) throw new Error("verification spec has no Language parity section");
  const end = verificationMarkdown.indexOf("\n## ", start + 1);
  const lines = verificationMarkdown.slice(start, end < 0 ? undefined : end).split("\n");
  const first = lines.findIndex((line) => line.startsWith("|"));
  const table = [];
  for (let index = first; first >= 0 && index < lines.length && lines[index].startsWith("|"); index += 1) table.push(lines[index]);
  const header = table.length === 0 ? [] : tableCells(table[0]);
  const expected = ["Left", "Right", "Table", "Columns", "Rows"];
  if (header.join(" | ") !== expected.join(" | ")) {
    throw new Error(`Language parity table has the columns ${header.join(" | ")}, not ${expected.join(" | ")}`);
  }
  const tables = new Map([LANGUAGE_TABLE, FRAMEWORK_TABLE].map((known) => [known.title, known]));
  const pairs = table.slice(2).map((line) => {
    const [leftCell, rightCell, title, columns, letter] = tableCells(line);
    const pathOf = (cell, side) => {
      const match = /^`([^`]+)`$/.exec(cell);
      if (!match) throw new Error(`Language parity row ${leftCell.replaceAll("`", "")} names its ${side} package without one code span: ${cell}`);
      return match[1];
    };
    const left = pathOf(leftCell, "left");
    const right = pathOf(rightCell, "right");
    const known = tables.get(title);
    if (!known) throw new Error(`Language parity row ${left} names the table ${title}, which is neither ${[...tables.keys()].join(" nor ")}`);
    const names = columns.split(",").map((name) => name.trim());
    if (names.length !== 2 || names.some((name) => name === "")) throw new Error(`Language parity row ${left} names the columns ${columns}, not two columns`);
    if (!/^[A-Z]$/.test(letter)) throw new Error(`Language parity row ${left} names the rows ${letter}, not one capital letter`);
    return { left, right, table: { title: known.title, left: names[0], right: names[1] }, letter };
  });
  if (pairs.length === 0) throw new Error("Language parity table has no pair");
  return pairs;
}

const allowed = (path, files) => files.some((key) => key.endsWith("/") ? path.startsWith(key) : path === key);

/**
 * Returns the rows of each table of the allowed differences of the host specification (docs/spec/hosts.md): for each table title, the
 * cells of each row by the column names of the header. A section or a table that is missing, and a row ID that appears twice across
 * the tables, are errors, so a pair cannot rely on a difference that the specification does not state once.
 */
export function allowedDifferenceTables(hostsMarkdown, tables = [LANGUAGE_TABLE, FRAMEWORK_TABLE]) {
  const start = hostsMarkdown.indexOf("## Allowed differences");
  if (start < 0) throw new Error("hosts spec has no Allowed differences section");
  const end = hostsMarkdown.indexOf("\n## ", start + 1);
  const section = hostsMarkdown.slice(start, end < 0 ? undefined : end);
  const result = new Map();
  const seen = new Map();
  for (const table of tables) {
    const heading = section.indexOf(`### ${table.title}\n`);
    if (heading < 0) throw new Error(`hosts spec has no ${table.title} in the Allowed differences section`);
    const next = section.indexOf("\n### ", heading + 1);
    const lines = section.slice(heading, next < 0 ? undefined : next).split("\n").filter((line) => line.startsWith("|"));
    const header = lines.length === 0 ? [] : tableCells(lines[0]);
    const rows = new Map();
    for (const line of lines.slice(2)) {
      const cells = tableCells(line);
      const id = cells[0];
      if (seen.has(id)) throw new Error(`hosts spec row ${id} appears in the ${seen.get(id)} and in the ${table.title}`);
      seen.set(id, table.title);
      rows.set(id, Object.fromEntries(header.map((name, index) => [name, cells[index]])));
    }
    result.set(table.title, rows);
  }
  return result;
}

/**
 * Returns the files that exist on the left package only (left) and on the right package only (right) in the rows of the table of
 * pair whose ID starts with the letter of the pair, or in the rows that pair.rows lists. The column of the left package lists the
 * left files and the column of the right package lists the right files; each file is compared without a .go or .rs extension, and a
 * path that ends with "/" is a directory. A cell of none lists no file, and a cell of content differs states a file that both
 * packages have with a different content, so a row with such a cell lists no file for that pair.
 */
export function allowedFileDifferences(hostsMarkdown, pair) {
  const tables = [LANGUAGE_TABLE, FRAMEWORK_TABLE];
  const rows = allowedDifferenceTables(hostsMarkdown, tables.some((table) => table.title === pair.table.title) ? tables : [...tables, pair.table]).get(pair.table.title);
  const ids = pair.rows ?? [...rows.keys()].filter((id) => id.startsWith(pair.letter));
  const result = { left: [], right: [] };
  for (const id of ids) {
    const row = rows.get(id);
    if (row === undefined) throw new Error(`hosts spec has no allowed difference row ${id} in the ${pair.table.title}`);
    const sides = [["left", pair.table.left], ["right", pair.table.right]];
    for (const [, column] of sides) {
      if (row[column] === undefined) throw new Error(`hosts spec ${pair.table.title} has no column ${column}`);
    }
    if (sides.some(([, column]) => row[column] === "content differs")) continue;
    for (const [side, column] of sides) {
      const cell = row[column];
      if (cell === "none") continue;
      const paths = [...cell.matchAll(/`([^`]+)`/g)].map((match) => match[1].replace(/\.(go|rs)$/, ""));
      if (paths.length === 0) throw new Error(`hosts spec row ${id} lists neither none nor a file in the ${column} cell: ${cell}`);
      result[side].push(...paths);
    }
  }
  return result;
}

export function auditHostPairs(tracked, pairs, hostsMarkdown = readFileSync(`${ROOT}docs/spec/hosts.md`, "utf8")) {
  const errors = [];
  for (const pair of pairs) {
    const only = allowedFileDifferences(hostsMarkdown, pair);
    const left = new Set(tracked
      .filter((path) => path.startsWith(`${pair.left}/`))
      .map((path) => path.slice(pair.left.length + 1).replace(/\.(go|rs)$/, "")));
    const right = new Set(tracked
      .filter((path) => path.startsWith(`${pair.right}/`))
      .map((path) => path.slice(pair.right.length + 1).replace(/\.(go|rs)$/, "")));
    if (left.size === 0) errors.push(`${pair.left}: no files`);
    if (right.size === 0) errors.push(`${pair.right}: no files`);
    for (const path of left) {
      if (!right.has(path) && !allowed(path, only.left)) errors.push(`${pair.left}/${path}: no counterpart in ${pair.right}`);
    }
    for (const path of right) {
      if (!left.has(path) && !allowed(path, only.right)) errors.push(`${pair.right}/${path}: no counterpart in ${pair.left}`);
    }
  }
  return errors;
}

// A module is a .go or .rs file of src/ that is no test file, is not generated and declares a function outside its comments: a Go
// declaration starts a line with func, and a Rust declaration is the word fn before a name whose signature is followed by a body
// ({), not by ; as a trait method without a body is. A Go interface declares its methods without func lines, so a Rust file that
// declares only a trait of methods without a body is no module either, and a default trait method with a body is a function. A ;
// inside the parentheses or brackets of a signature, as in an array type [u8; 4], does not end it. A file whose first line is the
// standard header of generated code of its language, `// Code generated ... DO NOT EDIT.` in Go and `// @generated` in Rust, which
// rustfmt recognizes, is no module, because the check of its generator verifies it and no person edits it.
const MODULE_DECLARATION = {
  go: (code) => /^func\s/m.test(code),
  rust: (code) => [...code.matchAll(/\bfn\s+[A-Za-z_]\w*/g)].some((match) => {
    let depth = 0;
    for (let index = match.index + match[0].length; index < code.length; index += 1) {
      const char = code[index];
      if (char === "(" || char === "[") depth += 1;
      else if (char === ")" || char === "]") depth -= 1;
      else if (depth === 0 && char === "{") return true;
      else if (depth === 0 && char === ";") return false;
    }
    return false;
  }),
};
const GENERATED = { go: /^\/\/ Code generated .* DO NOT EDIT\.$/, rust: /^\/\/ @generated\b/ };

/**
 * Returns an error for each module of a package of pairs without its test file (docs/spec/verification.md#language-parity, rule 2).
 * A generated file is no module.
 * The test file of src/<folder>/<module>.<ext> is <module>_test.<ext> in src/<folder>/ beside it, in tests/<folder>/, or in
 * tests/<folder>/<module>/, the folder that holds the child test module of a Rust module that Cargo would otherwise build as its own
 * integration test. A test file of another folder does not count, so a module and a module of the same name in another folder each
 * need their own. tracked are repository-relative paths and read(path) is their text; each package is read once, in the order of
 * pairs, and a file that cannot be read fails with its path.
 */
export function untestedModules(tracked, pairs, read) {
  const files = new Set(tracked);
  const packages = [...new Set(pairs.flatMap((pair) => [pair.left, pair.right]))];
  const errors = [];
  for (const root of packages) {
    for (const path of tracked) {
      const match = /^(.*\/)?([^/]+)\.(go|rs)$/.exec(path.startsWith(`${root}/src/`) ? path.slice(root.length + 5) : "");
      if (!match || match[2].endsWith("_test")) continue;
      const [, folder = "", module, ext] = match;
      let text;
      try {
        text = read(path);
      } catch (error) {
        throw new Error(`${path}: ${error.message}`, { cause: error });
      }
      const language = ext === "go" ? "go" : "rust";
      if (GENERATED[language].test(text.split("\n", 1)[0])) continue;
      if (!MODULE_DECLARATION[language](withoutComments(text, language))) continue;
      const test = `${module}_test.${ext}`;
      const folders = [`src/${folder}`, `tests/${folder}`, `tests/${folder}${module}/`];
      if (folders.some((place) => files.has(`${root}/${place}${test}`))) continue;
      // A module whose behavior only one system shows has its test file in the test folder of that system (docs/spec/hosts.md).
      const systemFolder = `${root}/tests/platform/`;
      const inSystem = (path) => {
        if (!path.startsWith(systemFolder)) return false;
        const place = path.slice(systemFolder.length).replace(/^[^/]+\/(system\/)?/, "");
        return place === `${folder}${test}`;
      };
      if (tracked.some(inSystem)) continue;
      errors.push(`${path}: no test file ${test} in ${folders.slice(0, -1).join(", ")} or ${folders.at(-1)}`);
    }
  }
  return errors;
}

// The build condition of a module: the diagnostic builds, the builds without diagnostics, or every build. A Go file states it in
// its //go:build line, and a Rust module in the cfg attributes of its declaration `mod <name>;` or in an inner cfg attribute of its
// file.
const BUILD_CONDITIONS = { diagnostics: "diagnostic builds only", release: "builds without diagnostics only", every: "every build" };

function goBuildCondition(text) {
  const line = text.split("\n").find((entry) => entry.startsWith("//go:build "));
  if (line === undefined) return "every";
  if (/!\s*diagnostics\b/.test(line)) return "release";
  return /\bdiagnostics\b/.test(line) ? "diagnostics" : "every";
}

function rustCfgCondition(attributes) {
  if (/cfg\(\s*not\(\s*feature\s*=\s*"diagnostics"\s*\)\s*\)/.test(attributes)) return "release";
  return /cfg\([^\n]*feature\s*=\s*"diagnostics"/.test(attributes) ? "diagnostics" : "every";
}

/**
 * Returns an error for each module of a Go and Rust pair whose two files build under different conditions
 * (docs/spec/verification.md#language-parity, rule 3): a module that exists only in diagnostic builds on one side exists only in
 * diagnostic builds on the other. A Rust module is a declaration `mod <name>;` of a source of src/ whose file is <name>.rs beside the
 * declaring file or in the folder of its name; a declaration with a path attribute names another file and is not compared, and a
 * test module is a test file. The Go counterpart is the .go file of the same path; a module without one is the concern of the file
 * comparison. tracked are repository-relative paths and read(path) is their text.
 */
export function moduleBuildConditionErrors(tracked, pairs, read) {
  const files = new Set(tracked);
  const errors = [];
  for (const pair of pairs.filter((entry) => entry.table.title === LANGUAGE_TABLE.title)) {
    const source = `${pair.right}/src/`;
    for (const declaring of tracked.filter((path) => path.startsWith(source) && path.endsWith(".rs"))) {
      const lines = withoutComments(read(declaring), "rust").split("\n");
      lines.forEach((line, index) => {
        const declaration = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/.exec(line);
        if (!declaration || declaration[1].endsWith("_test")) return;
        let first = index;
        while (first > 0 && /^\s*(?:#\[.*)?$/.test(lines[first - 1])) first -= 1;
        const attributes = lines.slice(first, index).join("\n");
        if (/#\[\s*path\b/.test(attributes) || /#\[\s*cfg\(\s*test\s*\)\s*\]/.test(attributes)) return;
        const folder = declaring.slice(0, declaring.lastIndexOf("/") + 1);
        const stem = declaring.slice(folder.length, -3);
        const module = [`${folder}${declaration[1]}.rs`, `${folder}${stem}/${declaration[1]}.rs`].find((path) => files.has(path));
        if (module === undefined) return;
        const goPath = `${pair.left}/src/${module.slice(source.length, -3)}.go`;
        if (!files.has(goPath)) return;
        const inner = /^\s*#!\[cfg\([^\]]*\]/m.exec(withoutComments(read(module), "rust"));
        let rust = rustCfgCondition(attributes);
        if (rust === "every" && inner) rust = rustCfgCondition(inner[0]);
        const go = goBuildCondition(read(goPath));
        if (go !== rust) {
          errors.push(`${goPath}: built in ${BUILD_CONDITIONS[go]}, while its counterpart ${module} is built in ${BUILD_CONDITIONS[rust]} (${declaring}:${index + 1})`);
        }
      });
    }
  }
  return errors;
}

// The places of the test file of a module src/<folder>/<module>, as untestedModules finds it.
const testPlaces = (folder, module) => [`src/${folder}`, `tests/${folder}`, `tests/${folder}${module}/`];

/**
 * Returns the build condition of each Rust test file of the package root: the condition of the cfg attributes of the declarations
 * `mod <name>;` that include it, of the file that declares it, of its own inner cfg attributes, and of the required features of its
 * Cargo test target. A declaration with a path attribute names its file relative to the folder of the declaring file; one without
 * names <name>.rs beside the declaring file or in the folder of its stem. The first condition other than every build decides.
 */
function rustTestConditions(root, tracked, read) {
  const sources = tracked.filter((path) => path.startsWith(`${root}/`) && path.endsWith(".rs"));
  const files = new Set(sources);
  const own = new Map();
  const declared = new Map();
  for (const declaring of sources) {
    const text = withoutComments(read(declaring), "rust");
    own.set(declaring, rustCfgCondition([...text.matchAll(/^\s*#!\[cfg\([^\n]*\]/gm)].map((match) => match[0]).join("\n")));
    const lines = text.split("\n");
    const folder = declaring.slice(0, declaring.lastIndexOf("/") + 1);
    const stem = declaring.slice(folder.length, -3);
    lines.forEach((line, index) => {
      const declaration = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/.exec(line);
      if (!declaration) return;
      let first = index;
      while (first > 0 && /^\s*(?:#\[.*)?$/.test(lines[first - 1])) first -= 1;
      const attributes = lines.slice(first, index).join("\n");
      const named = /#\[\s*path\s*=\s*"([^"]+)"\s*\]/.exec(attributes);
      const candidates = named
        ? [posix.normalize(posix.join(folder, named[1]))]
        : [`${folder}${declaration[1]}.rs`, `${folder}${stem}/${declaration[1]}.rs`];
      const module = candidates.find((path) => files.has(path));
      if (module !== undefined) declared.set(module, { declaring, condition: rustCfgCondition(attributes) });
    });
  }
  const required = new Map();
  if (tracked.includes(`${root}/Cargo.toml`)) {
    const manifest = parseToml(read(`${root}/Cargo.toml`));
    for (const target of manifest.test ?? []) {
      const features = target["required-features"] ?? [];
      required.set(`${root}/${target.path ?? `tests/${target.name}.rs`}`, features.includes("diagnostics") ? "diagnostics" : "every");
    }
  }
  const conditions = new Map();
  const condition = (path, seen = new Set()) => {
    if (conditions.has(path)) return conditions.get(path);
    if (seen.has(path)) return "every";
    seen.add(path);
    const declaration = declared.get(path);
    const found = [own.get(path), required.get(path) ?? "every", declaration?.condition ?? "every",
      declaration ? condition(declaration.declaring, seen) : "every"].find((entry) => entry !== "every") ?? "every";
    conditions.set(path, found);
    return found;
  };
  return condition;
}

/**
 * Returns an error for each pair of test files of one module whose two files run under different build conditions
 * (docs/spec/verification.md#language-parity, rule 3). The counterpart of a test file of the left package is the test file of the
 * same module in the right package, in any place of testPlaces; a test file without one is the concern of the file comparison. A Go
 * test file runs under its //go:build line and a Rust test file under the conditions that rustTestConditions reads. tracked are
 * repository-relative paths and read(path) is their text.
 */
export function testBuildConditionErrors(tracked, pairs, read) {
  const files = new Set(tracked);
  const rust = new Map();
  const conditionOf = (root, path) => {
    if (path.endsWith(".go")) return goBuildCondition(read(path));
    if (!rust.has(root)) rust.set(root, rustTestConditions(root, tracked, read));
    return rust.get(root)(path);
  };
  const errors = [];
  for (const pair of pairs) {
    for (const left of tracked.filter((path) => path.startsWith(`${pair.left}/`) && /_test\.(go|rs)$/.test(path))) {
      const match = /^(src|tests)\/(.*\/)?([^/]+)_test\.(go|rs)$/.exec(left.slice(pair.left.length + 1));
      if (!match) continue;
      const [, top, parent = "", module] = match;
      const folders = [parent];
      if (top === "tests" && parent.endsWith(`${module}/`)) folders.push(parent.slice(0, -module.length - 1));
      const right = folders.flatMap((folder) => testPlaces(folder, module))
        .flatMap((place) => ["go", "rs"].map((ext) => `${pair.right}/${place}${module}_test.${ext}`))
        .find((path) => files.has(path));
      if (right === undefined) continue;
      const leftCondition = conditionOf(pair.left, left);
      const rightCondition = conditionOf(pair.right, right);
      if (leftCondition !== rightCondition) {
        errors.push(`${left}: runs in ${BUILD_CONDITIONS[leftCondition]}, while the test file ${right} of the same module runs in ${BUILD_CONDITIONS[rightCondition]}`);
      }
    }
  }
  return errors;
}

// The language packages, whose tests count for each host of their language (docs/spec/host-contract.md#check).
const LANGUAGE_PACKAGES = ["packages/host/go", "packages/sok/go", "packages/host/rust", "packages/sok/rust"];

/**
 * Returns whether a tracked file holds tests that the host run of the package root counts. A language package counts its own files.
 * A framework adapter or an application counts the files of its host (docs/spec/host-contract.md#check): those of the adapter and
 * the application of the host, those of the language host library and the sok of its language, whose tests count for each host that
 * links them, and the host-call tests of its workbench, which are the entrance of the host calls of a host without a main page.
 */
function countsFor(root) {
  const within = (path, folder) => path.startsWith(`${folder}/`);
  const hosts = hostsOfPackage(root);
  if (hosts.length !== 1) return (path) => within(path, root);
  const [host] = hosts;
  const folders = [`packages/host/${host}`, `apps/${host}`, ...LANGUAGE_PACKAGES.filter((folder) => hostsOfPackage(folder).includes(host))];
  const workbench = WORKBENCH_HOST_CALL_TESTS[host]?.file;
  return (path) => folders.some((folder) => within(path, folder)) || (workbench?.test(path) ?? false);
}

/**
 * Returns an error for each contract case that a file of one package of a pair declares (`// contract: <id>[, <id>]`) and the host
 * run of the other package does not run (docs/spec/verification.md#language-parity, rule 4): no file that counts for the other
 * package (countsFor) declares it. A case whose scope in the contract cases of docs/spec/host-contract.md names no host of the other
 * package, which the contract assigns to the hosts of one side, is no error. A case that the contract does not define has no such
 * scope. tracked are repository-relative paths, read(path) is their text, and cases is the result of parseContractCases.
 */
export function contractCaseErrors(tracked, pairs, read, cases) {
  const declarations = new Map();
  const declarationsIn = (path) => {
    if (!declarations.has(path)) {
      const ids = [];
      for (const line of read(path).split("\n")) {
        const declaration = /^\s*\/\/\s*contract:\s*(.*)$/.exec(line);
        if (declaration) ids.push(...declaration[1].split(",").map((item) => item.trim()).filter((item) => item !== ""));
      }
      declarations.set(path, ids);
    }
    return declarations.get(path);
  };
  const sources = tracked.filter((entry) => /\.(go|rs)$/.test(entry));
  const declaredIn = (counts) => {
    const ids = new Map();
    for (const path of sources.filter(counts)) {
      for (const id of declarationsIn(path)) if (!ids.has(id)) ids.set(id, path);
    }
    return ids;
  };
  const errors = [];
  for (const pair of pairs) {
    for (const [side, other] of [[pair.left, pair.right], [pair.right, pair.left]]) {
      const hosts = hostsOfPackage(other);
      const runs = declaredIn(countsFor(other));
      for (const [id, path] of declaredIn((entry) => entry.startsWith(`${side}/`))) {
        if (runs.has(id)) continue;
        const contract = cases.get(id);
        if (contract && !contract.hosts.some((host) => hosts.includes(host))) continue;
        errors.push(`${path}: runs the contract case ${id}, which ${other} runs in no file`);
      }
    }
  }
  return errors;
}

// The language host libraries name no framework (docs/spec/hosts.md#host-tree): no Go file of packages/host/go imports a package of
// a framework module and its go.mod requires none, and no Rust source of packages/host/rust names a framework crate and its
// Cargo.toml depends on none.
const LIBRARIES = { go: "packages/host/go/", rust: "packages/host/rust/" };
const FRAMEWORK_MODULES = ["github.com/wailsapp/wails/v3", "github.com/egoist/mygo"];
const FRAMEWORK_CRATE = /^tauri(?:[-_][\w-]+)?$/;
const frameworkModule = (path) => FRAMEWORK_MODULES.find((module) => path === module || path.startsWith(`${module}/`));

/** Returns the import paths of a Go file with their lines. */
function goImports(text) {
  const imports = [];
  let block = false;
  text.split("\n").forEach((line, index) => {
    const code = line.replace(/\/\/.*$/, "").trim();
    if (block) {
      if (code === ")") block = false;
      else if (code.match(/"([^"]+)"/)) imports.push({ path: code.match(/"([^"]+)"/)[1], line: index + 1 });
      return;
    }
    if (/^import\s*\($/.test(code)) block = true;
    else if (/^import\s/.test(code) && code.match(/"([^"]+)"/)) imports.push({ path: code.match(/"([^"]+)"/)[1], line: index + 1 });
  });
  return imports;
}

/** Returns the module paths that the require directives of a go.mod file name, with their lines. */
function goRequires(text) {
  const requires = [];
  let block = false;
  text.split("\n").forEach((line, index) => {
    const code = line.replace(/\/\/.*$/, "").trim();
    if (block) {
      if (code === ")") block = false;
      else if (code) requires.push({ path: code.split(/\s+/)[0], line: index + 1 });
      return;
    }
    if (/^require\s*\($/.test(code)) block = true;
    else if (/^require\s+\S/.test(code)) requires.push({ path: code.split(/\s+/)[1], line: index + 1 });
  });
  return requires;
}

/** Returns the crates of the dependency tables of a Cargo.toml file with their lines. */
function cargoDependencies(text) {
  const dependencies = [];
  let table = "";
  text.split("\n").forEach((line, index) => {
    const code = line.replace(/#.*$/, "").trim();
    const header = code.match(/^\[([^\]]+)\]$/);
    if (header) {
      table = header[1];
      return;
    }
    const key = code.match(/^([A-Za-z0-9_-]+)\s*=/);
    if (key && /(^|\.)(dependencies|dev-dependencies|build-dependencies)$/.test(table)) dependencies.push({ name: key[1], line: index + 1 });
    const dotted = table.match(/(?:^|\.)(?:dependencies|dev-dependencies|build-dependencies)\.([A-Za-z0-9_-]+)$/);
    if (dotted && index > 0 && !dependencies.some((entry) => entry.name === dotted[1])) dependencies.push({ name: dotted[1], line: index });
  });
  return dependencies;
}

/**
 * Returns the lines of the language host libraries that name a framework. paths are repository-relative paths and read(path) is their
 * text; the files of other packages are not read.
 */
export function auditLibraryImports(paths, read) {
  const errors = [];
  for (const path of paths) {
    if (path.startsWith(LIBRARIES.go) && path.endsWith(".go")) {
      for (const entry of goImports(read(path))) {
        if (frameworkModule(entry.path)) errors.push({ path, line: entry.line, text: `the language host library imports the framework package ${entry.path}` });
      }
    } else if (path === `${LIBRARIES.go}go.mod`) {
      for (const entry of goRequires(read(path))) {
        if (frameworkModule(entry.path)) errors.push({ path, line: entry.line, text: `the language host library requires the framework ${entry.path}` });
      }
    } else if (path.startsWith(LIBRARIES.rust) && path.endsWith(".rs")) {
      read(path).split("\n").forEach((line, index) => {
        const code = line.replace(/\/\/.*$/, "");
        for (const match of code.matchAll(/(?<![\w"'])(tauri(?:_\w+)?)\s*::/g)) {
          errors.push({ path, line: index + 1, text: `the language host library names the framework crate ${match[1]}` });
        }
      });
    } else if (path === `${LIBRARIES.rust}Cargo.toml`) {
      for (const entry of cargoDependencies(read(path))) {
        if (FRAMEWORK_CRATE.test(entry.name)) errors.push({ path, line: entry.line, text: `the language host library requires the framework crate ${entry.name}` });
      }
    }
  }
  const lines = errors
    .sort((a, b) => a.path.localeCompare(b.path) || a.line - b.line)
    .map((error) => `${error.path}:${error.line}: ${error.text}`);
  return lines.filter((line, index) => lines.indexOf(line) === index);
}

// The language host libraries name no framework outside their comments (docs/spec/hosts.md#host-tree): no identifier and no string
// of a source or a test of packages/host/go or packages/host/rust has a word that names a framework or its host, and no contract
// declaration of their files names one. A word is a part of an identifier or a string split at underscores and at a change of case.
const FRAMEWORK_WORD = /^(?:wails|tauri|wry|tao|muda|mygo)(?:v[0-9]+)?$/i;
const LIBRARY_SOURCE = /\.(go|rs|m|h|c)$/;
const WORD = /[A-Z]+(?![a-z])[0-9]*|[A-Z]?[a-z]+[0-9]*|[0-9]+/g;
const frameworkWords = (text) => [...text.matchAll(/[A-Za-z0-9_]+/g)]
  .flatMap((token) => token[0].split("_").flatMap((part) => part.match(WORD) ?? []))
  .filter((word) => FRAMEWORK_WORD.test(word));

/**
 * Returns text with each comment replaced by spaces, so the lines keep their numbers. language is go, rust or c (also Objective-C).
 * A string, a Go raw string, a Rust raw string and a character literal are kept, so a comment marker inside them starts no comment;
 * a Rust block comment nests.
 */
export function withoutComments(text, language) {
  const blank = (part) => part.replace(/[^\n]/g, " ");
  let out = "";
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    const next = text[index + 1];
    let end;
    if (char === "/" && next === "/") {
      end = text.indexOf("\n", index);
      if (end < 0) end = text.length;
      out += blank(text.slice(index, end));
    } else if (char === "/" && next === "*") {
      let depth = 1;
      end = index + 2;
      while (end < text.length && depth > 0) {
        if (language === "rust" && text.startsWith("/*", end)) { depth += 1; end += 2; }
        else if (text.startsWith("*/", end)) { depth -= 1; end += 2; }
        else end += 1;
      }
      out += blank(text.slice(index, end));
    } else {
      const raw = language === "rust" && !/\w/.test(text[index - 1] ?? "") ? /^b?r(#*)"/.exec(text.slice(index, index + 260)) : null;
      const character = char === "'" ? /^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'/.exec(text.slice(index, index + 16)) : null;
      if (raw) {
        const close = `"${raw[1]}`;
        const at = text.indexOf(close, index + raw[0].length);
        end = at < 0 ? text.length : at + close.length;
      } else if (char === '"' || (language === "go" && char === "`")) {
        end = index + 1;
        while (end < text.length && text[end] !== char) end += char === '"' && text[end] === "\\" ? 2 : 1;
        end += 1;
      } else if (character) {
        end = index + character[0].length;
      } else {
        end = index + 1;
      }
      out += text.slice(index, end);
    }
    index = end;
  }
  return out;
}

/**
 * Returns the lines of the language host libraries whose code outside the comments names a framework, and the contract declarations
 * of their files that name one. paths are repository-relative paths and read(path) is their text; the files of other packages are
 * not read.
 */
export function auditLibraryNames(paths, read) {
  const errors = [];
  for (const path of paths) {
    if (!Object.values(LIBRARIES).some((library) => path.startsWith(library)) || !LIBRARY_SOURCE.test(path)) continue;
    const text = read(path);
    const language = path.endsWith(".go") ? "go" : path.endsWith(".rs") ? "rust" : "c";
    withoutComments(text, language).split("\n").forEach((line, index) => {
      for (const word of frameworkWords(line)) errors.push(`${path}:${index + 1}: the language host library names the framework ${word}`);
    });
    text.split("\n").forEach((line, index) => {
      const declaration = /^\s*\/\/\s*contract:\s*(\S+)/.exec(line);
      for (const word of declaration ? frameworkWords(declaration[1]) : []) {
        errors.push(`${path}:${index + 1}: the contract case ${declaration[1]} of the language host library names the framework ${word}`);
      }
    });
  }
  return errors.filter((line, index) => errors.indexOf(line) === index);
}

// Checks for markers of an unimplemented operation (a regression guard).
const UNIMPLEMENTED_PATTERNS = [
  /TODO:\s*Implement/,
  /not yet implemented/,
  /unimplemented!/,
  /todo!\(/,
];
const PRODUCT_DIRS = [
  "packages/host/go/src",
  "packages/host/rust/src",
  "packages/host/wailsv3/src",
  "packages/host/mygo/src",
  "packages/host/tauriv2/src",
  "packages/native/src/platform/darwin",
  "packages/workbench-mygo/src",
];
/** Paths that are not checked. Tests and the Windows unsupported implementation legitimately hold these markers. */
const EXCLUDE = /(^|\/)(test|tests|windows)(\/|$)/;
const MARKER_SOURCE = /\.(go|rs|m|js|mjs)$/;

/**
 * Returns the lines of unimplemented-operation markers in product sources. files are repository-relative paths and read(file) is their text. A file that cannot be read
 * was not checked, so the check fails with an error that holds the path.
 */
export function findUnimplementedMarkers(files, read) {
  const markers = [];
  for (const file of files) {
    if (!PRODUCT_DIRS.some((dir) => file.startsWith(`${dir}/`)) || !MARKER_SOURCE.test(file) || EXCLUDE.test(file)) continue;
    let content;
    try {
      content = read(file);
    } catch (error) {
      throw new Error(`${file}: ${error.message}`, { cause: error });
    }
    content.split("\n").forEach((line, index) => {
      for (const pattern of UNIMPLEMENTED_PATTERNS) if (pattern.test(line)) markers.push(`${file}:${index + 1}: ${pattern.source}`);
    });
  }
  return markers;
}

// An argument of a Tauri command is Argument<T> unless it is a framework object. Then the argument decoder of the host interprets it and rejects it with the same sentence as the Wails host
// (docs/spec/native-host.md#host-calls). A command that is generic over the runtime names the application handle as
// AppHandle<R>, which is the same framework object.
const FRAMEWORK_ARGUMENT = /^(Window|Webview|AppHandle(<R>)?|(tauri::)?State<.*>|tauri::ipc::Channel<.*>)$/s;
const COMMAND = /#\[tauri::command[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\(crate\))?\s+)?(?:async\s+)?fn\s+(\w+)(?:<[^>]*>)?\(([^)]*)\)/g;

/** Returns the arguments of the Tauri commands in source that are neither a framework object nor Argument<T>. */
export function findUndecodedCommandArguments(source, file) {
  const errors = [];
  for (const [, name, params] of source.matchAll(COMMAND)) {
    let depth = 0;
    let current = "";
    const parts = [];
    for (const ch of params) {
      if (ch === "<") depth++;
      if (ch === ">") depth--;
      if (ch === "," && depth === 0) {
        parts.push(current);
        current = "";
      } else {
        current += ch;
      }
    }
    parts.push(current);
    for (const part of parts.map((value) => value.trim()).filter(Boolean)) {
      const [argument, ...type] = part.split(":");
      const declared = type.join(":").trim();
      if (!FRAMEWORK_ARGUMENT.test(declared) && !declared.startsWith("Argument<")) {
        errors.push(`${file}: command ${name} argument ${argument.trim()} is ${declared}, not Argument<T>`);
      }
    }
  }
  return errors;
}

// The darwin layer of the Go language host library runs no Go code on the main thread (docs/spec/hosts.md, main thread of the
// Wails host). Its C code lives in canonical host_api implementations and webview.m, reached through generated Wails bindings.
// Legacy direct preambles remain audited while they exist; native declarations remain owned by the headers of packages/native.
const MAIN_THREAD_LAYER = "packages/host/go/src/platform/darwin/";
const MAIN_THREAD_BINDINGS = "packages/host/wailsv3/src/platform/darwin/bindings/";
const NATIVE_HOST_IMPLEMENTATIONS = /^packages\/native\/src\/platform\/darwin\/(?:host_api_[^/]+|webview)\.m$/;
const directLayerFile = (path) => path.startsWith(MAIN_THREAD_LAYER) && !path.slice(MAIN_THREAD_LAYER.length).includes("/");
const bindingFile = (path) => path.startsWith(MAIN_THREAD_BINDINGS) && !path.slice(MAIN_THREAD_BINDINGS.length).includes("/") && path.endsWith(".go");
const mainThreadImplementation = (path) => directLayerFile(path) || bindingFile(path) || NATIVE_HOST_IMPLEMENTATIONS.test(path);
const NATIVE_HEADERS = /^packages\/native\/(include|src\/platform\/darwin)\/.+\.h$/;
// The Linux layer of packages/native holds the host API functions that the Go and the Rust language host libraries call, in the
// canonical host_api implementations and webview.c, and the native functions that they run, in the other C files of the layer. The
// host API declaration names the host API functions, and the headers of include/ and of the Linux layer declare the native
// functions. The audit reads every C file of the library; web_process/extension.c is a module of the web process of WebKitGTK,
// which runs no function of a host.
const LINUX_LAYER = "packages/native/src/platform/linux/";
const LINUX_IMPLEMENTATIONS = /^packages\/native\/src\/platform\/linux\/[^/]+\.c$/;
// The units that define the host API functions, whose calls the audit follows from each host API function.
const LINUX_HOST_API_UNITS = /^packages\/native\/src\/platform\/linux\/(?:host_api_[^/]+|webview)\.c$/;
const LINUX_HEADERS = /^packages\/native\/(include|src\/platform\/linux)\/.+\.h$/;
// The unit that the Linux audit writes into its folder to read the declarations of include/host_api.h, which declares every function
// of the host API declaration.
const HOST_API_UNIT = "packages/native/host_api_declarations.c";
const mainThreadSource = (path) => mainThreadImplementation(path) || NATIVE_HEADERS.test(path) || LINUX_IMPLEMENTATIONS.test(path)
  || LINUX_HEADERS.test(path) || path === HOST_API;
const WORKER_WRAPPERS = new Set(["hostRunOnWorker", "ON_WORKER"]);
const MAIN_WRAPPERS = new Set(["hostRunOnMain", "ON_MAIN"]);

// The undecoded command argument audit reads the Rust sources of the Tauri framework adapter, which declares the Tauri commands.
const COMMAND_SOURCES = "packages/host/tauriv2/src/";

/**
 * Returns an error for each prefix of an audit that selects no file of tracked, so an audit whose package moved fails instead of
 * checking nothing.
 */
export function auditPrefixes(tracked) {
  const audits = [
    ["the main-thread audit", [MAIN_THREAD_LAYER, MAIN_THREAD_BINDINGS, "packages/native/src/platform/darwin/host_api_", `${LINUX_LAYER}host_api_`]],
    ["the undecoded command argument audit", [COMMAND_SOURCES]],
    ["the unimplemented-marker check", PRODUCT_DIRS.map((dir) => `${dir}/`)],
  ];
  const errors = [];
  for (const [audit, prefixes] of audits) {
    for (const prefix of prefixes) {
      const selected = tracked.some((path) => {
        if (!path.startsWith(prefix)) return false;
        if (prefix === MAIN_THREAD_BINDINGS) return bindingFile(path);
        if (prefix === "packages/native/src/platform/darwin/host_api_") return NATIVE_HOST_IMPLEMENTATIONS.test(path);
        if (prefix === `${LINUX_LAYER}host_api_`) return LINUX_IMPLEMENTATIONS.test(path);
        return true;
      });
      if (!selected) errors.push(`${audit} selects no file with the prefix ${prefix}`);
    }
  }
  return errors;
}

/**
 * The native functions of packages/native that Go code calls directly because they use no AppKit, WebKit or main-thread state;
 * a name that ends with * covers the functions with that prefix. Each value states why the function needs no thread.
 */
export const MAIN_THREAD_FREE = {
  sp_block_async_signals: "startup masks asynchronous signals on the calling native main thread before the framework starts; another thread is rejected and no AppKit state is accessed",
  sp_termination_signals_record: "startup installs the recorder of the senders of the termination signals with sigaction, which any thread may call, and accesses no AppKit state",
  sp_termination_signal_sender: "the routine of a termination signal reads the sender that the signal handler stored in a sig_atomic_t, which any thread reads, and accesses no AppKit state",
  hostInstallMainThread: "startup installs the framework dispatch pointers before the host starts, without calling a block or accessing AppKit",
  hostMainThreadInstalled: "startup reads the installed dispatch pointers without calling a block or accessing AppKit",
  "sp_event_*": "the event ring and its policy are atomic state that any thread writes and the host drains",
  sp_mono_ns: "the clock reads mach_continuous_time, which any thread reads",
  sp_input_source_role_identifier: "the role lookup reads a constant table of role and input source identifier strings without accessing AppKit or Text Input Sources",
  sp_input_source_identifier_role: "the identifier lookup reads a constant table of role and input source identifier strings without accessing AppKit or Text Input Sources",
  sp_observe_flush: "the observation counters are atomic, and the flush writes them to the event ring",
  sp_phys_footprint: "the footprint reads task_info of the own task, a Mach call of any thread",
  sp_core_root_buffer_create: "the resolver buffer is allocated with mach_vm_allocate in the own task, a Mach call of any thread, and its error goes to the event ring",
  sp_core_root_buffer_release: "the resolver buffer is released with mach_vm_deallocate in the own task, a Mach call of any thread, and its error goes to the event ring",
  sp_diagnostic_reports_directory: "the directory is a path of the file system that NSFileManager resolves on any thread",
  "sp_capture_*": "the window recording and the still capture keep their state in capture.m under its own lock and queues, take the stills of the window server on their own queues and wait for them, and hand their AppKit work to the main queue, so a step that called them would hold the main thread while those stills complete",
  sp_facts_free: "the function frees a string that a native function returned",
  SecTranslocateIsTranslocatedURL: "the application update reads in hostBundleOriginalPath whether the running bundle is a copy of App Translocation with this Security C call, which any thread may call and which accesses no AppKit state",
  SecTranslocateCreateOriginalPathForURL: "the application update reads in hostBundleOriginalPath the original location of a translocated bundle with this Security C call, which any thread may call and which accesses no AppKit state",
  "sp_secret_*": "the keychain store calls the SecItem functions, which are safe on any thread, and accesses no AppKit state; it runs on the calling thread so that the wait for the security daemon does not hold the main thread",
  sp_window_facts_finish: "the host reads the AppKit facts in a main-thread step (main_sp_window_facts_begin) and, after the step, reads the order of the window from the window list of the window server on its own thread, a CoreGraphics call of any thread, so the main thread does not wait for the window server; it accesses no AppKit state",
  sp_ui_enqueue: "the function adds a C function to the main queue of libdispatch, which any thread may do",
  sp_host_callbacks_install: "startup copies the complete host callback table before native work begins, without invoking a callback or accessing AppKit",
  sp_host_diagnostic_callbacks_install: "diagnostic startup copies its complete callback table before diagnostic work begins, without invoking a callback or accessing AppKit",
  sp_stall_heartbeat: "the stall watch calls it on its own thread, because a stalled main thread could not run it, and it uses atomics and CFRunLoopPerformBlock, which any thread may call",
  sp_stall_schedule: "the stall watch calls it on its own thread, because a stalled main thread could not run it, and it reads proc_pidinfo and getrusage of the process, which any thread may call",
  sp_connection_activity_hold: "the endpoint calls it on the goroutine or thread of a connection when the first connection opens and when the last one closes, and it begins or ends an activity of NSProcessInfo under a lock, which any thread may call",
  sp_stall_main_stack: "the stall watch calls it on its own thread when it finds a stall, because the late main thread could not run it; it suspends the main thread with thread_suspend, reads its registers and resumes it before it names the frames",
  sp_stall_await_awake: "the stall watch blocks its own thread on a semaphore until the main run loop wakes; on the main thread the function would wait for itself",
};

const mainThreadFree = (name) => Object.keys(MAIN_THREAD_FREE)
  .some((key) => key.endsWith("*") ? name.startsWith(key.slice(0, -1)) : name === key);

// The preamble file starts with the prolog of cgo, which includes stddef.h; the macros of the #cgo CFLAGS lines are passed to the
// compiler of the platform (nativeSyntaxTree of scripts/platform/platform.js).
const PREAMBLE_PROLOG = "#include <stddef.h>\n";

/**
 * Returns the nodes of the clang JSON AST of one translation unit with their locations. clang writes the file and the line of
 * a location only when they differ from the location that it wrote before, so the walk keeps the last file and line in the
 * order of the dump. A declaration takes its location (loc) and an expression, which has none, the beginning of its range; a
 * node in a macro takes the location where the macro is used (expansionLoc). Each node gets its enclosing nodes (parents).
 */
function astNodes(root) {
  const state = { file: undefined, line: undefined };
  const bare = (location) => {
    if (location.file !== undefined) state.file = location.file;
    if (location.line !== undefined) state.line = location.line;
    return location.offset === undefined ? undefined : { file: state.file, line: state.line };
  };
  const place = (location) => {
    if (location.spellingLoc) {
      bare(location.spellingLoc);
      return bare(location.expansionLoc);
    }
    return bare(location);
  };
  const nodes = [];
  // clang also lists a block of an Objective-C method as a declaration of the method, outside the BlockExpr that holds it; that
  // copy is walked for its locations and not returned, because it has lost its enclosing call.
  const visit = (node, parents, listed = true) => {
    const entry = { node, parents };
    if (node.loc) entry.place = place(node.loc);
    if (node.range) {
      const begin = place(node.range.begin);
      place(node.range.end);
      entry.place ??= begin;
    }
    const returned = listed && !(node.kind === "BlockDecl" && parents.at(-1)?.kind !== "BlockExpr");
    if (returned) nodes.push(entry);
    const inner = [...parents, node];
    for (const child of node.inner ?? []) visit(child, inner, returned);
  };
  visit(root, []);
  return nodes;
}

/** Returns the name of the function that a CallExpr calls, from the first DeclRefExpr of its callee. */
function calleeName(call) {
  const find = (node) => {
    if (node.kind === "DeclRefExpr") return node.referencedDecl?.name;
    for (const child of node.inner ?? []) {
      const name = find(child);
      if (name !== undefined) return name;
    }
    return undefined;
  };
  return call.inner?.[0] ? find(call.inner[0]) : undefined;
}

/** Returns whether a CallExpr calls a block: clang gives the callee the type of a block pointer, after its typedefs. */
function callsBlock(call) {
  const type = call.inner?.[0]?.type;
  return /^[^()]*\(\^/.test(type?.desugaredQualType ?? type?.qualType ?? "");
}

/**
 * Returns the nearest enclosing call of hostRunOnWorker or hostRunOnMain of a node (ON_WORKER and ON_MAIN expand to them),
 * whether any enclosing call is hostRunOnMain, and the function definition that holds the node.
 */
function enclosing(entry) {
  let wrapper;
  let main = false;
  let definition;
  for (let i = entry.parents.length - 1; i >= 0; i--) {
    const parent = entry.parents[i];
    const child = entry.parents[i + 1] ?? entry.node;
    if (parent.kind === "CallExpr" && parent.inner?.[0] !== child) {
      const name = calleeName(parent);
      if (name === "hostRunOnWorker" || name === "hostRunOnMain") {
        wrapper ??= name;
        if (name === "hostRunOnMain") main = true;
      }
    }
    if (definition === undefined && parent.kind === "FunctionDecl") definition = parent.name;
  }
  return { wrapper, main, definition };
}

/**
 * Returns the errors of the main-thread rule of the darwin layer of the Wails host. sources maps repository paths to their
 * text; the audit reads canonical native host_api implementations and webview.m, generated Wails bindings, legacy direct Go/Objective-C sources, and native headers.
 *
 * - A function that a Go file exports to C (//export) is referenced in C only inside hostRunOnWorker or ON_WORKER, so it runs
 *   on the worker while the main thread waits in C.
 * - Go code calls a native function only when MAIN_THREAD_FREE lists it; it calls each other native function through a
 *   function of the layer (a main_ wrapper) that runs it through hostRunOnMain or ON_MAIN.
 * - A function of the layer that Go code calls sends no Objective-C message and calls no native or NS function and no block
 *   outside hostRunOnMain or ON_MAIN, directly or through another function of the layer.
 * - No native function, no Objective-C message and no block runs inside hostRunOnWorker or ON_WORKER.
 *
 * go/parser reads the Go files (scripts/cgo-sources.go): the preamble, the #cgo CFLAGS, the //export functions and the calls of
 * C functions. The Objective-C compiler of the platform (clang with the Apple frameworks on macOS; nativeSyntaxTree of
 * scripts/platform/platform.js) reads each preamble and each Objective-C file and dumps its AST as JSON, with the macros expanded
 * and each called function resolved to its declaration; a function that a header of packages/native declares is a native function.
 * Two other parsers do not meet the check: cmd/cgo translates a package only with the pkg-config package soksak-darwin, which
 * packages/native installs with the built library and the structure job of CI does not build; tree-sitter-objc does not expand
 * ON_MAIN and ON_WORKER, whose first argument is a type, and does not resolve which header declares a called function. The
 * files are written to a temporary folder of their own, which the audit removes.
 *
 * The audit reads the layer of the platform that runs it, because each layer compiles only against the system headers of its own
 * platform: the darwin layer against the Apple frameworks, which only macOS has, and the Linux layer against GTK 3 and WebKitGTK
 * 4.1 (auditLinuxFolder). A platform without a compiler of its layer rejects with PlatformOperationNotImplemented.
 */
export async function auditMainThreadCalls(sources, { platform = currentSystem(), indirectCalls = [] } = {}) {
  const layer = await mainThreadLayer({ platform });
  if (layer === null) return [];
  const folder = mkdtempSync(join(tmpdir(), "main-thread-audit-"));
  try {
    for (const [path, text] of Object.entries(sources)) {
      if (!mainThreadSource(path)) continue;
      mkdirSync(dirname(join(folder, path)), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
    const audit = { darwin: auditFolder, linux: auditLinuxFolder }[layer];
    return await audit(folder, Object.keys(sources), platform, indirectCalls);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** Audits the files of paths that auditMainThreadCalls wrote into folder. */
async function auditFolder(folder, paths, platform) {
  const layerFiles = paths.filter(mainThreadImplementation);
  const goFiles = layerFiles.filter((path) => path.endsWith(".go"));
  const goSources = goFiles.length === 0 ? [] : JSON.parse(execFileSync("go", ["run", `${ROOT}scripts/cgo-sources.go`],
    { cwd: folder, input: goFiles.join("\n"), encoding: "utf8", maxBuffer: 1 << 26 }));
  const defines = [...new Set(goSources.flatMap((source) => source.cflags).filter((flag) => flag.startsWith("-D")))];
  const units = [];
  for (const source of goSources) {
    if (source.preamble === null) continue;
    const file = `${source.file}.preamble.m`;
    writeFileSync(join(folder, file), PREAMBLE_PROLOG + source.preamble.text);
    units.push({ path: source.file, file, line: (line) => line - 2 + source.preamble.line });
  }
  for (const path of layerFiles.filter((path) => path.endsWith(".m"))) units.push({ path, file: path, line: (line) => line });
  const nativeFolder = join(folder, "packages/native/");
  const nativeIncludes = [join(nativeFolder, "include/"), join(nativeFolder, "src/platform/darwin/")];
  const native = new Set();
  const definitions = new Map();
  const uses = [];
  const exports = new Set(goSources.flatMap((source) => source.exports));
  const callbackEntries = new Set();
  for (const unit of units) {
    let dump;
    try {
      dump = await nativeSyntaxTree(unit.file, { platform, cwd: folder, defines, includes: [...nativeIncludes, join(folder, MAIN_THREAD_LAYER)] });
    } catch (error) {
      if (error instanceof PlatformOperationNotImplemented) throw error;
      throw new Error(`${unit.path}: clang failed: ${error.stderr || error.message}`, { cause: error });
    }
    const main = join(folder, unit.file);
    for (const entry of astNodes(JSON.parse(dump))) {
      const { node } = entry;
      // Clang uses relative include paths for native translation units and absolute -I paths for preambles.
      const place = entry.place && { ...entry.place, file: entry.place.file === undefined ? undefined : resolve(folder, entry.place.file) };
      if (node.kind === "FunctionDecl" && place?.file?.startsWith(nativeFolder)) native.add(node.name);
      if (node.kind === "FunctionDecl" && place?.file === join(nativeFolder, "include/host_callbacks.h")
          && (node.name?.startsWith("sp_host_callback_") || node.name?.startsWith("sp_host_diagnostic_callback_"))) callbackEntries.add(node.name);
      if (place?.file !== main && place?.file !== unit.file) continue;
      const line = unit.line(place.line);
      // Each function that a unit of the macOS layer defines, such as a main_ wrapper of host_api_*.m, is followed through its body.
      if (node.kind === "FunctionDecl" && node.inner?.some((child) => child.kind === "CompoundStmt")) {
        definitions.set(node.name, { path: unit.path, line });
        continue;
      }
      let use;
      if (node.kind === "DeclRefExpr" && node.referencedDecl?.kind === "FunctionDecl") use = { kind: "reference", name: node.referencedDecl.name };
      else if (node.kind === "CallExpr" && callsBlock(node)) use = { kind: "block" };
      else if (node.kind === "CallExpr" && calleeName(node) !== undefined) use = { kind: "call", name: calleeName(node) };
      else if (node.kind === "ObjCMessageExpr") use = { kind: "message" };
      if (use) uses.push({ ...use, ...enclosing(entry), path: unit.path, line });
    }
  }
  const isNative = (name) => native.has(name) && !callbackEntries.has(name) && !mainThreadFree(name)
    && !WORKER_WRAPPERS.has(name) && !MAIN_WRAPPERS.has(name);
  const errors = [];
  for (const use of uses) {
    if (use.kind === "reference" && (exports.has(use.name) || callbackEntries.has(use.name)) && use.wrapper !== "hostRunOnWorker") {
      const kind = callbackEntries.has(use.name) ? "a registered host callback" : "exported to C";
      errors.push({ path: use.path, line: use.line, text: `${use.name} is ${kind} and is referenced outside hostRunOnWorker or ON_WORKER` });
    }
    if (use.wrapper !== "hostRunOnWorker") continue;
    if (use.kind === "call" && isNative(use.name)) {
      errors.push({ path: use.path, line: use.line, text: `${use.name} runs on the worker inside hostRunOnWorker or ON_WORKER; run it through hostRunOnMain or ON_MAIN` });
    }
    if (use.kind === "message") {
      errors.push({ path: use.path, line: use.line, text: "an Objective-C message runs on the worker inside hostRunOnWorker or ON_WORKER; run it through hostRunOnMain or ON_MAIN" });
    }
    if (use.kind === "block") {
      errors.push({ path: use.path, line: use.line, text: "a block is called on the worker inside hostRunOnWorker or ON_WORKER; run it through hostRunOnMain or ON_MAIN" });
    }
  }
  // Returns the chain of calls by which the function name reaches the main thread outside hostRunOnMain or ON_MAIN, or undefined.
  const reaches = new Map();
  const mainUse = (name, visiting = new Set()) => {
    if (reaches.has(name)) return reaches.get(name);
    if (visiting.has(name)) return undefined;
    visiting.add(name);
    let found;
    for (const use of uses) {
      if (found !== undefined) break;
      if (use.definition !== name || use.main) continue;
      if (use.kind === "message") found = `sends an Objective-C message (line ${use.line})`;
      else if (use.kind === "block") found = `calls a block (line ${use.line})`;
      else if (use.kind !== "call") continue;
      else if (definitions.has(use.name) && use.name !== name && use.name !== "hostRunOnMain" && use.name !== "hostRunOnWorker") {
        const inner = mainUse(use.name, visiting);
        if (inner) found = `calls ${use.name} (line ${use.line}), which ${inner}`;
      } else if (isNative(use.name)) found = `calls the native function ${use.name} (line ${use.line})`;
      else if (/^NS[A-Z]/.test(use.name)) found = `calls the AppKit function ${use.name} (line ${use.line})`;
    }
    reaches.set(name, found);
    return found;
  };
  for (const source of goSources) {
    for (const call of source.calls) {
      if (exports.has(call.name) || callbackEntries.has(call.name)) {
        errors.push({ path: source.file, line: call.line, text: `Go calls callback ${call.name} directly; run native callbacks through hostRunOnWorker or ON_WORKER` });
      } else if (isNative(call.name) && !definitions.has(call.name)) {
        errors.push({ path: source.file, line: call.line, text: `Go calls the native function ${call.name} directly; call a main_ wrapper that runs it through hostRunOnMain or ON_MAIN` });
      } else if (definitions.has(call.name)) {
        const use = mainUse(call.name);
        if (use) errors.push({ path: source.file, line: call.line, text: `Go calls ${call.name}, which ${use} outside hostRunOnMain or ON_MAIN` });
      }
    }
  }
  const lines = errors
    .sort((a, b) => a.path.localeCompare(b.path) || a.line - b.line)
    .map((error) => `${error.path}:${error.line}: ${error.text}`);
  return lines.filter((line, index) => lines.indexOf(line) === index);
}

/**
 * The native functions of the Linux library that a host calls directly, as the host API declares them, because they use no GTK,
 * GDK or WebKitGTK state, or use it before GTK initializes; a name that ends with * covers the functions with that prefix. Each
 * value states why the function needs no thread.
 */
export const LINUX_MAIN_THREAD_FREE = {
  sp_block_async_signals: "startup masks asynchronous signals with pthread_sigmask on the calling thread, which it refuses unless that thread is the main thread, and uses no GTK state",
  sp_termination_signals_record: "startup installs the recorder of the senders of the termination signals with sigaction, which any thread may call, and uses no GTK state",
  sp_termination_signal_sender: "the routine of a termination signal reads the sender that the signal handler stored in a sig_atomic_t, which any thread reads",
  hostInstallMainThread: "startup of a host without the main-thread protocol stores the two main-thread functions before the host starts, without calling a task",
  hostMainThreadInstalled: "startup reads the two stored main-thread functions without calling a task",
  sp_main_thread_start: "the main goroutine starts the main-thread protocol on the main thread before the host starts: it records the thread, acquires the default main context and stores the task entries, without calling a task",
  sp_main_thread_worker_loop: "the worker goroutine enters the worker loop of the main-thread protocol, which runs only the steps that the main thread hands it",
  sp_main_thread_is_worker: "the worker query compares the calling thread with the worker that the protocol recorded, without GTK state",
  "sp_event_*": "the event ring and its policy are atomic state and a pipe that any thread writes and the host drains",
  sp_mono_ns: "the clock reads clock_gettime of CLOCK_MONOTONIC, which any thread reads",
  sp_observe_flush: "the observation counters are atomic, the table of the sources has a lock, and the flush writes them to the event ring",
  sp_core_root_buffer_create: "the resolver buffer is mapped with mmap in the own process, which any thread may call, and its error goes to the event ring",
  sp_core_root_buffer_release: "the resolver buffer is unmapped with munmap in the own process, which any thread may call, and its error goes to the event ring",
  sp_diagnostic_reports_directory: "the folder is read from /proc/sys/kernel/core_pattern, a file that any thread reads",
  "sp_capture_*": "the window recording and the still capture keep their state under the lock of capture.c, wait for their stills on the calling thread, and put their GTK work on the default main context with sp_ui_enqueue, so a task of hostRunOnMain that called them would hold the main thread while those stills complete",
  sp_facts_free: "the function frees a string that a native function returned",
  sp_window_facts_finish: "the host reads the GTK facts in a task of hostRunOnMain (main_sp_window_facts_begin) and, after the task, reads the order of the window from the X server through a connection of its own, which XCB allows on any thread, so the main thread does not wait for the X server",
  sp_input_source_role_identifier: "the role lookup reads a constant table of role and input source identifier strings without IBus or GTK state",
  sp_input_source_identifier_role: "the identifier lookup reads a constant table of role and input source identifier strings without IBus or GTK state",
  "sp_secret_*": "the secret store calls the synchronous functions of libsecret, each of which runs a main context of its own until the Secret Service answers, and uses no GTK state; it runs on the calling thread so that the wait for the service does not hold the main thread",
  sp_ui_enqueue: "the function attaches an idle source to the default main context, which g_source_attach does from any thread",
  sp_stall_heartbeat: "the stall watch calls it on its own thread, because a stalled main thread could not run it, and it reads atomics that the poll function of the default main context writes",
  sp_stall_schedule: "the stall watch calls it on its own thread, because a stalled main thread could not run it, and it reads /proc/self/stat, which any thread reads",
  sp_stall_await_awake: "the stall watch blocks its own thread on a condition until the default main context wakes; on the main thread the function would wait for itself",
  sp_connection_activity_hold: "the endpoint calls it on the goroutine or thread of a connection when the first connection opens and when the last one closes, and it changes a state under a lock and writes the change to the event ring",
  sp_host_callbacks_install: "startup copies the complete host callback table before native work begins, without invoking a callback or using GTK state",
  sp_host_diagnostic_callbacks_install: "diagnostic startup copies its complete callback table before diagnostic work begins, without invoking a callback or using GTK state",
  sp_log_install_fatal_handlers: "startup installs the handlers of the fatal signals with sigaction, which any thread may call, and uses no GTK state",
  sp_log_error: "the record goes through a JsonBuilder of its own to the event ring, which any thread writes, and uses no GTK state",
  sp_stall_sample: "the stall watch calls it on its own thread, because a stalled main thread could not run it, and it reads /proc, signals the other threads and unwinds their stacks with libdw, without GTK state",
  sp_x11_display_select: "startup calls it before the framework initializes GTK, which then reads the allowed backends of GDK that it stored, so no thread uses GDK and no main context runs a task yet",
};

/**
 * The indirect calls of the Linux layer outside a task of hostRunOnWorker, each as `<file> <function> <callee>`, in groups with
 * the reason why the call runs no Go function of a language host library on the main thread. An indirect call calls a function
 * pointer, which can hold a function that a host passed to the layer; such a function runs only in a task of hostRunOnWorker
 * (docs/spec/hosts.md#linux-state). A host passes a function only through installMainThread, the callback tables and the
 * functions of the host API declaration with a parameter of function type, whose functions hostFunctionErrors follows to their
 * calls in tasks of hostRunOnWorker.
 */
export const LINUX_INDIRECT_CALLS = [
  {
    reason: "hostRunOnWorker and hostRunOnMain call the two functions that a host installed with installMainThread or the task entries that the start of the main-thread protocol installed, which hand the task to the worker or to the main thread (main_thread_linux.h); they dispatch the tasks and are no host function that a task runs",
    calls: [
      "main_thread.c hostRunOnMain main",
      "main_thread.c hostRunOnWorker worker",
    ],
  },
  {
    reason: "the main-thread protocol of a Go host is the worker of hostRunOnWorker (main_thread_linux.h): it runs a task of hostRunOnWorker and a callback that the main thread enters on the worker (runStep, runOnWorkerTask), enters a callback that another thread enters on that thread (sp_main_thread_callback), makes a call that purego prepared or a task of hostRunOnMain on the main thread (runOnMain), and runs the loop of the framework on the main thread and hands its end to the callback hook, which runs it on the worker (sp_main_thread_run); enterFunction is crosscall2 and callFunction syscallX, which the start received",
    calls: [
      "main_thread.c runOnMain callFunction",
      "main_thread.c runOnMain record->function",
      "main_thread.c runOnWorkerTask task",
      "main_thread.c runStep enterFunction",
      "main_thread.c runStep record->function",
      "main_thread.c sp_main_thread_callback enterFunction",
      "main_thread.c sp_main_thread_run ended",
      "main_thread.c sp_main_thread_run loop",
    ],
  },
  {
    reason: "the handler of a signal calls the earlier handler that sigaction returned when the library installed its own, which the C runtime, GLib or another library installed and which is no function of a host",
    calls: [
      "application_log.c fatalSignal previous.__sigaction_handler.sa_handler",
      "application_log.c fatalSignal previous.__sigaction_handler.sa_sigaction",
      "signals.c recordTermination earlier.__sigaction_handler.sa_handler",
      "signals.c recordTermination earlier.__sigaction_handler.sa_sigaction",
    ],
  },
  {
    reason: "the function chains up to the method of the parent class or of the class of the widget, a function of GTK, GIO or WebKitGTK that the GObject type system holds",
    calls: [
      "document_blur.c drawBlurred widget->g_class->draw",
      "document_scheme.c coreStreamFinalize g_type_check_class_cast()->finalize",
      "document_scheme.c fileStreamClose g_type_check_class_cast()->close_fn",
      "document_scheme.c fileStreamFinalize g_type_check_class_cast()->finalize",
      "webview_geometry.c clipFixedDraw g_type_check_class_cast()->draw",
      "webview_geometry.c clipFixedFinalize g_type_check_class_cast()->finalize",
      "webview_geometry.c viewDraw view->g_class->draw",
      "webview_input_method.c finalize g_type_check_class_cast()->finalize",
      "webview_paint.c drawFullHeight widget->g_class->draw",
    ],
  },
  {
    reason: "the function calls a clock or a schedule that only a native test sets (sp_event_test_set_report_clock, sp_event_test_set_gated_schedule, sp_observe_test_set_clock, sp_stall_set_blocked_hook_for_test), and no host binds these setters",
    calls: [
      "event_ring.c reportGated readNow",
      "event_ring.c wakeWriterForCount schedule",
      "observe.c monotonicNs readNow",
      "stall_watch.c sp_stall_await_awake blocked",
    ],
  },
  {
    reason: "observe.c calls the GLib handler, emission hook, filter, deadline or JSON builder that a module of the layer registered through it and the poll function of GLib around which it measures, and on Linux only modules of the layer register reports with sp_event_on_policy; no host binds these registrations",
    calls: [
      "event_ring.c sp_event_set_policy policyReports[]",
      "observe.c deliverDbusSignal delivery->handler",
      "observe.c deliverFd delivery->handler",
      "observe.c deliverFilter delivery->filter",
      "observe.c deliverHook delivery->hook",
      "observe.c dispatchDeadline deadline->handler",
      "observe.c objectText build",
      "observe.c observedPoll earlierPoll",
      "observe.c observedPoll pollAfter",
      "observe.c observedPoll pollBefore",
    ],
  },
  {
    reason: "the watch thread of the GLib main context polls through the poll function of the default main context, which is g_poll or the poll function of observe.c that wraps it (sp_observe_main_poll), as g_main_context_iteration polls; no host installs a poll function",
    calls: [
      "main_context.c watch poll",
    ],
  },
  {
    reason: "the main queue runs the steps that the layer enqueues with sp_ui_enqueue: the capture steps of capture.c, and nativeUIRun of host_api_ui_queue.c, which runs the host callback in a task of hostRunOnWorker",
    calls: [
      "capture.c onMain step",
      "capture.c runQueuedStep queued->step",
      "capture.c runRecordingStep queued->step",
      "ui_queue.c runQueuedCall call->callback",
    ],
  },
  {
    reason: "the pointer holds a function of the Linux layer or of a native test: no host binds the native function that takes it, and the host API functions pass functions of their units, which run each host callback in a task of hostRunOnWorker (the rule of the registered host callbacks)",
    calls: [
      "appearance.c settingChanged appearanceReport",
      "document_capture.c deliver run->reply",
      "document_capture.c refuseCapture refusal->reply",
      "document_capture.c scrollFinished run->moved",
      "document_capture.c snapshotFinished run->taken",
      "document_page.c boxesMeasured call->reply",
      "document_page.c pressed region->event",
      "document_page.c refuseBoxes refusal->reply",
      "document_page.c scriptFinished call->done",
      "document_page.c sendMessage region->message",
      "document_page.c sendStream region->stream",
      "document_page.c sp_document_query reply",
      "document_region.c deliver region->changed",
      "document_region.c finishStoreEnd end->closed",
      "document_region.c processTerminated region->viewEnded",
      "document_region.c responsivenessChanged region->viewResponsiveness",
      "document_region.c sp_document_store_close closed",
      "document_region.c viewMessaged region->viewMessage",
      "document_view.c sp_core_root_resolve coreRootResolver",
      "file_drop.c deliver receiver->event",
      "file_drop.c sp_window_file_drop previous",
      "file_drop.c webviewDisposed receiver->release",
      "host_api_layout.c sp_host_presentation_complete presented",
      "image_region.c deliver region->event",
      "image_region.c regionDestroyed region->released",
      "image_region.c reportFrame region->event",
      "image_region.c sp_region_present region->released",
      "input_inject.c activateWindow done",
      "input_inject.c finishActivation wait->done",
      "input_inject.c finishScroll wait->done",
      "input_inject.c heldDone done",
      "input_inject.c pointerThen done",
      "input_inject.c requestAnswered request->done",
      "input_inject.c requestWindowDestroyed request->done",
      "input_inject.c sp_input_activate_at done",
      "input_reference.c reply done",
      "input_reference.c sp_input_reference done",
      "input_source.c finish wait->adopted",
      "input_source.c finishMatching failure",
      "input_source.c finishMatching matches",
      "input_source.c sp_input_source_select_and_await adopted",
      "memory_pressure.c receive reportFunction",
      "mouse_buttons.c rawButton reported",
      "mouse_buttons.c sp_mouse_buttons_watch changed",
      "notifications.c answerDelivered answer->done",
      "notifications.c emitObject handler",
      "process_exit.c answer done",
      "quit_request.c queryEnd requestFunction",
      "surface_layout.c answerRequest request->ready",
      "surface_layout.c answerSettled done",
      "surface_layout.c askPresentation presentation->present",
      "surface_layout.c deliverDrawn done->done",
      "surface_layout.c endClosedJoin join->ended",
      "surface_layout.c endPresentationWait wait->done",
      "surface_layout.c endViewJoins join->ended",
      "surface_layout.c joinPresented join->ended",
      "surface_layout.c refreshFrame done",
      "surface_layout.c releasePresentation presentation->ended",
      "surface_layout.c sp_surface_layout_after_drawn done",
      "surface_layout.c sp_surface_layout_after_refresh done",
      "surface_layout.c sp_surface_layout_after_settled done",
      "surface_layout.c sp_surface_layout_ended layoutEnded",
      "surface_layout.c sp_surface_layout_started layoutStarted",
      "surface_layout.c tracedPresented done",
      "webview_dialogs.c ask hold->requested",
      "webview_dialogs.c downloadEnded request->answered",
      "webview_dialogs.c sp_dialog_answer answered",
      "webview_geometry.c objectsCounted call->done",
      "webview_geometry.c sp_webview_count_objects done",
      "webview_input.c endAll token->ended",
      "webview_input.c finishWait wait->done",
      "webview_input.c webviewInputObserveEnd ended",
      "webview_input.c webviewInputSendThen done",
      "webview_input.c webviewInputSendThen send",
      "window_fullscreen.c answer done",
      "window_fullscreen.c sp_window_fullscreen done",
      "window_keyboard.c dropPiece piece->deliver",
      "window_keyboard.c giveKeys piece->deliver",
      "window_objects.c settle waiter->done",
      "window_observation.c cursorChanged observation->changed",
      "window_observation.c endOcclusion observation->release",
      "window_observation.c focusSet observation->changed",
      "window_observation.c judge observation->changed",
      "window_observation.c scaleNotified observation->changed",
      "window_observation.c scaleWindowDestroyed observation->release",
      "window_reveal.c revealEnd waiter.done",
      "window_reveal.c sp_window_after_reveal done",
      "window_reveal.c sp_window_show showHold.held",
    ],
  },
];

const linuxMainThreadFree = (name) => Object.keys(LINUX_MAIN_THREAD_FREE)
  .some((key) => key.endsWith("*") ? name.startsWith(key.slice(0, -1)) : name === key);

// GTK, GDK, WebKitGTK and the JavaScriptCore of WebKitGTK are not thread safe: their functions run only on the thread of the default
// main context, the main thread (docs/spec/hosts.md#linux-state). A function of these libraries is a toolkit function of the audit,
// as an NS function is on macOS.
const TOOLKIT_FUNCTION = /^(?:gtk|gdk|webkit|jsc)_/;
const TOOLKIT_NAMES = { gtk: "GTK", gdk: "GDK", webkit: "WebKitGTK", jsc: "JavaScriptCore" };
const LINUX_WRAPPERS = new Set(["hostRunOnWorker", "hostRunOnMain"]);

/**
 * Returns the text of the callee of an indirect call: a variable, a member of a structure (`observation->changed`), an element of
 * an array (`steps[]`) or a call result, through casts and parentheses.
 */
function calleeText(node) {
  if (node === undefined) return "?";
  switch (node.kind) {
    case "DeclRefExpr": return node.referencedDecl?.name ?? "?";
    case "MemberExpr": return `${calleeText(node.inner?.[0])}${node.isArrow ? "->" : "."}${node.name}`;
    case "ArraySubscriptExpr": return `${calleeText(node.inner?.[0])}[]`;
    case "CallExpr": return `${calleeText(node.inner?.[0])}()`;
    case "UnaryOperator": return node.opcode === "*" ? `*${calleeText(node.inner?.[0])}` : calleeText(node.inner?.[0]);
    case "ImplicitCastExpr":
    case "CStyleCastExpr":
    case "ParenExpr": return calleeText(node.inner?.[0]);
    default: return node.kind;
  }
}

/** Returns the name of the function that the expression `node` names, through casts and parentheses, or undefined. */
function referencedFunction(node) {
  if (node === undefined) return undefined;
  if (node.kind === "DeclRefExpr") return node.referencedDecl?.kind === "FunctionDecl" ? node.referencedDecl.name : undefined;
  if (node.kind === "ImplicitCastExpr" || node.kind === "CStyleCastExpr" || node.kind === "ParenExpr" || node.kind === "UnaryOperator") {
    return referencedFunction(node.inner?.[0]);
  }
  return undefined;
}

/**
 * Returns the errors of the main-thread rule of the Linux layer of packages/native, which both language host libraries call
 * through the host API declaration. A task of main_thread_linux.h is a C function that hostRunOnWorker or hostRunOnMain receives
 * with its context, because Linux has no blocks, so a task of the audit is a function whose name is the first argument of one of
 * those calls, and a use runs in a task when the definition of the task holds it:
 *
 * - A registered host callback (sp_host_callback_*, sp_host_diagnostic_callback_*) is referenced only in a task of
 *   hostRunOnWorker, so its Go or Rust function runs on the worker while the main thread waits in C.
 * - A task of hostRunOnWorker calls no native function and no GTK, GDK, WebKitGTK or JavaScriptCore function.
 * - A host API function that a host_api implementation or webview.c defines calls no native function and no GTK, GDK, WebKitGTK
 *   or JavaScriptCore function outside a task of hostRunOnMain, directly or through another function of its unit; a task is not
 *   called, so the audit does not follow the reference that passes it to hostRunOnMain.
 * - A host API function that those units do not define is a function of a system library, or a native function or a toolkit
 *   function that LINUX_MAIN_THREAD_FREE lists with its reason.
 * - An indirect call, whose callee is no function declaration but a function pointer, a member of a structure or an element of
 *   an array, runs in a task of hostRunOnWorker or in the definition of a registered host callback, unless indirectCalls
 *   (LINUX_INDIRECT_CALLS for the check) names it with its reason; a name of the list that names no such call is an error.
 * - A function of a host that a parameter of function type of a declared function takes is called only in a task of
 *   hostRunOnWorker, wherever the layer keeps it (hostFunctionErrors).
 *
 * clang reads each C file of the layer with the toolkit headers of the Linux library (nativeSyntaxTree of
 * scripts/platform/platform.js) and dumps its AST as JSON, with the macros expanded and each called function resolved to its
 * declaration; a function that a header of packages/native declares is a native function. A static function is known by its unit
 * and its name, because several units define static functions of the same name.
 */
async function auditLinuxFolder(folder, paths, platform, indirectCalls) {
  const units = paths.filter((path) => LINUX_IMPLEMENTATIONS.test(path)).sort();
  if (units.length === 0) return [];
  const entries = hostApiFunctions(readFileSync(join(folder, HOST_API), "utf8"));
  const nativeFolder = join(folder, "packages/native/");
  const includes = [join(nativeFolder, "include/"), join(folder, LINUX_LAYER)];
  const native = new Set();
  const callbackEntries = new Set();
  // The definitions by key (`<unit>#<name>` for a static function, the name otherwise) and the static names of each unit.
  const definitions = new Map();
  const statics = new Map(units.map((unit) => [unit, new Set()]));
  const workerTasks = new Set();
  const mainTasks = new Set();
  const uses = [];
  // The declarations of the host API name the native function of each entry that no unit defines.
  writeFileSync(join(folder, HOST_API_UNIT), '#include "host_api.h"\n');
  statics.set(HOST_API_UNIT, new Set());
  const dumps = [];
  for (const unit of [...units, HOST_API_UNIT]) {
    let dump;
    try {
      dump = await nativeSyntaxTree(unit, { platform, cwd: folder, defines: [], includes });
    } catch (error) {
      if (error instanceof PlatformOperationNotImplemented) throw error;
      throw new Error(`${unit}: clang failed: ${error.stderr || error.message}`, { cause: error });
    }
    dumps.push({ unit, nodes: astNodes(JSON.parse(dump)) });
  }
  for (const { unit, nodes } of dumps) {
    const main = join(folder, unit);
    for (const entry of nodes) {
      const { node } = entry;
      const place = entry.place && { ...entry.place, file: entry.place.file === undefined ? undefined : resolve(folder, entry.place.file) };
      if (node.kind === "FunctionDecl" && place?.file?.startsWith(nativeFolder) && place.file !== main) native.add(node.name);
      if (node.kind === "FunctionDecl" && place?.file === join(nativeFolder, "include/host_callbacks.h")
          && (node.name?.startsWith("sp_host_callback_") || node.name?.startsWith("sp_host_diagnostic_callback_"))) callbackEntries.add(node.name);
      if (place?.file !== main) continue;
      if (node.kind === "FunctionDecl" && node.storageClass === "static") statics.get(unit).add(node.name);
      if (node.kind === "FunctionDecl" && LINUX_HOST_API_UNITS.test(unit) && node.inner?.some((child) => child.kind === "CompoundStmt")) {
        definitions.set(node.storageClass === "static" ? `${unit}#${node.name}` : node.name, { path: unit, line: place.line, name: node.name });
      }
    }
  }
  const key = (unit, name) => statics.get(unit)?.has(name) ? `${unit}#${name}` : name;
  for (const { unit, nodes } of dumps) {
    const main = join(folder, unit);
    for (const entry of nodes) {
      const { node } = entry;
      const place = entry.place && { ...entry.place, file: entry.place.file === undefined ? undefined : resolve(folder, entry.place.file) };
      if (place?.file !== main) continue;
      const definition = entry.parents.findLast((parent) => parent.kind === "FunctionDecl")?.name;
      if (definition === undefined) continue;
      const at = { path: unit, line: place.line, definition: key(unit, definition) };
      if (node.kind === "DeclRefExpr" && node.referencedDecl?.kind === "FunctionDecl") uses.push({ kind: "reference", name: node.referencedDecl.name, ...at });
      if (node.kind !== "CallExpr") continue;
      if (referencedFunction(node.inner?.[0]) === undefined) uses.push({ kind: "indirect", callee: calleeText(node.inner?.[0]), ...at });
      const name = calleeName(node);
      if (name === undefined) continue;
      uses.push({ kind: "call", name, target: key(unit, name), ...at });
      if (LINUX_WRAPPERS.has(name)) {
        const task = referencedFunction(node.inner?.[1]);
        if (task !== undefined) (name === "hostRunOnWorker" ? workerTasks : mainTasks).add(key(unit, task));
      }
    }
  }
  const isNative = (name) => native.has(name) && !callbackEntries.has(name) && !linuxMainThreadFree(name) && !LINUX_WRAPPERS.has(name);
  const toolkit = (name) => TOOLKIT_FUNCTION.test(name) && !linuxMainThreadFree(name);
  const toolkitName = (name) => TOOLKIT_NAMES[name.slice(0, name.indexOf("_"))];
  const errors = [];
  // A registered host callback runs only in a task of hostRunOnWorker (the rule below), so its definition calls the installed host
  // function on the worker.
  const onWorker = (definition) => workerTasks.has(definition) || callbackEntries.has(definition);
  const named = new Set();
  for (const group of indirectCalls) {
    if (!group.reason) errors.push({ path: "scripts/check-host-files.mjs", line: 0, text: `LINUX_INDIRECT_CALLS names ${group.calls.join(", ")} without a reason` });
    for (const name of group.calls) {
      if (named.has(name)) errors.push({ path: "scripts/check-host-files.mjs", line: 0, text: `LINUX_INDIRECT_CALLS names ${name} twice` });
      named.add(name);
    }
  }
  const listed = new Set();
  for (const use of uses) {
    if (use.kind !== "indirect" || onWorker(use.definition)) continue;
    const function_ = use.definition.slice(use.definition.indexOf("#") + 1);
    const name = `${use.path.slice(LINUX_LAYER.length)} ${function_} ${use.callee}`;
    if (named.has(name)) listed.add(name);
    else errors.push({ path: use.path, line: use.line, text: `${function_} calls ${use.callee} outside a task of hostRunOnWorker; run a host function in a task of hostRunOnWorker or list the call with its reason in LINUX_INDIRECT_CALLS` });
  }
  for (const name of [...named].filter((name) => !listed.has(name)).sort()) {
    errors.push({ path: "scripts/check-host-files.mjs", line: 0, text: `LINUX_INDIRECT_CALLS names ${name}, which is no indirect call of the Linux layer outside a task of hostRunOnWorker` });
  }
  for (const use of uses) {
    if (use.kind === "reference" && callbackEntries.has(use.name) && !workerTasks.has(use.definition)) {
      errors.push({ path: use.path, line: use.line, text: `${use.name} is a registered host callback and is referenced outside a task of hostRunOnWorker` });
    }
    if (use.kind === "call" && workerTasks.has(use.definition) && (isNative(use.name) || toolkit(use.name))) {
      const task = definitions.get(use.definition)?.name ?? use.definition;
      errors.push({ path: use.path, line: use.line, text: `${use.name} runs on the worker in the task ${task} of hostRunOnWorker; run it through hostRunOnMain` });
    }
  }
  // Returns the chain of calls by which the function of the key runs a native or a toolkit function on its calling thread.
  const found = new Map();
  const callingThreadUse = (definition, visiting = new Set()) => {
    if (found.has(definition)) return found.get(definition);
    if (visiting.has(definition)) return undefined;
    visiting.add(definition);
    let chain;
    for (const use of uses) {
      if (chain !== undefined) break;
      if (use.definition !== definition || use.kind !== "call" || LINUX_WRAPPERS.has(use.name)) continue;
      if (definitions.has(use.target) && use.target !== definition) {
        const inner = callingThreadUse(use.target, visiting);
        if (inner) chain = `calls ${use.name} (line ${use.line}), which ${inner}`;
      } else if (isNative(use.name)) chain = `calls the native function ${use.name} (line ${use.line})`;
      else if (toolkit(use.name)) chain = `calls the ${toolkitName(use.name)} function ${use.name} (line ${use.line})`;
    }
    found.set(definition, chain);
    return chain;
  };
  for (const name of entries) {
    const defined = definitions.get(name);
    if (defined !== undefined) {
      const chain = callingThreadUse(name);
      if (chain) errors.push({ path: defined.path, line: defined.line, text: `the host API function ${name} ${chain} outside a task of hostRunOnMain` });
    } else if (isNative(name) || toolkit(name)) {
      errors.push({ path: HOST_API, line: 0, text: `the host API declares the native function ${name}, which a host calls directly; list it with its reason in LINUX_MAIN_THREAD_FREE or declare a host API function that runs it through hostRunOnMain` });
    }
  }
  errors.push(...hostFunctionErrors(dumps, folder, entries, key, workerTasks, named));
  const lines = errors
    .sort((a, b) => a.path.localeCompare(b.path) || a.line - b.line)
    .map((error) => error.line === 0 ? `${error.path}: ${error.text}` : `${error.path}:${error.line}: ${error.text}`);
  return lines.filter((line, index) => lines.indexOf(line) === index);
}

// The expressions through which the value of a function pointer passes unchanged: casts, parentheses and the dereference of the
// pointer, which a call of (*pointer)(...) makes.
const TRANSPARENT = new Set(["ImplicitCastExpr", "CStyleCastExpr", "ParenExpr"]);
const transparent = (node) => TRANSPARENT.has(node.kind) || (node.kind === "UnaryOperator" && node.opcode === "*");
/** Returns whether a type of the clang AST is a pointer to a function, after its typedefs. */
const functionPointer = (type) => /\(\*\)\s*\(/.test(type?.desugaredQualType ?? type?.qualType ?? "");

/**
 * Returns the errors of the functions of a host that the functions of the host API declaration take. A parameter of function type
 * of a declared function that the layer defines holds a function of a host, which runs only in a task of hostRunOnWorker
 * (docs/spec/hosts.md#linux-state). The audit follows the value of each such parameter through every unit of the layer, from the
 * parameter to the places that hold it, the carriers: an assignment and the initializer of a variable carry it to the variable or
 * to the field of a structure, an element of the initializer of a structure carries it to the field of that element, and an
 * argument of a call of a function that the layer defines carries it to the parameter of that function. A field is known by the
 * place of its declaration, so a field of a header is one carrier in every unit. A call of a carrier outside a task of
 * hostRunOnWorker is an error, and so is a carrier that a function returns, passes to a function that the layer does not define or
 * stores in a place that is no variable and no field, because the audit does not follow the value there. A carrier that a
 * condition or a comparison reads holds no call. A call that listedCalls names, the calls of LINUX_INDIRECT_CALLS with their reason,
 * is no error: the main-thread protocol calls the functions of purego that its start received, which finish a call and enter a
 * callback on the thread that the protocol chose.
 */
function hostFunctionErrors(dumps, folder, entries, key, workerTasks, listedCalls) {
  const declared = new Set(entries);
  const errors = [];
  // The origin of each carrier, as the text of the parameter of the declared function from which its value comes.
  const carriers = new Map();
  const defined = new Set();
  const read = dumps.map(({ unit, nodes }) => {
    const main = join(folder, unit);
    const byId = new Map();
    const fields = new Map();
    const parameters = new Map();
    const records = new Map();
    const typedefs = new Map();
    const named = new Map();
    const own = [];
    for (const entry of nodes) {
      const { node } = entry;
      if (node.id !== undefined) byId.set(node.id, node);
      if (node.kind === "FieldDecl" && entry.place) fields.set(node.id, `${resolve(folder, entry.place.file)}:${entry.place.line}:${node.name}`);
      if (node.kind === "RecordDecl" && node.completeDefinition) {
        records.set(node.id, (node.inner ?? []).filter((child) => child.kind === "FieldDecl").map((child) => child.id));
        if (node.name) named.set(node.name, node.id);
      }
      if (node.kind === "TypedefDecl") {
        const find = (child) => child.ownedTagDecl?.kind === "RecordDecl" ? child.ownedTagDecl.id
          : child.decl?.kind === "RecordDecl" ? child.decl.id : (child.inner ?? []).map(find).find((id) => id !== undefined);
        const record = find(node);
        if (record !== undefined) typedefs.set(node.id, record);
      }
      const place = entry.place && resolve(folder, entry.place.file ?? "");
      if (place !== main) continue;
      own.push(entry);
      if (node.kind === "FunctionDecl" && node.inner?.some((child) => child.kind === "CompoundStmt")) {
        const function_ = key(unit, node.name);
        defined.add(function_);
        const params = (node.inner ?? []).filter((child) => child.kind === "ParmVarDecl");
        params.forEach((param, index) => {
          parameters.set(param.id, `${function_}#${index}`);
          if (declared.has(node.name) && functionPointer(param.type)) {
            carriers.set(`${function_}#${index}`, `the function ${param.name ?? `of the parameter ${index + 1}`} that a host passes to ${node.name}`);
          }
        });
      }
    }
    // The carrier of an expression: a parameter, a variable of the unit or a field of a structure.
    const carrier = (node) => {
      if (node?.kind === "DeclRefExpr" && node.referencedDecl?.kind === "ParmVarDecl") return parameters.get(node.referencedDecl.id);
      if (node?.kind === "DeclRefExpr" && node.referencedDecl?.kind === "VarDecl") return `${unit}@${node.referencedDecl.id}`;
      if (node?.kind === "MemberExpr") return fields.get(node.referencedMemberDecl);
      return undefined;
    };
    const record = (type) => {
      if (type?.typeAliasDeclId !== undefined) return records.get(typedefs.get(type.typeAliasDeclId));
      const tag = /^struct (\w+)$/.exec(type?.qualType ?? "");
      return tag ? records.get(named.get(tag[1])) : undefined;
    };
    return { unit, own, carrier, record, fields, byId };
  });
  const calls = [];
  const failures = new Map();
  const fail = (path, line, text) => failures.set(`${path}:${line}:${text}`, { path, line, text });
  for (let changed = true; changed;) {
    changed = false;
    const carry = (target, origin) => {
      if (target === undefined || carriers.has(target)) return;
      carriers.set(target, origin);
      changed = true;
    };
    for (const { unit, own, carrier, record, fields } of read) {
      for (const entry of own) {
        const origin = carriers.get(carrier(entry.node));
        if (origin === undefined) continue;
        let child = entry.node;
        let index = entry.parents.length - 1;
        while (index >= 0 && transparent(entry.parents[index])) child = entry.parents[index--];
        const parent = entry.parents[index];
        const function_ = entry.parents.findLast((node) => node.kind === "FunctionDecl")?.name;
        const at = { path: unit, line: entry.place.line, function_, definition: function_ === undefined ? undefined : key(unit, function_) };
        if (parent === undefined) continue;
        if (parent.kind === "CallExpr" && parent.inner?.[0] === child) {
          calls.push({ ...at, callee: calleeText(parent.inner[0]), origin });
        } else if (parent.kind === "CallExpr") {
          const callee = referencedFunction(parent.inner?.[0]);
          const target = callee === undefined ? undefined : key(unit, callee);
          if (target !== undefined && defined.has(target)) carry(`${target}#${parent.inner.indexOf(child) - 1}`, origin);
          else fail(at.path, at.line, `${function_} passes ${origin} to ${callee ?? calleeText(parent.inner?.[0])}, which the Linux layer does not define, so the audit does not follow it`);
        } else if (parent.kind === "BinaryOperator" && parent.opcode === "=" && parent.inner?.[1] === child) {
          let target = parent.inner[0];
          while (transparent(target)) target = target.inner?.[0];
          const stored = carrier(target);
          if (stored === undefined) fail(at.path, at.line, `${function_} stores ${origin} in ${calleeText(target)}, which is no variable and no field, so the audit does not follow it`);
          else carry(stored, origin);
        } else if (parent.kind === "VarDecl") {
          carry(`${unit}@${parent.id}`, origin);
        } else if (parent.kind === "InitListExpr") {
          const field = record(parent.type)?.[parent.inner.indexOf(child)];
          if (field === undefined) fail(at.path, at.line, `${function_} initializes ${parent.type?.qualType} with ${origin}, whose field the audit does not find`);
          else carry(fields.get(field), origin);
        } else if (parent.kind === "ReturnStmt") {
          fail(at.path, at.line, `${function_} returns ${origin}, so the audit does not follow it`);
        }
      }
    }
  }
  for (const call of calls) {
    if (call.definition !== undefined && workerTasks.has(call.definition)) continue;
    if (listedCalls.has(`${call.path.slice(LINUX_LAYER.length)} ${call.function_} ${call.callee}`)) continue;
    fail(call.path, call.line, `${call.function_} calls ${call.callee}, which holds ${call.origin}, outside a task of hostRunOnWorker; run the function of the host in a task of hostRunOnWorker`);
  }
  errors.push(...failures.values());
  return errors;
}

// The Linux layer of the Go language host library binds the functions of the shared native library through purego with hand-written
// function types (bind of native.go), so the binding audit compares each of them with the C declaration of its symbol.
const GO_LINUX_LAYER = "packages/host/go/src/platform/linux/";
const goLinuxBinding = (path) => path.startsWith(GO_LINUX_LAYER) && !path.slice(GO_LINUX_LAYER.length).includes("/")
  && path.endsWith(".go") && !path.endsWith("_test.go");
// The headers that declare the functions of the Linux library: every header of its Linux layer, the host API declaration and the
// host callback table. The other headers of include/ hold the blocks of the darwin layer, which a C compiler rejects.
const LINUX_DECLARATION_HEADERS = ["host_api.h", "host_callbacks.h"];
// The Linux layers of the Rust language host library and of the Tauri and GPUI framework adapters bind the functions of the shared
// native library in extern blocks, which the Rust linker resolves against the library, and call GTK through gtk-rs; their test files
// bind test functions of the library.
const RUST_LINUX_LAYERS = ["packages/host/rust/src/platform/linux/", "packages/host/tauriv2/src/platform/linux/",
  "packages/host/gpuikit/src/platform/linux/"];
const rustLinuxBinding = (path) => RUST_LINUX_LAYERS.some((layer) => path.startsWith(layer) && !path.slice(layer.length).includes("/"))
  && path.endsWith(".rs") && !path.endsWith("_test.rs");
// The test support of the hosts on Linux: the Go and Rust files of a tests/ folder of a host package under a linux/ folder or with
// the suffix _linux.go, and the test files of the Linux layers. No framework runs in a test, so the test support starts GTK, runs
// the default main context and makes windows and web views in place of the framework (docs/spec/hosts.md#x11-display).
const HOST_TESTS = /^packages\/host\/[^/]+\/tests\/(?:.+\/)?(?:linux\/.+|[^/]+_linux)\.(?:go|rs)$/;
const goTestSupport = (path) => path.endsWith(".go") && (HOST_TESTS.test(path)
  || (path.startsWith(GO_LINUX_LAYER) && !path.slice(GO_LINUX_LAYER.length).includes("/") && path.endsWith("_test.go")));
const rustTestSupport = (path) => path.endsWith(".rs") && (HOST_TESTS.test(path)
  || RUST_LINUX_LAYERS.some((layer) => path.startsWith(layer) && !path.slice(layer.length).includes("/") && path.endsWith("_test.rs")));
const bindingSource = (path) => goLinuxBinding(path) || rustLinuxBinding(path) || goTestSupport(path) || rustTestSupport(path)
  || LINUX_HEADERS.test(path) || path === HOST_API;
// The probes are declarations of the unit whose types clang writes without the typedefs of their top level.
const PUREGO_PROBE = "sp_purego_probe_";
const PUREGO_UNIT = "purego_bindings.c";

/**
 * The functions of the system libraries that the Linux layer of the Go language host library binds, each with the header that
 * declares it. Every other bound symbol is a function that a header of the Linux layer of packages/native, host_api.h or
 * host_callbacks.h declares.
 */
export const LINUX_SYSTEM_FUNCTIONS = {
  free: "stdlib.h",
  strdup: "string.h",
  getpwuid_r: "pwd.h",
};

// A host calls GTK, GDK, WebKitGTK, JavaScriptCore and GLib, with GObject and GIO, whose functions share the prefix g_, only through
// the functions of the Linux library that the host API declares, so the rules of that declaration decide their thread and their
// order; a binding of a function of these libraries by a host is refused, whatever thread the function needs.
const HOST_TOOLKIT_BINDING = /^(?:gtk|gdk|webkit|jsc|g)_/;
const HOST_TOOLKIT_NAMES = { ...TOOLKIT_NAMES, g: "GLib" };

/**
 * The toolkit functions that a function of the Linux library that the host API declares calls, each with that declared function
 * and the last segments of the path of the gtk-rs function that calls it, which the gtk crate re-exports from the gdk crate. A host
 * and its test support call the declared function, so that one function of the library is the one path of the fact that it makes
 * (docs/spec/hosts.md#x11-display). The other gtk-rs calls of the Rust layers call toolkit functions that no declared function
 * makes, and the test support binds the other toolkit functions in place of the framework.
 */
export const LIBRARY_TOOLKIT_CALLS = [
  { toolkit: "gdk_set_allowed_backends", declared: "sp_x11_display_select", gtkRs: ["gdk", "set_allowed_backends"] },
];

const RAW_FFI_MODULE = (segment) => segment === "ffi" || segment.endsWith("_ffi") || segment.endsWith("_sys");

/**
 * The paths of the code of a Rust source from its facts of readRust, each with the segments that its use items give it: a path
 * whose first segment a use item names or renames starts with the path of that item, and a path of one segment also stands for
 * that segment under each glob of the file.
 */
function resolvedRustPaths({ uses, paths }) {
  const named = new Map();
  const globs = [];
  for (const use of uses) {
    if (use.glob) globs.push(use.path);
    else if (use.alias !== "_") named.set(use.alias ?? use.path.at(-1), use.path);
  }
  return paths.flatMap(({ line, segments }) => {
    const [first, ...rest] = segments;
    if (named.has(first)) return [{ line, segments: [...named.get(first), ...rest] }];
    if (rest.length === 0) return [{ line, segments }, ...globs.map((prefix) => ({ line, segments: [...prefix, first] }))];
    return [{ line, segments }];
  });
}

// The scalar types of C and of Go as class, size in bytes and signedness, for the LP64 data model of the 64-bit Linux systems that
// purego supports. The signedness of char is that of the system, so a char takes a Go integer of either signedness.
const C_SCALARS = {
  _Bool: ["bool", 1, false],
  char: ["int", 1, undefined],
  "signed char": ["int", 1, true],
  "unsigned char": ["int", 1, false],
  short: ["int", 2, true],
  "unsigned short": ["int", 2, false],
  int: ["int", 4, true],
  "unsigned int": ["int", 4, false],
  long: ["int", 8, true],
  "unsigned long": ["int", 8, false],
  "long long": ["int", 8, true],
  "unsigned long long": ["int", 8, false],
  float: ["float", 4, true],
  double: ["float", 8, true],
};
const GO_SCALARS = {
  bool: ["bool", 1, false],
  int8: ["int", 1, true],
  uint8: ["int", 1, false],
  byte: ["int", 1, false],
  int16: ["int", 2, true],
  uint16: ["int", 2, false],
  int32: ["int", 4, true],
  uint32: ["int", 4, false],
  int64: ["int", 8, true],
  uint64: ["int", 8, false],
  int: ["int", 8, true],
  uint: ["int", 8, false],
  uintptr: ["int", 8, false],
  float32: ["float", 4, true],
  float64: ["float", 8, true],
};
// The Go types that hold an address of any type.
const GO_ADDRESSES = new Set(["unsafe.Pointer", "uintptr"]);
const HOST_LAYOUT = "structs.HostLayout";

/** A type name that the audit has not resolved yet: a typedef that a probe resolves, or a struct tag whose definition it reads. */
class PendingType extends Error {
  constructor(kind, name) {
    super(`${kind} ${name} is not resolved`);
    this.kind = kind;
    this.name = name;
  }
}

/** Returns the position of the opening parenthesis of the last parenthesized group of a C type text that ends with ")". */
function lastGroup(text) {
  let depth = 0;
  for (let index = text.length - 1; index >= 0; index -= 1) {
    if (text[index] === ")") depth += 1;
    else if (text[index] === "(" && --depth === 0) return index;
  }
  return -1;
}

/**
 * Returns the C type of a type text as clang writes it: void, a scalar, a pointer to a type, a struct or union, a function or an
 * enum. A typedef takes its type from typedefs; a typedef that it lacks throws PendingType.
 */
function cType(text, typedefs) {
  const plain = text.replace(/\b(?:restrict|__restrict|volatile)\b/g, " ").replace(/\s+/g, " ").trim();
  if (plain.endsWith(")")) return /\(\*\)$/.test(plain.slice(0, lastGroup(plain)).trim()) ? { kind: "pointer", pointee: { kind: "function" }, constant: false } : { kind: "function" };
  const pointer = /^(.*)\*(?: const)?$/.exec(plain);
  if (pointer) {
    const pointee = pointer[1].trim();
    const constant = /^const\b|\bconst$/.test(pointee);
    return { kind: "pointer", pointee: cType(pointee.replace(/^const\b|\bconst$/g, "").trim(), typedefs), constant };
  }
  const base = plain.replace(/\bconst\b/g, " ").replace(/\s+/g, " ").trim();
  if (base === "void") return { kind: "void" };
  if (Object.hasOwn(C_SCALARS, base)) {
    const [kind, size, signed] = C_SCALARS[base];
    return { kind: "scalar", class: kind, size, signed };
  }
  const tag = /^(struct|union) (\S+)$/.exec(base);
  if (tag) return { kind: tag[1], tag: tag[2] };
  if (/^enum /.test(base)) return { kind: "enum" };
  if (!typedefs.has(base)) throw new PendingType("typedef", base);
  const target = typedefs.get(base);
  return typeof target === "string" ? cType(target, typedefs) : target;
}

/**
 * Returns undefined when the Go type go holds the C type c, and otherwise the reason that follows the two type texts in the error,
 * which is empty when the types differ in kind. A parameter or a result (place "value") passes a scalar by its class, size and
 * signedness and an address by any of its Go forms; a pointed type or a field of a struct (place "memory") is compared by its class
 * and size. A struct needs the field structs.HostLayout and the fields of the C struct in their order.
 */
function goHolds(c, go, place, resolved) {
  if (c.kind === "scalar") {
    const scalar = go.kind === "name" ? GO_SCALARS[go.name] : undefined;
    if (scalar === undefined || scalar[0] !== c.class || scalar[1] !== c.size) return "";
    return place === "value" && c.signed !== undefined && scalar[2] !== c.signed ? "" : undefined;
  }
  if (c.kind === "pointer") {
    if (go.kind === "name" && GO_ADDRESSES.has(go.name)) return undefined;
    if (place === "value" && go.kind === "name" && go.name === "string") {
      return c.constant && c.pointee.kind === "scalar" && c.pointee.size === 1 && c.pointee.class === "int" ? undefined : "";
    }
    if (go.kind !== "pointer") return "";
    const pointee = c.pointee;
    if (pointee.kind === "void") return undefined;
    if (pointee.kind === "function" || pointee.kind === "enum") return "";
    return goHolds(pointee, go.elem, "memory", resolved);
  }
  if (c.kind === "struct") {
    if (go.kind !== "struct") return "";
    const record = resolved.record(c.tag);
    const layout = go.fields.filter((field) => field.name === "_" && field.type.kind === "name" && field.type.name === HOST_LAYOUT);
    if (layout.length === 0) return `, which has no field ${HOST_LAYOUT}`;
    const fields = go.fields.filter((field) => !layout.includes(field));
    if (fields.length !== record.length) return `, which has ${fields.length} fields where C has ${record.length}`;
    for (const [index, field] of fields.entries()) {
      const reason = goHolds(cType(record[index].text, resolved.typedefs), field.type, "memory", resolved);
      if (reason !== undefined) return `, whose field ${field.name} is ${field.type.text} where the field ${record[index].name} of C is ${record[index].text}`;
    }
    return undefined;
  }
  return "";
}

/** Returns the JSON objects of a dump that clang wrote with -ast-dump-filter, one object for each declaration. */
function filteredDeclarations(text) {
  const trimmed = text.trim();
  return trimmed === "" ? [] : JSON.parse(`[${trimmed.replace(/\n}\n{/g, "\n},\n{")}]`);
}

/**
 * Returns the errors of the binding audit of the Linux layers of the hosts (docs/spec/hosts.md#linux-state). sources maps repository
 * paths to their text; the audit reads the Go files of packages/host/go/src/platform/linux, the Rust files of the Linux layers of
 * RUST_LINUX_LAYERS, the headers of packages/native and the host API declaration.
 *
 * - A function of a bind call of a Go file or of an extern block of a Rust file that a header of the Linux library declares is a
 *   function of the host API declaration, so the main-thread audit reads it as a function that a host calls. syn reads the extern
 *   blocks (foreignFunctions of scripts/rust-syntax, through readRust of check-components.mjs), as the compiler reads them, with
 *   the link_name of a function and without the items of test builds; the Rust linker resolves the other symbols.
 * - No bind call of a Go file and no extern block of a Rust file binds a function of GTK, GDK, WebKitGTK, JavaScriptCore or GLib
 *   (HOST_TOOLKIT_BINDING): a host calls them through a function of the host API declaration.
 * - No path of the code of a Rust file, with the use items of the file applied, names a function of gtk-rs whose toolkit function a
 *   function of the host API declaration calls (LIBRARY_TOOLKIT_CALLS), and each declared function of that list is in the host API
 *   declaration.
 * - No path of the code of a Rust file of a host layer names a function of GTK, GDK, WebKitGTK, JavaScriptCore or GLib through a
 *   raw ffi module of gtk-rs (a segment ffi or *_ffi, or a crate *_sys), which binds that function as an extern block of the host
 *   would (docs/spec/hosts.md#linux-state).
 * - The test support of the hosts (goTestSupport, rustTestSupport) binds no toolkit function of LIBRARY_TOOLKIT_CALLS: no string
 *   literal of a Go file names one (scripts/purego-bindings.go -literals), since purego binds a symbol by its text, and neither an
 *   extern block nor a path of the code of a Rust file names one. It binds the other toolkit functions, because it starts GTK, runs the default main
 *   context and makes windows and web views in place of the framework, which no test runs.
 * - Each bind("<symbol>", &<variable>) of a Go file names a function that the Linux library declares in a header of its Linux
 *   layer, host_api.h or host_callbacks.h, or a function of a system library that LINUX_SYSTEM_FUNCTIONS lists with its header.
 * - The function type of the variable has the parameters of the C declaration in their number and order, and the result of it.
 * - A scalar takes the Go type of its class, size and signedness; an address takes unsafe.Pointer, uintptr, a Go pointer to a type
 *   of the size and class of the pointed C type, or, for const char *, a Go string; a struct takes a Go struct with the field
 *   structs.HostLayout and the fields of the C struct in their order.
 *
 * go/parser reads the Go files (scripts/purego-bindings.go), and clang reads the declarations through nativeSyntaxTree of
 * scripts/platform/platform.js. A probe declaration of the unit, extern __typeof__(<symbol>) or extern __typeof__(<typedef>), gives
 * each parameter and each typedef the type of its top level without the typedefs; a struct of a system header, which the
 * precompiled system headers hold, is read from a dump of the declarations of its name, whose unit computes the size of the struct
 * so that clang reads its fields from the precompiled headers. The files are written to a temporary folder
 * of their own, which the audit removes.
 */
export async function auditLinuxBindings(sources, { platform = currentSystem() } = {}) {
  const folder = mkdtempSync(join(tmpdir(), "purego-binding-audit-"));
  try {
    for (const [path, text] of Object.entries(sources)) {
      if (!bindingSource(path)) continue;
      mkdirSync(dirname(join(folder, path)), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
    const goFiles = Object.keys(sources).filter(goLinuxBinding).sort();
    const rustFiles = Object.keys(sources).filter(rustLinuxBinding).sort();
    const goSupport = Object.keys(sources).filter(goTestSupport).sort();
    const rustSupport = Object.keys(sources).filter(rustTestSupport).sort();
    if (goFiles.length + rustFiles.length + goSupport.length + rustSupport.length === 0) return [];
    const goBindings = (files, args) => files.length === 0 ? [] : JSON.parse(execFileSync("go", ["run", `${ROOT}scripts/purego-bindings.go`, ...args],
      { cwd: folder, input: files.join("\n"), encoding: "utf8", maxBuffer: 1 << 26 }));
    const bindings = goBindings(goFiles, []);
    const allRustFacts = readRust([...rustFiles, ...rustSupport].map((file) => ({ file, text: sources[file] })));
    const rustFacts = allRustFacts.filter(({ file }) => rustLinuxBinding(file));
    const supportFacts = allRustFacts.filter(({ file }) => rustTestSupport(file));
    const foreign = (facts) => facts.flatMap(({ file, foreignFunctions }) => foreignFunctions.map(({ symbol, line }) => ({ symbol, file, line })));
    const rustBindings = foreign(rustFacts);
    const hostApi = new Set(hostApiFunctions(sources[HOST_API]));
    const nativeFolder = join(folder, "packages/native/");
    const includes = [join(nativeFolder, "include/"), join(folder, LINUX_LAYER)];
    const headers = [...LINUX_DECLARATION_HEADERS.filter((name) => existsSync(join(nativeFolder, "include", name))),
      ...readdirSync(join(folder, LINUX_LAYER)).filter((name) => name.endsWith(".h")).sort()];
    const systemHeaders = [...new Set(bindings.filter((binding) => Object.hasOwn(LINUX_SYSTEM_FUNCTIONS, binding.symbol))
      .map((binding) => LINUX_SYSTEM_FUNCTIONS[binding.symbol]))].sort();
    const dump = async (probes, filter) => {
      writeFileSync(join(folder, PUREGO_UNIT), [...headers.map((name) => `#include "${name}"`), ...systemHeaders.map((name) => `#include <${name}>`),
        ...probes, ""].join("\n"));
      try {
        return await nativeSyntaxTree(PUREGO_UNIT, { platform, cwd: folder, defines: [], includes, filter });
      } catch (error) {
        if (error instanceof PlatformOperationNotImplemented) throw error;
        throw new Error(`${PUREGO_UNIT}: clang failed: ${error.stderr || error.message}`, { cause: error });
      }
    };
    // The functions that the headers of the Linux library declare.
    const declared = new Set(astNodes(JSON.parse(await dump([]))).filter(({ node, place }) => node.kind === "FunctionDecl"
      && place?.file !== undefined && resolve(folder, place.file).startsWith(nativeFolder)).map(({ node }) => node.name));
    const errors = [];
    const toolkitBinding = (binding) => HOST_TOOLKIT_BINDING.test(binding.symbol);
    for (const binding of [...bindings, ...rustBindings]) {
      if (toolkitBinding(binding)) {
        const library = HOST_TOOLKIT_NAMES[binding.symbol.slice(0, binding.symbol.indexOf("_"))];
        errors.push({ binding, text: `${binding.symbol} is a function of ${library} that the host binds directly; call it through a function of the Linux library that ${HOST_API} declares` });
      } else if (declared.has(binding.symbol) && !hostApi.has(binding.symbol)) {
        errors.push({ binding, text: `${binding.symbol} is a function of the Linux library that the host binds and the host API declaration does not declare; declare it in ${HOST_API}` });
      }
    }
    for (const { file, ...facts } of rustFacts) {
      for (const { line, segments } of resolvedRustPaths(facts)) {
        const name = segments.at(-1);
        if (!HOST_TOOLKIT_BINDING.test(name) || !segments.slice(0, -1).some(RAW_FFI_MODULE)) continue;
        const library = HOST_TOOLKIT_NAMES[name.slice(0, name.indexOf("_"))];
        errors.push({ binding: { file, line }, text: `${segments.join("::")} is a function of ${library} that the host calls through the raw ffi module of gtk-rs; call it through a function of the Linux library that ${HOST_API} declares` });
      }
    }
    const libraryCall = new Map(LIBRARY_TOOLKIT_CALLS.map((entry) => [entry.toolkit, entry]));
    const supportCall = (binding) => {
      const { declared } = libraryCall.get(binding.symbol);
      const library = HOST_TOOLKIT_NAMES[binding.symbol.slice(0, binding.symbol.indexOf("_"))];
      errors.push({ binding, text: `${binding.symbol} is a function of ${library} that ${declared} of the Linux library calls; the test support makes that call through the host` });
    };
    const supportBindings = [...goBindings(goSupport, ["-literals"]), ...foreign(supportFacts)];
    for (const binding of supportBindings) if (libraryCall.has(binding.symbol)) supportCall(binding);
    for (const { toolkit, declared, gtkRs } of LIBRARY_TOOLKIT_CALLS) {
      if (!hostApi.has(declared)) {
        errors.push({ binding: { file: "scripts/check-host-files.mjs", line: 0 }, text: `LIBRARY_TOOLKIT_CALLS names ${declared}, which ${HOST_API} does not declare` });
      }
      for (const { file, ...facts } of [...rustFacts, ...supportFacts]) {
        for (const { line, segments } of resolvedRustPaths(facts)) {
          if (rustTestSupport(file) && segments.at(-1) === toolkit) supportCall({ symbol: toolkit, file, line });
          if (segments.length < gtkRs.length || gtkRs.some((segment, index) => segments[segments.length - gtkRs.length + index] !== segment)) continue;
          errors.push({ binding: { file, line }, text: `${gtkRs.join("::")} of gtk-rs calls ${toolkit}, which ${declared} of the Linux library calls; call ${declared} through the host API` });
        }
      }
    }
    const probed = [];
    for (const binding of bindings.filter((binding) => !toolkitBinding(binding))) {
      if (declared.has(binding.symbol) || Object.hasOwn(LINUX_SYSTEM_FUNCTIONS, binding.symbol)) probed.push(binding);
      else errors.push({ binding, text: `${binding.symbol} has no C declaration: no header of the Linux library, host_api.h or host_callbacks.h declares it, and LINUX_SYSTEM_FUNCTIONS does not list it` });
    }
    const typeProbes = [];
    const records = new Map();
    for (let pass = 0; ; pass += 1) {
      const entries = astNodes(JSON.parse(await dump([
        ...probed.map((binding, index) => `extern __typeof__(${binding.symbol}) ${PUREGO_PROBE}${index};`),
        ...typeProbes.map((name, index) => `extern __typeof__(${name}) ${PUREGO_PROBE}type_${index};`),
      ])));
      const nodes = entries.map(({ node }) => node);
      const byId = new Map(nodes.map((node) => [node.id, node]));
      const typedefs = new Map();
      for (const node of nodes) {
        if (node.kind !== "TypedefDecl") continue;
        const owned = (node.inner ?? []).flatMap(function tags(child) { return [child, ...(child.inner ?? []).flatMap(tags)]; })
          .find((child) => child.ownedTagDecl?.kind === "RecordDecl")?.ownedTagDecl;
        const record = owned && byId.get(owned.id);
        typedefs.set(node.name, record && !record.name ? { kind: record.tagUsed, tag: `#${record.id}` } : node.type.desugaredQualType ?? node.type.qualType);
        if (record && !record.name) records.set(`#${record.id}`, record);
      }
      const probes = new Map(nodes.filter((node) => node.name?.startsWith(PUREGO_PROBE)).map((node) => [node.name, node]));
      typeProbes.forEach((name, index) => {
        const probe = probes.get(`${PUREGO_PROBE}type_${index}`);
        typedefs.set(name, probe.type.desugaredQualType ?? probe.type.qualType);
      });
      // A struct of a header of the library is in the dump; a struct of the precompiled system headers is there without its fields.
      for (const { node, place } of entries) {
        if (node.kind === "RecordDecl" && node.name && node.completeDefinition && place?.file !== undefined
          && resolve(folder, place.file).startsWith(nativeFolder)) records.set(node.name, node);
      }
      const resolved = {
        typedefs,
        record: (tag) => {
          const node = records.get(tag);
          if (node === undefined) throw new PendingType("struct", tag);
          return (node.inner ?? []).filter((child) => child.kind === "FieldDecl").map((child) => {
            if (child.isBitfield) throw new Error(`the struct ${tag} has the bit field ${child.name}, which the binding audit has no rule for`);
            return { name: child.name, text: child.type.qualType };
          });
        },
      };
      const pending = new Map();
      const found = [];
      for (const [index, binding] of probed.entries()) {
        const probe = probes.get(`${PUREGO_PROBE}${index}`);
        try {
          found.push(...compareBinding(binding, probe, resolved));
        } catch (error) {
          if (!(error instanceof PendingType)) throw error;
          pending.set(`${error.kind} ${error.name}`, error);
        }
      }
      if (pending.size === 0) {
        errors.push(...found);
        break;
      }
      if (pass === 8) throw new Error(`the binding audit resolves no type of ${[...pending.keys()].join(", ")} after ${pass} passes`);
      for (const { kind, name } of pending.values()) {
        if (kind === "typedef") {
          typeProbes.push(name);
          continue;
        }
        // The fields of a struct of the precompiled headers enter the dump when the unit computes its layout.
        const layout = `enum { ${PUREGO_PROBE}layout = sizeof(struct ${name}) };`;
        const record = filteredDeclarations(await dump([layout], name)).find((node) => node.kind === "RecordDecl" && node.name === name && node.completeDefinition);
        if (record === undefined) throw new Error(`the binding audit finds no definition of the struct ${name}`);
        records.set(name, record);
      }
    }
    const lines = errors
      .sort((a, b) => a.binding.file.localeCompare(b.binding.file) || a.binding.line - b.binding.line)
      .map((error) => `${error.binding.file}:${error.binding.line}: ${error.text}`);
    return lines.filter((line, index) => lines.indexOf(line) === index);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** Returns the errors of one binding against the probe declaration of its symbol, in the order of the parameters and the result. */
function compareBinding(binding, probe, resolved) {
  const errors = [];
  const fail = (text) => errors.push({ binding, text });
  const { symbol } = binding;
  if (probe.variadic) return [{ binding, text: `${symbol} takes a variable number of arguments in C, which purego does not call` }];
  const functionType = probe.type.desugaredQualType ?? probe.type.qualType;
  const result = functionType.slice(0, lastGroup(functionType)).trim();
  const parameters = (probe.inner ?? []).filter((node) => node.kind === "ParmVarDecl").map((node) => node.type.qualType);
  if (result.includes("(")) return [{ binding, text: `${symbol} returns the function type ${result} in C, which the binding audit has no rule for` }];
  if (binding.results.length > 1) fail(`${symbol} returns ${binding.results.length} values in Go, where C returns one`);
  const cResult = cType(result, resolved.typedefs);
  const goResult = binding.results[0];
  if (cResult.kind === "void" && goResult !== undefined) fail(`${symbol} returns nothing in C and ${goResult.text} in Go`);
  else if (cResult.kind !== "void" && goResult === undefined) fail(`${symbol} returns ${result} in C and nothing in Go`);
  else if (goResult !== undefined) {
    const reason = goHolds(cResult, goResult, "value", resolved);
    if (reason !== undefined) fail(`${symbol} returns ${result} in C and ${goResult.text} in Go${reason}`);
  }
  if (parameters.length !== binding.params.length) {
    fail(`${symbol} takes ${parameters.length} parameters in C and ${binding.params.length} in Go`);
    return errors;
  }
  for (const [index, text] of parameters.entries()) {
    const reason = goHolds(cType(text, resolved.typedefs), binding.params[index], "value", resolved);
    if (reason !== undefined) fail(`the parameter ${index + 1} of ${symbol} is ${text} in C and ${binding.params[index].text} in Go${reason}`);
  }
  return errors;
}

// The findings of the audits that a later step of a feature resolves (docs/features.md): each group names its feature, the reason that the
// finding waits, and the findings as the audits report them. The run leaves a listed finding out and fails on a listed finding that the
// audits no longer report, so the step that resolves a finding removes it from this list.
export const PENDING_FINDINGS = [
  {
    feature: "F1798-10-2-2",
    reason: "The Windows modules of the host libraries get their tests in the Windows work of another session, which runs them on Windows; this Mac does not run them.",
    findings: [
      "packages/host/go/src/platform/windows/capture_diagnostics.go: no test file capture_diagnostics_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/capture_diagnostics/",
      "packages/host/go/src/platform/windows/com.go: no test file com_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/com/",
      "packages/host/go/src/platform/windows/foreground_wait_windows.go: no test file foreground_wait_windows_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/foreground_wait_windows/",
      "packages/host/go/src/platform/windows/mouse_watch_windows.go: no test file mouse_watch_windows_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/mouse_watch_windows/",
      "packages/host/go/src/platform/windows/observe.go: no test file observe_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/observe/",
      "packages/host/go/src/platform/windows/unsupported.go: no test file unsupported_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/unsupported/",
      "packages/host/rust/src/platform/windows/foreground_wait_windows.rs: no test file foreground_wait_windows_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/foreground_wait_windows/",
      "packages/host/rust/src/platform/windows/mouse_watch_windows.rs: no test file mouse_watch_windows_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/mouse_watch_windows/",
      "packages/host/rust/src/platform/windows/observe.rs: no test file observe_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/observe/",
      "packages/host/rust/src/platform/windows/unsupported.rs: no test file unsupported_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/unsupported/",
      "packages/host/rust/src/platform/windows/windows.rs: no test file windows_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/windows/",
      "packages/host/go/src/platform/windows/application_identifier_test.go:19: the language host library names the framework wails",
      "packages/host/rust/src/platform/windows/application_identifier_test.rs:16: the language host library names the framework tauri",
    ],
  },
  {
    feature: "F1798-10-2-3",
    reason: "The Windows modules of sok get their tests in the Windows work of another session, which runs them on Windows; this Mac does not run them.",
    findings: [
      "packages/sok/rust/tests/platform/windows/access_list: no counterpart in packages/sok/go",
      "packages/sok/rust/src/platform/windows/unsupported.rs: no test file unsupported_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/unsupported/",
      "packages/sok/rust/tests/platform/windows/private_files_test.rs: runs the contract case platform.private.creates-owner-only-directories, which packages/sok/go runs in no file",
    ],
  },
  {
    feature: "F1798-10-2-4",
    reason: "The Windows modules of the gpuikit adapter get their tests and counterparts in the Windows work of another session, which runs them on Windows.",
    findings: [
      "packages/host/gpuikit/src/platform/windows/deep_links: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/window: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/tests/platform/windows/windows_window_test: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/deep_links.rs: no test file deep_links_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/deep_links/",
      "packages/host/gpuikit/tests/platform/windows/window_test: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/windows.rs: no test file windows_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/windows/",
    ],
  },
  {
    feature: "F1798-10-2-3",
    reason: "The macOS process modules of sok get their tests after the merge of the gpuikit round, as the Linux ones did.",
    findings: [
      "packages/sok/go/src/platform/darwin/process.go: no test file process_test.go in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/process/",
      "packages/sok/rust/src/platform/darwin/darwin.rs: no test file darwin_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/darwin/",
      "packages/sok/rust/src/platform/darwin/process.rs: no test file process_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/process/",
    ],
  },
  {
    feature: "F1798-10-2-4",
    reason: "The Linux tests of the framework adapters and the file drop of gpuikit get their counterparts or their allowed-difference rows after the merge of the gpuikit round.",
    findings: [
      "packages/host/wailsv3/tests/platform/linux/main_thread_stack_test: no counterpart in packages/host/tauriv2",
      "packages/host/mygo/tests/platform/linux/system/system_test: no counterpart in packages/host/wailsv3",
      "packages/host/wailsv3/tests/platform/linux/main_thread_stack_test: no counterpart in packages/host/gpuikit",
      "packages/host/gpuikit/src/file_drop: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/tests/file_drop/file_drop_test: no counterpart in packages/host/wailsv3",
    ],
  },
  {
    feature: "F1798-10-2-2",
    reason: "The Linux stack sampler test of the Go host gets its Rust counterpart or its allowed-difference row after the merge of the gpuikit round.",
    findings: [
      "packages/host/go/tests/platform/linux/stack_sampler: no counterpart in packages/host/rust",
    ],
  },
  {
    feature: "F1798-10-2-4",
    reason: "The Wails application runs the theme case off the main thread after the merge of the gpuikit round.",
    findings: [
      "apps/tauriv2/tests/view_theme_reload_test.rs: runs the contract case view.theme.set-off-main, which apps/wailsv3 runs in no file",
    ],
  },
  {
    feature: "F1798-10-2-8",
    reason: "The file watch libraries came from main with the merge of the gpuikit round; their contract cases test them through cases_test, and their modules get test files of their names in a later step.",
    findings: [
      "packages/watch/go/src/platform/darwin/limit.go: no test file limit_test.go in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/limit/",
      "packages/watch/go/src/platform/linux/limit.go: no test file limit_test.go in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/limit/",
      "packages/watch/go/src/platform/platform.go: no test file platform_test.go in src/platform/, tests/platform/ or tests/platform/platform/",
      "packages/watch/go/src/platform/windows/limit.go: no test file limit_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/limit/",
      "packages/watch/go/src/watch.go: no test file watch_test.go in src/, tests/ or tests/watch/",
      "packages/watch/rust/src/platform/darwin/darwin.rs: no test file darwin_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/darwin/",
      "packages/watch/rust/src/platform/darwin/kqueue.rs: no test file kqueue_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/kqueue/",
      "packages/watch/rust/src/platform/darwin/limit.rs: no test file limit_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/limit/",
      "packages/watch/rust/src/platform/linux/inotify.rs: no test file inotify_test.rs in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/inotify/",
      "packages/watch/rust/src/platform/linux/limit.rs: no test file limit_test.rs in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/limit/",
      "packages/watch/rust/src/platform/linux/linux.rs: no test file linux_test.rs in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/linux/",
      "packages/watch/rust/src/platform/platform.rs: no test file platform_test.rs in src/platform/, tests/platform/ or tests/platform/platform/",
      "packages/watch/rust/src/platform/windows/limit.rs: no test file limit_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/limit/",
      "packages/watch/rust/src/platform/windows/read_directory_changes.rs: no test file read_directory_changes_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/read_directory_changes/",
      "packages/watch/rust/src/platform/windows/windows.rs: no test file windows_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/windows/",
      "packages/watch/rust/src/watch.rs: no test file watch_test.rs in src/, tests/ or tests/watch/",
    ],
  },
  {
    feature: "F1798-10-2-2",
    reason: "The Windows modules and test support of the host libraries that the Windows line brought at its merge into the gpuikit line get their tests and counterparts in the Windows work, which runs them on Windows.",
    findings: [
      "packages/host/go/src/platform/windows/file_mode_test.go: runs the contract case platform.windows.file-mode.program-extensions, which packages/host/rust runs in no file",
    ],
  },
  {
    feature: "F1798-10-2-3",
    reason: "The Windows modules and test support of sok that the Windows line brought at its merge into the gpuikit line get their tests and counterparts in the Windows work, which runs them on Windows.",
    findings: [
      "packages/sok/go/src/platform/file_error: no counterpart in packages/sok/rust",
      "packages/sok/go/src/registration_path_test: no counterpart in packages/sok/rust",
      "packages/sok/go/tests/platform/windows/executable_file_test: no counterpart in packages/sok/rust",
      "packages/sok/go/tests/support/endpoint: no counterpart in packages/sok/rust",
      "packages/sok/go/tests/support/platform/darwin/darwin: no counterpart in packages/sok/rust",
      "packages/sok/go/tests/support/platform/linux/linux: no counterpart in packages/sok/rust",
      "packages/sok/go/tests/support/platform/windows/windows: no counterpart in packages/sok/rust",
      "packages/sok/rust/tests/registration_path_test: no counterpart in packages/sok/go",
      "packages/sok/rust/tests/support/platform/system: no counterpart in packages/sok/go",
      "packages/sok/go/src/platform/file_error.go: no test file file_error_test.go in src/platform/, tests/platform/ or tests/platform/file_error/",
      "packages/sok/go/src/platform/windows/pipe.go: no test file pipe_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/pipe/",
      "packages/sok/rust/src/platform/windows/pipe.rs: no test file pipe_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/pipe/",
    ],
  },
  {
    feature: "F1798-10-2-4",
    reason: "The Windows modules of the gpuikit and Tauri adapters and the start scripts of each system that the Windows line brought at its merge into the gpuikit line get their tests and counterparts in the Windows work, which runs them on Windows.",
    findings: [
      "packages/host/tauriv2/tests/platform/windows/scheme_test: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/page: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/menu: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/menu_bar: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/src/platform/windows/panels: no counterpart in packages/host/wailsv3",
      "packages/host/gpuikit/tests/platform/windows/page_test: no counterpart in packages/host/wailsv3",
      "apps/wailsv3/runtime/start.js: no counterpart in apps/tauriv2",
      "apps/tauriv2/runtime/platform/darwin/start.js: no counterpart in apps/wailsv3",
      "apps/tauriv2/runtime/platform/linux/start.js: no counterpart in apps/wailsv3",
      "apps/tauriv2/runtime/platform/windows/start.js: no counterpart in apps/wailsv3",
      "apps/gpuikit/runtime/platform/darwin/start.js: no counterpart in apps/wailsv3",
      "apps/gpuikit/runtime/platform/linux/start.js: no counterpart in apps/wailsv3",
      "apps/gpuikit/runtime/platform/windows/start.js: no counterpart in apps/wailsv3",
      "packages/host/gpuikit/src/platform/windows/menu.rs: no test file menu_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/menu/",
      "packages/host/gpuikit/src/platform/windows/menu_bar.rs: no test file menu_bar_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/menu_bar/",
      "packages/host/gpuikit/src/platform/windows/panels.rs: no test file panels_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/panels/",
    ],
  },
  {
    feature: "F1798-90-8-3-9",
    reason: "The Rust host creates no document region on Windows yet; the Rust modules of the background, the viewport marker and the covered drawing of a region, the test files of the module names in both languages, and the Rust tests of the region cases come with the Rust regions of Windows.",
    findings: [
      "packages/host/go/src/platform/windows/document_background: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_draw_covered: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_draw_covered_test: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_viewport_marker: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_viewport_marker_test: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_background.go: no test file document_background_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/document_background/",
      "packages/host/go/src/platform/windows/document_draw_covered_test.go: runs the contract case platform.windows.document-region.diagnostic-covered-drawing, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_viewport_marker_test.go: runs the contract case platform.windows.document-region.diagnostic-viewport-marker, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.created-in-an-open-apartment, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.webview2-in-its-surface-host, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.view-page.import-map-insertion, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.answers-its-local-host, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.answers-its-query-and-boxes, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.blurred-still-while-a-dialog-is-open, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.tests-share-one-browser-process, which packages/host/rust runs in no file",
    ],
  },
  {
    feature: "F1798-90-8-4-8",
    reason: "The Rust host delivers no channel of a document region on Windows yet; the Rust module of the binary store, the test files of the module name in both languages, and the Rust tests of the message, event, stream, binary and restore cases come with the Rust channel of the regions of Windows.",
    findings: [
      "packages/host/go/src/platform/windows/document_binary: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_binary.go: no test file document_binary_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/document_binary/",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.messages-and-posts, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.press-is-a-click-event, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.streams, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.binary-store, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.restores-only-an-empty-state, which packages/host/rust runs in no file",
    ],
  },
  {
    feature: "F1798-90-8-4",
    reason: "The view channel and the document scripts of a region view of the Rust host on Windows come with the channel of the Rust regions of Windows; the Rust module of the view channel, the test files of the module name in both languages and the Rust tests of the two cases come with it.",
    findings: [
      "packages/host/go/src/platform/windows/document_view: no counterpart in packages/host/rust",
      "packages/host/go/src/platform/windows/document_view.go: no test file document_view_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/document_view/",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.view-channel, which packages/host/rust runs in no file",
      "packages/host/go/src/platform/windows/document_test.go: runs the contract case platform.windows.document-region.document-scripts, which packages/host/rust runs in no file",
    ],
  },
  {
    feature: "F1798-90-8-1-11",
    reason: "The Rust host keeps no surface host through its close on Windows yet: retain_view and release_view of its Windows platform answer that the view retain and the view release are not implemented, so no Rust test runs the case.",
    findings: [
      "packages/host/go/src/platform/windows/surface_test.go: runs the contract case platform.windows.surface-host.retained-host-outlives-its-close, which packages/host/rust runs in no file",
    ],
  },
  {
    feature: "F1798-90-2-117-7",
    reason: "The Rust host sets the overlay mask of a surface host on Windows, and its Windows test of the native mask values, the counterpart of the Go test, is not written yet.",
    findings: [
      "packages/host/go/src/platform/windows/webview_overlay_test: no counterpart in packages/host/rust",
    ],
  },
  {
    feature: "F1798-10-2-3",
    reason: "The hook entries of each system and the user variable Path of Windows that the Windows work added to sok in both languages get test files of their module names; the commands that use them are tested through hook_test and user_path_test.",
    findings: [
      "packages/sok/go/src/platform/darwin/hook.go: no test file hook_test.go in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/hook/",
      "packages/sok/go/src/platform/linux/hook.go: no test file hook_test.go in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/hook/",
      "packages/sok/go/src/platform/windows/hook.go: no test file hook_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/hook/",
      "packages/sok/go/src/user_path_variable.go: no test file user_path_variable_test.go in src/, tests/ or tests/user_path_variable/",
      "packages/sok/rust/src/platform/darwin/hook.rs: no test file hook_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/hook/",
      "packages/sok/rust/src/platform/linux/hook.rs: no test file hook_test.rs in src/platform/linux/, tests/platform/linux/ or tests/platform/linux/hook/",
      "packages/sok/rust/src/platform/windows/hook.rs: no test file hook_test.rs in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/hook/",
      "packages/sok/rust/src/user_path_variable.rs: no test file user_path_variable_test.rs in src/, tests/ or tests/user_path_variable/",
    ],
  },
  {
    feature: "F1798-10-2-8",
    reason: "The ended watch of the Go watch library answers false on macOS and Windows, and those modules get test files of their names with the other modules of the watch libraries; the Linux module has its test.",
    findings: [
      "packages/watch/go/src/platform/darwin/ended.go: no test file ended_test.go in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/ended/",
      "packages/watch/go/src/platform/windows/ended.go: no test file ended_test.go in src/platform/windows/, tests/platform/windows/ or tests/platform/windows/ended/",
    ],
  },
  {
    feature: "F1798-90-2-35",
    reason: "The Rust sok creates no symbolic link on Windows yet, so its Windows platform keeps the operation that is not implemented, which the Go sok has no file for.",
    findings: [
      "packages/sok/rust/src/platform/windows/unsupported: no counterpart in packages/sok/go",
    ],
  },
];

/**
 * Returns errors without the findings that pending lists, followed by an error for each listed finding that errors does not hold.
 * A group without a feature or a reason is an error.
 */
export function withoutPendingFindings(errors, pending = PENDING_FINDINGS) {
  const listed = new Map();
  const problems = [];
  for (const group of pending) {
    if (!group.feature || !group.reason) problems.push(`PENDING_FINDINGS has a group without a feature or a reason: ${group.findings[0]}`);
    for (const finding of group.findings) listed.set(finding, group.feature);
  }
  const reported = new Set(errors.map(String));
  for (const [finding, feature] of listed) {
    if (!reported.has(finding)) problems.push(`PENDING_FINDINGS lists for ${feature} the finding "${finding}", which the audits no longer report; remove it`);
  }
  return [...errors.filter((error) => !listed.has(String(error))), ...problems];
}

/**
 * Returns the errors of every audit of the host structure for tracked, the repository paths that Git tracks or would track, whose
 * text read(path) returns: errors holds the findings of the prefix, pair, untested module, library, module and test build condition,
 * contract case and command argument audits, then those of the
 * main-thread audit and, on Linux, those of the binding audit of the Linux layer, and markerErrors those of the unimplemented-marker
 * check. The audits other than the main-thread audit and the binding audit read only the tracked files and run on every system. The main-thread audit needs the Objective-C compiler of the platform; where the
 * platform does not implement it, its PlatformOperationNotImplemented is the last error, so the run fails with the operation that
 * the platform lacks after it reported the findings of the other audits. Any other error of an audit is thrown.
 */
export async function hostStructureErrors(tracked, read, {
  pairs = languagePairs(readFileSync(`${ROOT}docs/spec/verification.md`, "utf8")),
  hostsMarkdown = readFileSync(`${ROOT}docs/spec/hosts.md`, "utf8"),
  cases = parseContractCases(readFileSync(`${ROOT}docs/spec/host-contract.md`, "utf8")),
  platform,
} = {}) {
  const errors = auditPrefixes(tracked);
  errors.push(...auditHostPairs(tracked, pairs, hostsMarkdown));
  errors.push(...untestedModules(tracked, pairs, read));
  errors.push(...auditLibraryImports(tracked, read));
  errors.push(...auditLibraryNames(tracked, read));
  errors.push(...moduleBuildConditionErrors(tracked, pairs, read));
  errors.push(...testBuildConditionErrors(tracked, pairs, read));
  errors.push(...contractCaseErrors(tracked, pairs, read, cases));
  for (const file of tracked.filter((path) => path.startsWith(COMMAND_SOURCES) && path.endsWith(".rs"))) {
    errors.push(...findUndecodedCommandArguments(read(file), file));
  }
  const markerErrors = findUnimplementedMarkers(tracked, read);
  const sources = Object.fromEntries(tracked.filter(mainThreadSource).map((path) => [path, read(path)]));
  try {
    errors.push(...await auditMainThreadCalls(sources, { platform, indirectCalls: LINUX_INDIRECT_CALLS }));
  } catch (error) {
    if (!(error instanceof PlatformOperationNotImplemented)) throw error;
    errors.push(`the main-thread audit: ${error.message}`);
  }
  // The headers of the Linux library compile only against GTK 3 and WebKitGTK 4.1, so the binding audit runs on Linux; the darwin
  // bindings are generated from their headers and compared by check-host-api.mjs on macOS.
  if ((platform ?? currentSystem()) === "linux") {
    errors.push(...await auditLinuxBindings(Object.fromEntries(tracked.filter(bindingSource).map((path) => [path, read(path)])), { platform: "linux" }));
  }
  return { errors, markerErrors };
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const tracked = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"],
    { cwd: ROOT, encoding: "utf8" }).split("\0").filter((path) => path && existsSync(`${ROOT}${path}`));
  const pairs = languagePairs(readFileSync(`${ROOT}docs/spec/verification.md`, "utf8"));
  const found = await hostStructureErrors(tracked, (file) => readFileSync(`${ROOT}${file}`, "utf8"), { pairs });
  const { markerErrors } = found;
  const errors = withoutPendingFindings(found.errors);
  if (markerErrors.length) {
    console.error("Unimplemented-operation markers found (anti-regression check failed):");
    console.error(markerErrors.join("\n"));
    process.exitCode = 1;
  }
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else if (markerErrors.length === 0) {
    console.log(`Host structure checks passed: ${pairs.length} pairs`);
  }
}
