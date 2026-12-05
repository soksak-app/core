import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import {
  mkdtemp,
  readFile,
  rm,
  writeFile,
  mkdir,
  readdir,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import test from "node:test";
import { BREAKS } from "../../packages/soksak/scripts/breaks.mjs";
import { find as findReleaseMarkers } from "../check-release.mjs";
import { FRAMEWORK_TABLE, LANGUAGE_TABLE, auditHostPairs, findUnimplementedMarkers, findUndecodedCommandArguments } from "../check-host-files.mjs";
import { auditPlatformSource } from "../check-platform-files.mjs";
import { GATE_SOURCES } from "../check-boundaries.mjs";
import { auditUnboundNames, auditE2ESource, auditedSources } from "../check-app-tests.mjs";
import { untilFolderState } from "@soksak/window-check/folder-wait.mjs";
import { runBounded } from "../../packages/soksak/scripts/bounded.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const packageRoot = join(root, "packages/soksak");
const node = process.execPath;
const typescriptRequire = createRequire(join(packageRoot, "package.json"));
// A command under test that writes `ready` once it handles SIGTERM and `term` at SIGTERM, and then exits or stays.
const LEADER = fileURLToPath(new URL("./fixtures/test-command/leader.cjs", import.meta.url));
const { API: TypeScriptAPI } = await import(pathToFileURL(typescriptRequire.resolve("typescript/unstable/sync")).href);

function run(command, args, options = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd: options.cwd ?? root,
      env: options.env ?? process.env,
      stdio: ["ignore", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout += chunk; });
    child.stderr.on("data", (chunk) => { stderr += chunk; });
    child.once("error", reject);
    child.once("close", (code, signal) => resolve({ code, signal, stdout, stderr }));
  });
}

function diagnosticApi(program, onClose = () => {}) {
  return {
    updateSnapshot() {
      return {
        getProject: () => ({ program }),
        dispose() {},
      };
    },
    close: onClose,
  };
}

// The limit of a test that runs the boundary audit in a process of its own, on the tree or on a fixture. The limit ends a
// stopped audit and does not judge its speed: an audit takes about 2 seconds alone and more than 5 seconds at the load of the
// pre-push checks, which run beside the builds of both hosts.
const TREE_AUDIT_LIMIT_MS = 30000;

test("bounded command propagates success and reports its deadline", { timeout: 5000 }, async () => {
  // The child ends with its own code after 1200 ms, and the deadline is the largest test limit, so the result is the code of the
  // child and not the time that the machine takes to start it.
  const quick = await run(node, [
    join(packageRoot, "scripts/bounded.mjs"),
    "600000",
    node,
    "-e",
    "setTimeout(() => process.exit(0), 1200)",
  ]);
  assert.equal(quick.code, 0, quick.stderr);

  // The child never ends, so only the deadline ends the run.
  const timedOut = await run(node, [
    join(packageRoot, "scripts/bounded.mjs"),
    "30",
    node,
    "-e",
    "setInterval(() => {}, 1000)",
  ]);
  assert.equal(timedOut.code, 124, timedOut.stderr);
});

// Waits for the file `name` of `folder` and resolves with its text; the wait fails when the command `running` ends first.
function untilFile(folder, name, running) {
  const ended = new AbortController();
  running.then(() => ended.abort(new Error(`the command ended before it wrote ${name}`)));
  const path = join(folder, name);
  return untilFolderState(folder, () => (existsSync(path) ? readFileSync(path, "utf8") : undefined), { signal: ended.signal });
}

test("a cancelled bounded command receives SIGTERM and ends by it", { timeout: 60000 }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "bounded-term-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const controller = new AbortController();
  const running = runBounded(node, [LEADER, directory, "exit"], { timeout: 600000, stdout: "ignore", stderr: "ignore", signal: controller.signal });
  await untilFile(directory, "ready", running);
  controller.abort();
  const result = await running;
  assert.equal(existsSync(join(directory, "term")), true, "the command received no SIGTERM before its end");
  assert.deepEqual({ reason: result.reason, code: result.code, signal: result.signal, error: result.error, kill: result.kill },
    { reason: "cancelled", code: 0, signal: null, error: null, kill: null });
});

test("a bounded command that ignores SIGTERM gets SIGKILL after the grace, and the result names it", { timeout: 60000 }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "bounded-grace-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const controller = new AbortController();
  const running = runBounded(node, [LEADER, directory, "stay"], { timeout: 600000, stdout: "ignore", stderr: "ignore", signal: controller.signal });
  const pid = Number(await untilFile(directory, "ready", running));
  controller.abort();
  const result = await running;
  assert.equal(existsSync(join(directory, "term")), true, "the command received no SIGTERM before its end");
  assert.deepEqual({ reason: result.reason, signal: result.signal, error: result.error, kill: result.kill?.reason },
    { reason: "cancelled", signal: "SIGKILL", error: null, kill: "grace" });
  assert.deepEqual(result.kill.running.map((member) => member.pid), [pid]);
});

test("a second signal to the bounded command sends SIGKILL without waiting for the grace", { timeout: 60000 }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "bounded-second-"));
  let cli;
  t.after(async () => {
    if (cli?.exitCode === null && cli.signalCode === null) cli.kill("SIGKILL");
    await rm(directory, { recursive: true, force: true });
  });
  cli = spawn(node, [join(packageRoot, "scripts/bounded.mjs"), "600000", node, LEADER, directory, "stay"], { stdio: ["ignore", "ignore", "pipe"] });
  let stderr = "";
  cli.stderr.on("data", (chunk) => { stderr += chunk; });
  const closed = new Promise((resolve) => cli.once("close", (code, signal) => resolve({ code, signal })));
  const pid = Number(await untilFile(directory, "ready", closed));
  cli.kill("SIGTERM");
  // The second signal comes at the record of the SIGTERM, which starts the grace; the reason of the kill tells whether the
  // second signal or the grace sent SIGKILL.
  await untilFile(directory, "term", closed);
  cli.kill("SIGTERM");
  const result = await closed;
  assert.equal(result.code, 125, stderr);
  assert.match(stderr, /^signal:SIGTERM: SIGKILL$/m);
  assert.match(stderr, new RegExp(`^SIGKILL \\(second-cancellation\\): pid ${pid} `, "m"));
});

test("deliberate breaks are uniquely anchored and actionable", { timeout: 2000 }, () => {
  assert.ok(BREAKS.length > 0);
  const ids = new Set();
  for (const entry of BREAKS) {
    assert.match(entry.id, /^[a-z0-9-]+$/);
    assert.equal(ids.has(entry.id), false, `duplicate break id: ${entry.id}`);
    ids.add(entry.id);
    assert.match(entry.file, /^dist\/[a-zA-Z0-9._-]+\.js$/);
    assert.equal(typeof entry.find, "string");
    assert.notEqual(entry.find.length, 0);
    assert.equal(typeof entry.to, "string");
  }
});

test("fuzz runner executes a bounded deterministic smoke case", { timeout: 5000 }, async () => {
  const result = await run(node, [join(packageRoot, "scripts/fuzz.mjs"), "1", "1"], { cwd: packageRoot });
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /0\/1 seeds failed/);
});

test("DOM declaration emitter is idempotent and preserves the declaration", { timeout: 5000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-dom-reference-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const scripts = join(fixture, "scripts");
  const dist = join(fixture, "dist");
  await mkdir(scripts, { recursive: true });
  await mkdir(dist, { recursive: true });
  const source = await readFile(join(packageRoot, "scripts/emit-dom-reference.mjs"), "utf8");
  await writeFile(join(scripts, "emit-dom-reference.mjs"), source);
  const declaration = "export declare const element: HTMLElement;\n";
  await writeFile(join(dist, "dom.d.ts"), declaration);

  const script = join(scripts, "emit-dom-reference.mjs");
  const first = await run(node, [script], { cwd: fixture });
  assert.equal(first.code, 0, first.stderr);
  const expected = `/// <reference lib="dom" />\n${declaration}`;
  assert.equal(await readFile(join(dist, "dom.d.ts"), "utf8"), expected);

  const second = await run(node, [script], { cwd: fixture });
  assert.equal(second.code, 0, second.stderr);
  assert.equal(await readFile(join(dist, "dom.d.ts"), "utf8"), expected);
});

test("boundary audit reports a clean component graph", { timeout: TREE_AUDIT_LIMIT_MS }, async () => {
  const result = await run(node, [join(root, "scripts/check-boundaries.mjs")]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /Boundary checks passed:/);
});

test("boundary audit reports a check that names a plugin other than a fixture plugin, and knows no plugin of another repository", { timeout: TREE_AUDIT_LIMIT_MS }, async (t) => {
  // The fixture names are joined from parts: the boundary audit scans this file for @soksak/ names.
  const scoped = (name) => ["@soksak", name].join("/");
  const fixture = await mkdtemp(join(tmpdir(), "soksak-boundaries-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const core = join(fixture, "core");
  const write = async (path, text) => {
    await mkdir(join(path, ".."), { recursive: true });
    await writeFile(path, text);
  };
  await write(join(core, "packages/a/package.json"), JSON.stringify({ name: scoped("a") }));
  await write(join(core, "packages/a/index.js"), `import "${scoped("sidecar-probe")}";\n`);
  await write(join(core, "e2e/fixtures/probe/plugin.json"), JSON.stringify({ id: "probe" }));
  await write(join(core, "e2e/fixtures/absent-plugins.json"), JSON.stringify({ ids: ["absentprobe"] }));
  await write(join(core, "e2e/fixture-tab.test.mjs"), `await s.run("core.card.add-tab", { plugin: "probe" });\n`);
  await write(join(core, "e2e/absent-tab.test.mjs"), `await s.run("core.card.add-tab", { plugin: "absentprobe" });\n`);
  await write(join(core, "e2e/other.test.mjs"), `const ready = () => true;\nawait s.until("other.session", ready);\n`);
  await write(join(core, "e2e/listed.test.mjs"), `await s.run("listed.focus");\n`);
  await write(join(core, "docs/spec/verification-boundaries.json"),
    JSON.stringify({ schema: 1, files: [{ file: "e2e/listed.test.mjs", owner: "core", reason: "converts to a fixture" }] }));
  // The gate sources that the audit reads: the window check runner names a registry that is not the fixture registry, and each
  // other gate source names none.
  const gate = { Makefile: "FIXTURE_REGISTRY = target/fixture-registry\n", "scripts/test-app.mjs": "const index = 'target/registry/index.json';\n" };
  for (const source of GATE_SOURCES) await write(join(core, source), gate[source] ?? "\n");
  assert.equal((await run("git", ["init", "--quiet", core])).code, 0);
  // The audit reads the tracked files of the checkout.
  assert.equal((await run("git", ["-C", core, "add", "--", "Makefile", "packages", "e2e", "scripts", "docs"])).code, 0);
  const script = join(root, "scripts/check-boundaries.mjs");
  const named = await run(node, [script, core]);
  assert.equal(named.code, 1, `${named.stdout}\n${named.stderr}`);
  assert.deepEqual(named.stderr.trim().split("\n"), [
    `packages/a/index.js:1: core source names ${scoped("sidecar-probe")}, which is not a core package`,
    "e2e/other.test.mjs:2: names the plugin other, which is neither core nor a fixture plugin of e2e/fixtures",
    "scripts/test-app.mjs:1: the gate of a core release names a registry other than the fixture registry",
  ]);
});

test("native and host contract tests stage the frontend without resetting an application bundle", { timeout: 60000 }, async () => {
  // A test run must not remove the executable of the debug app that window checks use. It only reads the plan and does not run it.
  for (const target of ["test-native", "test-hosts"]) {
    const plan = await run("make", ["-n", target], { cwd: root });
    assert.equal(plan.code, 0, plan.stderr);
    assert.deepEqual(plan.stdout.split("\n").filter((line) => /rm -rf \S*\.app\/Contents/.test(line)), [],
      `${target} removes an application bundle`);
  }
});

// The allowed differences of a tree with language host libraries and framework adapters: a language table and a framework table.
const TWO_TABLES = `## Allowed differences

### Language table

| ID | Go | Rust | Reason |
| --- | --- | --- | --- |
| H1 | none | \`build.rs\` | Build script |
| H2 | \`go.mod\` | \`Cargo.toml\` | Manifests of the libraries |
| C1 | \`src/cmd/sok/main.go\` | \`src/main.rs\` | Command |
| C2 | \`go.mod\` | \`Cargo.toml\` | Manifests of the command lines |
| W1 | \`go.mod\` | \`Cargo.toml\` | Manifests of the file watch libraries |

### Framework table

| ID | Wails | Tauri | mygo | gpuikit | Reason |
| --- | --- | --- | --- | --- | --- |
| H3 | \`src/bridge.js\` | none | \`src/workbench.go\` | \`src/frontend.rs\` | Call channel |
| A2 | none | \`build.rs\` | none | none | Build script |
| A6 | \`runtime/\` | content differs | none | content differs | Main page runtime |

## Memory pressure
`;

test("host structure audit compares the language host libraries, the framework adapters and the command lines", { timeout: 1000 }, () => {
  const tracked = [
    "packages/host/go/go.mod", "packages/host/go/src/host.go",
    "packages/host/rust/Cargo.toml", "packages/host/rust/build.rs", "packages/host/rust/src/host.rs",
    "packages/host/wailsv3/src/host.go", "packages/host/wailsv3/src/bridge.js",
    "packages/host/tauriv2/src/host.rs",
    "packages/sok/go/go.mod", "packages/sok/go/src/sok.go", "packages/sok/go/src/cmd/sok/main.go",
    "packages/sok/rust/Cargo.toml", "packages/sok/rust/src/sok.rs", "packages/sok/rust/src/main.rs",
    "packages/watch/go/go.mod", "packages/watch/go/src/watch.go", "packages/watch/rust/Cargo.toml", "packages/watch/rust/src/watch.rs",
    "apps/wailsv3/src/main.go", "apps/wailsv3/runtime/index.js", "apps/tauriv2/src/main.rs", "apps/tauriv2/runtime/index.js", "apps/tauriv2/build.rs",
    "packages/host/mygo/src/host.go", "packages/host/mygo/src/workbench.go", "apps/mygo/src/main.go",
    "packages/host/gpuikit/src/host.rs", "packages/host/gpuikit/src/frontend.rs", "apps/gpuikit/src/main.rs", "apps/gpuikit/runtime/index.js",
  ];
  assert.deepEqual(auditHostPairs(tracked, undefined, TWO_TABLES), []);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/go/src/extra.go"], undefined, TWO_TABLES),
    ["packages/host/go/src/extra: no counterpart in packages/host/rust"]);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/wailsv3/src/extra.go"], undefined, TWO_TABLES),
    ["packages/host/wailsv3/src/extra: no counterpart in packages/host/tauriv2", "packages/host/wailsv3/src/extra: no counterpart in packages/host/mygo", "packages/host/wailsv3/src/extra: no counterpart in packages/host/gpuikit"]);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/tauriv2/build.rs"], undefined, TWO_TABLES),
    ["packages/host/tauriv2/build: no counterpart in packages/host/wailsv3"]);
  assert.throws(() => auditHostPairs(tracked, undefined, TWO_TABLES.replace("| A2 |", "| H1 |")),
    /row H1 appears in the Language table and in the Framework table/);
  assert.deepEqual(auditHostPairs([...tracked, "packages/host/mygo/src/extra.go"], undefined, TWO_TABLES),
    ["packages/host/mygo/src/extra: no counterpart in packages/host/wailsv3"]);
  assert.deepEqual(auditHostPairs([...tracked, "apps/mygo/src/extra.js"], undefined, TWO_TABLES),
    ["apps/mygo/src/extra.js: no counterpart in apps/wailsv3"]);
  assert.deepEqual(auditHostPairs(tracked.filter((path) => !path.startsWith("apps/mygo/")), undefined, TWO_TABLES),
    ["apps/mygo: no files", "apps/wailsv3/src/main: no counterpart in apps/mygo"]);
  // A row of content differs in one column lists files for the other pair only: the runtime of the Wails application still needs the Tauri counterpart.
  assert.deepEqual(auditHostPairs(tracked.filter((path) => path !== "apps/tauriv2/runtime/index.js"), undefined, TWO_TABLES),
    ["apps/wailsv3/runtime/index.js: no counterpart in apps/tauriv2"]);
  assert.throws(() => auditHostPairs(tracked, undefined, TWO_TABLES.replaceAll(" | mygo |", " |").replace("| none | \\`src/workbench.go\\` |", "| none |")),
    /has no column mygo/);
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

test("a prefix audit of the host structure fails when a prefix selects no file", { timeout: 1000 }, async () => {
  const { auditPrefixes } = await import("../check-host-files.mjs");
  const tracked = ["packages/host/go/src/platform/darwin/window.go", "packages/host/tauriv2/src/host.rs", "packages/host/go/src/host.go",
    "packages/host/rust/src/host.rs", "packages/host/wailsv3/src/host.go", "packages/host/mygo/src/host.go", "native/darwin/src/a.m", "packages/workbench-mygo/src/layout/grid.go",
    "packages/host/wailsv3/src/platform/darwin/bindings/native_api.go", "native/darwin/src/host_api_window.m"];
  assert.deepEqual(auditPrefixes(tracked), []);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => !path.includes("/platform/darwin/"))), [
    "the main-thread audit selects no file with the prefix packages/host/go/src/platform/darwin/",
    "the main-thread audit selects no file with the prefix packages/host/wailsv3/src/platform/darwin/bindings/",
  ]);
  assert.deepEqual(auditPrefixes(tracked.filter((path) => !path.startsWith("native/darwin/src/host_api_"))), [
    "the main-thread audit selects no file with the prefix native/darwin/src/host_api_",
  ]);
  assert.deepEqual(auditPrefixes(tracked.map((path) => path === "native/darwin/src/host_api_window.m" ? "native/darwin/src/host_api_window.h" : path)), [
    "the main-thread audit selects no file with the prefix native/darwin/src/host_api_",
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
    "native/darwin/src/a.m": "// TODO: Implement the panel\n",
    "packages/host/go/src/a.go": "func f() {}\n",
    "packages/host/go/tests/a_test.go": "// TODO: Implement later\n",
    "packages/host/go/src/platform/windows/unsupported.go": "// not yet implemented\n",
    "packages/workbench-mygo/src/layout/a.go": "// not yet implemented\n",
  };
  assert.deepEqual(findUnimplementedMarkers(Object.keys(files), (file) => files[file]), ["native/darwin/src/a.m:1: TODO:\\s*Implement",
    "packages/workbench-mygo/src/layout/a.go:1: not yet implemented"]);
  assert.throws(() => findUnimplementedMarkers(["native/darwin/src/a.m"], () => { throw new Error("EACCES: permission denied"); }),
    /native\/darwin\/src\/a\.m: EACCES: permission denied/);
});

test("window-source audit rejects forbidden control paths", { timeout: TREE_AUDIT_LIMIT_MS }, async () => {
  const result = await run(node, [join(root, "scripts/check-app-tests.mjs")]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /Window check sources use only the endpoint/);
});

// A harness fixture program is an input of a harness test and is not audited, while a window check or harness source with the same
// code is audited (the fixture program keeps its code: the exclusion is the scope of the audit, not the rules).
test("window-source audit reads harness sources but not the harness fixture programs", { timeout: 1000 }, () => {
  const files = auditedSources().map((path) => relative(root, path));
  assert.ok(files.includes("packages/window-check/app.mjs"), files.join("\n"));
  assert.deepEqual(files.filter((file) => file.startsWith("packages/window-check/fixtures/")), []);
  const code = "setInterval(() => {}, 2 ** 30);";
  assert.deepEqual(auditE2ESource(code, "packages/window-check/app.mjs"), ["packages/window-check/app.mjs:1: uses a repeating timer"]);
});

// The endpoint of an application is a Unix socket that node:net connects to by its path; a TCP address is a port.
test("window-source audit accepts a connection to the endpoint path and rejects a TCP address", { timeout: 1000 }, () => {
  const file = "e2e/probe.test.mjs";
  assert.deepEqual(auditE2ESource('import { connect } from "node:net";\nconnect(endpoint.path);', file), []);
  assert.deepEqual(auditE2ESource('import { connect } from "node:net";\nconnect({ port: 49731 });', file),
    [`${file}:2: uses TCP control port`]);
  assert.deepEqual(auditE2ESource("connect(8080, host);", file), [`${file}:1: uses TCP control port`]);
});

test("window check source audit rejects unresolved identifiers", { timeout: 5000 }, () => {
  assert.deepEqual(auditUnboundNames(), []);
});

test("unbound-name audit ignores unrelated multiline TypeScript diagnostics", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-ts-diagnostic-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  await writeFile(source, `
const pending = Math.random() > 0.5;
const state = pending
  ? { current: "" }
  : Math.random() > 0.5
    ? { open: true, focused: true, inputContextCurrent: true, document: "", marked: null, selected: { location: 0, length: 0 } }
    : { open: true, focused: true, inputContextCurrent: true, document: "", marked: null, selected: { location: 0, length: 0 }, extra: true };
/** @type {{ current: string } | { open: boolean; focused: boolean; inputContextCurrent: boolean; document: string; marked: null; selected: { location: number; length: number } }} */
const checked = state;
void checked;
`);

  assert.deepEqual(auditUnboundNames([source]), []);
});

test("unbound-name audit reports the selected TypeScript diagnostic codes", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-unbound-codes-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  await writeFile(source, `
void missingName;
const shorthand = { missingProperty };
const existingName = 1;
void exstingName;
void shorthand;
`);

  const diagnostics = auditUnboundNames([source]);
  assert.equal(diagnostics.length, 3, diagnostics.join("\n"));
  assert.ok(diagnostics.some((diagnostic) => diagnostic.includes("Cannot find name 'missingName'")), diagnostics.join("\n"));
  assert.ok(diagnostics.some((diagnostic) => diagnostic.includes("shorthand property 'missingProperty'")), diagnostics.join("\n"));
  assert.ok(diagnostics.some((diagnostic) => diagnostic.includes("Did you mean 'existingName'?")), diagnostics.join("\n"));
});

test("unbound-name audit reports compiler syntax errors", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-syntax-error-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  await writeFile(source, "const value = {\n");

  assert.throws(() => auditUnboundNames([source]), /could not analyze window check sources: .*error TS/);
});

test("unbound-name audit preserves analysis and cleanup failures", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-cleanup-failure-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  await writeFile(source, "const value = {\n");
  let tempDirectory;
  let closeCount = 0;
  let closeReturned = false;
  const createAPI = (options) => {
    assert.equal(resolve(options.cwd), resolve(root));
    const delegate = new TypeScriptAPI(options);
    return {
      updateSnapshot({ openProjects }) {
        const [configPath] = openProjects;
        tempDirectory = dirname(configPath);
        const config = JSON.parse(readFileSync(configPath, "utf8"));
        assert.deepEqual(config.compilerOptions, {
          allowJs: true,
          checkJs: true,
          noEmit: true,
          noResolve: true,
          target: "ESNext",
          module: "NodeNext",
          moduleResolution: "NodeNext",
          skipLibCheck: true,
        });
        assert.deepEqual(config.files, [source]);
        return delegate.updateSnapshot({ openProjects });
      },
      close() {
        delegate.close();
        closeReturned = true;
        closeCount++;
        throw new Error("controlled close failure after close");
      },
    };
  };

  assert.throws(() => auditUnboundNames([source], { createAPI }), (error) => {
    assert.ok(error instanceof AggregateError);
    assert.equal(error.errors.length, 2);
    assert.match(error.errors[0].message, /could not analyze window check sources: .*error TS1005/);
    assert.match(error.errors[1].message, /API cleanup failed: controlled close failure after close/);
    return true;
  });
  assert.equal(closeCount, 1);
  assert.equal(closeReturned, true);
  assert.equal(existsSync(tempDirectory), false);
});

test("unbound-name audit rejects malformed selected diagnostics", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-malformed-diagnostic-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  await writeFile(source, "void value;\n");
  const program = {
    getProgramDiagnostics: () => [],
    getGlobalDiagnostics: () => [],
    getSyntacticDiagnostics: () => [],
    getSemanticDiagnostics: () => [{ code: 2304, category: 1, text: "Cannot find name 'value'." }],
  };

  assert.throws(() => auditUnboundNames([source], { createAPI: () => diagnosticApi(program) }),
    /TS2304 has no valid source file and position/);
});

test("unbound-name audit skips only confirmed external diagnostics", { timeout: 3000 }, async (t) => {
  const fixture = await mkdtemp(join(tmpdir(), "soksak-unbound-external-diagnostic-"));
  t.after(() => rm(fixture, { recursive: true, force: true }));
  const source = join(fixture, "check.mjs");
  const external = join(fixture, "external.d.ts");
  await writeFile(source, "void value;\n");
  await writeFile(external, "declare const value: string;\n");
  const program = {
    getProgramDiagnostics: () => [],
    getGlobalDiagnostics: () => [],
    getSyntacticDiagnostics: () => [],
    getSemanticDiagnostics: () => [{ fileName: external, pos: 0, code: 2304, category: 1, text: "external diagnostic" }],
    getSourceFileMetadata: () => ({ isFromExternalLibrary: true }),
  };

  assert.deepEqual(auditUnboundNames([source], { createAPI: () => diagnosticApi(program) }), []);
});

test("window-source audit accepts a Promise reject forwarded through a local timeout helper", { timeout: 1000 }, () => {
  const direct = 'new Promise((resolve, reject) => { setTimeout(() => reject(new Error("no later status")), 1500); });';
  assert.deepEqual(auditE2ESource(direct, "e2e/timeout-case.mjs"), []);
  const source = `
new Promise((resolve, reject) => {
  const finish = (callback, value) => {
    clearTimeout(timer);
    callback(value);
  };
  const timer = setTimeout(() => finish(reject, new Error("no later status")), 1500);
});
`;
  assert.deepEqual(auditE2ESource(source, "e2e/activation/timeout-case.mjs"), []);
  const completion = `
new Promise((resolve, reject) => {
  const finish = (settle) => Promise.resolve().then(settle);
  const check = () => finish(() => reject(new Error("deadline reached")));
  setTimeout(() => check(), 1500);
});
`;
  assert.deepEqual(auditE2ESource(completion, "e2e/timeout-case.mjs"), []);
});

// A timer whose callback is a name and not a function is a wait of a fixed duration unless it rejects, so the audit reports it
// with the file and the line instead of failing on the callback (F487).
test("window-source audit reports a timer whose callback is a name", { timeout: 1000 }, () => {
  const source = "new Promise((resolve) => { setTimeout(resolve, 1500); });";
  assert.deepEqual(auditE2ESource(source, "e2e/timeout-case.mjs"),
    ["e2e/timeout-case.mjs:1: uses setTimeout as a wait; a timeout must reject"]);
});

// The harness reports a check of an application whose host process exited as not run, since the check that found the exit failed
// with it; a window check that skips itself still hides a failed precondition.
test("window-source audit accepts the not-run report of the harness and rejects a check that skips itself", { timeout: 1000 }, () => {
  const source = "if (notRun !== null) t.skip(notRun);";
  assert.deepEqual(auditE2ESource(source, "packages/window-check/app.mjs"), []);
  assert.deepEqual(auditE2ESource(source, "e2e/skip-case.mjs"), ["e2e/skip-case.mjs:1: uses a skipped test; assert its precondition"]);
});

test("window-source audit does not resolve a timeout helper through a callback shadow", { timeout: 1000 }, () => {
  const source = `
new Promise((resolve, reject) => {
  const finish = (callback, value) => callback(value);
  setTimeout(() => {
    const finish = () => {};
    finish(reject, new Error("deadline reached"));
  }, 1500);
});
`;
  assert.equal(auditE2ESource(source, "e2e/timeout-case.mjs").length, 1);
});

test("window-source audit keeps a local helper's rejection bound to its definition scope", { timeout: 1000 }, () => {
  const source = `
new Promise((resolve, reject) => {
  const finish = () => reject(new Error("deadline reached"));
  setTimeout(() => {
    const reject = () => {};
    finish();
  }, 1500);
});
`;
  assert.deepEqual(auditE2ESource(source, "e2e/timeout-case.mjs"), []);
});

test("window-source audit requires a timeout to reject rather than only resolve, wait, or mention rejection", { timeout: 1000 }, () => {
  const sources = [
    'new Promise((resolve) => { setTimeout(() => resolve(null), 1500); });',
    'setTimeout(() => {}, 1500);',
    'setTimeout(() => {}, 1500); const note = "reject(";',
    'new Promise((resolve, reject) => { setTimeout(() => { const reject = () => {}; reject(); }, 1500); });',
    'new Promise((resolve, reject) => { const finish = (callback) => {}; setTimeout(() => finish(reject), 1500); });',
    'new Promise((resolve, reject) => { const finish = (callback, value) => callback(value); setTimeout(() => finish(resolve, null), 1500); });',
  ];
  for (const source of sources) {
    assert.equal(auditE2ESource(source, "e2e/timeout-case.mjs").length, 1, source);
  }
});

test("window-source audit permits a timeout that only records an observation", { timeout: 1000 }, () => {
  assert.deepEqual(auditE2ESource('setTimeout(() => report("sample"), 1500);', "e2e/timeout-case.mjs"), []);
  assert.equal(auditE2ESource('setTimeout(() => {}, 1500); const note = "report(";', "e2e/timeout-case.mjs").length, 1);
});

test("window-source audit rejects a source path of another repository component", { timeout: 1000 }, () => {
  for (const line of [
    'import { THEMES } from "../packages/workbench/settings.js";',
    'const { THEMES } = await import("../packages/workbench/settings.js");',
    'readFileSync(join(root, "plugins/probe/plugin.json"));',
  ]) {
    const errors = auditE2ESource(line, "e2e/fixture.test.mjs");
    assert.equal(errors.length, 1, `${line}: ${JSON.stringify(errors)}`);
    assert.match(errors[0], /source path of another repository component/);
  }
  assert.deepEqual(auditE2ESource('import { APPS } from "./app.mjs";', "e2e/fixture.test.mjs"), []);
  // A sidecar fixture of the core fixtures is part of the checks, not another component.
  assert.deepEqual(auditE2ESource('const SERVICE = join(ROOT, "e2e/fixtures/sidecars/rasterprobe");', "e2e/test/fixture.test.mjs"), []);
  assert.equal(auditE2ESource('const SERVICE = join(ROOT, "sidecars/rasterprobe");', "e2e/test/fixture.test.mjs").length, 1);
});

test("window-source audit distinguishes expected path literals from source access", { timeout: 1000 }, () => {
  const expected = `import assert from "node:assert/strict";
assert.deepEqual(calls[1], ["make", "-C", "/work/project/native/darwin", "build"]);`;
  assert.deepEqual(auditE2ESource(expected, "e2e/test/fixture.test.mjs"), []);

  for (const source of [
    'import "../native/darwin/src/private.h";',
    'readFileSync("/work/project/native/darwin/src/private.h");',
    'import assert from "node:assert/strict"; assert.deepEqual(actual, readFileSync("/work/project/native/darwin/src/private.h"));',
    'import assert from "node:assert/strict"; function verify(assert) { assert.deepEqual(actual, ["/work/project/native/darwin/src/private.h"]); }',
  ]) {
    const errors = auditE2ESource(source, "e2e/test/fixture.test.mjs");
    assert.equal(errors.length, 1, `${source}: ${JSON.stringify(errors)}`);
    assert.match(errors[0], /source path of another repository component/);
  }
});

test("window-source audit requires window-check cleanup through the session", { timeout: 1000 }, () => {
  const line = "t.after(() => server.close());";
  assert.deepEqual(auditE2ESource(line, "e2e/fixture.test.mjs"), [
    "e2e/fixture.test.mjs:1: uses t.after for cleanup; register it with session.cleanup",
  ]);
  assert.deepEqual(auditE2ESource(line, "e2e/person/fixture.test.mjs").length, 1);
  assert.deepEqual(auditE2ESource(line, "packages/window-check/app.mjs"), []);
  assert.deepEqual(auditE2ESource(line, "e2e/test/fixture.test.mjs"), []);
  assert.deepEqual(auditE2ESource("s.cleanup(() => server.close());", "e2e/fixture.test.mjs"), []);
});

test("window-source audit allows an emulated activation and no input pacing", { timeout: 1000 }, () => {
  const line = 'await session.pointer(x, y, "move", { activate: true });';
  assert.deepEqual(auditE2ESource(line, "e2e/probe.test.mjs"), []);
  assert.deepEqual(auditE2ESource(line, "packages/window-check/app.mjs"), []);
  const pacing = "  if (step.wait) delay(step.wait / 1000);";
  assert.deepEqual(auditE2ESource(pacing, "e2e/real/hid.mjs"), ["e2e/real/hid.mjs:1: uses a fixed sleep"]);
  assert.deepEqual(auditE2ESource(pacing, "packages/window-check/app.mjs"), ["packages/window-check/app.mjs:1: uses a fixed sleep"]);
  assert.deepEqual(auditE2ESource(pacing, "e2e/probe.test.mjs"), ["e2e/probe.test.mjs:1: uses a fixed sleep"]);
});

test("window-source audit refuses the real input, the real pointer and a wait for the real activation", { timeout: 1000 }, () => {
  const hid = 'import { post, systemCursor } from "./hid.mjs";';
  assert.deepEqual(auditE2ESource(hid, "e2e/card.test.mjs"), ["e2e/card.test.mjs:1: uses the real input of the window server; use input.pointer, input.key and input.text"]);
  const post = "const ok = $.CGEventPost($.kCGHIDEventTap, event);";
  assert.deepEqual(auditE2ESource(post, "e2e/hid.mjs"), ["e2e/hid.mjs:1: uses the real input of the window server; use input.pointer, input.key and input.text"]);
  const pointer = "  await s.keepPointerOutside();";
  assert.deepEqual(auditE2ESource(pointer, "e2e/probe.test.mjs"), ["e2e/probe.test.mjs:1: uses the real pointer of the window server"]);
  for (const wait of ['await s.until("host.window", (state) => state.active && state.key, "x");',
    "await s.until(\"host.window\", (host) => host.active === true && host.key === true, \"x\");",
    'await s.until("host.window", (state) => state.virtualKey || (state.active && state.key), "x");']) {
    assert.deepEqual(auditE2ESource(wait, "e2e/probe.test.mjs"),
      ["e2e/probe.test.mjs:1: uses a wait for the real activation; wait for virtualKey of host.window"], wait);
  }
  assert.deepEqual(auditE2ESource('await s.until("host.window", (state) => state.virtualKey, "x");', "e2e/probe.test.mjs"), []);
  // The checks of the input method of the system and of the save panel keep the real activation and the person (F756).
  assert.deepEqual(auditE2ESource(pointer, "e2e/activation/ime.test.mjs"), []);
  assert.deepEqual(auditE2ESource(pointer, "packages/window-check/app.mjs"), []);
});

test("exposure audit verifies every declared core entry", { timeout: TREE_AUDIT_LIMIT_MS }, async () => {
  const result = await run(node, [join(root, "scripts/check-exposure.mjs")]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /Exposure checks passed: core/);
});

// The limit bounds a hang: the audit starts the node, pnpm and shasum commands, and `pnpm --version` takes about 2 s alone, more than
// 5 s when scripts/node-tests.mjs runs the package tests in parallel, as `pnpm test` and CI do (F244-1).
test("build environment audit reports the measured toolchain", { timeout: 30000 }, async () => {
  const result = await run("sh", [join(root, "scripts/check-tools.sh")]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /BUILD_ENVIRONMENT_READY node=v\S+ pnpm=\S+ runtime=\S+\/\S+ lockSHA256=[a-f0-9]{64}/);
});

test("break inventory lists only requested, known entries", { timeout: 5000 }, async () => {
  const copies = async () => (await readdir(tmpdir())).filter((name) => name.startsWith("soksak-breaks-"));
  const before = new Set(await copies());
  const result = await run(node, [
    join(packageRoot, "scripts/check-breaks.mjs"),
    "state",
    "--list",
  ]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /^state\tdist\/tree\.js\t/m);
  assert.doesNotMatch(result.stdout, /^frozen\t/m);

  const invalid = await run(node, [
    join(packageRoot, "scripts/check-breaks.mjs"),
    "not-a-break",
    "--list",
  ]);
  assert.equal(invalid.code, 2);
  assert.match(invalid.stderr, /Unknown break id/);
  // A list and an invalid id need no copy with an injected defect, so no copy is made.
  assert.deepEqual((await copies()).filter((name) => !before.has(name)), [],
    "listing or rejecting break ids left a package copy");
});

test("a workspace copy holds the package and the root files its suite reads", { timeout: 10000 }, async () => {
  const { copyWorkspace } = await import(pathToFileURL(join(packageRoot, "scripts/workspace-copy.mjs")).href);
  const { top, root: copied } = copyWorkspace("soksak-copy-test-");
  try {
    for (const part of ["package.json", "Makefile", ".node-version"]) {
      assert.equal(await readFile(join(top, part), "utf8"), await readFile(join(root, part), "utf8"), part);
    }
    // The layout cases test reads the shared cases through the root (F502-15).
    const cases = "docs/spec/cases/layout";
    assert.deepEqual((await readdir(join(top, cases))).sort(), (await readdir(join(root, cases))).sort());
    for (const part of ["test", "scripts", "src", "package.json", "tsconfig.json"]) {
      assert.ok(existsSync(join(copied, part)), `the copy has no ${part}`);
    }
    assert.ok(existsSync(join(copied, "node_modules/jsdom")), "the copy does not reach the package dependencies");
  } finally {
    await rm(top, { recursive: true, force: true });
  }
});

test("mutation inventory lists candidates without running the mutation suite", { timeout: 5000 }, async () => {
  const result = await run(node, [join(packageRoot, "scripts/mutate.mjs"), "--list"]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /mutation candidates/);
  assert.match(result.stdout, /\.js:/);
  assert.doesNotMatch(result.stdout, /score /);
});

test("release marker scanner reports diagnostics and ignores clean content", { timeout: 2000 }, () => {
  const errors = [];
  findReleaseMarkers(errors, "fixture.js", "const x = diagnostics.fixture();");
  assert.equal(errors.length, 1);
  assert.match(errors[0], /diagnostic method/);

  const clean = [];
  findReleaseMarkers(clean, "clean.js", "export const ready = true;");
  assert.deepEqual(clean, []);
});

test("release marker scanner finds the diagnostic registry authority argument", { timeout: 2000 }, () => {
  const errors = [];
  findReleaseMarkers(errors, "sok-wailsv3", "unknown argument\u0000registry-ca\u0000config-dir");
  assert.equal(errors.length, 1);
  assert.match(errors[0], /diagnostic argument/);
});

test("release marker scanner finds capture code in an executable without symbols", { timeout: 2000 }, () => {
  // An executable with symbols stripped has no sp_capture_ symbol, but the ObjC class names remain as strings.
  const errors = [];
  findReleaseMarkers(errors, "stripped", "\u0000SPCapture\u0000frame-%04d.bgra\u0000");
  assert.equal(errors.length, 1, errors.join("\n"));
  assert.match(errors[0], /window capture/);
});

test("platform audit finds no selectors outside platform directories", { timeout: TREE_AUDIT_LIMIT_MS }, async () => {
  const result = await run(node, [join(root, "scripts/check-platform-files.mjs")]);
  const output = `${result.stdout}\n${result.stderr}`;
  assert.equal(result.code, 0, output);
  assert.match(output, /Platform checks passed: \d+ files/);
});

test("platform audit permits direct runtime metadata but rejects all other selectors", { timeout: 2000 }, () => {
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/declared-ui.mjs",
    `function environment() { return { packageVersion, platform: process.platform, arch: process.arch }; }`), []);
  assert.deepEqual(auditPlatformSource("packages/workbench/test/declared-ui-benchmark.test.mjs",
    `assert.equal(result.environment.platform, process.platform);`), []);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `assert.equal(result.environment.platform, process.platform);`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `function other() { return { platform: process.platform }; }`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `if (process.platform === 'darwin') useNativePath();`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/test/implementation.test.mjs",
    `if (process.platform === 'darwin') useNativePath();`), [
    "packages/workbench/test/implementation.test.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("scripts/test/bundle-preparation.test.mjs",
    `test('darwin case', { skip: process.platform !== 'darwin' });`), [
    "scripts/test/bundle-preparation.test.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/sok/rust/tests/process_wait_test.rs",
    '#[cfg(target_os = "macos")]'), [
    "packages/sok/rust/tests/process_wait_test.rs:1: Rust OS cfg outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("scripts/test/soksak-scripts.test.mjs",
    `const example = '#[cfg(target_os = "macos")] process.platform';`), []);
});
