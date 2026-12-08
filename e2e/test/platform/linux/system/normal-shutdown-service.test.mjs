// The cases of the normal shutdown check that end a persistent service by SIGTERM on Linux, which Windows does not send: the raster probe
// service runs on macOS and Linux (e2e/fixtures/sidecars/rasterprobe/src/platform/), and the check ends the service that it started with
// SIGTERM, on which the service removes its endpoint.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { join } from "node:path";
import test from "node:test";

import { runNormalShutdown } from "../../../../normal-shutdown-runner.mjs";
import { QUIET, serviceEndpoint, startApp } from "../../../support/normal-shutdown.mjs";

/**
 * A running service process of the check: it ends on SIGTERM, and it removes the endpoint file first when `removes` holds. It
 * answers once its SIGTERM handler is installed, so a signal of the check never finds the process without it. The open standard input
 * of the check keeps the process running without a timer.
 */
async function runningService(t, file, removes) {
  const end = removes ? `require("node:fs").rmSync(${JSON.stringify(file)}); process.exit(0);` : "process.exit(0);";
  const script = `process.on("SIGTERM", () => { ${end} }); process.stdout.write("ready\\n"); process.stdin.resume();`;
  const child = spawn(process.execPath, ["-e", script], { stdio: ["pipe", "pipe", "inherit"] });
  const exited = new Promise((resolve) => child.once("exit", resolve));
  t.after(async () => {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
    await exited;
  });
  await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.stdout.once("data", resolve);
  });
  return child;
}

test("service shutdown rejects a service endpoint that remains after the service ended", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-service-quit");
  const file = join(app.configDir, "services", "rasterprobe", "endpoint.json");
  const service = await runningService(t, file, false);
  serviceEndpoint(app.configDir, { protocol: 1, pid: service.pid, socket: "unused", token: "unused" });
  await assert.rejects(runNormalShutdown({ app, env: { SOKSAK_SHUTDOWN_SERVICE: "1" }, write: QUIET }),
    (error) => error.message.includes(`${file} remains after service PID ${service.pid} ended`));
});

test("service shutdown passes when the quit keeps the service and the check ends it", { timeout: 20000 }, async (t) => {
  const { app } = await startApp(t, "normal-shutdown-service-quit");
  const file = join(app.configDir, "services", "rasterprobe", "endpoint.json");
  const service = await runningService(t, file, true);
  serviceEndpoint(app.configDir, { protocol: 1, pid: service.pid, socket: "unused", token: "unused" });
  const result = await runNormalShutdown({ app, env: { SOKSAK_SHUTDOWN_SERVICE: "1" }, write: QUIET });
  assert.equal(result.appName, "wailsv3");
});
