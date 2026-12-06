// The quit of a replaced application and the end of the persistent services of a run of the end-to-end checks (scripts/test-app.mjs,
// docs/operations/examples.md#end-to-end-run). Each test reads the process table of macOS through the run, so it lives in the darwin folder.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
// The run waits for the end of a process that is not its child with `sok process wait` of the sok of the step (F1929).
import { builtSok } from "@soksak/client/testing/sok-build";
import { endEndedRuns, newConfigRoot, runPlan } from "../../../../test-app.mjs";
import { MENUS, QUIT_TEST_LIMIT_MS, recorder, workspace } from "../../../fixtures/test-app-run.mjs";

test("a quit whose connection names a replacement waits for the end of the process that answers it, not for the handle", { timeout: 30000 }, async (t) => {
  const configDir = workspace(t);
  // The handle ended before the quit, as a relaunched host does; the replacement answers the connection of the quit.
  const handle = spawn(process.execPath, ["-e", "process.exit(0)"], { stdio: "ignore" });
  await once(handle, "exit");
  // The replacement writes endpoint.json at its start, and its quit takes 300 ms to close, so an end that does not wait for it is visible.
  const replacement = spawn(process.execPath, ["-e", `
    const fs = require("node:fs"), path = require("node:path");
    const dir = process.argv[1];
    fs.writeFileSync(path.join(dir, "endpoint.json"), JSON.stringify({ pid: process.pid, application: "replacement" }));
    process.on("SIGTERM", () => setTimeout(() => { fs.rmSync(path.join(dir, "endpoint.json"), { force: true }); process.exit(0); }, 300));
    setInterval(() => {}, 1000);
  `, configDir], { stdio: "ignore" });
  t.after(() => replacement.kill("SIGKILL"));
  await once(replacement, "spawn");
  await new Promise((resolve) => setTimeout(resolve, 100));
  const quitting = { endpoint: { pid: replacement.pid }, request: async (method) => {
    if (method === "status.get") return MENUS;
    if (method === "command.run") { replacement.kill("SIGTERM"); return null; }
    throw new Error(`unexpected request ${method}`);
  }, close() {} };
  let exitedBeforeReturn = false;
  replacement.once("exit", () => { exitedBeforeReturn = true; });
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir, sok: builtSok() }],
    { write: () => {}, children: new Map([["app", handle]]), connectClient: async () => quitting, quitLimitMs: QUIT_TEST_LIMIT_MS * 10 });
  assert.deepEqual(failures, [], JSON.stringify(failures));
  assert.equal(exitedBeforeReturn, true, `the quit passed before the process ${replacement.pid} that answered it ended`);
});

test("a quit step whose application handle exited follows the replacement that process.lock names and quits it normally", { timeout: 30000 }, async (t) => {
  const configDir = workspace(t);
  // The handle of the start step names a process that ended, as after a host relaunch that replaced it.
  const handle = spawn(process.execPath, ["-e", "process.exit(0)"], { stdio: "ignore" });
  await once(handle, "exit");
  // The replacement writes the declared records of its host after the first quit attempt, as a restarted host does: process.lock holds
  // its pid, endpoint.json names it, and a quit request ends it (the normal close removes both records).
  const replacement = spawn(process.execPath, ["-e", `
    const fs = require("node:fs"), path = require("node:path");
    const dir = process.argv[1];
    const remove = () => { fs.rmSync(path.join(dir, "endpoint.json"), { force: true }); fs.rmSync(path.join(dir, "process.lock"), { force: true }); };
    process.on("SIGTERM", () => { remove(); process.exit(0); });
    setTimeout(() => {
      fs.writeFileSync(path.join(dir, "process.lock"), JSON.stringify({ pid: process.pid, boot: "replacement" }));
      fs.writeFileSync(path.join(dir, "endpoint.json"), JSON.stringify({ pid: process.pid, application: "replacement" }));
    }, 400);
    setInterval(() => {}, 1000);
  `, configDir], { stdio: "ignore" });
  t.after(() => replacement.kill("SIGKILL"));
  await once(replacement, "spawn");
  // The connection of the quit reads the endpoint file of the configuration directory, as connect does, and a quit request that reaches
  // the replacement's endpoint sends the signal that the replacement answers with its normal close.
  const quitting = { endpoint: { pid: replacement.pid }, request: async (method) => {
    if (method === "status.get") return MENUS;
    if (method === "command.run") { replacement.kill("SIGTERM"); return null; }
    throw new Error(`unexpected request ${method}`);
  }, close() {} };
  const connectClient = async ({ configDir: dir }) => {
    if (!existsSync(join(dir, "endpoint.json"))) throw new Error(`${dir}/endpoint.json does not exist; the application is not running`);
    return quitting;
  };
  const { lines, write } = recorder();
  // The exit of the replacement is listened for before the quit, because the replacement can end during the run.
  const ended = once(replacement, "exit").then(([code, signal]) => ({ code, signal }));
  const failures = await runPlan([{ name: "quit app", phase: "cleanup", kind: "quit", platform: "darwin", by: "menu", app: "app", configDir, sok: builtSok() }],
    { write, children: new Map([["app", handle]]), connectClient, quitLimitMs: QUIT_TEST_LIMIT_MS * 10 });
  const end = await Promise.race([ended, new Promise((resolve) => setTimeout(() => resolve(null), 10000))]);
  // The replacement closes normally on the quit request: its exit code is 0, and its close removes the declared records.
  assert.ok(end !== null && end.code === 0 && end.signal === null, `the replacement ${replacement.pid} named by process.lock was not quit normally: ${JSON.stringify(end)}`);
  assert.equal(existsSync(join(configDir, "process.lock")), false, "the normal close of the replacement removes process.lock");
  assert.equal(failures.length, 1, `the replaced application is reported once: ${JSON.stringify(failures)}`);
  assert.match(failures[0], new RegExp(`^quit app: .*endpoint\\.json does not exist.*${replacement.pid} named by process\\.lock quit normally$`));
  assert.ok(lines.some((line) => line.includes(`${replacement.pid}`)), lines.join("\n"));
});

test("a run ends a persistent service that stays after its folder is removed, by the SIGTERM that its service declares", { timeout: 30000 }, async (t) => {
  const configRoot = workspace(t);
  const services = join(configRoot, "soksak-check-app", "services");
  const directory = join(services, "sok-term");
  mkdirSync(directory, { recursive: true });
  // The service ignores the removal of its folder and exits by SIGTERM, which docs/spec/persistent-services.md declares as its exit.
  const service = spawn(process.execPath, ["-e", `process.on("SIGTERM", () => process.exit(0)); setInterval(() => {}, 1000);`, directory], { stdio: "ignore" });
  t.after(() => service.kill("SIGKILL"));
  await once(service, "spawn");
  const serviceEnded = once(service, "exit");
  const failures = await runPlan([{ name: "persistent services end", phase: "cleanup", kind: "services", directories: [services], platform: "darwin", sok: builtSok() }],
    { write: () => {}, serviceLimitMs: 5000, serviceFolderLimitMs: 500 });
  assert.deepEqual(failures, [], `the services of the run did not end: ${JSON.stringify(failures)}`);
  const [code] = await serviceEnded;
  assert.equal(code, 0, "the service ended by its SIGTERM handler, which runs its cleanup");
});

test("a run ends the persistent services of its applications before its process audit, and names a service that does not end", { timeout: 30000 }, async (t) => {
  const configRoot = workspace(t);
  const services = join(configRoot, "soksak-check-app", "services");
  const directory = join(services, "sok-stub");
  mkdirSync(directory, { recursive: true });
  // A service exits when its folder is removed (docs/spec/persistent-services.md); the child polls its folder for that removal.
  const service = spawn(process.execPath, ["-e", `const fs = require("node:fs"); const dir = process.argv[1];
    const timer = setInterval(() => { if (!fs.existsSync(dir)) { clearInterval(timer); process.exit(0); } }, 50);`, directory], { stdio: "ignore" });
  await once(service, "spawn");
  // The exit of the service is listened for before the run, because the service exits during the step.
  const serviceEnded = once(service, "exit");
  const steps = [{ name: "persistent services end", phase: "cleanup", kind: "services", directories: [services], platform: "darwin", sok: builtSok() },
    { name: "remaining processes", phase: "cleanup", kind: "remaining", paths: [configRoot], platform: "darwin" }];
  const failures = await runPlan(steps, { write: () => {} });
  assert.deepEqual(failures, [], `the services of the run did not end before the audit: ${JSON.stringify(failures)}`);
  assert.equal(existsSync(services), false, "the services folder of the run is removed");
  await serviceEnded;

  // A service that stays after its folder is removed fails the step and names its pid; the test ends it.
  mkdirSync(directory, { recursive: true });
  const stuck = spawn(process.execPath, ["-e", `process.on("SIGTERM", () => {}); setInterval(() => {}, 1000);`, directory], { stdio: "ignore" });
  t.after(() => stuck.kill("SIGKILL"));
  await once(stuck, "spawn");
  const stuckFailures = await runPlan([{ name: "persistent services end", phase: "cleanup", kind: "services", directories: [services], platform: "darwin", sok: builtSok() }],
    { write: () => {}, serviceLimitMs: 1000, serviceFolderLimitMs: 100 });
  assert.equal(stuckFailures.length, 1, JSON.stringify(stuckFailures));
  assert.match(stuckFailures[0], new RegExp(`^persistent services end: .*${stuck.pid}`));
});

test("a run ends the services of each earlier run whose runner no longer runs, and keeps those of a run that still runs", { timeout: 10000 }, async (t) => {
  // A run that a signal ended without its cleanup, such as SIGKILL of its group, leaves its persistent services running, because they
  // exit when their folder is removed (docs/spec/persistent-services.md). The next run removes the services folders of such a run.
  const root = workspace(t);
  const base = join(root, "target", "e2e");
  const ended = spawn(process.execPath, ["-e", ""], { stdio: "ignore" });
  await new Promise((resolve) => ended.once("exit", resolve));
  const running = spawn(process.execPath, ["-e", "setTimeout(() => {}, 20000)", "scripts/test-app.mjs"], { stdio: "ignore" });
  t.after(() => running.kill());
  const folders = (name, pid) => {
    const services = join(base, name, "soksak-check-app", "services", "sok-service");
    mkdirSync(services, { recursive: true });
    writeFileSync(join(base, name, "runner.json"), JSON.stringify({ pid }));
    return join(base, name, "soksak-check-app", "services");
  };
  const left = folders("left", ended.pid);
  const live = folders("live", running.pid);
  const { lines, write } = recorder();
  const current = newConfigRoot(root);
  await endEndedRuns(base, current, write);
  assert.equal(existsSync(left), false, "the services folder of the ended run remains");
  assert.equal(existsSync(live), true, "the services folder of the running run was removed");
  assert.ok(lines.includes(`removed ${left}: the runner ${ended.pid} of its run no longer runs`), lines.join("\n"));
  mkdirSync(join(base, "unnamed"));
  await assert.rejects(endEndedRuns(base, current, write), { message: `${join(base, "unnamed", "runner.json")} does not exist, so the run of ${join(base, "unnamed")} names no runner` });
});
