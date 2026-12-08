// Tests of the structure audit of the hosts (scripts/check-host-files.mjs): the pairs of the language parity table, the files of
// each pair against the allowed differences, the test file and the build condition of each module of a pair, the framework names of the language host libraries, the command arguments of the
// Tauri commands and the markers of unimplemented operations.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  FRAMEWORK_TABLE, LANGUAGE_TABLE, auditHostPairs, findUnimplementedMarkers, findUndecodedCommandArguments, languagePairs,
  PENDING_FINDINGS, untestedModules, withoutPendingFindings,
} from "../check-host-files.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));

// The allowed differences of a tree with language host libraries and framework adapters: a language table and a framework table.
const TWO_TABLES = `## Allowed differences

### Language table

| ID | Go | Rust | Reason |
| --- | --- | --- | --- |
| H1 | none | \`build.rs\` | Build script |
| H2 | \`go.mod\` | \`Cargo.toml\` | Manifests of the libraries |
| C1 | \`src/cmd/sok/main.go\` | \`src/main.rs\` | Command |
| C2 | \`go.mod\` | \`Cargo.toml\` | Manifests of the command lines |

### Framework table

| ID | Wails | Tauri | mygo | gpuikit | Reason |
| --- | --- | --- | --- | --- | --- |
| H3 | \`src/bridge.js\` | none | \`src/workbench.go\` | \`src/frontend.rs\` | Call channel |
| A2 | none | \`build.rs\` | none | none | Build script |
| A6 | \`runtime/\` | content differs | none | content differs | Main page runtime |

## Memory pressure
`;

// The pairs of a tree with language host libraries, framework adapters, command lines and applications.
const PARITY = `## Language parity

| Left | Right | Table | Columns | Rows |
| --- | --- | --- | --- | --- |
| \`packages/host/go\` | \`packages/host/rust\` | Language table | Go, Rust | H |
| \`packages/sok/go\` | \`packages/sok/rust\` | Language table | Go, Rust | C |
| \`packages/host/wailsv3\` | \`packages/host/tauriv2\` | Framework table | Wails, Tauri | H |
| \`packages/host/wailsv3\` | \`packages/host/mygo\` | Framework table | Wails, mygo | H |
| \`packages/host/wailsv3\` | \`packages/host/gpuikit\` | Framework table | Wails, gpuikit | H |
| \`apps/wailsv3\` | \`apps/tauriv2\` | Framework table | Wails, Tauri | A |
| \`apps/wailsv3\` | \`apps/mygo\` | Framework table | Wails, mygo | A |
| \`apps/wailsv3\` | \`apps/gpuikit\` | Framework table | Wails, gpuikit | A |

## CI and release ownership
`;

test("the host structure pairs are the rows of the language parity table of the verification specification", { timeout: 1000 }, () => {
  const pairs = languagePairs(PARITY);
  assert.equal(pairs.length, 8);
  assert.deepEqual(pairs[0], { left: "packages/host/go", right: "packages/host/rust", table: LANGUAGE_TABLE, letter: "H" });
  assert.deepEqual(pairs[3], { left: "packages/host/wailsv3", right: "packages/host/mygo", table: { ...FRAMEWORK_TABLE, right: "mygo" }, letter: "H" });
  assert.throws(() => languagePairs("## Coverage and evidence\n"), /verification spec has no Language parity section/);
  assert.throws(() => languagePairs(PARITY.replace("| Left | Right | Table | Columns | Rows |", "| Left | Right | Table |")),
    /Language parity table has the columns Left \| Right \| Table, not Left \| Right \| Table \| Columns \| Rows/);
  assert.throws(() => languagePairs(PARITY.replace("| Language table | Go, Rust | C |", "| Pair table | Go, Rust | C |")),
    /Language parity row packages\/sok\/go names the table Pair table, which is neither Language table nor Framework table/);
  assert.throws(() => languagePairs(PARITY.replace("| Wails, mygo | A |", "| Wails | A |")),
    /Language parity row apps\/wailsv3 names the columns Wails, not two columns/);
  assert.throws(() => languagePairs(PARITY.replace("| Wails, gpuikit | A |", "| Wails, gpuikit | AB |")),
    /Language parity row apps\/wailsv3 names the rows AB, not one capital letter/);
  assert.throws(() => languagePairs(PARITY.replace("| \`apps/wailsv3\` | \`apps/tauriv2\` |", "| apps/wailsv3 | \`apps/tauriv2\` |")),
    /Language parity row apps\/wailsv3 names its left package without one code span/);
  assert.throws(() => languagePairs(PARITY.replace(/\| `packages[^\n]*\n/g, "").replace(/\| `apps[^\n]*\n/g, "")),
    /Language parity table has no pair/);
});

test("the language parity table of the verification specification names every pair that the host structure audit compares", { timeout: 1000 }, () => {
  const pairs = languagePairs(readFileSync(join(root, "docs/spec/verification.md"), "utf8"));
  assert.deepEqual(pairs.map(({ left, right }) => `${left} ${right}`), [
    "packages/host/go packages/host/rust", "packages/sok/go packages/sok/rust", "packages/watch/go packages/watch/rust",
    "packages/host/wailsv3 packages/host/tauriv2", "packages/host/wailsv3 packages/host/mygo", "packages/host/wailsv3 packages/host/gpuikit",
    "apps/wailsv3 apps/tauriv2", "apps/wailsv3 apps/mygo", "apps/wailsv3 apps/gpuikit",
  ]);
});

test("host structure audit compares the language host libraries, the framework adapters and the command lines", { timeout: 1000 }, () => {
  const tracked = [
    "packages/host/go/go.mod", "packages/host/go/src/host.go",
    "packages/host/rust/Cargo.toml", "packages/host/rust/build.rs", "packages/host/rust/src/host.rs",
    "packages/host/wailsv3/src/host.go", "packages/host/wailsv3/src/bridge.js",
    "packages/host/tauriv2/src/host.rs",
    "packages/sok/go/go.mod", "packages/sok/go/src/sok.go", "packages/sok/go/src/cmd/sok/main.go",
    "packages/sok/rust/Cargo.toml", "packages/sok/rust/src/sok.rs", "packages/sok/rust/src/main.rs",
    "apps/wailsv3/src/main.go", "apps/wailsv3/runtime/index.js", "apps/tauriv2/src/main.rs", "apps/tauriv2/runtime/index.js", "apps/tauriv2/build.rs",
    "packages/host/mygo/src/host.go", "packages/host/mygo/src/workbench.go", "apps/mygo/src/main.go",
    "packages/host/gpuikit/src/host.rs", "packages/host/gpuikit/src/frontend.rs", "apps/gpuikit/src/main.rs", "apps/gpuikit/runtime/index.js",
  ];
  assert.deepEqual(auditHostPairs(tracked, languagePairs(PARITY), TWO_TABLES), []);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/go/src/extra.go"], languagePairs(PARITY), TWO_TABLES),
    ["packages/host/go/src/extra: no counterpart in packages/host/rust"]);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/wailsv3/src/extra.go"], languagePairs(PARITY), TWO_TABLES),
    ["packages/host/wailsv3/src/extra: no counterpart in packages/host/tauriv2", "packages/host/wailsv3/src/extra: no counterpart in packages/host/mygo", "packages/host/wailsv3/src/extra: no counterpart in packages/host/gpuikit"]);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/tauriv2/build.rs"], languagePairs(PARITY), TWO_TABLES),
    ["packages/host/tauriv2/build: no counterpart in packages/host/wailsv3"]);
  assert.throws(() => auditHostPairs(tracked, languagePairs(PARITY), TWO_TABLES.replace("| A2 |", "| H1 |")),
    /row H1 appears in the Language table and in the Framework table/);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/mygo/src/extra.go"], languagePairs(PARITY), TWO_TABLES),
    ["packages/host/mygo/src/extra: no counterpart in packages/host/wailsv3"]);
  assert.deepEqual(auditHostPairs([...tracked, "apps/mygo/src/extra.js"], languagePairs(PARITY), TWO_TABLES),
    ["apps/mygo/src/extra.js: no counterpart in apps/wailsv3"]);
  assert.deepEqual(auditHostPairs(tracked.filter((path) => !path.startsWith("apps/mygo/")), languagePairs(PARITY), TWO_TABLES),
    ["apps/mygo: no files", "apps/wailsv3/src/main: no counterpart in apps/mygo"]);
  // A row of content differs in one column lists files for the other pair only: the runtime of the Wails application still needs the Tauri counterpart.
  assert.deepEqual(auditHostPairs(tracked.filter((path) => path !== "apps/tauriv2/runtime/index.js"), languagePairs(PARITY), TWO_TABLES),
    ["apps/wailsv3/runtime/index.js: no counterpart in apps/tauriv2"]);
  assert.throws(() => auditHostPairs(tracked, languagePairs(PARITY), TWO_TABLES.replaceAll(" | mygo |", " |").replace("| none | \\`src/workbench.go\\` |", "| none |")),
    /has no column mygo/);
});

test("host structure audit lists each module of a pair without a test file of its name on each side", { timeout: 1000 }, () => {
  const files = {
    // Modules with a test file beside them in src/, in the same folder of tests/, or in the folder of the module's name in tests/.
    "packages/host/go/src/windows.go": "package host\n\nfunc (w *Windows) Close() error { return nil }\n",
    "packages/host/go/tests/windows_test.go": "package host_test\n",
    "packages/host/go/src/platform/darwin/window.go": "package darwin\n\nfunc prepare() {}\n",
    "packages/host/go/src/platform/darwin/window_test.go": "package darwin\n",
    "packages/host/go/src/bindings.go": "package host\n\nfunc Call() {}\n",
    "packages/host/go/tests/bindings/bindings_test.go": "package bindings_test\n",
    "packages/host/rust/src/windows.rs": "pub(crate) async fn close() {}\n",
    "packages/host/rust/tests/windows_test.rs": "",
    "packages/host/rust/src/platform/darwin/window.rs": "impl Window {\n    pub fn prepare(&self) {}\n}\n",
    "packages/host/rust/src/platform/darwin/window_test.rs": "",
    "packages/host/rust/src/bindings.rs": "fn call() {}\n#[cfg(test)]\n#[path = \"../tests/bindings/bindings_test.rs\"]\nmod bindings_test;\n",
    "packages/host/rust/tests/bindings/bindings_test.rs": "",
    // Files that declare no function are no modules: types, a function word in a comment, a function type, module declarations.
    "packages/host/go/src/types.go": "package host\n\n/*\nfunc Close is described here.\n*/\ntype Close func() error\n",
    "packages/host/rust/src/types.rs": "// fn close is described here.\npub type Close = fn() -> Result<(), String>;\n",
    "packages/host/rust/src/platform/platform.rs": "#[path = \"darwin/darwin.rs\"]\nmod darwin;\n",
    // A Go file whose first line is the standard header of generated code is no module; the header elsewhere or in another form is none.
    "packages/host/go/src/platform/darwin/native_api.go": "// Code generated by scripts/check-host-api.mjs --write; DO NOT EDIT.\n\npackage darwin\n\nfunc call() {}\n",
    "packages/host/go/src/event_classes.go": "// Code generated by a script; change the catalog and run the script.\n\npackage host\n\nfunc Class() {}\n",
    "packages/host/go/src/classes.go": "// Code generated by a script. DO NOT EDIT.\n\npackage host\n\nfunc Class() {}\n",
    "packages/host/go/src/catalog.go": "package host\n\n// Code generated by a script; DO NOT EDIT.\nfunc Catalog() {}\n",
    // A Rust file whose first line is the marker of generated code that rustfmt reads is no module; the marker on a later line is none.
    "packages/host/rust/src/event_classes.rs": "// @generated by a script; change the catalog and run the script.\n\npub fn class() {}\n",
    "packages/host/rust/src/catalog.rs": "//! The catalog.\n// @generated by a script.\npub fn catalog() {}\n",
    // Modules without a test file of their name: none at all, one of another module, one of another folder, one of the other language.
    "packages/host/go/src/menu.go": "package host\n\nfunc Menu() {}\n",
    "packages/host/go/src/theme.go": "package host\n\nfunc Theme() {}\n",
    "packages/host/go/tests/themes_test.go": "package host_test\n",
    "packages/host/go/src/platform/darwin/endpoint.go": "package darwin\n\nfunc listen() {}\n",
    "packages/host/go/src/endpoint.go": "package host\n\nfunc Listen() {}\n",
    "packages/host/go/tests/endpoint_test.go": "package host_test\n",
    "packages/host/rust/src/menu.rs": "pub fn menu() {}\n",
    "packages/host/rust/src/menu_test.go": "package host\n",
    "packages/host/rust/src/platform/darwin/endpoint.rs": "pub fn listen() {}\n",
    "packages/host/rust/src/endpoint.rs": "pub fn listen() {}\n",
    "packages/host/rust/tests/endpoint_test.rs": "",
    "packages/host/rust/tests/topic/menu_test.rs": "",
    // A Rust function declaration has a body: a trait of methods without a body is no module, as a Go interface is none; a default
    // method with a body and a free function with generics, a where clause and an array type in its signature are modules.
    "packages/host/rust/src/platform/port.rs": "pub trait Port {\n    fn window(&self, id: u64) -> Result<[u8; 4], String>;\n    fn close(&self)\n    where\n        Self: Sized;\n}\n",
    "packages/host/rust/src/shape.rs": "pub trait Shape {\n    fn area(&self) -> f64;\n    fn name(&self) -> &str {\n        \"shape\"\n    }\n}\n",
    "packages/host/rust/src/convert.rs": "pub fn convert<T>(value: T, bytes: [u8; 4]) -> u32\nwhere\n    T: Into<u32>,\n{\n    value.into() + u32::from_le_bytes(bytes)\n}\n",
    // A package of three pairs is listed once, and the command lines of the second language pair are read as well.
    "packages/host/wailsv3/src/host.go": "package adapter\n\nfunc Run() {}\n",
    // A module whose behavior only one system shows has its test file in the test folder of that system.
    "packages/host/wailsv3/src/buttons.go": "package adapter\n\nfunc buttons() {}\n",
    "packages/host/wailsv3/tests/platform/windows/system/buttons_test.go": "package system\n",
    "packages/host/rust/src/caption.rs": "pub fn caption() {}\n",
    "packages/host/rust/tests/platform/linux/caption_test.rs": "",
    "packages/sok/rust/src/main.rs": "fn main() {}\n",
    "packages/sok/rust/tests/main_test.rs": "",
    "packages/sok/go/src/cmd/sok/main.go": "package main\n\nfunc main() {}\n",
    "packages/sok/go/tests/main_test.go": "package main_test\n",
  };
  assert.deepEqual(untestedModules(Object.keys(files), languagePairs(PARITY), (path) => files[path]), [
    "packages/host/go/src/event_classes.go: no test file event_classes_test.go in src/, tests/ or tests/event_classes/",
    "packages/host/go/src/catalog.go: no test file catalog_test.go in src/, tests/ or tests/catalog/",
    "packages/host/go/src/menu.go: no test file menu_test.go in src/, tests/ or tests/menu/",
    "packages/host/go/src/theme.go: no test file theme_test.go in src/, tests/ or tests/theme/",
    "packages/host/go/src/platform/darwin/endpoint.go: no test file endpoint_test.go in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/endpoint/",
    "packages/host/rust/src/catalog.rs: no test file catalog_test.rs in src/, tests/ or tests/catalog/",
    "packages/host/rust/src/menu.rs: no test file menu_test.rs in src/, tests/ or tests/menu/",
    "packages/host/rust/src/platform/darwin/endpoint.rs: no test file endpoint_test.rs in src/platform/darwin/, tests/platform/darwin/ or tests/platform/darwin/endpoint/",
    "packages/host/rust/src/shape.rs: no test file shape_test.rs in src/, tests/ or tests/shape/",
    "packages/host/rust/src/convert.rs: no test file convert_test.rs in src/, tests/ or tests/convert/",
    "packages/sok/go/src/cmd/sok/main.go: no test file main_test.go in src/cmd/sok/, tests/cmd/sok/ or tests/cmd/sok/main/",
    "packages/host/wailsv3/src/host.go: no test file host_test.go in src/, tests/ or tests/host/",
  ]);
  assert.throws(() => untestedModules(["packages/host/go/src/menu.go"], languagePairs(PARITY), () => { throw new Error("EACCES: permission denied"); }),
    /packages\/host\/go\/src\/menu\.go: EACCES: permission denied/);
});

test("host structure audit lists each module of a Go and Rust pair whose files build under different conditions", { timeout: 1000 }, async () => {
  const { moduleBuildConditionErrors } = await import("../check-host-files.mjs");
  const files = {
    "packages/host/rust/src/host.rs": [
      "#[cfg(feature = \"diagnostics\")]",
      "pub mod hook;",
      "#[cfg(feature = \"diagnostics\")]",
      "// A comment between the attribute and the declaration.",
      "pub mod recording;",
      "pub mod endpoint;",
      "#[cfg(not(feature = \"diagnostics\"))]",
      "mod fault_release;",
      "pub mod marker;",
      "#[cfg(feature = \"diagnostics\")]",
      "#[path = \"stall_fault.rs\"]",
      "mod fault;",
      "#[cfg(test)]",
      "mod endpoint_test;",
      "pub mod platform;",
      "",
    ].join("\n"),
    "packages/host/rust/src/hook.rs": "pub fn hook() {}\n",
    "packages/host/rust/src/recording.rs": "pub fn record() {}\n",
    "packages/host/rust/src/endpoint.rs": "pub fn listen() {}\n",
    "packages/host/rust/src/fault_release.rs": "pub fn fault() {}\n",
    "packages/host/rust/src/marker.rs": "#![cfg(feature = \"diagnostics\")]\npub fn mark() {}\n",
    "packages/host/rust/src/stall_fault.rs": "pub fn fault() {}\n",
    "packages/host/rust/src/endpoint_test.rs": "",
    "packages/host/rust/src/platform.rs": "#[cfg(feature = \"diagnostics\")]\npub mod probe;\n",
    "packages/host/rust/src/platform/probe.rs": "pub fn probe() {}\n",
    "packages/host/go/src/hook.go": "package host\n\nfunc Hook() {}\n",
    "packages/host/go/src/recording.go": "//go:build diagnostics\n\npackage host\n\nfunc Record() {}\n",
    "packages/host/go/src/endpoint.go": "//go:build diagnostics\n\npackage host\n\nfunc Listen() {}\n",
    "packages/host/go/src/fault_release.go": "//go:build !diagnostics\n\npackage host\n\nfunc fault() {}\n",
    "packages/host/go/src/marker.go": "package host\n\nfunc Mark() {}\n",
    "packages/host/go/src/stall_fault.go": "package host\n\nfunc fault() {}\n",
    "packages/host/go/src/platform/probe.go": "//go:build linux && diagnostics\n\npackage platform\n\nfunc Probe() {}\n",
    "packages/host/wailsv3/src/hook.go": "package adapter\n\nfunc Hook() {}\n",
    "packages/host/tauriv2/src/lib.rs": "#[cfg(feature = \"diagnostics\")]\npub mod hook;\n",
    "packages/host/tauriv2/src/hook.rs": "pub fn hook() {}\n",
  };
  assert.deepEqual(moduleBuildConditionErrors(Object.keys(files), languagePairs(PARITY), (path) => files[path]), [
    "packages/host/go/src/hook.go: built in every build, while its counterpart packages/host/rust/src/hook.rs is built in diagnostic builds only (packages/host/rust/src/host.rs:2)",
    "packages/host/go/src/endpoint.go: built in diagnostic builds only, while its counterpart packages/host/rust/src/endpoint.rs is built in every build (packages/host/rust/src/host.rs:6)",
    "packages/host/go/src/marker.go: built in every build, while its counterpart packages/host/rust/src/marker.rs is built in diagnostic builds only (packages/host/rust/src/host.rs:9)",
  ]);
});

test("host structure audit lists the two test files of one module of a pair that run under different build conditions", { timeout: 1000 }, async () => {
  const { testBuildConditionErrors } = await import("../check-host-files.mjs");
  const files = {
    // A Rust test file runs under the cfg attributes of its declaration, of the file that declares it and of its own file, and under
    // the required features of its Cargo test target.
    "packages/host/rust/Cargo.toml": [
      "[package]",
      "name = \"soksak-host\"",
      "",
      "[[test]]",
      "name = \"fatal_test\"",
      "required-features = [\"diagnostics\"]",
      "",
      "[[test]]",
      "name = \"crash_test\"",
      "path = \"tests/platform/darwin/crash_test.rs\"",
      "required-features = [\"host-test\", \"diagnostics\"]",
      "",
    ].join("\n"),
    "packages/host/rust/src/hook.rs": "pub fn hook() {}\n\n#[cfg(test)]\n#[path = \"hook_test.rs\"]\nmod tests;\n",
    "packages/host/rust/src/hook_test.rs": "",
    "packages/host/go/src/hook.go": "package host\n\nfunc Hook() {}\n",
    "packages/host/go/src/hook_test.go": "//go:build diagnostics\n\npackage host\n",
    "packages/host/rust/tests/endpoint_test.rs": "#![cfg(target_os = \"linux\")]\n#![cfg(feature = \"diagnostics\")]\n",
    "packages/host/go/tests/endpoint_test.go": "//go:build diagnostics\n\npackage host_test\n",
    "packages/host/rust/tests/menu_test.rs": "#![cfg(not(feature = \"diagnostics\"))]\n",
    "packages/host/go/tests/menu_test.go": "package host_test\n",
    "packages/host/rust/tests/platform/linux/linux_test.rs": "#![cfg(feature = \"diagnostics\")]\n\n#[path = \"capture_test.rs\"]\nmod capture_test;\n",
    "packages/host/rust/tests/platform/linux/capture_test.rs": "",
    "packages/host/go/tests/platform/linux/capture_test.go": "//go:build linux\n\npackage linux_test\n",
    "packages/host/rust/tests/fatal_test.rs": "",
    "packages/host/go/tests/fatal_test.go": "//go:build diagnostics\n\npackage host_test\n",
    "packages/host/rust/tests/platform/darwin/crash_test.rs": "",
    "packages/host/go/tests/platform/darwin/crash_test.go": "//go:build darwin\n\npackage darwin_test\n",
    // The test files of one module are paired by their module when they sit in different folders.
    "packages/host/rust/src/theme.rs": "pub fn theme() {}\n",
    "packages/host/rust/tests/theme_test.rs": "",
    "packages/host/go/src/theme.go": "package host\n\nfunc Theme() {}\n",
    "packages/host/go/src/theme_test.go": "//go:build diagnostics\n\npackage host\n",
    // A test file on one side only is the concern of the file comparison.
    "packages/host/go/src/view_test.go": "//go:build diagnostics\n\npackage host\n",
    // The pairs of the framework table compare their test files as well.
    "packages/host/wailsv3/src/host.go": "package adapter\n\nfunc Run() {}\n",
    "packages/host/wailsv3/tests/host_test.go": "//go:build !diagnostics\n\npackage adapter_test\n",
    "packages/host/tauriv2/src/host.rs": "pub fn run() {}\n",
    "packages/host/tauriv2/tests/host_test.rs": "",
    "packages/host/mygo/src/host.go": "package adapter\n\nfunc Run() {}\n",
    "packages/host/mygo/tests/host_test.go": "//go:build !diagnostics\n\npackage adapter_test\n",
  };
  assert.deepEqual(testBuildConditionErrors(Object.keys(files), languagePairs(PARITY), (path) => files[path]), [
    "packages/host/go/src/hook_test.go: runs in diagnostic builds only, while the test file packages/host/rust/src/hook_test.rs of the same module runs in every build",
    "packages/host/go/tests/menu_test.go: runs in every build, while the test file packages/host/rust/tests/menu_test.rs of the same module runs in builds without diagnostics only",
    "packages/host/go/tests/platform/linux/capture_test.go: runs in every build, while the test file packages/host/rust/tests/platform/linux/capture_test.rs of the same module runs in diagnostic builds only",
    "packages/host/go/tests/platform/darwin/crash_test.go: runs in every build, while the test file packages/host/rust/tests/platform/darwin/crash_test.rs of the same module runs in diagnostic builds only",
    "packages/host/go/src/theme_test.go: runs in diagnostic builds only, while the test file packages/host/rust/tests/theme_test.rs of the same module runs in every build",
    "packages/host/wailsv3/tests/host_test.go: runs in builds without diagnostics only, while the test file packages/host/tauriv2/tests/host_test.rs of the same module runs in every build",
  ]);
});

test("host structure audit lists each contract case that one side of a pair runs and the other does not", { timeout: 1000 }, async () => {
  const { contractCaseErrors } = await import("../check-host-files.mjs");
  const { parseContractCases } = await import("../test-hosts.mjs");
  const cases = parseContractCases([
    "# Host contract",
    "",
    "## Contract cases",
    "",
    "| Case | Behavior | Scope |",
    "| --- | --- | --- |",
    "| `menu.shared` | Both languages run it. | all |",
    "| `menu.go-only` | The Go hosts run it. | wailsv3, mygo only: only the Go library has it |",
    "| `menu.mygo-only` | The mygo host runs it. | mygo only: only the mygo adapter has it |",
    "| `menu.linux` | Both languages run it on Linux. | all on linux: it controls the Linux module |",
    "| `menu.adapter` | Every host runs it. | all |",
    "",
  ].join("\n"));
  const files = {
    "packages/host/go/tests/menu_test.go": "package host_test\n\n// contract: menu.shared, menu.go-only\nfunc TestMenu(t *testing.T) {}\n",
    "packages/host/rust/tests/menu_test.rs": "// contract: menu.linux\n#[test]\nfn menu() {}\n",
    "packages/host/rust/tests/platform/linux/menu_test.rs": "    // contract: menu.shared\n#[test]\nfn menu() {}\n",
    "packages/host/go/tests/platform/linux/menu_test.go": "package linux_test\n",
    // A case that the other side names only outside a declaration line does not count.
    "packages/host/go/src/menu.go": "package host\n\n// The menu runs menu.linux.\nfunc Menu() {}\n",
    "packages/host/wailsv3/tests/menu_test.go": "package adapter_test\n\n// contract: menu.shared\nfunc TestMenu(t *testing.T) {}\n",
    "packages/host/mygo/tests/menu_test.go": "package adapter_test\n\n// contract: menu.mygo-only, menu.unknown\nfunc TestMenu(t *testing.T) {}\n",
    // A framework adapter and an application run the cases of their host: those of the adapter and the application of the host, of
    // the language host library and the sok of its language, and of the host-call tests of its workbench. So the Tauri, mygo and
    // gpuikit hosts run menu.shared through their libraries, the Tauri host runs menu.adapter through its application, the mygo
    // host through its workbench, and the Wails application through its adapter. A test of a workbench outside its host-call tests
    // counts for no host, so the gpuikit host does not run menu.adapter.
    "packages/host/wailsv3/src/menu_test.go": "package adapter\n\n// contract: menu.adapter\nfunc TestAdapterMenu(t *testing.T) {}\n",
    "packages/workbench-mygo/src/host_calls_menu_test.go": "package workbench\n\n// contract: menu.adapter\nfunc TestHostCallMenu(t *testing.T) {}\n",
    "packages/workbench-gpuikit/tests/menu_test.rs": "// contract: menu.adapter\n#[test]\nfn menu() {}\n",
    "apps/tauriv2/tests/menu_test.rs": "// contract: menu.adapter\n#[test]\nfn menu() {}\n",
  };
  assert.deepEqual(contractCaseErrors(Object.keys(files), languagePairs(PARITY), (path) => files[path], cases), [
    "packages/host/rust/tests/menu_test.rs: runs the contract case menu.linux, which packages/host/go runs in no file",
    "packages/host/mygo/tests/menu_test.go: runs the contract case menu.unknown, which packages/host/wailsv3 runs in no file",
    "packages/host/wailsv3/src/menu_test.go: runs the contract case menu.adapter, which packages/host/gpuikit runs in no file",
  ]);
});

test("host structure audit rejects a language host library that imports a package of a framework", { timeout: 1000 }, async () => {
  const { auditLibraryImports } = await import("../check-host-files.mjs");
  const files = {
    "packages/host/go/src/windows.go": 'package host\n\nimport (\n\t"github.com/wailsapp/wails/v3/pkg/application"\n)\n',
    "packages/host/go/src/platform/darwin/window.go": 'package darwin\n\nimport _ "github.com/wailsapp/wails/v3/pkg/events"\n',
    "packages/host/go/go.mod": "module m\n\nrequire github.com/wailsapp/wails/v3 v3.0.0\n",
    "packages/host/go/src/quit.go": "package host\n\n// Wails is a word of this comment.\n",
    "packages/host/rust/src/windows.rs": "use tauri::Manager;\n",
    "packages/host/rust/Cargo.toml": '[dependencies]\ntauri = "2"\n',
    "packages/host/rust/src/quit.rs": "// tauri is a word of this comment.\n",
    "packages/host/go/src/view.go": 'package host\n\nimport "github.com/egoist/mygo/ui"\n',
    "packages/host/wailsv3/src/windows.go": 'package adapter\n\nimport "github.com/wailsapp/wails/v3/pkg/application"\n',
    "packages/host/mygo/src/windows.go": 'package adapter\n\nimport "github.com/egoist/mygo"\n',
  };
  assert.deepEqual(auditLibraryImports(Object.keys(files), (file) => files[file]), [
    "packages/host/go/go.mod:3: the language host library requires the framework github.com/wailsapp/wails/v3",
    "packages/host/go/src/platform/darwin/window.go:3: the language host library imports the framework package github.com/wailsapp/wails/v3/pkg/events",
    "packages/host/go/src/view.go:3: the language host library imports the framework package github.com/egoist/mygo/ui",
    "packages/host/go/src/windows.go:4: the language host library imports the framework package github.com/wailsapp/wails/v3/pkg/application",
    "packages/host/rust/Cargo.toml:2: the language host library requires the framework crate tauri",
    "packages/host/rust/src/windows.rs:1: the language host library names the framework crate tauri",
  ]);
});

test("host structure audit rejects a language host library whose code or contract declaration names a framework", { timeout: 1000 }, async () => {
  const { auditLibraryNames } = await import("../check-host-files.mjs");
  const files = {
    "packages/host/rust/src/start.rs": 'pub const PAGE_ORIGIN: &str = "tauri://localhost";\n// The Tauri page origin is a word of this comment.\n',
    "packages/host/rust/src/raw.rs": 'let a = r#"// "#; let b = TauriWindow::new(); /* Tauri /* nested */ still a comment */\nlet c = \'"\'; // tauri\n',
    "packages/host/go/src/windows.go": "package host\n\nconst application = \"wailsv3\" // Wails\nvar text = `/* not a comment */ wry`\n",
    "packages/host/go/tests/assets_test.go": "package host_test\n\n// contract: wailsv3.assets.missing\nfunc TestMuda(t *testing.T) {}\n",
    "packages/host/go/src/platform/darwin/webview.m": "// mygo\nstatic NSString *name = @\"tao\"; /* tao */ int datao = 1;\n",
    "packages/host/rust/src/images_test.rs": "// contract: images.presentation.runs-after-framework-event\nfn stable() {}\n",
    "packages/host/tauriv2/src/host.rs": 'const PAGE_ORIGIN: &str = "tauri://localhost";\n',
  };
  assert.deepEqual(auditLibraryNames(Object.keys(files), (file) => files[file]), [
    "packages/host/rust/src/start.rs:1: the language host library names the framework tauri",
    "packages/host/rust/src/raw.rs:1: the language host library names the framework Tauri",
    "packages/host/go/src/windows.go:3: the language host library names the framework wailsv3",
    "packages/host/go/src/windows.go:4: the language host library names the framework wry",
    "packages/host/go/tests/assets_test.go:4: the language host library names the framework Muda",
    "packages/host/go/tests/assets_test.go:3: the contract case wailsv3.assets.missing of the language host library names the framework wailsv3",
    "packages/host/go/src/platform/darwin/webview.m:2: the language host library names the framework tao",
  ]);
});

test("host structure audit reports the pair findings, the untested modules and the main-thread audit that the platform does not implement", { timeout: 5000 }, async () => {
  const { hostStructureErrors } = await import("../check-host-files.mjs");
  const tracked = [
    "packages/host/go/go.mod", "packages/host/go/src/host.go", "packages/host/go/src/extra.go",
    "packages/host/rust/Cargo.toml", "packages/host/rust/build.rs", "packages/host/rust/src/host.rs",
    "packages/host/wailsv3/src/host.go", "packages/host/wailsv3/src/bridge.js",
    "packages/host/tauriv2/src/host.rs",
    "packages/sok/go/go.mod", "packages/sok/go/src/sok.go", "packages/sok/go/src/cmd/sok/main.go",
    "packages/sok/rust/Cargo.toml", "packages/sok/rust/src/sok.rs", "packages/sok/rust/src/main.rs",
    "apps/wailsv3/src/main.go", "apps/wailsv3/runtime/index.js", "apps/tauriv2/src/main.rs", "apps/tauriv2/runtime/index.js", "apps/tauriv2/build.rs",
    "packages/host/mygo/src/host.go", "packages/host/mygo/src/workbench.go", "apps/mygo/src/main.go",
    "packages/host/gpuikit/src/host.rs", "packages/host/gpuikit/src/frontend.rs", "apps/gpuikit/src/main.rs", "apps/gpuikit/runtime/index.js",
    "packages/native/src/platform/darwin/host_api_window.m",
  ];
  const read = (path) => (path === "packages/host/go/src/extra.go" ? "package host\n\nfunc Extra() {}\n" : "");
  const { errors, markerErrors } = await hostStructureErrors(tracked, read, { pairs: languagePairs(PARITY), hostsMarkdown: TWO_TABLES, platform: "aix" });
  assert.ok(errors.includes("packages/host/go/src/extra: no counterpart in packages/host/rust"), errors.join("\n"));
  // A module without its test file fails the check (docs/spec/verification.md#language-parity, rule 2).
  assert.ok(errors.includes("packages/host/go/src/extra.go: no test file extra_test.go in src/, tests/ or tests/extra/"), errors.join("\n"));
  assert.ok(errors.includes("the main-thread audit selects no file with the prefix packages/host/go/src/platform/darwin/"), errors.join("\n"));
  // The audit that the platform does not implement fails with the error of its operation after the findings of the other audits.
  assert.equal(errors.at(-1), "the main-thread audit: mainThreadLayer is not implemented on aix");
  assert.deepEqual(markerErrors, []);
});

// The hosts of Windows call Win32 from their Go and Rust code and have no native layer, so the main-thread audit reads no file there
// and reports nothing (docs/spec/hosts.md, main thread of the hosts).
test("the main-thread audit reads no native layer on Windows", { timeout: 5000 }, async () => {
  const { auditMainThreadCalls } = await import("../check-host-files.mjs");
  const sources = { "packages/host/go/src/platform/darwin/window.go": "package darwin\n\n/*\nvoid f(void);\n*/\nimport \"C\"\n\nfunc F() { C.f() }\n" };
  assert.deepEqual(await auditMainThreadCalls(sources, { platform: "win32" }), []);
});

test("a prefix audit of the host structure fails when a prefix selects no file", { timeout: 1000 }, async () => {
  const { auditPrefixes } = await import("../check-host-files.mjs");
  const tracked = ["packages/host/go/src/platform/darwin/window.go", "packages/host/tauriv2/src/host.rs", "packages/host/go/src/host.go",
    "packages/host/rust/src/host.rs", "packages/host/wailsv3/src/host.go", "packages/host/mygo/src/host.go", "packages/native/src/platform/darwin/a.m", "packages/workbench-mygo/src/layout/grid.go",
    "packages/host/wailsv3/src/platform/darwin/bindings/native_api.go", "packages/native/src/platform/darwin/host_api_window.m",
    "packages/native/src/platform/linux/host_api_window.c"];
  assert.deepEqual(auditPrefixes(tracked), []);
  assert.deepEqual(auditPrefixes(tracked.map((path) => path.replace("linux/host_api_window.c", "linux/host_api_window.h"))), [
    "the main-thread audit selects no file with the prefix packages/native/src/platform/linux/host_api_",
  ]);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => !path.includes("/platform/darwin/"))), [
    "the main-thread audit selects no file with the prefix packages/host/go/src/platform/darwin/",
    "the main-thread audit selects no file with the prefix packages/host/wailsv3/src/platform/darwin/bindings/",
    "the main-thread audit selects no file with the prefix packages/native/src/platform/darwin/host_api_",
    "the unimplemented-marker check selects no file with the prefix packages/native/src/platform/darwin/",
  ]);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => !path.startsWith("packages/native/src/platform/darwin/host_api_"))), [
    "the main-thread audit selects no file with the prefix packages/native/src/platform/darwin/host_api_",
  ]);
  assert.deepEqual(auditPrefixes(tracked.map((path) => path === "packages/native/src/platform/darwin/host_api_window.m" ? "packages/native/include/host_api_window.h" : path)), [
    "the main-thread audit selects no file with the prefix packages/native/src/platform/darwin/host_api_",
  ]);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => path !== "packages/host/rust/src/host.rs")), [
    "the unimplemented-marker check selects no file with the prefix packages/host/rust/src/",
  ]);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => !path.startsWith("packages/workbench-mygo/"))), [
    "the unimplemented-marker check selects no file with the prefix packages/workbench-mygo/src/",
  ]);
});

test("host structure audit rejects a missing host and a missing counterpart", { timeout: 1000 }, () => {
  const pairs = [{ left: "hosts/wails", right: "hosts/tauri", table: FRAMEWORK_TABLE, rows: [] }];
  assert.deepEqual(auditHostPairs(["hosts/wails/src/host.go"], pairs), ["hosts/tauri: no files", "hosts/wails/src/host: no counterpart in hosts/tauri"]);
  assert.deepEqual(auditHostPairs(["hosts/wails/src/host.go", "hosts/tauri/src/host.rs", "hosts/tauri/src/extra.rs"], pairs), ["hosts/tauri/src/extra: no counterpart in hosts/wails"]);
});

test("host structure audit reads the allowed file differences from the table rows", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const withoutH1 = hostsSpec.split("\n").filter((line) => !line.startsWith("| H1 |")).join("\n");
  const tracked = ["packages/host/go/src/host.go", "packages/host/rust/src/host.rs", "packages/host/rust/build.rs"];
  const libraries = [{ left: "packages/host/go", right: "packages/host/rust", table: LANGUAGE_TABLE, letter: "H" }];
  assert.deepEqual(auditHostPairs(tracked, libraries, hostsSpec), []);
  assert.deepEqual(auditHostPairs(tracked, libraries, withoutH1), ["packages/host/rust/build: no counterpart in packages/host/go"]);
  assert.throws(() => auditHostPairs(tracked, [{ ...libraries[0], rows: ["H1"] }], withoutH1), /H1/);
  const pairs = [{ left: "hosts/wails", right: "hosts/tauri", table: LANGUAGE_TABLE, rows: ["H1"] }];
  assert.deepEqual(auditHostPairs(["hosts/wails/src/host.go", "hosts/tauri/src/host.rs", "hosts/tauri/build.rs"], pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs(["hosts/wails/src/host.go", "hosts/tauri/src/host.rs", "hosts/tauri/src/extra.rs"], pairs, hostsSpec), ["hosts/tauri/src/extra: no counterpart in hosts/wails"]);
});

test("host structure audit permits only the Rust channel send test in H15", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const tracked = [
    "packages/host/go/src/host.go",
    "packages/host/rust/src/host.rs",
    "packages/host/rust/tests/view_source_stream/stream_test.rs",
  ];
  const pairs = [{ left: "packages/host/go", right: "packages/host/rust", table: LANGUAGE_TABLE, rows: ["H15"] }];
  assert.deepEqual(auditHostPairs(tracked, pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs([
    ...tracked,
    "packages/host/rust/tests/view_source_stream/unlisted_test.rs",
  ], pairs, hostsSpec), [
    "packages/host/rust/tests/view_source_stream/unlisted_test: no counterpart in packages/host/go",
  ]);
});

test("host structure audit permits only the child tests of the Tauri commands in H30", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const tracked = [
    "packages/host/wailsv3/src/host.go",
    "packages/host/tauriv2/src/host.rs",
    "packages/host/tauriv2/tests/view_source_stream/bindings_test.rs",
  ];
  const pairs = [{ left: "packages/host/wailsv3", right: "packages/host/tauriv2", table: FRAMEWORK_TABLE, rows: ["H30"] }];
  assert.deepEqual(auditHostPairs(tracked, pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs([
    ...tracked,
    "packages/host/tauriv2/tests/view_source_stream/unlisted_test.rs",
  ], pairs, hostsSpec), [
    "packages/host/tauriv2/tests/view_source_stream/unlisted_test: no counterpart in packages/host/wailsv3",
  ]);
});

test("host structure audit maps only the Go view-record test package paths in H16", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const tracked = [
    "packages/host/go/src/host.go",
    "packages/host/rust/src/host.rs",
    "packages/host/go/src/view_call_record_test.go",
    "packages/host/go/src/view_error_test.go",
    "packages/host/rust/tests/view_call_record_test.rs",
    "packages/host/rust/tests/view_error_test.rs",
  ];
  const pairs = [{ left: "packages/host/go", right: "packages/host/rust", table: LANGUAGE_TABLE, rows: ["H16"] }];
  assert.deepEqual(auditHostPairs(tracked, pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs([
    ...tracked,
    "packages/host/go/src/unlisted_view_test.go",
  ], pairs, hostsSpec), [
    "packages/host/go/src/unlisted_view_test: no counterpart in packages/host/rust",
  ]);
});

test("host structure audit permits only the Rust view-generation child module in H17", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const tracked = [
    "packages/host/go/src/host.go",
    "packages/host/rust/src/host.rs",
    "packages/host/rust/tests/view_source_origins/view_generation_test.rs",
  ];
  const pairs = [{ left: "packages/host/go", right: "packages/host/rust", table: LANGUAGE_TABLE, rows: ["H17"] }];
  assert.deepEqual(auditHostPairs(tracked, pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs([
    ...tracked,
    "packages/host/rust/tests/view_source_origins/unlisted_test.rs",
  ], pairs, hostsSpec), [
    "packages/host/rust/tests/view_source_origins/unlisted_test: no counterpart in packages/host/go",
  ]);
});

test("host structure audit permits only the Rust private process-wait test in C6", { timeout: 1000 }, async () => {
  const hostsSpec = await readFile(join(root, "docs/spec/hosts.md"), "utf8");
  const tracked = [
    "packages/sok/go/src/sok.go",
    "packages/sok/rust/src/sok.rs",
    "packages/sok/go/tests/process_wait_test.go",
    "packages/sok/rust/src/process_wait_test.rs",
  ];
  const pairs = [{ left: "packages/sok/go", right: "packages/sok/rust", table: LANGUAGE_TABLE, rows: ["C6"] }];
  assert.deepEqual(auditHostPairs(tracked, pairs, hostsSpec), []);
  assert.deepEqual(auditHostPairs([
    ...tracked,
    "packages/sok/rust/src/unlisted_process_wait_test.rs",
  ], pairs, hostsSpec), [
    "packages/sok/rust/src/unlisted_process_wait_test: no counterpart in packages/sok/go",
  ]);
});

test("command argument audit rejects a Tauri command argument that the framework decodes", { timeout: 1000 }, () => {
  const source = `
#[tauri::command]
fn place(window: Window, request: Argument<PlaceRequest>) -> Result<(), String> {}

#[tauri::command(async)]
fn run(
    plugins: tauri::State<'_, Plugins>,
    id: String,
) -> Result<(), String> {}
`;
  assert.deepEqual(findUndecodedCommandArguments(source, "bindings.rs"),
    ["bindings.rs: command run argument id is String, not Argument<T>"]);
});

test("command argument audit accepts a framework channel argument", { timeout: 1000 }, () => {
  const source = `
#[tauri::command(async)]
fn listen(on_message: tauri::ipc::Channel<Vec<ViewSourceEvent>>) -> Result<(), String> {}

#[tauri::command(async)]
fn reject(channel: other::ipc::Channel<Vec<ViewSourceEvent>>) -> Result<(), String> {}
`;
  assert.deepEqual(findUndecodedCommandArguments(source, "bindings.rs"), [
    "bindings.rs: command reject argument channel is other::ipc::Channel<Vec<ViewSourceEvent>>, not Argument<T>",
  ]);
});

test("command argument audit accepts the application handle of a command that is generic over the runtime", { timeout: 1000 }, () => {
  const source = `
#[tauri::command]
async fn plugins_run<R: tauri::Runtime>(
    app: AppHandle<R>,
    request: Argument<RunRequest>,
) -> Result<(), String> {}

#[tauri::command]
async fn other(app: AppHandle<R, Extra>) -> Result<(), String> {}
`;
  assert.deepEqual(findUndecodedCommandArguments(source, "bindings.rs"), [
    "bindings.rs: command other argument app is AppHandle<R, Extra>, not Argument<T>",
  ]);
});

test("unimplemented-marker audit reads every product source file and reports a file it cannot read", { timeout: 1000 }, () => {
  const files = {
    "packages/native/src/platform/darwin/a.m": "// TODO: Implement the panel\n",
    "packages/host/go/src/a.go": "func f() {}\n",
    "packages/host/go/tests/a_test.go": "// TODO: Implement later\n",
    "packages/host/go/src/platform/windows/unsupported.go": "// not yet implemented\n",
    "packages/workbench-mygo/src/layout/a.go": "// not yet implemented\n",
  };
  assert.deepEqual(findUnimplementedMarkers(Object.keys(files), (file) => files[file]), ["packages/native/src/platform/darwin/a.m:1: TODO:\\s*Implement",
    "packages/workbench-mygo/src/layout/a.go:1: not yet implemented"]);
  assert.throws(() => findUnimplementedMarkers(["packages/native/src/platform/darwin/a.m"], () => { throw new Error("EACCES: permission denied"); }),
    /packages\/native\/src\/platform\/darwin\/a\.m: EACCES: permission denied/);
});

test("the host structure run leaves out a pending finding and fails on a pending finding that the audits no longer report", { timeout: 1000 }, () => {
  const pending = [{ feature: "F1-1", reason: "a later step resolves it", findings: ["a.go: no test file a_test.go", "b.go: no test file b_test.go"] }];
  assert.deepEqual(withoutPendingFindings(["a.go: no test file a_test.go", "c.go: no counterpart"], pending), [
    "c.go: no counterpart",
    'PENDING_FINDINGS lists for F1-1 the finding "b.go: no test file b_test.go", which the audits no longer report; remove it',
  ]);
  assert.deepEqual(withoutPendingFindings(["a.go: no test file a_test.go"], [{ feature: "", reason: "", findings: ["a.go: no test file a_test.go"] }]),
    ["PENDING_FINDINGS has a group without a feature or a reason: a.go: no test file a_test.go"]);
  for (const group of PENDING_FINDINGS) {
    assert.match(group.feature, /^F\d+(-\d+)*$/, `the group of ${group.findings[0]} names a feature`);
    assert.ok(group.reason.length > 0 && group.findings.length > 0, `the group of ${group.feature} states a reason and its findings`);
  }
});
