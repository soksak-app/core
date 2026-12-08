// The support of the normal shutdown tests (e2e/test/normal-shutdown-audit.test.mjs and the service tests of platform/darwin/ and
// platform/linux/): the bundled sok programs, the application of an endpoint case and the endpoint file of a persistent service.
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { startCasePlayer } from "@soksak/client/testing";
import { builtSok } from "@soksak/client/testing/sok-build";
import { siblingSok } from "@soksak/window-check/app.mjs";
import { executableName } from "@soksak/window-check/platform/platform.mjs";

// The bundled sok executable of the tests is a real program of the system in the folder of the host binary, as the CLI of a bundle is:
// the fixture program of the CLI, which answers once the process of the PID is gone, and the fixture program that writes its arguments
// as text, which answers no JSON. Each is a Go module of the standard library that the test builds once (`.exe` on Windows); the build
// folder is removed at the exit of the process.
const PROGRAMS = mkdtempSync(join(tmpdir(), "normal-shutdown-programs-"));
process.on("exit", () => rmSync(PROGRAMS, { recursive: true, force: true }));
function buildProgram(name) {
  const program = join(PROGRAMS, executableName(name));
  execFileSync("go", ["build", "-o", program, "."], { cwd: fileURLToPath(new URL(`../../fixtures/programs/${name}/`, import.meta.url)),
    env: { ...process.env, GOWORK: "off", CGO_ENABLED: "0" }, stdio: ["ignore", "ignore", "inherit"] });
  return program;
}
export const SOK_FIXTURE = buildProgram("sok-process-wait");
export const SOK_TEXT_FIXTURE = buildProgram("sok-text-output");

/** A configuration folder whose host folder holds the bundled sok executable `install(path)` puts in place. */
export function bundledSok(install) {
  const configDir = mkdtempSync(join(tmpdir(), "normal-shutdown-sok-"));
  const appDirectory = join(configDir, "MacOS");
  mkdirSync(appDirectory, { recursive: true });
  const binary = join(appDirectory, executableName("Host"));
  install(siblingSok(binary));
  return { configDir, binary };
}

/**
 * The application of the endpoint case `name` for the shutdown check: the player of the case is the endpoint of the host whose process is
 * the process of the test, its configuration folder holds the event log of that host, and the host folder of `app.binary` holds the
 * bundled sok executable of the fixture program. The player removes endpoint.json when it receives host.quit, as the host does before its process ends, and
 * `onQuit` runs at the same request. Closing the player fails when the case was not played.
 */
export async function startApp(t, name, { onQuit, removeEndpoint = true } = {}) {
  const server = await startCasePlayer(name);
  t.after(() => server.close());
  const logs = join(server.configDir, "logs");
  mkdirSync(logs);
  const log = join(logs, `host-100-${process.pid}.jsonl`);
  writeFileSync(log, `${JSON.stringify({ seq: 1, level: "info", layer: "host", event: "log.open", fields: {} })}\n`);
  const sok = bundledSok((path) => copyFileSync(SOK_FIXTURE, path));
  t.after(() => rmSync(sok.configDir, { recursive: true, force: true }));
  server.events.on("request", ({ method, params }) => {
    if (method !== "command.run" || params.name !== "host.quit") return;
    if (removeEndpoint) rmSync(join(server.configDir, "endpoint.json"));
    onQuit?.({ log, configDir: server.configDir });
  });
  // The requests of the check go through the built sok (docs/spec/cli.md#session); the bundled sok of the host folder answers the
  // waits for the end of a service.
  return { server, log, app: { name: "wailsv3", configDir: server.configDir, binary: sok.binary, sok: builtSok() } };
}

/** Writes the endpoint file of a persistent service of the raster probe in its folder of the configuration folder. */
export function serviceEndpoint(configDir, content) {
  const directory = join(configDir, "services", "rasterprobe");
  mkdirSync(directory, { recursive: true });
  const file = join(directory, "endpoint.json");
  writeFileSync(file, `${JSON.stringify(content)}\n`);
  return file;
}

/** The writer of the report lines of a check that a test does not read. */
export const QUIET = () => {};
