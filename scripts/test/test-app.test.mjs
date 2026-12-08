// The run of the end-to-end checks (scripts/test-app.mjs, docs/operations/examples.md#end-to-end-run): the steps of a run, a fresh
// configuration root for each run, the report of each step, and the failure on a process that remains after the applications quit.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, posix } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import test from "node:test";
import { startCasePlayer } from "@soksak/client/testing";
import { builtSok } from "@soksak/client/testing/sok-build";
import { collectLogs, e2ePlan, finishRoot, newConfigRoot, remainingProcesses, runPlan, quitApplication } from "../test-app.mjs";
import { applicationArtifact, applicationExecutables } from "../platform/platform.js";
import { fixturePluginIds } from "../fixture-registry.mjs";
import { MENUS, QUIT_TEST_LIMIT_MS, recorder, workspace } from "./fixtures/test-app-run.mjs";

const node = (code) => [process.execPath, "-e", code];
// The limit of a test of a start step is the limit of the step (START_LIMIT_MS, 60 s) and some more: at a high load of the file system
// events service the watch of the folder can become active after that limit, and the read at the limit then ends the step.
const START_TEST_LIMIT_MS = 70000;
const step = (name, phase, code) => ({ name, phase, kind: "run", argv: node(code), env: {} });

// A path under the root of the plan tests, as the plan builds it with the path functions of the system that runs the test.
const W = (path) => join("/work", path);
// A path of a macOS or Linux application under the build folder of the plan tests: the plan joins the build folder with the path
// functions of the system that runs the test, and the platform module of macOS and Linux joins the application with POSIX paths.
const D = (path) => posix.join(W("target/debug"), path);

test("--defaults gives each started application the argument-domain pair and the window checks the same entries", async () => {
  const root = "/work";
  const configRoot = "/work/target/e2e/run";
  const plan = await e2ePlan({ root, configRoot, script: "test-app", platform: "darwin", fixtures: ["probe"], only: "design-hosts",
    defaults: ["AppleShowScrollBars=Always", "_Key2=a=b"] });
  for (const app of ["wailsv3", "tauriv2", "mygo"]) {
    assert.deepEqual(plan.find((item) => item.name === `start ${app}`).argv, [
      D(`sok-${app}.app/Contents/MacOS/sok-${app}`),
      "--config-dir", W(`target/e2e/run/soksak-check-${app}`),
      "--registry-ca", W("target/e2e/run/soksak-check-registry-tls/ca.pem"), "--system-notifications", "off",
      "-AppleShowScrollBars", "Always", "-_Key2", "a=b",
    ], app);
  }
  // The pair reaches only the started applications: sok and the other steps run without it.
  for (const item of plan.filter((entry) => entry.kind !== "start" && entry.argv)) {
    assert.ok(!item.argv.includes("-AppleShowScrollBars"), item.name);
  }
  const checks = plan.find((item) => item.name === "window checks");
  assert.deepEqual(JSON.parse(checks.env.SOKSAK_DEFAULTS), { AppleShowScrollBars: "Always", _Key2: "a=b" });
  // Without --defaults the applications start with the style of the computer, and the checks get no SOKSAK_DEFAULTS.
  const plain = await e2ePlan({ root, configRoot, script: "test-app", platform: "darwin", fixtures: ["probe"] });
  assert.equal(plain.find((item) => item.name === "start mygo").argv.length, 7);
  assert.equal(Object.hasOwn(plain.find((item) => item.name === "window checks").env, "SOKSAK_DEFAULTS"), false);
  for (const [entry, message] of [["AppleShowScrollBars", /value is empty/], ["AppleShowScrollBars=", /value is empty/],
    ["Apple.Show=Always", /not an identifier/], ["1Key=x", /not an identifier/], ["=x", /not an identifier/]]) {
    await assert.rejects(() => e2ePlan({ root, configRoot, script: "test-app", platform: "darwin", fixtures: [], defaults: [entry] }), message, entry);
  }
  await assert.rejects(() => e2ePlan({ root, configRoot, script: "test-app", platform: "darwin", fixtures: [],
    defaults: ["AppleShowScrollBars=Always", "AppleShowScrollBars=WhenScrolling"] }), /AppleShowScrollBars is given twice/);
});

test("a repeated --only reaches the window checks as one --only for each selector, in order", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "darwin", fixtures: [],
    only: ["/outside.test.mjs", "/paint.test.mjs", "/card-chrome.test.mjs"] });
  assert.deepEqual(plan.find((item) => item.name === "window checks").argv.slice(8),
    ["--only", "/outside.test.mjs", "--only", "/paint.test.mjs", "--only", "/card-chrome.test.mjs"]);
  const one = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "darwin", fixtures: [],
    only: "window-end.test.mjs" });
  assert.deepEqual(one.find((item) => item.name === "window checks").argv.slice(8), ["--only", "window-end.test.mjs"]);
  const none = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "darwin", fixtures: [] });
  assert.equal(none.find((item) => item.name === "window checks").argv.includes("--only"), false);
});

test("the removed candidate and prebuilt options are unknown to the run, so no file is read and no application starts", () => {
  for (const args of [["--candidate", "/must-not-read.json"], ["--artifacts", "/must-not-read.json"], ["--config-root", "/must-not-create"]]) {
    const result = spawnSync(process.execPath, [fileURLToPath(new URL("../test-app.mjs", import.meta.url)), "--script", "test-app", ...args], { encoding: "utf8" });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /Unknown option/, args[0]);
  }
});

test("a window run waits for no idle time of the person: the runner and the make targets have no idle option", { timeout: 10000 }, () => {
  const result = spawnSync(process.execPath, [fileURLToPath(new URL("../test-app.mjs", import.meta.url)), "--when-idle", "5"], { encoding: "utf8" });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Unknown option '--when-idle'/);
  const cwd = fileURLToPath(new URL("../../", import.meta.url));
  for (const target of ["test-app", "test-app-capture-input-close"]) {
    const planned = spawnSync("make", ["--no-print-directory", "-n", target, "WHEN_IDLE=60"], { cwd, encoding: "utf8" });
    assert.equal(planned.status, 0, planned.stderr);
    assert.doesNotMatch(planned.stdout, /--when-idle/, `make ${target} passes an idle wait`);
  }
});

test("the candidate make entrypoint is removed from the Makefile", { timeout: 10000 }, () => {
  const cwd = fileURLToPath(new URL('../../', import.meta.url));
  const removed = spawnSync('make', ['--no-print-directory', '-n', 'test-app-candidate'], { cwd, encoding: 'utf8' });
  assert.notEqual(removed.status, 0);
  assert.match(removed.stderr, /No rule to make target/);
});

test("each run gets a new configuration root under target/e2e that names only its runner", { timeout: 5000 }, (t) => {
  const root = workspace(t);
  const first = newConfigRoot(root);
  const second = newConfigRoot(root);
  assert.notEqual(first, second);
  for (const folder of [first, second]) {
    assert.equal(join(folder, ".."), join(root, "target", "e2e"));
    assert.deepEqual(readdirSync(folder), ["runner.json"]);
    assert.deepEqual(JSON.parse(readFileSync(join(folder, "runner.json"), "utf8")), { pid: process.pid });
  }
});

test("the plan prepares, starts the four applications, checks and quits them in this order", { timeout: 5000 }, async () => {
  const root = "/work";
  const configRoot = "/work/target/e2e/run";
  const plan = await e2ePlan({ root, configRoot, script: "verify", native: "e2e", platform: "darwin", fixtures: ["probe", "probe2"] });
  assert.deepEqual(plan.map((item) => [item.phase, item.name]), [
    ["prepare", "display session"],
    ["prepare", "registry certificates"],
    ...["wailsv3", "tauriv2", "mygo", "gpuikit"].flatMap((app) => [
      ["prepare", `registry ${app}`], ["prepare", `install probe ${app}`], ["prepare", `install probe2 ${app}`]]),
    // Each start follows the verification of the signature of its bundle (docs/operations/examples.md#end-to-end-run).
    ...["wailsv3", "tauriv2", "mygo", "gpuikit"].flatMap((app) => [["prepare", `verify artifact ${app}`], ["prepare", `start ${app}`]]),
    ["check", "window checks"],
    ["check", "native end-to-end tests"],
    ["cleanup", "quit wailsv3"],
    ["cleanup", "quit tauriv2"],
    ["cleanup", "quit mygo"],
    ["cleanup", "quit gpuikit"],
    ["cleanup", "collect logs"],
    ["cleanup", "persistent services end"],
    ["cleanup", "display session end"],
    ["cleanup", "remaining processes"],
  ]);
  assert.deepEqual(plan[0], { name: "display session", phase: "prepare", kind: "session", folder: W("target/e2e/run/session"), platform: "darwin" });
  for (const item of plan.filter((entry) => entry.kind === "run")) assert.equal(item.env.SOKSAK_CONFIG_ROOT, configRoot, item.name);
  const start = plan.find((item) => item.name === "start wailsv3");
  assert.deepEqual(start.argv, [
    D("sok-wailsv3.app/Contents/MacOS/sok-wailsv3"),
    "--config-dir", W("target/e2e/run/soksak-check-wailsv3"),
    "--registry-ca", W("target/e2e/run/soksak-check-registry-tls/ca.pem"), "--system-notifications", "off",
  ]);
  assert.deepEqual(plan.find((item) => item.name === "verify artifact tauriv2"), { name: "verify artifact tauriv2", phase: "prepare", kind: "verify",
    artifact: D("sok-tauriv2.app"), platform: "darwin" });
  const checks = plan.find((item) => item.name === "window checks");
  assert.equal(checks.env.SOKSAK_BINARY_TAURIV2, D("sok-tauriv2.app/Contents/MacOS/sok-tauriv2"));
  assert.equal(checks.env.SOKSAK_BINARY_MYGO, D("sok-mygo.app/Contents/MacOS/sok-mygo"));
  assert.deepEqual(plan.find((item) => item.name === "start mygo").argv, [
    D("sok-mygo.app/Contents/MacOS/sok-mygo"),
    "--config-dir", W("target/e2e/run/soksak-check-mygo"),
    "--registry-ca", W("target/e2e/run/soksak-check-registry-tls/ca.pem"), "--system-notifications", "off",
  ]);
  assert.ok(plan.find((item) => item.name === "remaining processes").paths.includes(D("sok-mygo.app")));
  // A person quits through the quit item of the application menu or the quit key: the last application ends by the key.
  assert.deepEqual(plan.filter((item) => item.kind === "quit").map((item) => [item.app, item.by]),
    [["wailsv3", "menu"], ["tauriv2", "menu"], ["mygo", "menu"], ["gpuikit", "key"]]);
  assert.equal(checks.env.SOKSAK_CANDIDATE_REGISTRY, pathToFileURL(W("target/fixture-registry/index.json")).href);
  // The debug bundles install the fixtures of the checkout through the sok of each bundle, and no step builds or installs the
  // workspace registry.
  assert.deepEqual(plan.find((item) => item.name === "registry wailsv3").argv, [D("sok-wailsv3.app/Contents/MacOS/sok"),
    "registry", "use", W("target/fixture-registry/index.json"), "--config-dir", W("target/e2e/run/soksak-check-wailsv3")]);
  assert.deepEqual(plan.find((item) => item.name === "install probe2 mygo").argv, [D("sok-mygo.app/Contents/MacOS/sok"),
    "plugin", "install", "probe2", "--config-dir", W("target/e2e/run/soksak-check-mygo")]);
  assert.ok(!/install-plugins|target\/registry|build-registry|workspace-registry/.test(JSON.stringify(plan)), "the plan names the workspace registry");
  assert.deepEqual(checks.argv.slice(2, 4), ["--script", "verify"]);
  assert.ok(!checks.argv.includes("--when-idle"));
  assert.deepEqual(plan.find((item) => item.name === "native end-to-end tests"), { name: "native end-to-end tests", phase: "check", kind: "native",
    target: "e2e", platform: "darwin", env: { SOKSAK_CONFIG_ROOT: configRoot } });
  assert.equal(plan.some((item) => item.name === "capture text warm-up"), false);
});

test("test-app resolves the executables of each platform from its declared application artifact", { timeout: 5000 }, async () => {
  const root = "/work";
  const configRoot = "/work/target/e2e/run";
  const plan = await e2ePlan({ root, configRoot, script: "test-app", native: "test-app", platform: "darwin" });
  const checks = plan.find((item) => item.name === "window checks");
  for (const app of ["wailsv3", "tauriv2", "mygo", "gpuikit"]) {
    const artifact = await applicationArtifact(join(root, "target", "debug"), app, { platform: "darwin" });
    const { application } = await applicationExecutables(artifact, app, { platform: "darwin" });
    assert.equal(plan.find((item) => item.name === `start ${app}`).argv[0], application, app);
    assert.equal(checks.env[`SOKSAK_BINARY_${app.toUpperCase()}`], application, app);
    assert.ok(plan.find((item) => item.name === "remaining processes").paths.includes(artifact), app);
  }
  // On Linux the artifact is the application folder <build>/<app>/soksak that the build writes, which holds the executable sok-<app>
  // and sok (docs/spec/installation.md#application-forms).
  const linux = await e2ePlan({ root, configRoot, script: "test-app", platform: "linux", fixtures: ["probe"] });
  assert.deepEqual(linux.find((item) => item.name === "start tauriv2").argv.slice(0, 3), [D("tauriv2/soksak/sok-tauriv2"), "--config-dir",
    W("target/e2e/run/soksak-check-tauriv2")]);
  assert.deepEqual(linux.find((item) => item.name === "registry mygo").argv.slice(0, 1), [D("mygo/soksak/sok")]);
  assert.ok(linux.find((item) => item.name === "remaining processes").paths.includes(D("wailsv3/soksak")));
  // A platform without a declared application artifact fails before any step can start an application, with the named operation.
  await assert.rejects(() => e2ePlan({ root, configRoot, script: "test-app", platform: "freebsd" }),
    { name: "PlatformOperationNotImplemented", message: "applicationArtifact is not implemented on freebsd" });
});

test("--application runs one application, and the window checks cover that application", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app:start", platform: "linux",
    fixtures: ["probe"], app: "tauriv2" });
  assert.deepEqual(plan.map((item) => item.name), ["display session", "registry certificates", "registry tauriv2", "install probe tauriv2",
    "verify artifact tauriv2", "start tauriv2", "window checks", "quit tauriv2", "collect logs", "persistent services end",
    "display session end", "remaining processes"]);
  const checks = plan.find((item) => item.name === "window checks");
  assert.equal(checks.env.SOKSAK_APP, "tauriv2");
  assert.deepEqual(Object.keys(checks.env).filter((name) => name.startsWith("SOKSAK_BINARY_")), ["SOKSAK_BINARY_TAURIV2"]);
  // The one application ends by the quit key, as the last application of a run does.
  assert.equal(plan.find((item) => item.name === "quit tauriv2").by, "key");
  assert.deepEqual(plan.find((item) => item.name === "remaining processes").paths, ["/work/target/e2e/run", D("tauriv2/soksak")]);
  await assert.rejects(() => e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "linux", app: "browser" }),
    /^Error: --application browser is not one of wailsv3, tauriv2, mygo, gpuikit$/);
});

test("--application gpuikit runs the gpuikit application alone, which a run without --application also starts", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "darwin",
    fixtures: ["probe"], app: "gpuikit" });
  const checks = plan.find((item) => item.name === "window checks");
  assert.equal(checks.env.SOKSAK_APP, "gpuikit");
  assert.deepEqual(Object.keys(checks.env).filter((name) => name.startsWith("SOKSAK_BINARY_")), ["SOKSAK_BINARY_GPUIKIT"]);
  assert.equal(plan.find((item) => item.name === "start gpuikit").argv[0], D("sok-gpuikit.app/Contents/MacOS/sok-gpuikit"));
  const all = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", platform: "darwin", fixtures: ["probe"] });
  assert.equal(all.some((item) => item.name === "start gpuikit"), true);
});

test("--without-plugins starts the applications without the registry certificates, a registry or a plugin", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app:start", platform: "linux",
    fixtures: ["probe"], app: "tauriv2", plugins: false });
  assert.deepEqual(plan.map((item) => item.name), ["display session", "verify artifact tauriv2", "start tauriv2",
    "window checks", "quit tauriv2", "collect logs", "persistent services end", "display session end", "remaining processes"]);
  // --registry-ca serves only a download from the registry, so the application starts without it, as a person starts it.
  assert.deepEqual(plan.find((item) => item.name === "start tauriv2").argv, [D("tauriv2/soksak/sok-tauriv2"),
    "--config-dir", W("target/e2e/run/soksak-check-tauriv2"), "--system-notifications", "off"]);
  // The logs of the run go to its output folder under target/e2e-logs, which outlives the configuration root.
  assert.deepEqual(plan.find((item) => item.name === "collect logs"), { name: "collect logs", phase: "cleanup", kind: "collect",
    folder: W("target/e2e-logs/run"), applications: [{ app: "tauriv2", output: W("target/e2e/run/tauriv2.out"),
      configDir: W("target/e2e/run/soksak-check-tauriv2") }] });
  assert.equal(Object.hasOwn(plan.find((item) => item.name === "window checks").env, "SOKSAK_CANDIDATE_REGISTRY"), false);
});

test("the display session reaches the commands and the applications of the run, and its end runs after the applications ended", { timeout: 10000 }, async (t) => {
  const configDir = workspace(t);
  const folder = join(configDir, "session");
  const opened = [];
  let ended = 0;
  const displaySession = async (path, options) => {
    opened.push([path, options]);
    return { env: { SOKSAK_SESSION_PROBE: "on" }, end: async () => { ended += 1; } };
  };
  const { lines, write } = recorder();
  const failures = await runPlan([
    { name: "display session", phase: "prepare", kind: "session", folder, platform: "linux" },
    step("command", "check", "if (process.env.SOKSAK_SESSION_PROBE !== 'on') process.exit(3)"),
    { name: "display session end", phase: "cleanup", kind: "session-end" },
  ], { write, displaySession });
  assert.deepEqual(failures, []);
  assert.deepEqual(opened, [[folder, { platform: "linux" }]]);
  assert.ok(existsSync(folder), "the session step creates its folder");
  assert.equal(ended, 1);
  // A session that did not open has nothing to end.
  const skipped = recorder();
  const notOpened = await runPlan([
    { name: "display session", phase: "prepare", kind: "session", folder: join(configDir, "other"), platform: "linux" },
    { name: "display session end", phase: "cleanup", kind: "session-end" },
  ], { write: skipped.write, displaySession: async () => { throw new Error("Xvfb wrote no first line in 30s"); } });
  assert.deepEqual(notOpened, ["display session: Xvfb wrote no first line in 30s"]);
  assert.ok(skipped.lines.includes("skipped display session end: the display session was not opened"), skipped.lines.join("\n"));
  assert.ok(lines.some((line) => line.startsWith("passed display session end")), lines.join("\n"));
});

test("the test-app plan carries platform operations as neutral steps, with no quit key, menu key or program of a platform", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/work/target/e2e/run", script: "test-app", native: "test-app", platform: "darwin" });
  // A quit step names the sok of the bundle of its application, through which it sends the quit and waits for the end of a process.
  assert.deepEqual(plan.filter((item) => item.kind === "quit").map(({ name, phase, kind, by, app, configDir, sok, platform }) =>
    ({ name, phase, kind, by, app, configDir, sok, platform })), plan.filter((item) => item.kind === "quit"));
  assert.deepEqual(plan.filter((item) => item.kind === "quit").map((item) => item.sok),
    ["wailsv3", "tauriv2", "mygo", "gpuikit"].map((app) => D(`sok-${app}.app/Contents/MacOS/sok`)));
  assert.deepEqual(plan.find((item) => item.kind === "native"), { name: "native end-to-end tests", phase: "check", kind: "native",
    target: "test-app", platform: "darwin", env: { SOKSAK_CONFIG_ROOT: "/work/target/e2e/run" } });
  assert.deepEqual(Object.keys(plan.find((item) => item.kind === "remaining")).sort(), ["kind", "name", "paths", "phase", "platform"]);
  const text = JSON.stringify(plan);
  for (const term of ["shortcut", "cmd", "command", "Command", "lockf", "\"ps\"", "packages/native", "Library"]) {
    assert.ok(!text.includes(term), `the plan names ${term}`);
  }
});

test("a quit step quits through the platform operation of its platform and fails with the named error on a platform without it", { timeout: 10000 }, async (t) => {
  const player = await startCasePlayer("no-request");
  t.after(() => player.close());
  // The failed quit ends the application that still runs, so each platform quits an application of its own.
  for (const platform of ["freebsd"]) {
    const app = await quittingApplication(t);
    const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform, by: "key", app: "app", configDir: player.configDir, sok: builtSok() }],
      { write: () => {}, children: new Map([["app", app]]) });
    assert.deepEqual(failures, [`quit app: quitApplication is not implemented on ${platform}; the application still ran and was ended with SIGKILL`]);
  }
  assert.deepEqual(player.requests, [], "a platform without the quit operation sends no request");
});

test("a native step and a remaining step fail with the named error on a platform without the operation, and are not skipped", { timeout: 10000 }, async () => {
  const { lines, write } = recorder();
  const failures = await runPlan([
    { name: "native end-to-end tests", phase: "check", kind: "native", target: "test-app", platform: "linux", env: {} },
    { name: "remaining processes", phase: "cleanup", kind: "remaining", paths: ["/never"], platform: "freebsd" },
  ], { write });
  assert.deepEqual(failures, ["native end-to-end tests: runNativeTests is not implemented on linux",
    "remaining processes: listProcesses is not implemented on freebsd"]);
  assert.equal(lines.some((line) => line.startsWith("skipped")), false, lines.join("\n"));
});

test("a failed preparation skips the checks, runs the cleanup and names the failed step", { timeout: 10000 }, async () => {
  const { lines, write } = recorder();
  const failures = await runPlan([
    step("first", "prepare", "process.exit(3)"),
    step("second", "prepare", ""),
    step("checks", "check", ""),
    step("end", "cleanup", ""),
  ], { write });
  assert.deepEqual(failures, ["first: exited with code 3"]);
  assert.ok(lines.some((line) => /^failed first .*\d+(\.\d+)?s: exited with code 3$/.test(line)), lines.join("\n"));
  assert.ok(lines.includes("skipped second: first failed"), lines.join("\n"));
  assert.ok(lines.includes("skipped checks: first failed"), lines.join("\n"));
  assert.ok(lines.some((line) => /^passed end /.test(line)), lines.join("\n"));
});

test("a plan records failed and skipped steps and runs the cleanup after a failed check", { timeout: 10000 }, async () => {
  const outcomes = [];
  const failures = await runPlan([
    step("window checks", "check", "process.exit(1)"),
    step("close", "cleanup", ""),
  ], { write() {}, outcome: (value) => outcomes.push(value) });
  assert.deepEqual(failures, ["window checks: exited with code 1"]);
  assert.deepEqual(outcomes.map(({ name, status }) => [name, status]),
    [["window checks", "fail"], ["close", "pass"]]);
  const skipped = [];
  await runPlan([step("prepare", "prepare", "process.exit(1)"), step("check", "check", ""), step("cleanup", "cleanup", "")],
    { write() {}, outcome: (value) => skipped.push(value) });
  assert.deepEqual(skipped.map(({ name, status }) => [name, status]), [["prepare", "fail"], ["check", "skip"], ["cleanup", "pass"]]);
});

test("a failed check does not skip the next check", { timeout: 10000 }, async () => {
  const { lines, write } = recorder();
  const failures = await runPlan([step("one", "check", "process.exit(1)"), step("two", "check", "")], { write });
  assert.deepEqual(failures, ["one: exited with code 1"]);
  assert.ok(lines.some((line) => /^passed two /.test(line)), lines.join("\n"));
});

test("a start step ends when the application writes endpoint.json and fails when the application exits first", { timeout: START_TEST_LIMIT_MS }, async (t) => {
  const configDir = workspace(t);
  const writes = `setTimeout(() => require("fs").writeFileSync(${JSON.stringify(join(configDir, "endpoint.json"))}, "{}"), 200); setInterval(() => {}, 1000)`;
  const { lines, write } = recorder();
  const started = { name: "start app", phase: "prepare", kind: "start", app: "app", argv: node(writes), configDir, output: join(configDir, "app.out") };
  const children = new Map();
  t.after(() => children.get("app")?.kill());
  assert.deepEqual(await runPlan([started], { write, children }), []);
  const exits = { ...started, configDir: workspace(t), argv: node("process.exit(4)") };
  const failures = await runPlan([exits], { write });
  assert.deepEqual(failures, ["start app: the application exited with code 4 before it wrote endpoint.json"]);
  assert.ok(lines.some((line) => line.startsWith("failed start app ")), lines.join("\n"));
});

test("a start step ends when endpoint.json is written before the watch of the folder is active", { timeout: START_TEST_LIMIT_MS }, async (t) => {
  // The file is in the folder before the step starts its watch, so no notification of the watch reports it: only the read of the
  // folder once the watch is active, or at the limit, finds it.
  const configDir = workspace(t);
  writeFileSync(join(configDir, "endpoint.json"), "{}");
  const children = new Map();
  t.after(() => children.get("app")?.kill());
  const started = { name: "start app", phase: "prepare", kind: "start", app: "app", argv: node("setInterval(() => {}, 1000)"), configDir, output: join(configDir, "app.out") };
  assert.deepEqual(await runPlan([started], { write: () => {}, children }), []);
});

test("a quit step that fails while its application runs ends that application and names the end in its failure", { timeout: START_TEST_LIMIT_MS }, async (t) => {
  // The application listens on a socket of its folder, so it runs until a signal ends it, and its endpoint.json holds a part of
  // its JSON, as a file that is read while it is written does; the quit cannot reach the application through it.
  const configDir = workspace(t);
  writeFileSync(join(configDir, "endpoint.json"), "{");
  const children = new Map();
  t.after(() => children.get("app")?.kill("SIGKILL"));
  const listens = `require("net").createServer().listen(${JSON.stringify(join(configDir, "app.sock"))})`;
  const started = { name: "start app", phase: "prepare", kind: "start", app: "app", argv: node(listens), configDir, output: join(configDir, "app.out") };
  assert.deepEqual(await runPlan([started], { write: () => {}, children }), []);
  const quit = { name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir };
  const failures = await runPlan([quit], { write: () => {}, children });
  const file = join(configDir, "endpoint.json");
  assert.equal(failures.length, 1, JSON.stringify(failures));
  assert.match(failures[0], new RegExp(`^quit app: ${file.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} is not valid JSON: .+; the application still ran and was ended with SIGKILL$`));
  assert.equal(children.get("app").signalCode, "SIGKILL", "the application of the failed quit still runs");
});

test("quit deadline covers connection and closes a client that arrives after expiry", { timeout: 10000 }, async (t) => {
  const configDir = workspace(t), child = { exitCode: 0, signalCode: null };
  let arrive, calls = 0, closed = 0;
  const client = { request: async (method) => { calls++; return method === "status.get" ? MENUS : null; }, close() { closed++; } };
  const pending = quitApplication({ app: "fixture", platform: "darwin", by: "menu", configDir }, new Map([["fixture", child]]), 0, () => {},
    () => new Promise((resolve) => { arrive = resolve; }), undefined, QUIT_TEST_LIMIT_MS);
  t.after(async () => { arrive(client); await pending.catch(() => {}); });
  // The deadline rejects the step while the connection is still pending.
  const error = await pending.then(() => null, (failure) => failure);
  assert.ok(error, "connection bypassed the quit deadline");
  assert.match(error.message, /quit.*1s/i);
  arrive(client);
  await new Promise(setImmediate);
  assert.equal(calls, 0, "a late connection dispatched a quit after the step had expired");
  assert.equal(closed, 1, "the late client remained connected");
});

test("quit deadline closes a pending RPC and runs the remaining quit and process audit", { timeout: 10000 }, async (t) => {
  const firstDir = workspace(t), nextDir = workspace(t);
  // The started applications are processes that ended, so their ends are read from their wait status.
  const exitedChild = async () => { const child = spawn(process.execPath, ["-e", "process.exit(0)"], { stdio: "ignore" }); await once(child, "exit"); return child; };
  const firstChild = await exitedChild(), nextChild = await exitedChild();
  let release, entered;
  const requested = new Promise((resolve) => { entered = resolve; });
  let firstClosed = 0, nextClosed = 0;
  const first = { endpoint: { pid: firstChild.pid }, request: async (method) => {
    if (method === "status.get") return MENUS;
    entered(); return new Promise((resolve) => { release = resolve; });
  }, close() { firstClosed++; } };
  const next = { endpoint: { pid: nextChild.pid }, request: async (method) => method === "status.get" ? MENUS : null, close() { nextClosed++; } };
  const { lines, write } = recorder();
  const item = (app, configDir) => ({ name: `quit ${app}`, phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app, configDir });
  const listed = [];
  const processes = async ({ platform }) => { listed.push(platform); return []; };
  const pending = runPlan([item("first", firstDir), item("next", nextDir), { name: "remaining processes", phase: "cleanup", kind: "remaining", paths: [], platform: "darwin" }],
    { write, children: new Map([["first", firstChild], ["next", nextChild]]), connectClient: async ({ configDir }) => configDir === firstDir ? first : next,
      processes, quitLimitMs: QUIT_TEST_LIMIT_MS });
  t.after(async () => { release(null); await pending; });
  await requested;
  // The pending Quit RPC stays pending until the quit limit of the step expires in real time.
  const failures = await pending;
  assert.equal(failures.length, 1);
  assert.match(failures[0], /quit first:.*1s/);
  assert.equal(firstClosed, 1);
  assert.equal(nextClosed, 1);
  assert.ok(lines.some((line) => line.startsWith("passed quit next")), lines.join("\n"));
  assert.ok(lines.some((line) => line.startsWith("passed remaining processes")), lines.join("\n"));
  assert.deepEqual(listed, ["darwin"]);
});

/** A started application that exits with status 0 on SIGTERM, as a host ends after its quit, once it handles the signal. */
// The stand-in of an application quits with status 0 when its standard input receives a line, as an application quits by its Quit
// item or its quit key. The test does not quit it with SIGTERM, because Windows ends a process at a signal without running its handler.
async function quittingApplication(t) {
  const app = spawn(process.execPath, ["-e", "process.stdin.once('data', () => process.exit(0)); process.stdout.write('ready')"],
    { stdio: ["pipe", "pipe", "ignore"] });
  t.after(() => app.kill("SIGKILL"));
  await new Promise((resolve) => app.stdout.once("data", resolve));
  return app;
}
const quit = (app) => app.stdin.write("quit\n");

test("a quit step by the menu selects the Quit item that host.menu lists and passes when the application exits with status 0", { timeout: 10000 }, async (t) => {
  const app = await quittingApplication(t);
  const player = await startCasePlayer("scripts-quit-menu", { pid: app.pid });
  t.after(() => player.close());
  // The application ends after the reply to host.menu.select, as the Quit item ends it.
  player.events.on("request", (message) => { if (message.method === "command.run") quit(app); });
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir: player.configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", app]]) });
  assert.deepEqual(failures, []);
  assert.deepEqual(player.requests.map((request) => request.method), ["status.get", "command.run"]);
  assert.deepEqual(player.requests.map((request) => [request.params.name, request.params.params]),
    [["host.menu", undefined], ["host.menu.select", { menu: "soksak", title: "Quit soksak" }]]);
});

test("a quit step by the key sends Command+Q down and up to the window and passes when the application exits with status 0", { timeout: 10000 }, async (t) => {
  const app = await quittingApplication(t);
  const player = await startCasePlayer("scripts-quit-key", { pid: app.pid });
  t.after(() => player.close());
  // The application ends after the reply to the key up, as the quit of Command+Q ends it.
  player.events.on("request", (message) => { if (message.method === "input.key" && message.params.phase === "up") quit(app); });
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "key", app: "app", configDir: player.configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", app]]) });
  assert.deepEqual(failures, []);
  const keys = player.requests.filter((request) => request.method === "input.key").map((request) => request.params);
  assert.deepEqual(keys, ["down", "up"].map((phase) => ({ window: "w1", key: "q", text: "q", modifiers: ["command"], phase })));
});

test("a quit step fails when the application ends with another status than 0 after its Quit item", { timeout: 10000 }, async (t) => {
  const app = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
  const player = await startCasePlayer("scripts-quit-menu", { pid: app.pid });
  t.after(() => player.close());
  player.events.on("request", (message) => { if (message.method === "command.run") app.kill("SIGTERM"); });
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir: player.configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", app]]) });
  assert.deepEqual(failures, ["quit app: the application ended with signal SIGTERM"]);
});

test("a quit step fails when the application menu has no item with the key equivalent cmd+q", { timeout: 10000 }, async (t) => {
  const app = await quittingApplication(t);
  const player = await startCasePlayer("scripts-quit-menu-no-key");
  t.after(() => player.close());
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir: player.configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", app]]) });
  assert.deepEqual(failures, ["quit app: the application menu has no item with the key equivalent cmd+q; the application still ran and was ended with SIGKILL"]);
});

test("a quit step ends when the process that holds the configuration lock exits, also when that process is not the started one", { timeout: 10000 }, async (t) => {
  // diagnostics.host.relaunch replaces the started application with a new process, which owns process.lock (docs/spec/endpoint.md).
  const started = spawn(process.execPath, ["-e", ""], { stdio: "ignore" });
  await new Promise((resolve) => started.once("exit", resolve));
  const holder = spawn(process.execPath, ["-e", "process.stdout.write('held'); setTimeout(() => {}, 400)"], { stdio: ["ignore", "pipe", "ignore"] });
  t.after(() => holder.kill());
  const holderExit = new Promise((resolve) => holder.once("exit", resolve));
  await new Promise((resolve) => holder.stdout.once("data", resolve));
  // The endpoint names the holder, the process that answers the quit.
  const player = await startCasePlayer("scripts-quit-menu", { pid: holder.pid });
  t.after(() => player.close());
  // The lock release wait of the platform is replaced by one that returns when the holder exits, as the kernel wakes the wait of the
  // platform when the owner of the lock exits (scripts/test/platform/darwin/end-to-end.test.mjs checks the wait of macOS).
  const lock = join(player.configDir, "process.lock");
  copyFileSync(fileURLToPath(new URL("./fixtures/test-app/empty", import.meta.url)), lock);
  const waits = [];
  const lockRelease = async (path, seconds, { platform }) => { waits.push([path, seconds, platform]); await holderExit; return true; };
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir: player.configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", started]]), lockRelease });
  assert.deepEqual(failures, []);
  assert.deepEqual(waits, [[lock, 60, "darwin"]]);
  assert.notEqual(holder.exitCode, null, "the quit step ended while the process that holds process.lock was running");
});

test("after an interrupt the quit step of an application that the interrupt ended takes its exit status as the quit", { timeout: 10000 }, async (t) => {
  // An interrupt of the terminal signals the whole foreground group, so the applications receive it too and quit by themselves; their
  // endpoint.json is gone when the cleanup runs. The quit step reads the end of its process instead of waiting for a replacement.
  const configDir = workspace(t);
  const run = async (code) => {
    const started = spawn(process.execPath, ["-e", `process.exit(${code})`], { stdio: "ignore" });
    await new Promise((resolve) => started.once("exit", resolve));
    const interrupt = new AbortController();
    interrupt.abort("SIGINT");
    const { lines, write } = recorder();
    const from = performance.now();
    const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir }],
      { write, children: new Map([["app", started]]), interrupted: interrupt.signal });
    return { failures, lines, ms: performance.now() - from };
  };
  const quit = await run(0);
  assert.deepEqual(quit.failures, []);
  assert.ok(quit.lines.includes("app ended with code 0 at the interrupt by SIGINT"), quit.lines.join("\n"));
  assert.ok(quit.ms < 5000, `the quit step took ${quit.ms} ms`);
  const failed = await run(3);
  assert.deepEqual(failed.failures, ["quit app: the application ended with code 3 at the interrupt by SIGINT"]);
});

test("a failed start skips the quit of its application, so the run reports the start as its one failure", { timeout: 10000 }, async (t) => {
  const configDir = workspace(t);
  const { lines, write } = recorder();
  const failures = await runPlan([
    { name: "start app", phase: "prepare", kind: "start", app: "app", argv: node("process.exit(4)"), configDir, output: join(configDir, "app.out") },
    { name: "quit app", phase: "cleanup", kind: "quit", app: "app", configDir },
  ], { write });
  assert.deepEqual(failures, ["start app: the application exited with code 4 before it wrote endpoint.json"]);
  assert.ok(lines.includes("skipped quit app: app was not started"), lines.join("\n"));
});

test("a quit step without a started application is skipped", { timeout: 5000 }, async () => {
  const { lines, write } = recorder();
  assert.deepEqual(await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", app: "app", configDir: "/none" }], { write }), []);
  assert.ok(lines.includes("skipped quit app: app was not started"), lines.join("\n"));
});

test("a process whose executable or arguments name the configuration root or an application artifact remains", { timeout: 1000 }, () => {
  const processes = [
    { pid: 101, ppid: 1, executable: "/work/target/debug/sok-wailsv3/vt", arguments: "vt --config-dir /x" },
    { pid: 102, ppid: 1, executable: "/usr/bin/other", arguments: "/usr/bin/other /tmp" },
    { pid: 103, ppid: 1, executable: "/bin/sh", arguments: "/bin/sh -c cat /work/target/e2e/run/soksak-check-tauriv2/logs/host.jsonl" },
  ];
  assert.deepEqual(remainingProcesses(processes, ["/work/target/e2e/run", "/work/target/debug/sok-wailsv3"], 999),
    ["101 vt --config-dir /x", "103 /bin/sh -c cat /work/target/e2e/run/soksak-check-tauriv2/logs/host.jsonl"]);
  assert.deepEqual(remainingProcesses([{ pid: 999, ppid: 1, executable: "node", arguments: "node scripts/test-app.mjs /work/target/e2e/run" }],
    ["/work/target/e2e/run"], 999), []);
});

test("a passed run removes its configuration root and a failed run keeps it", { timeout: 5000 }, (t) => {
  const root = workspace(t);
  const { lines, write } = recorder();
  const passed = newConfigRoot(root);
  finishRoot(passed, [], write);
  assert.equal(existsSync(passed), false);
  const failed = newConfigRoot(root);
  finishRoot(failed, ["one: exited with code 1"], write);
  assert.equal(existsSync(failed), true);
  assert.ok(lines.includes(`kept ${failed}: 1 step failed`), lines.join("\n"));
});

test("a failed run keeps the logs and removes the service folders, so the services of a host that ended without host.quit exit", { timeout: 5000 }, (t) => {
  const root = workspace(t);
  const failed = newConfigRoot(root);
  for (const app of ["soksak-check-wailsv3", "soksak-check-tauriv2"]) {
    mkdirSync(join(failed, app, "services", "sok-rasterprobe"), { recursive: true });
    writeFileSync(join(failed, app, "services", "sok-rasterprobe", "endpoint.json"), "{}");
    mkdirSync(join(failed, app, "logs"), { recursive: true });
    writeFileSync(join(failed, app, "logs", "host.jsonl"), "{}\n");
  }
  const { lines, write } = recorder();
  finishRoot(failed, ["window checks: exited with code 1"], write);
  for (const app of ["soksak-check-wailsv3", "soksak-check-tauriv2"]) {
    assert.equal(existsSync(join(failed, app, "services")), false, `${app}: the service folders are removed`);
    assert.equal(existsSync(join(failed, app, "logs", "host.jsonl")), true, `${app}: the logs are kept`);
  }
  assert.ok(lines.includes(`removed ${join(failed, "soksak-check-tauriv2", "services")}: the services of the run exit`), lines.join("\n"));
});

test("an interrupting signal ends the running step, runs the cleanup steps and fails the run with the signal", { timeout: 10000 }, async (t) => {
  const root = workspace(t);
  const pidFile = join(root, "check.pid");
  const cleaned = join(root, "cleaned");
  const controller = new AbortController();
  const { lines, write } = recorder();
  const steps = [
    // The rename makes the file appear with its content, so the interrupt below cannot read a file that the step has created but not written.
    step("checks", "check", `const fs = require("node:fs"); fs.writeFileSync(${JSON.stringify(`${pidFile}.partial`)}, String(process.pid)); fs.renameSync(${JSON.stringify(`${pidFile}.partial`)}, ${JSON.stringify(pidFile)}); setTimeout(() => {}, 30000);`),
    step("later checks", "check", "process.exit(0)"),
    step("cleanup", "cleanup", `require("node:fs").writeFileSync(${JSON.stringify(cleaned)}, "")`),
  ];
  const interrupt = setInterval(() => { if (existsSync(pidFile)) { clearInterval(interrupt); controller.abort("SIGTERM"); } }, 20);
  t.after(() => clearInterval(interrupt));
  let timer;
  const ended = new Promise((resolve, reject) => { timer = setTimeout(() => reject(new Error("the run did not end within 5 s of the interrupt")), 5000); });
  t.after(() => clearTimeout(timer));
  const failures = await Promise.race([runPlan(steps, { write, interrupted: controller.signal }), ended]);
  assert.deepEqual(failures, ["checks: interrupted by SIGTERM"]);
  assert.ok(lines.includes("skipped later checks: interrupted by SIGTERM"), lines.join("\n"));
  assert.ok(existsSync(cleaned), "the cleanup step did not run after the interrupt");
  const pid = Number(readFileSync(pidFile, "utf8"));
  assert.throws(() => process.kill(pid, 0), { code: "ESRCH" }, `the process ${pid} of the interrupted step remains`);
});

test("each end-to-end target of the Makefile names prerequisites, a window-check script and a native target that exist", { timeout: 5000 }, () => {
  const declared = (makefile) => new Set([...readFileSync(makefile, "utf8").matchAll(/^([a-z][a-z0-9-]*):/gm)].map((match) => match[1]));
  const makefile = readFileSync("Makefile", "utf8");
  const scripts = JSON.parse(readFileSync("e2e/package.json", "utf8")).scripts;
  const root = declared("Makefile");
  const native = declared("packages/native/Makefile");
  const build = /^E2E_BUILD = (.*)$/m.exec(makefile);
  assert.ok(build !== null, "the Makefile declares E2E_BUILD");
  assert.deepEqual(build[1].split(/\s+/).filter((target) => /registry/.test(target)), ["build-fixture-registry"],
    "E2E_BUILD builds the fixture registry and no workspace registry");
  for (const prerequisite of build[1].split(/\s+/)) assert.ok(root.has(prerequisite), `E2E_BUILD: the Makefile declares no target ${prerequisite}`);
  const runs = [...makefile.matchAll(/^\t@node scripts\/test-app\.mjs --script (\S+)(?: --native (\S+))?/gm)];
  assert.ok(runs.length > 0, "the Makefile runs scripts/test-app.mjs");
  for (const [line, script, target] of runs) {
    assert.ok(scripts[script] !== undefined, `${line.trim()}: e2e/package.json declares no script ${script}`);
    if (target !== undefined) assert.ok(native.has(target), `${line.trim()}: packages/native/Makefile declares no target ${target}`);
  }
});

test("the fixture registry target builds the sidecar fixtures and the registry with the sok that FIXTURE_SOK names and builds no sok",{ timeout: 10000 }, () => {
  const planned = spawnSync("make", ["--no-print-directory", "-n", "build-fixture-registry-from-sok", "FIXTURE_SOK=/candidate/sok", "FIXTURE_REGISTRY=/run/fixture-registry"],
    { encoding: "utf8" });
  assert.equal(planned.status, 0, planned.stderr);
  assert.match(planned.stdout, /node scripts\/fixture-registry\.mjs --sok "\/candidate\/sok" --out "\/run\/fixture-registry"/);
  assert.match(planned.stdout, /for dir in e2e\/fixtures\/sidecars\/\S+.*pnpm --dir "\$dir" run build[^\n]*\nnode scripts\/fixture-registry/,
    "the sidecar fixtures build before the registry");
  assert.doesNotMatch(planned.stdout, /soksak-sok|workspace-registry/);
  // The debug build gives the sok of the target folder that cargo metadata reports, which CARGO_TARGET_DIR names here. make -n runs
  // the line of $(MAKE), so the planned registry build shows the path of that sok. The folder is an absolute path of the system: the
  // sh of Git for Windows converts a POSIX path in the environment of a Windows program, such as cargo, into a path under its own root.
  const elsewhere = join(tmpdir(), "elsewhere-cargo-target");
  const debug = spawnSync("make", ["--no-print-directory", "-n", "build-fixture-registry"],
    { encoding: "utf8", env: { ...process.env, CARGO_TARGET_DIR: elsewhere } });
  assert.equal(debug.status, 0, debug.stderr);
  assert.match(debug.stdout, /build --locked -p soksak-sok/);
  assert.match(debug.stdout, /build-fixture-registry-from-sok FIXTURE_SOK="\$target\/debug\/sok" FIXTURE_REGISTRY=target\/fixture-registry/);
  assert.ok(debug.stdout.includes(`node scripts/fixture-registry.mjs --sok "${elsewhere}/debug/sok" --out "target/fixture-registry"`), debug.stdout);
  const unnamed = spawnSync("make", ["--no-print-directory", "build-fixture-registry-from-sok", "FIXTURE_REGISTRY=/run/fixture-registry"],
    { encoding: "utf8" });
  assert.equal(unnamed.status, 2, unnamed.stdout + unnamed.stderr);
  assert.match(unnamed.stderr, /build-fixture-registry-from-sok requires FIXTURE_SOK=PATH/);
});

test("the plan installs every fixture plugin of e2e/fixtures by default", { timeout: 5000 }, async () => {
  const plan = await e2ePlan({ root: "/work", configRoot: "/run", script: "test-app", platform: "darwin" });
  const installs = plan.filter((item) => item.name.startsWith("install ") && item.name.endsWith(" mygo")).map((item) => item.argv[3]);
  assert.deepEqual(installs, fixturePluginIds());
  assert.ok(installs.includes("layoutprobe"), "the default tab of fresh is a fixture plugin");
});

test("collect logs copies the output and the logs of each application and writes each error record of their event logs", { timeout: 5000 }, (t) => {
  const root = workspace(t);
  const configDir = join(root, "run", "soksak-check-tauriv2");
  const logs = join(configDir, "logs");
  mkdirSync(join(logs, "captures"), { recursive: true });
  writeFileSync(join(root, "run", "tauriv2.out"), "started\n");
  const failure = JSON.stringify({ level: "error", layer: "workbench", text: "surface presentation failed: lost" });
  writeFileSync(join(logs, "host-1-2.jsonl"), `${JSON.stringify({ level: "info", text: "host run" })}\r\n${failure}\n`);
  writeFileSync(join(logs, "host-1-2.debug.jsonl"), `${JSON.stringify({ level: "error", text: "not a main log" })}\n`);
  writeFileSync(join(logs, "host-1-2.stderr"), "native fatal\n");
  writeFileSync(join(logs, "captures", "main.png"), "still");
  const folder = join(root, "e2e-logs", "run");
  const { lines, write } = recorder();
  collectLogs({ folder, applications: [{ app: "tauriv2", output: join(root, "run", "tauriv2.out"), configDir },
    { app: "mygo", output: join(root, "run", "mygo.out"), configDir: join(root, "run", "soksak-check-mygo") }] }, write);
  assert.equal(readFileSync(join(folder, "tauriv2", "tauriv2.out"), "utf8"), "started\n");
  assert.equal(readFileSync(join(folder, "tauriv2", "logs", "host-1-2.stderr"), "utf8"), "native fatal\n");
  assert.equal(readFileSync(join(folder, "tauriv2", "logs", "captures", "main.png"), "utf8"), "still");
  assert.deepEqual(lines, [`error tauriv2: ${failure}`, `mygo wrote no ${join(root, "run", "mygo.out")}`,
    `mygo wrote no ${join(root, "run", "soksak-check-mygo", "logs")}`, `kept the logs of the run in ${folder}`]);
  // A line that is no record is an error that names the file.
  writeFileSync(join(logs, "host-1-2.jsonl"), "{cut\n");
  assert.throws(() => collectLogs({ folder, applications: [{ app: "tauriv2", output: join(root, "run", "tauriv2.out"), configDir }] }, write),
    (error) => error.message.startsWith(`${join(logs, "host-1-2.jsonl")}: a line is no JSON record: `));
});
