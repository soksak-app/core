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
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import test from "node:test";
import { BREAKS } from "../../packages/soksak/scripts/breaks.mjs";
import { find as findReleaseMarkers } from "../check-release.mjs";
import { GATE_SOURCES } from "../check-boundaries.mjs";
import { auditUnboundNames, auditE2ESource, auditedSources } from "../check-app-tests.mjs";
import { untilFolderState } from "@soksak/window-check/folder-wait.mjs";
import { runBounded } from "../../packages/soksak/scripts/bounded.mjs";
import { groupKind } from "@soksak/window-check/process-group.mjs";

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
// preflight, which runs beside the builds of both hosts.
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

// The cases of the SIGTERM of a bounded command state their skip on Windows, whose group is a job object that ends its members without a
// signal (docs/spec/verification.md#process-groups); the run reports each such case as skipped with its reason.
const ONLY_SIGNALS = groupKind() === "job object"
  && "Windows ends a job object without a signal: no member receives SIGTERM, handles or ignores it, or ends by a signal";

test("a cancelled bounded command receives SIGTERM and ends by it", { timeout: 60000, skip: ONLY_SIGNALS }, async (t) => {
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

test("a bounded command that ignores SIGTERM gets SIGKILL after the grace, and the result names it", { timeout: 60000, skip: ONLY_SIGNALS }, async (t) => {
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

test("a second signal to the bounded command sends SIGKILL without waiting for the grace", { timeout: 60000, skip: ONLY_SIGNALS }, async (t) => {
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

test("window-source audit rejects forbidden control paths", { timeout: TREE_AUDIT_LIMIT_MS }, async () => {
  const result = await run(node, [join(root, "scripts/check-app-tests.mjs")]);
  assert.equal(result.code, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /Window check sources use only the endpoint/);
});

// A harness fixture program is an input of a harness test and is not audited, while a window check or harness source with the same
// code is audited (the fixture program keeps its code: the exclusion is the scope of the audit, not the rules).
test("window-source audit reads harness sources but not the harness fixture programs", { timeout: 1000 }, () => {
  // The audited sources are paths of the system, compared here in the form with `/`.
  const files = auditedSources().map((path) => relative(root, path).split(sep).join("/"));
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
assert.deepEqual(calls[1], ["make", "-C", "/work/project/packages/native", "build"]);`;
  assert.deepEqual(auditE2ESource(expected, "e2e/test/fixture.test.mjs"), []);

  for (const source of [
    'import "../packages/native/src/platform/darwin/private.h";',
    'readFileSync("/work/project/packages/native/src/platform/darwin/private.h");',
    'import assert from "node:assert/strict"; assert.deepEqual(actual, readFileSync("/work/project/packages/native/src/platform/darwin/private.h"));',
    'import assert from "node:assert/strict"; function verify(assert) { assert.deepEqual(actual, ["/work/project/packages/native/src/platform/darwin/private.h"]); }',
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

