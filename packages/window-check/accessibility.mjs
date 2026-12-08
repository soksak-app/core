// Reads what the accessibility API reports of the windows of an application, for the benchmarks that count those elements. It reads
// only: it posts no input and brings no window to the front. On macOS the terminal that runs it needs the Accessibility permission.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { PlatformOperationNotImplemented, runPlatform } from "./platform/platform.mjs";

// The accessibility elements of each system (platform/<platform>/accessibility.mjs): those of the accessibility API of macOS and the
// elements of UI Automation on Windows. The operations are synchronous, so the module of the system that runs the check is loaded
// with this file.
const systems = new Map([["darwin", "./platform/darwin/accessibility.mjs"], ["win32", "./platform/windows/accessibility.mjs"]]);
const systemModule = systems.get(runPlatform());
const elements = systemModule === undefined ? null : await import(systemModule);

/** The module of the system; a system without one fails with the operation that it lacks. */
function system(operation) {
  if (elements === null) throw new PlatformOperationNotImplemented(operation, runPlatform());
  return elements;
}

/** Whether the process that runs this script may read the accessibility elements; it reads the permission and asks for nothing. */
export function trusted() {
  return system("accessibility permission").trusted();
}

/** The application process that endpoint.json of the configuration directory names. */
function appPid(app) {
  return JSON.parse(readFileSync(join(app.configDir, "endpoint.json"), "utf8")).pid;
}

/**
 * The accessibility elements of the windows of an application as the accessibility API reads them (`read` is the reply of System
 * Events: the number of windows and the role of each window and of each element in it): { windows, elements, roles }, where roles counts
 * the elements of each role. `name` names the application in the errors.
 */
export function windowElementsOf(read, name) {
  if (read === null) throw new Error(`System Events has no process with the pid of ${name}`);
  if (read.windows === 0) throw new Error(`${name} has no window that the accessibility API reads`);
  const roles = {};
  for (const role of read.roles) roles[role] = (roles[role] ?? 0) + 1;
  return { windows: read.windows, elements: read.roles.length, roles };
}

/** The accessibility elements of the windows of the application `app` (windowElementsOf). */
export function readWindowElements(app) {
  assert.equal(trusted(), true, "the terminal that reads the accessibility elements has no Accessibility permission");
  return windowElementsOf(system("accessibility elements").windowRoles({ pid: appPid(app) }), app.name);
}
