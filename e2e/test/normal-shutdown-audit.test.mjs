import assert from "node:assert/strict";
import { appendFileSync, copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import test from "node:test";

import { runNormalShutdown, runSokProcessWait } from "../normal-shutdown-runner.mjs";
import { bundledSok, QUIET, serviceEndpoint, SOK_FIXTURE, SOK_TEXT_FIXTURE, startApp } from "./support/normal-shutdown.mjs";

const errorLine = (seq, where, text) => `${JSON.stringify({ seq, level: "error", layer: "host", event: "host.record.error", fields: { where, text } })}\n`;


test("no-service shutdown refuses a sidecar session before requesting quit", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-session-live");
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }), /no-service shutdown precondition failed: sidecar sessions=/);
});

test("no-service shutdown refuses a persistent service endpoint without a session", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-objects-empty");
  const endpointFile = serviceEndpoint(app.configDir, { protocol: 1, pid: 321, socket: "unused", token: "unused" });
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }), (error) => {
    assert.match(error.message, /no-service shutdown precondition failed/);
    // The error lists the endpoint files as JSON, which writes a backslash of a Windows path as two.
    assert.ok(error.message.includes(JSON.stringify(endpointFile)), `the error does not name ${endpointFile}: ${error.message}`);
    return true;
  });
});

test("no-service shutdown records the empty session and endpoint precondition", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-quit");
  const lines = [];
  await runNormalShutdown({ app, env: {}, write: (line) => lines.push(line) });
  assert.ok(lines.includes("PRECONDITION normal-shutdown app=wailsv3 mode=no-service sidecar_sessions=0 service_endpoints=0"),
    `the empty no-service precondition was not recorded: ${JSON.stringify(lines)}`);
});

test("no-service shutdown reports invalid diagnostic session metadata", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-objects-invalid");
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }), /diagnostics\.objects returned no sidecar session list/);
});

test("no-service shutdown reports a non-directory service entry", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-objects-empty");
  const serviceEntry = join(app.configDir, "services", "invalid-entry");
  mkdirSync(join(app.configDir, "services"));
  writeFileSync(serviceEntry, "invalid\n");
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }), (error) => {
    assert.equal(error.message, `${serviceEntry} is not a service directory`);
    return true;
  });
});

test("normal shutdown rejects an application error written by the controlled host during quit", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-quit", { onQuit: ({ log }) => appendFileSync(log, errorLine(2, "shutdown", "quit failed")) });
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }),
    /wailsv3: the application logged 1 error during shutdown:\nerror host shutdown: quit failed/);
});

test("normal shutdown ignores an application error written before the audit offset", { timeout: 20000 }, async (t) => {
  const { app, log } = await startApp(t, "normal-shutdown-quit");
  appendFileSync(log, errorLine(2, "earlier", "old failure"));
  const result = await runNormalShutdown({ app, env: {}, write: QUIET });
  assert.equal(result.appName, "wailsv3");
  assert.equal(result.pid, process.pid);
});

test("normal shutdown retains an application error when the shutdown wait fails", { timeout: 20000 }, async (t) => {
  // The host keeps endpoint.json after it ends the connection, so the wait for the shutdown fails.
  const { app } = await startApp(t, "normal-shutdown-quit", {
    removeEndpoint: false,
    onQuit: ({ log }) => appendFileSync(log, errorLine(2, "shutdown", "late quit failure")),
  });
  await assert.rejects(runNormalShutdown({ app, env: {}, write: QUIET }), (error) => {
    assert.ok(error instanceof AggregateError, `expected both failures, received ${error}`);
    assert.match(error.errors[0].message, /endpoint\.json exists \d+ms after the request; the host removes it before its process ends/);
    assert.match(error.errors[1].message, /application logged 1 error during shutdown/);
    assert.match(error.errors[1].message, /error host shutdown: late quit failure/);
    return true;
  });
});

test("normal shutdown fails when the host keeps its endpoint file after the end of the connection of a service shutdown", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-service-quit", { removeEndpoint: false });
  serviceEndpoint(app.configDir, { protocol: 1, pid: 321, socket: "unused", token: "unused" });
  await assert.rejects(runNormalShutdown({ app, env: { SOKSAK_SHUTDOWN_SERVICE: "1" }, write: QUIET }),
    /endpoint\.json exists \d+ms after the request/);
});

test("service shutdown fails when the service process ended at the quit", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-service-quit");
  // The service process is a real process that ended: the quit keeps the service, so a gone PID is the failure.
  const service = spawnSync(process.execPath, ["--eval", ""]);
  serviceEndpoint(app.configDir, { protocol: 1, pid: service.pid, socket: "unused", token: "unused" });
  await assert.rejects(runNormalShutdown({ app, env: { SOKSAK_SHUTDOWN_SERVICE: "1" }, write: QUIET }),
    new RegExp(`service PID ${service.pid} ended at the quit, which keeps the service`));
});


test("service shutdown names an invalid service endpoint, rejects its PID and closes the connection", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-service-prepared");
  const file = serviceEndpoint(app.configDir, { protocol: 2, pid: -1 });
  await assert.rejects(runNormalShutdown({ app, env: { SOKSAK_SHUTDOWN_SERVICE: "1" }, write: QUIET }),
    (error) => error.message === `${file} must contain protocol 1 and a positive int32 pid`);
});

test("service process wait takes no limit", async () => {
  await assert.rejects(runSokProcessWait({ binary: "/nonexistent/Host", configDir: "/nonexistent", pid: 321, timeoutMs: 700 }),
    /^TypeError: runSokProcessWait takes no timeoutMs: the wait ends by the end of the process or of the CLI$/);
});

test("service process wait rejects malformed CLI output", { timeout: 10000 }, async () => {
  const { configDir, binary } = bundledSok((sok) => copyFileSync(SOK_TEXT_FIXTURE, sok));
  try {
    await assert.rejects(runSokProcessWait({ binary, configDir, pid: 321 }), /returned invalid JSON for service PID 321/);
  } finally {
    rmSync(configDir, { recursive: true, force: true });
  }
});

test("service process wait invokes the bundled CLI with the original PID", { timeout: 10000 }, async () => {
  const { configDir, binary } = bundledSok((sok) => copyFileSync(SOK_FIXTURE, sok));
  // The service process of the wait is a real process that ended: its PID is gone, which the CLI reports as the end.
  const service = spawnSync(process.execPath, ["--eval", ""]);
  try {
    await runSokProcessWait({ binary, configDir, pid: service.pid });
    // A process that still runs is not ended: the CLI refuses, and the refusal is the error of the wait.
    await assert.rejects(runSokProcessWait({ binary, configDir, pid: process.pid }), /process wait failed for service PID \d+ with exit 1: process \d+ still runs/);
  } finally {
    rmSync(configDir, { recursive: true, force: true });
  }
});
