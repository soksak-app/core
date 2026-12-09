// Tests of scripts/check-native-bindings.mjs: a host manifest that declares an objc2, block2, objc2-*, gtk-rs or muda dependency that
// the framework of its package, or of every application that links a library without a framework, does not bring with the features
// that the manifest enables, and a host Go file that imports "C" are findings unless a pending entry with an open item lists them,
// and an entry without its item or use is a finding.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { ANY_FRAMEWORK, bindingFindings, cargoBindings, cfgSystems, CGO, checkedFiles, FRAMEWORKS, frameworkClosure, goBindings, linkingApplications, SYSTEMS, unbroughtBindings } from "../check-native-bindings.mjs";
import { cargoCommand } from '@soksak/window-check/cargo.mjs';

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const OPEN = new Map([["F1", " "], ["F2", "o"], ["F3", "-"]]);

const MANIFEST = [
  "[package]",
  'name = "host"',
  "[dependencies]",
  'serde = "1"',
  "[target.'cfg(target_os = \"macos\")'.dependencies]",
  'objc2-app-kit = { version = "0.3", features = ["NSView"] }',
  'cocoa = { package = "block2", version = "0.6" }',
  "[target.'cfg(target_os = \"macos\")'.dev-dependencies]",
  'objc2 = "0.6"',
  "[build-dependencies]",
  'objc2-foundation = "0.3"',
].join("\n");

/** The Go sources of files, a map of relative path to text, as scripts/cgo-sources.go reads them in a temporary folder. */
function goSources(t, files) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-native-bindings-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(folder, path, ".."), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
  return JSON.parse(execFileSync("go", ["run", join(ROOT, "scripts/cgo-sources.go")], { cwd: folder, input: Object.keys(files).join("\n"), encoding: "utf8" }));
}

test("a new objc2, block2 or objc2-* dependency in any dependency table of a manifest fails with the file and the binding", { timeout: 5000 }, () => {
  const uses = cargoBindings("packages/host/x/Cargo.toml", MANIFEST);
  assert.deepEqual(uses.map(({ binding, where, features }) => `${binding} ${where} ${features.join(",")}`), [
    "objc2-foundation [build-dependencies] default",
    "objc2-app-kit [target.'cfg(target_os = \"macos\")'.dependencies] default,NSView",
    "block2 [target.'cfg(target_os = \"macos\")'.dependencies] default",
    "objc2 [target.'cfg(target_os = \"macos\")'.dev-dependencies] default",
  ]);
  const findings = bindingFindings(uses, [], OPEN);
  assert.equal(findings.length, 4);
  assert.match(findings[0], /^packages\/host\/x\/Cargo\.toml: objc2-foundation \(\[build-dependencies\]\) binds an operating system framework/);
});

test("a gtk-rs or muda dependency of a manifest fails with the file and the binding, also under a renamed key", { timeout: 5000 }, () => {
  const manifest = [
    "[package]",
    'name = "host"',
    "[target.'cfg(target_os = \"linux\")'.dependencies]",
    'gtk = "0.19"',
    'gdk = "0.19"',
    'gdkx11 = "0.19"',
    'glib = "0.22"',
    'gio = "0.22"',
    'webkit2gtk = "3"',
    'jsc = { package = "javascriptcore-rs", version = "1" }',
    'muda = "0.22"',
    'x11rb = "0.13"',
  ].join("\n");
  const uses = cargoBindings("packages/host/x/Cargo.toml", manifest);
  assert.deepEqual(uses.map(({ binding }) => binding), ["gtk", "gdk", "gdkx11", "glib", "gio", "webkit2gtk", "javascriptcore-rs", "muda"]);
  assert.match(bindingFindings(uses, [], OPEN)[0], /^packages\/host\/x\/Cargo\.toml: gtk \(\[target\.'cfg\(target_os = "linux"\)'\.dependencies\]\) binds an operating system framework/);
});

test("muda binds a framework on macOS and Linux, and on Windows it calls the Windows API that the hosts call themselves", { timeout: 1000 }, () => {
  const manifest = ["[dependencies]", 'muda = "0.22"', "", "[target.'cfg(windows)'.dependencies]", 'muda = "0.22"'].join("\n");
  const uses = cargoBindings("packages/host/x/Cargo.toml", manifest);
  assert.deepEqual(uses.map(({ binding, systems }) => [binding, systems]), [["muda", ["macos", "linux"]]]);
});

test("the systems of a target table follow its cfg expression, and a form that the check does not read is an error", { timeout: 1000 }, () => {
  assert.deepEqual(cfgSystems("a/Cargo.toml", 'cfg(target_os = "linux")'), ["linux"]);
  assert.deepEqual(cfgSystems("a/Cargo.toml", 'cfg(any(target_os = "macos", windows))'), ["macos", "windows"]);
  assert.deepEqual(cfgSystems("a/Cargo.toml", "cfg(unix)"), ["macos", "linux"]);
  assert.deepEqual(cfgSystems("a/Cargo.toml", 'cfg(all(unix, not(target_os = "macos")))'), ["linux"]);
  assert.throws(() => cfgSystems("a/Cargo.toml", 'cfg(target_arch = "x86_64")'), /^Error: a\/Cargo\.toml: the target table .* has a cfg form/);
  assert.throws(() => cfgSystems("a/Cargo.toml", "x86_64-unknown-linux-gnu"), /^Error: a\/Cargo\.toml: the target table .* is no cfg expression/);
});

/** A package of cargo metadata: its name, whether it has a binary target, its dependency declarations ([name, kind, whether it uses
 * the default features, features]) and its feature table. */
const pkg = (name, { bin = false, dependencies = [], features = {} } = {}) => ({
  id: `${name}#1`,
  name,
  targets: [{ kind: [bin ? "bin" : "lib"] }],
  dependencies: dependencies.map(([dependency, kind, defaults, enabled]) => ({ name: dependency, kind, uses_default_features: defaults, features: enabled })),
  features,
});
/** A node of the resolved graph: the package name and its dependencies as [name, kind]. */
const node = (name, deps) => ({ id: `${name}#1`, deps: deps.map(([dependency, kind]) => ({ pkg: `${dependency}#1`, dep_kinds: [{ kind }] })) });

/** Metadata of cargo for one target: host depends on gpui-pre-core and on wry; gpui-pre-core depends on gtk with the feature v3_24,
 * which enables v3_22, and wry on webkit2gtk; a dev dependency of the framework on muda brings no crate. */
const METADATA = {
  workspace_members: ["host#1"],
  packages: [
    pkg("host", { dependencies: [["gpui-pre-core", null, true, []], ["wry", null, true, []]] }),
    pkg("gpui-pre-core", { dependencies: [["gtk", "build", false, ["v3_24"]], ["muda", "dev", true, []]] }),
    pkg("wry", { dependencies: [["webkit2gtk", null, true, []]] }),
    pkg("gtk", { features: { v3_24: ["v3_22"], v3_22: [], v4: [] } }),
    pkg("webkit2gtk"),
    pkg("muda"),
  ],
  resolve: {
    nodes: [
      node("host", [["gpui-pre-core", null], ["wry", null]]),
      node("gpui-pre-core", [["gtk", "build"], ["muda", "dev"]]),
      node("wry", [["webkit2gtk", null]]),
      node("gtk", []),
      node("webkit2gtk", []),
      node("muda", []),
    ],
  },
};

const GPUI = { name: "GPUI", crate: (name) => name.startsWith("gpui-pre-") };

test("the framework closure holds the crates that the framework crates of the host reach, without dev dependencies, with the features they enable", { timeout: 1000 }, () => {
  const closure = frameworkClosure(METADATA, "host", GPUI);
  assert.deepEqual([...closure.keys()].sort(), ["gpui-pre-core", "gtk"]);
  assert.deepEqual([...closure.get("gtk")].sort(), ["v3_22", "v3_24"]);
});

test("a binding that the framework of its host brings on each system of its table with its features passes, and any other use stays", { timeout: 1000 }, () => {
  const closure = frameworkClosure(METADATA, "host", GPUI);
  const closures = { macos: () => new Map(), linux: () => closure, windows: () => new Map() };
  const applications = { macos: () => [], linux: () => [], windows: () => [] };
  const use = (name, binding, systems, features = []) => ({ file: "x/Cargo.toml", binding, where: "[dependencies]", package: name, systems, features });
  const uses = [
    use("soksak-host-gpuikit", "gtk", ["linux"], ["v3_22"]),
    use("soksak-host-gpuikit", "gtk", ["linux"], ["v4"]),
    use("soksak-host-gpuikit", "webkit2gtk", ["linux"]),
    use("soksak-host-gpuikit", "gtk", ["linux", "macos"]),
    use("soksak-host", "gtk", ["linux"]),
  ];
  assert.deepEqual(unbroughtBindings(uses, closures, applications), uses.slice(1));
});

/** Metadata of cargo for macOS with the library `library`, which names no framework: app-gpui links it and the GPUI crate
 * gpui-pre-core, which depends on block2 and objc2 with their default features; app-tao links it and tao, which depends on block2
 * with the feature alloc only; app-plain links it and no framework; no application links orphan. applications names the
 * applications of the workspace. */
const libraryMetadata = (applications) => ({
  workspace_members: ["library#1", "orphan#1", ...applications.map((name) => `${name}#1`)],
  packages: [
    pkg("library", { dependencies: [["block2", null, true, []], ["objc2", null, true, []]] }),
    pkg("orphan", { dependencies: [["block2", null, true, []]] }),
    pkg("app-gpui", { bin: true, dependencies: [["library", null, true, []], ["gpui-pre-core", null, true, []]] }),
    pkg("app-tao", { bin: true, dependencies: [["library", null, true, []], ["tao", null, true, []]] }),
    pkg("app-plain", { bin: true, dependencies: [["library", null, true, []]] }),
    pkg("gpui-pre-core", { dependencies: [["block2", null, true, []], ["objc2", null, true, []]] }),
    pkg("tao", { dependencies: [["block2", null, false, ["alloc"]]] }),
    pkg("block2", { dependencies: [["objc2", null, false, []]], features: { default: ["std"], std: ["alloc"], alloc: [] } }),
    pkg("objc2", { features: { default: ["std"], std: [], exception: [] } }),
  ],
  resolve: {
    nodes: [
      node("library", [["block2", null], ["objc2", null]]),
      node("orphan", [["block2", null]]),
      node("app-gpui", [["library", null], ["gpui-pre-core", null]]),
      node("app-tao", [["library", null], ["tao", null]]),
      node("app-plain", [["library", null]]),
      node("gpui-pre-core", [["block2", null], ["objc2", null]]),
      node("tao", [["block2", null]]),
      node("block2", [["objc2", null]]),
      node("objc2", []),
    ],
  },
});

/** The uses that the check finds in uses against metadata of macOS. */
function libraryUnbrought(metadata, uses) {
  const closures = { macos: (root, framework) => frameworkClosure(metadata, root, framework) };
  const applications = { macos: (library) => linkingApplications(metadata, library) };
  return unbroughtBindings(uses, closures, applications);
}

const libraryUse = (name, binding, features) => ({ file: `${name}/Cargo.toml`, binding, where: "[dependencies]", package: name, systems: ["macos"], features });

test("the applications that link a library are the workspace members with a binary target that reach it", { timeout: 1000 }, () => {
  assert.deepEqual(linkingApplications(libraryMetadata(["app-gpui", "app-tao", "app-plain"]), "library"), ["app-gpui", "app-plain", "app-tao"]);
  assert.deepEqual(linkingApplications(libraryMetadata(["app-gpui"]), "orphan"), []);
});

test("a library without a framework passes a binding only when the frameworks of every application that links it bring it with its features", { timeout: 1000 }, () => {
  const uses = [
    libraryUse("library", "block2", ["alloc"]),
    libraryUse("library", "block2", ["default"]),
    libraryUse("library", "objc2", ["default"]),
    libraryUse("orphan", "block2", ["alloc"]),
  ];
  assert.deepEqual(libraryUnbrought(libraryMetadata(["app-gpui", "app-tao"]), uses), uses.slice(1));
  const exception = libraryUse("library", "objc2", ["exception"]);
  assert.deepEqual(libraryUnbrought(libraryMetadata(["app-gpui"]), [libraryUse("library", "objc2", ["default"]), exception]), [exception]);
  const plain = libraryUse("library", "block2", ["alloc"]);
  assert.deepEqual(libraryUnbrought(libraryMetadata(["app-gpui", "app-plain"]), [plain]), [plain]);
});

test("every application that links the Rust language host library brings block2 on macOS, and GPUI brings objc2 without its exception feature", { timeout: 60_000 }, () => {
  const metadata = JSON.parse(execFileSync(cargoCommand(), ["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", SYSTEMS.macos.target],
    { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 }));
  const applications = linkingApplications(metadata, "soksak-host");
  assert.deepEqual(applications, ["sok-gpuikit", "sok-tauriv2", "sok-window-race"]);
  for (const application of applications) assert.ok(frameworkClosure(metadata, application, ANY_FRAMEWORK).get("block2")?.has("default"), application);
  assert.ok(!frameworkClosure(metadata, "soksak-host-gpuikit", FRAMEWORKS["soksak-host-gpuikit"]).get("objc2").has("exception"));
});

test("the gtk-rs crates of the Tauri adapter are crates of its framework on Linux, and those of gpuikit are none of GPUI", { timeout: 60_000 }, () => {
  const metadata = JSON.parse(execFileSync(cargoCommand(), ["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", SYSTEMS.linux.target],
    { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 }));
  const tauri = frameworkClosure(metadata, "soksak-host-tauriv2", FRAMEWORKS["soksak-host-tauriv2"]);
  assert.ok(tauri.has("gtk") && tauri.has("webkit2gtk"));
  const gpui = frameworkClosure(metadata, "soksak-host-gpuikit", FRAMEWORKS["soksak-host-gpuikit"]);
  assert.deepEqual(["gtk", "gdkx11", "webkit2gtk", "muda"].filter((crate) => gpui.has(crate)), []);
});

test("a manifest that is no TOML document is an error that names the file", { timeout: 5000 }, () => {
  assert.throws(() => cargoBindings("apps/x/Cargo.toml", "[dependencies\n"), /^Error: apps\/x\/Cargo\.toml: the manifest is no TOML document/);
});

test("a new import \"C\" in a Go file fails with the file and the binding, whatever its build constraint", { timeout: 60_000 }, (t) => {
  const sources = goSources(t, {
    "packages/host/x/bind.go": '//go:build darwin\n\npackage x\n\n// #include <stdint.h>\nimport "C"\n',
    "packages/host/x/grouped.go": 'package x\n\nimport (\n\t"C"\n\t"fmt"\n)\n\nvar _ = fmt.Sprint\n',
    "packages/host/x/plain.go": 'package x\n\nimport "unsafe"\n\nvar _ unsafe.Pointer\n',
  });
  const uses = goBindings(sources);
  assert.deepEqual(uses.map(({ file, binding }) => `${file} ${binding}`), [`packages/host/x/bind.go ${CGO}`, `packages/host/x/grouped.go ${CGO}`]);
  assert.deepEqual(bindingFindings(uses, [], OPEN).map((finding) => finding.split(" binds ")[0]), [
    'packages/host/x/bind.go: import "C" (cgo preamble at line 5)',
    'packages/host/x/grouped.go: import "C" (cgo preamble at line 4)',
  ]);
});

test("a pending entry with an open item passes its use", { timeout: 1000 }, () => {
  const uses = [{ file: "a/Cargo.toml", binding: "objc2", where: "[dependencies]" }, { file: "b/Cargo.toml", binding: "block2", where: "[dependencies]" }];
  const pending = [{ file: "a/Cargo.toml", binding: "objc2", item: "F1" }, { file: "b/Cargo.toml", binding: "block2", item: "F1" }];
  assert.deepEqual(bindingFindings(uses, pending, OPEN), []);
});

test("a pending entry for import \"C\" is a finding and passes no use, so no entry allows cgo", { timeout: 1000 }, () => {
  const uses = [{ file: "a/b.go", binding: CGO, where: "cgo preamble at line 3" }];
  const findings = bindingFindings(uses, [{ file: "a/b.go", binding: CGO, item: "F1" }], OPEN);
  assert.deepEqual(findings.map((finding) => finding.split(" binds ")[0]), [
    'PENDING entry a/b.go: import "C" allows cgo, which no Go file under packages or apps uses; load the native library through purego (docs/spec/hosts.md#main-thread-of-the-wails-host)',
    'a/b.go: import "C" (cgo preamble at line 3)',
  ]);
});

test("an entry that matches no use fails, so a finished move removes its entry", { timeout: 1000 }, () => {
  assert.deepEqual(bindingFindings([], [{ file: "b/Cargo.toml", binding: "block2", item: "F1" }, { file: "a/Cargo.toml", binding: "objc2", item: "F1" }], OPEN), [
    "PENDING entry b/Cargo.toml: block2 matches no use; remove the entry",
    "PENDING entry a/Cargo.toml: objc2 matches no use; remove the entry",
  ]);
});

test("a pending entry whose item is closed, missing or not named fails", { timeout: 1000 }, () => {
  const use = (file) => ({ file, binding: "objc2", where: "[dependencies]" });
  const uses = ["a", "b", "c", "d"].map((name) => use(`${name}/Cargo.toml`));
  const pending = [
    { file: "a/Cargo.toml", binding: "objc2", item: "F2" },
    { file: "b/Cargo.toml", binding: "objc2", item: "F3" },
    { file: "c/Cargo.toml", binding: "objc2", item: "F9" },
    { file: "d/Cargo.toml", binding: "objc2" },
  ];
  assert.deepEqual(bindingFindings(uses, pending, OPEN), [
    "PENDING entry a/Cargo.toml: objc2 names F2, which is closed; the use remains without an open item",
    "PENDING entry b/Cargo.toml: objc2 names F3, which is closed; the use remains without an open item",
    "PENDING entry c/Cargo.toml: objc2 names F9, which is no item of the checklist",
    "PENDING entry d/Cargo.toml: objc2 names no checklist item",
  ]);
});

test("an entry listed twice fails", { timeout: 1000 }, () => {
  const uses = [{ file: "a/Cargo.toml", binding: "objc2", where: "[dependencies]" }];
  const entry = { file: "a/Cargo.toml", binding: "objc2", item: "F1" };
  assert.deepEqual(bindingFindings(uses, [entry, entry], OPEN), ["PENDING entry a/Cargo.toml: objc2 is listed twice"]);
});

test("the check reads the manifests and Go files of packages and applications only", { timeout: 1000 }, () => {
  assert.deepEqual(checkedFiles([
    "packages/host/rust/Cargo.toml",
    "apps/tauriv2/Cargo.toml",
    "packages/host/wailsv3/src/platform/linux/main_thread.go",
    "apps/mygo/main.go",
    "scripts/test/fixtures/repeat-go/cgolink/cgolink.go",
    "Cargo.toml",
    "packages/host/rust/src/lib.rs",
  ]), {
    manifests: ["packages/host/rust/Cargo.toml", "apps/tauriv2/Cargo.toml"],
    goFiles: ["packages/host/wailsv3/src/platform/linux/main_thread.go", "apps/mygo/main.go"],
  });
});

test("the hosts of the repository bind no framework outside the declared entries", { timeout: 120_000 }, () => {
  const run = spawnSync(process.execPath, ["scripts/check-native-bindings.mjs"], { cwd: ROOT, encoding: "utf8" });
  assert.equal(run.status, 0, `${run.stdout}${run.stderr}`);
  assert.match(run.stdout, /^Native binding check passed: \d+ Cargo manifests and \d+ Go files, \d+ pending uses\n$/);
});
