// Checks that no host source or manifest binds an operating system framework in its own language (docs/spec/hosts.md, native
// hosts): a Cargo manifest under packages/ or apps/ declares no `objc2`, `block2` or `objc2-*` dependency in any dependency table,
// and a Go file under packages/ or apps/ has no `import "C"`. Native functionality lives in packages/native, which the Rust hosts
// link and the Go hosts load through purego.
//
// A use passes only through one entry of two lists. ALLOWED holds a use that a framework requires, with the reason. PENDING holds
// a use that an open checklist item moves into packages/native or into the framework, with the id of that item. An entry without
// its reason or item, an entry that matches no use, and a pending entry whose item is closed or missing are findings, so a finished
// move removes its entry. smol-toml reads the manifests, and go/parser reads the Go files through scripts/cgo-sources.go, whose
// preamble is present exactly when a file imports "C"; the build constraints are not applied, so the files of every system are read.
//
//   node scripts/check-native-bindings.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parse as parseToml } from "smol-toml";
import { checklist } from "@soksak/kit/checklist";
import { checklistText } from "./checklist.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

/** The binding of a Go file that imports the pseudo-package of cgo. */
export const CGO = 'import "C"';

/** The uses that a framework requires: { file, binding, reason }. */
export const ALLOWED = [];

/** The uses that an open checklist item removes: { file, binding, item }. */
export const PENDING = [
  { file: "apps/tauriv2/Cargo.toml", binding: "objc2", item: "F1798-420-2" },
  { file: "packages/host/gpuikit/Cargo.toml", binding: "block2", item: "F1798-420-2" },
  { file: "packages/host/gpuikit/Cargo.toml", binding: "objc2", item: "F1798-420-2" },
  { file: "packages/host/gpuikit/Cargo.toml", binding: "objc2-app-kit", item: "F1798-420-2" },
  { file: "packages/host/gpuikit/Cargo.toml", binding: "objc2-foundation", item: "F1798-420-2" },
  { file: "packages/host/gpuikit/Cargo.toml", binding: "objc2-web-kit", item: "F1798-420-2" },
  { file: "packages/host/rust/Cargo.toml", binding: "block2", item: "F1798-420-2" },
  { file: "packages/host/rust/Cargo.toml", binding: "objc2", item: "F1798-420-2" },
  { file: "packages/host/rust/tests/support/Cargo.toml", binding: "block2", item: "F1798-420-2" },
  { file: "packages/host/rust/tests/support/Cargo.toml", binding: "objc2", item: "F1798-420-2" },
  { file: "packages/host/go/tests/platform/darwin/standalone/bindings/callback_bindings.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/go/tests/platform/darwin/standalone/bindings/callback_bindings_diagnostics.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/go/tests/platform/darwin/standalone/bindings/native_api.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/go/tests/platform/darwin/standalone/bindings/native_api_diagnostics.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/go/tests/platform/darwin/standalone/staticsupport/support.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/go/tests/platform/darwin/standalone/testbindings/native_api.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/darwin/bindings/callback_bindings.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/darwin/bindings/callback_bindings_diagnostics.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/darwin/bindings/native_api.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/darwin/bindings/native_api_diagnostics.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/darwin/main_thread.go", binding: CGO, item: "F1798-420-3" },
  { file: "packages/host/wailsv3/src/platform/linux/main_thread.go", binding: CGO, item: "F1798-411" },
];

/** Whether the package name of a Rust dependency is a binding of the Apple frameworks. */
const bindingCrate = (name) => name === "objc2" || name === "block2" || name.startsWith("objc2-");

const DEPENDENCY_TABLES = ["dependencies", "dev-dependencies", "build-dependencies"];

/** The tables of a manifest that declare dependencies, each with its name: the three dependency tables, those of each target, and
 * the dependencies of a workspace. */
function dependencyTables(manifest) {
  const tables = [];
  for (const kind of DEPENDENCY_TABLES) if (manifest[kind]) tables.push({ name: kind, table: manifest[kind] });
  for (const [target, declaration] of Object.entries(manifest.target ?? {})) {
    for (const kind of DEPENDENCY_TABLES) {
      if (declaration[kind]) tables.push({ name: `target.'${target}'.${kind}`, table: declaration[kind] });
    }
  }
  if (manifest.workspace?.dependencies) tables.push({ name: "workspace.dependencies", table: manifest.workspace.dependencies });
  return tables;
}

/** The bindings that the Cargo manifest text of file declares: { file, binding, where }. The package name is the `package` key of
 * a renamed dependency, or its key. */
export function cargoBindings(file, text) {
  let manifest;
  try {
    manifest = parseToml(text);
  } catch (error) {
    throw new Error(`${file}: the manifest is no TOML document: ${error.message}`);
  }
  const uses = [];
  for (const { name, table } of dependencyTables(manifest)) {
    for (const [key, value] of Object.entries(table)) {
      const crate = typeof value === "object" && typeof value.package === "string" ? value.package : key;
      if (bindingCrate(crate)) uses.push({ file, binding: crate, where: `[${name}]` });
    }
  }
  return uses;
}

/** The bindings of the Go sources that scripts/cgo-sources.go read: { file, binding, where } for each file that imports "C". */
export function goBindings(sources) {
  return sources.filter((source) => source.preamble !== null).map((source) => ({ file: source.file, binding: CGO, where: `cgo preamble at line ${source.preamble.line}` }));
}

const sameUse = (entry, use) => entry.file === use.file && entry.binding === use.binding;
const OPEN_STATES = new Set([" ", "~", "!"]);

/** The findings of uses against the allowed and pending entries and the states of the checklist items (a Map of id to state). */
export function bindingFindings(uses, allowed, pending, states) {
  const findings = [];
  const entries = [...allowed.map((entry) => ({ ...entry, list: "ALLOWED" })), ...pending.map((entry) => ({ ...entry, list: "PENDING" }))];
  const seen = new Set();
  for (const entry of entries) {
    const label = `${entry.list} entry ${entry.file}: ${entry.binding}`;
    const key = `${entry.file}\0${entry.binding}`;
    if (seen.has(key)) findings.push(`${label} is listed twice`);
    seen.add(key);
    if (entry.list === "ALLOWED" && !(typeof entry.reason === "string" && entry.reason.trim())) {
      findings.push(`${label} states no reason why the framework requires the binding`);
    }
    if (entry.list === "PENDING") {
      if (!(typeof entry.item === "string" && /^F\d+(?:-\d+)*$/.test(entry.item))) findings.push(`${label} names no checklist item`);
      else if (!states.has(entry.item)) findings.push(`${label} names ${entry.item}, which is no item of the checklist`);
      else if (!OPEN_STATES.has(states.get(entry.item))) findings.push(`${label} names ${entry.item}, which is closed; the use remains without an open item`);
    }
    if (!uses.some((use) => sameUse(entry, use))) findings.push(`${label} matches no use; remove the entry`);
  }
  for (const use of uses) {
    if (entries.some((entry) => sameUse(entry, use))) continue;
    findings.push(`${use.file}: ${use.binding} (${use.where}) binds an operating system framework in the language of the host; call a function of packages/native instead (docs/spec/hosts.md)`);
  }
  return findings;
}

/** The tracked Cargo manifests and Go files under packages/ and apps/. */
export function checkedFiles(paths) {
  const scoped = paths.filter((path) => /^(?:packages|apps)\//.test(path) && !/(?:^|\/)node_modules\//.test(path));
  return { manifests: scoped.filter((path) => /(?:^|\/)Cargo\.toml$/.test(path)), goFiles: scoped.filter((path) => path.endsWith(".go")) };
}

function main() {
  const { manifests, goFiles } = checkedFiles(execFileSync("git", ["ls-files", "-z"], { cwd: ROOT, encoding: "utf8" }).split("\0"));
  const sources = JSON.parse(execFileSync("go", ["run", `${ROOT}scripts/cgo-sources.go`], { cwd: ROOT, input: goFiles.join("\n"), encoding: "utf8", maxBuffer: 1 << 28 }));
  const uses = [
    ...manifests.flatMap((path) => cargoBindings(path, readFileSync(`${ROOT}${path}`, "utf8"))),
    ...goBindings(sources),
  ];
  const errors = [];
  const items = checklist(checklistText(false, ROOT), "docs/features.md", errors);
  if (errors.length > 0) throw new Error(errors.join("\n"));
  const findings = bindingFindings(uses, ALLOWED, PENDING, new Map(items.map((item) => [item.id, item.state])));
  if (findings.length > 0) {
    console.error(findings.join("\n"));
    console.error(`Native binding check failed: ${findings.length} findings`);
    process.exitCode = 1;
    return;
  }
  console.log(`Native binding check passed: ${manifests.length} Cargo manifests and ${goFiles.length} Go files, ${ALLOWED.length} allowed and ${PENDING.length} pending uses`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) main();
