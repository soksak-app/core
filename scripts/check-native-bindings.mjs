// Checks that no host source or manifest binds an operating system framework in its own language (docs/spec/hosts.md, native
// hosts): a Cargo manifest under packages/ or apps/ declares an `objc2`, `block2` or `objc2-*` dependency, a crate of gtk-rs
// (`gtk`, `gdk`, `gdkx11`, `glib`, `gio`, `webkit2gtk`, `javascriptcore-rs`) or `muda` in a dependency table only for a system on
// which the framework of its host crate (FRAMEWORKS) already depends on that crate with each feature that the table enables, and a
// Go file under packages/ or apps/ has no `import "C"`. A package without a framework, such as the Rust language host library,
// passes only when at least one application links it and the frameworks of every application that links it bring the crate with
// those features. Native functionality lives in packages/native, which the Rust hosts link and the Go hosts load through purego.
// `cargo metadata --locked --offline --filter-platform` reads the resolved dependency graph of Cargo.lock for the target of each
// system of SYSTEMS, because Cargo.lock itself records no target of a dependency.
//
// No host use is allowed; framework code outside this repository is no host source and is not read. A use passes only through an
// entry of PENDING, which names the open checklist item that moves the use into packages/native. An entry without its item, an
// entry that matches no use, and an entry whose item is closed or missing are findings, so a finished move removes its entry.
// smol-toml reads the manifests, and go/parser reads the Go files through scripts/cgo-sources.go, whose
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
import { cargoCommand } from '@soksak/window-check/cargo.mjs';

const ROOT = urlPath(new URL("../", import.meta.url));

/** The binding of a Go file that imports the pseudo-package of cgo. */
export const CGO = 'import "C"';

/** The uses that an open checklist item removes: { file, binding, item }. */
export const PENDING = [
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
];

/** The crates of gtk-rs that declare the C interfaces of GTK, GDK, GLib, GIO, WebKitGTK and JavaScriptCore in Rust, and muda, the
 * menu library that builds GTK menus through them. */
const TOOLKIT_CRATES = new Set(["gtk", "gdk", "gdkx11", "glib", "gio", "webkit2gtk", "javascriptcore-rs", "muda"]);

/** Whether the package name of a Rust dependency is a binding of the Apple frameworks or of the Linux toolkit. */
const bindingCrate = (name) => name === "objc2" || name === "block2" || name.startsWith("objc2-") || TOOLKIT_CRATES.has(name);

/** The systems on which a binding crate binds a framework that packages/native holds, for a crate that is no binding on every
 * system: muda builds its menus with AppKit on macOS and with GTK on Linux, and with the Windows API on Windows, which the hosts call
 * through the crate windows because packages/native holds no Windows module. */
const BINDING_SYSTEMS = { muda: ["macos", "linux"] };

const DEPENDENCY_TABLES = ["dependencies", "dev-dependencies", "build-dependencies"];

/** The systems of the hosts, each with the Rust target whose dependency graph the check reads and the cfg values of the system. */
export const SYSTEMS = {
  macos: { target: "aarch64-apple-darwin", family: "unix" },
  linux: { target: "x86_64-unknown-linux-gnu", family: "unix" },
  windows: { target: "x86_64-pc-windows-msvc", family: "windows" },
};

/**
 * The framework of each host crate, by package name, and the crates of that framework. A host crate may depend on a binding crate on
 * a system only when a crate of its framework already depends on it there, directly or through other crates: the framework brings
 * the binding into the build of the host, so a host that wrote the same calls again in packages/native would remove nothing from
 * the build (docs/spec/hosts.md). The Tauri crates are those that hold its windows and web views; the crate tauri itself also holds
 * the menu and the tray, which the Tauri adapter does not reach through a binding of its own.
 */
export const FRAMEWORKS = {
  "soksak-host-gpuikit": { name: "GPUI", crate: (name) => name.startsWith("gpui-pre-") },
  "soksak-host-tauriv2": { name: "Tauri", crate: (name) => ["tao", "wry", "tauri-runtime-wry"].includes(name) },
  "sok-window-race": { name: "Tauri", crate: (name) => ["tao", "wry", "tauri-runtime-wry"].includes(name) },
};

/** The frameworks of an application: the crates of each framework of FRAMEWORKS. An application that links a package without a
 * framework names no framework in FRAMEWORKS, so the check reads the framework crates that it reaches. */
export const ANY_FRAMEWORK = { name: "any framework", crate: (name) => Object.values(FRAMEWORKS).some((framework) => framework.crate(name)) };

/** The systems of SYSTEMS on which the cfg expression text of a target table holds. The forms are target_os = "<os>", windows,
 * unix, target_family = "<family>", any(...), all(...) and not(...); any other form is an error that names the file. */
export function cfgSystems(file, text) {
  const match = /^cfg\((.*)\)$/s.exec(text.trim());
  if (!match) throw new Error(`${file}: the target table ${text} is no cfg expression`);
  const source = match[1];
  let at = 0;
  const skip = () => { while (/\s/.test(source[at] ?? "")) at += 1; };
  const fail = () => { throw new Error(`${file}: the target table ${text} has a cfg form that the check does not read at ${at}`); };
  const expression = () => {
    skip();
    const word = /^[a-z_]+/.exec(source.slice(at))?.[0] ?? fail();
    at += word.length;
    skip();
    if (source[at] === "(") {
      at += 1;
      const parts = [];
      for (skip(); source[at] !== ")"; skip()) {
        parts.push(expression());
        skip();
        if (source[at] === ",") at += 1;
        else if (source[at] !== ")") fail();
      }
      at += 1;
      if (word === "any") return (system) => parts.some((part) => part(system));
      if (word === "all") return (system) => parts.every((part) => part(system));
      if (word === "not" && parts.length === 1) return (system) => !parts[0](system);
      return fail();
    }
    if (source[at] === "=") {
      at += 1;
      skip();
      const value = /^"([^"]*)"/.exec(source.slice(at)) ?? fail();
      at += value[0].length;
      if (word === "target_os") return (system) => system === value[1];
      if (word === "target_family") return (system) => SYSTEMS[system].family === value[1];
      return fail();
    }
    if (word === "windows" || word === "unix") return (system) => SYSTEMS[system].family === word;
    return fail();
  };
  const holds = expression();
  skip();
  if (at !== source.length) fail();
  return Object.keys(SYSTEMS).filter((system) => holds(system));
}

/** The tables of a manifest that declare dependencies, each with its name and the systems of SYSTEMS on which it applies: the three
 * dependency tables, those of each target, and the dependencies of a workspace. */
function dependencyTables(file, manifest) {
  const every = Object.keys(SYSTEMS);
  const tables = [];
  for (const kind of DEPENDENCY_TABLES) if (manifest[kind]) tables.push({ name: kind, table: manifest[kind], systems: every });
  for (const [target, declaration] of Object.entries(manifest.target ?? {})) {
    for (const kind of DEPENDENCY_TABLES) {
      if (declaration[kind]) tables.push({ name: `target.'${target}'.${kind}`, table: declaration[kind], systems: cfgSystems(file, target) });
    }
  }
  if (manifest.workspace?.dependencies) tables.push({ name: "workspace.dependencies", table: manifest.workspace.dependencies, systems: every });
  return tables;
}

/** The features that a dependency declaration enables: `default` unless `default-features` is false, and its `features`. */
function declaredFeatures(file, key, value) {
  if (typeof value !== "object") return ["default"];
  const features = value.features ?? [];
  if (!Array.isArray(features) || !features.every((feature) => typeof feature === "string")) {
    throw new Error(`${file}: the features of the dependency ${key} are no list of names`);
  }
  return [...(value["default-features"] === false ? [] : ["default"]), ...features];
}

/** The bindings that the Cargo manifest text of file declares: { file, binding, where, package, systems, features }. The binding is
 * the package name, the `package` key of a renamed dependency or its key; package is the name of the package of the manifest, or
 * null for a manifest without one; features are the features that the declaration enables. */
export function cargoBindings(file, text) {
  let manifest;
  try {
    manifest = parseToml(text);
  } catch (error) {
    throw new Error(`${file}: the manifest is no TOML document: ${error.message}`);
  }
  const uses = [];
  const pkg = manifest.package?.name ?? null;
  for (const { name, table, systems } of dependencyTables(file, manifest)) {
    for (const [key, value] of Object.entries(table)) {
      const crate = typeof value === "object" && typeof value.package === "string" ? value.package : key;
      if (!bindingCrate(crate)) continue;
      const bound = systems.filter((system) => BINDING_SYSTEMS[crate]?.includes(system) ?? true);
      if (bound.length > 0) uses.push({ file, binding: crate, where: `[${name}]`, package: pkg, systems: bound, features: declaredFeatures(file, key, value) });
    }
  }
  return uses;
}

/** The ids of the packages of metadata that the packages of roots reach through normal and build dependencies, roots included. */
function reachable(metadata, roots) {
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const seen = new Set();
  const stack = [...roots];
  while (stack.length > 0) {
    const id = stack.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dependency of nodes.get(id)?.deps ?? []) {
      if (dependency.dep_kinds.some((kind) => kind.kind !== "dev")) stack.push(dependency.pkg);
    }
  }
  return seen;
}

/** The id of the one package of metadata named name. */
function packageId(metadata, name) {
  const ids = metadata.packages.filter((pkg) => pkg.name === name).map((pkg) => pkg.id);
  if (ids.length !== 1) throw new Error(`cargo metadata holds ${ids.length} packages named ${name}, where it holds one`);
  return ids[0];
}

/** Adds feature of the package pkg and the features of the same package that its entry of the feature table enables to enabled. An
 * entry `dep:<name>` or `<crate>/<feature>` enables a dependency or a feature of another crate, which the closure reads from the
 * declarations of that crate. */
function enableFeature(pkg, feature, enabled) {
  if (enabled.has(feature)) return;
  enabled.add(feature);
  for (const entry of pkg.features[feature] ?? []) if (!entry.includes(":") && !entry.includes("/")) enableFeature(pkg, entry, enabled);
}

/**
 * The crates that the framework of the package root depends on in metadata, the output of `cargo metadata --filter-platform` for one
 * target, which reads the resolved graph of Cargo.lock: the crates that root reaches through its normal and build dependencies and
 * that the framework predicate names, and every crate that those reach in the same way. The result maps the name of each crate to
 * the features that the dependency declarations of the closure enable on it. A declaration counts when the resolved graph of the
 * target holds its edge; the feature tables of the crates of the closure, which enable features of their dependencies when one of
 * their own features is on, are not read, so a feature that only such an entry enables is missing and its use is a finding.
 */
export function frameworkClosure(metadata, root, framework) {
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const packages = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
  const rootId = packageId(metadata, root);
  const frameworkIds = [...reachable(metadata, [rootId])].filter((id) => id !== rootId && framework.crate(packages.get(id).name));
  const ids = reachable(metadata, frameworkIds);
  const closure = new Map([...ids].map((id) => [packages.get(id).name, new Set()]));
  for (const id of ids) {
    const declarations = packages.get(id).dependencies;
    for (const dependency of nodes.get(id)?.deps ?? []) {
      if (!dependency.dep_kinds.some((kind) => kind.kind !== "dev")) continue;
      const target = packages.get(dependency.pkg);
      for (const declaration of declarations) {
        if (declaration.name !== target.name || declaration.kind === "dev") continue;
        const features = declaration.uses_default_features ? ["default", ...declaration.features] : declaration.features;
        for (const feature of features) enableFeature(target, feature, closure.get(target.name));
      }
    }
  }
  return closure;
}

/** The names of the applications of metadata that link library: the workspace members other than library that have a binary target
 * and reach library through normal and build dependencies. */
export function linkingApplications(metadata, library) {
  const members = new Set(metadata.workspace_members);
  const libraryId = packageId(metadata, library);
  return metadata.packages
    .filter((pkg) => members.has(pkg.id) && pkg.id !== libraryId && pkg.targets.some((target) => target.kind.includes("bin")))
    .filter((pkg) => reachable(metadata, [pkg.id]).has(libraryId))
    .map((pkg) => pkg.name)
    .sort();
}

/** The uses that the frameworks do not bring: a use passes when, on each system of its table, the closure of each framework that
 * judges it holds the binding with each feature of the use. The framework of a package of FRAMEWORKS judges the uses of that package;
 * the frameworks of each application that links a package without a framework judge its uses, and such a package that no
 * application links is judged by none and fails. closures maps a system to a function of a package and its framework, and
 * applications maps a system to a function of a package that answers the applications that link it. */
export function unbroughtBindings(uses, closures, applications) {
  const brought = (use, system) => {
    if (use.package === null) return false;
    const own = FRAMEWORKS[use.package];
    const judges = own
      ? [{ root: use.package, framework: own }]
      : applications[system](use.package).map((root) => ({ root, framework: ANY_FRAMEWORK }));
    return judges.length > 0 && judges.every(({ root, framework }) => {
      const features = closures[system](root, framework).get(use.binding);
      return features !== undefined && use.features.every((feature) => features.has(feature));
    });
  };
  return uses.filter((use) => !use.systems.every((system) => brought(use, system)));
}

/** The bindings of the Go sources that scripts/cgo-sources.go read: { file, binding, where } for each file that imports "C". */
export function goBindings(sources) {
  return sources.filter((source) => source.preamble !== null).map((source) => ({ file: source.file, binding: CGO, where: `cgo preamble at line ${source.preamble.line}` }));
}

const sameUse = (entry, use) => entry.file === use.file && entry.binding === use.binding;
const OPEN_STATES = new Set([" ", "~", "!"]);

/** The findings of uses against the pending entries and the states of the checklist items (a Map of id to state). */
export function bindingFindings(uses, pending, states) {
  const findings = [];
  const seen = new Set();
  for (const entry of pending) {
    const label = `PENDING entry ${entry.file}: ${entry.binding}`;
    const key = `${entry.file}\0${entry.binding}`;
    if (seen.has(key)) findings.push(`${label} is listed twice`);
    seen.add(key);
    if (!(typeof entry.item === "string" && /^F\d+(?:-\d+)*$/.test(entry.item))) findings.push(`${label} names no checklist item`);
    else if (!states.has(entry.item)) findings.push(`${label} names ${entry.item}, which is no item of the checklist`);
    else if (!OPEN_STATES.has(states.get(entry.item))) findings.push(`${label} names ${entry.item}, which is closed; the use remains without an open item`);
    if (!uses.some((use) => sameUse(entry, use))) findings.push(`${label} matches no use; remove the entry`);
  }
  for (const use of uses) {
    if (pending.some((entry) => sameUse(entry, use))) continue;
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
  const metadata = {};
  const closures = {};
  const applications = {};
  for (const [system, { target }] of Object.entries(SYSTEMS)) {
    const read = () => (metadata[system] ??= JSON.parse(execFileSync(cargoCommand(), ["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", target],
      { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 })));
    const cache = new Map();
    closures[system] = (root, framework) => {
      const key = `${root}\0${framework.name}`;
      if (!cache.has(key)) cache.set(key, frameworkClosure(read(), root, framework));
      return cache.get(key);
    };
    applications[system] = (library) => linkingApplications(read(), library);
  }
  const uses = [
    ...unbroughtBindings(manifests.flatMap((path) => cargoBindings(path, readFileSync(`${ROOT}${path}`, "utf8"))), closures, applications),
    ...goBindings(sources),
  ];
  const errors = [];
  const items = checklist(checklistText(false, ROOT), "docs/features.md", errors);
  if (errors.length > 0) throw new Error(errors.join("\n"));
  const findings = bindingFindings(uses, PENDING, new Map(items.map((item) => [item.id, item.state])));
  if (findings.length > 0) {
    console.error(findings.join("\n"));
    console.error(`Native binding check failed: ${findings.length} findings`);
    process.exitCode = 1;
    return;
  }
  console.log(`Native binding check passed: ${manifests.length} Cargo manifests and ${goFiles.length} Go files, ${PENDING.length} pending uses`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) main();
