// Reads the active application for diagnostic messages and finds the windows that cover a window. Frontmost state is not a criterion of a check result.
import assert from "node:assert/strict";
import { PlatformOperationNotImplemented, runPlatform } from "./platform/platform.mjs";

// The active application and the window list of each system (platform/<platform>/frontmost.mjs). The operations are synchronous, so
// the module of the system that runs the check is loaded with this file.
const systems = new Map([["darwin", "./platform/darwin/frontmost.mjs"], ["win32", "./platform/windows/frontmost.mjs"]]);
const systemModule = systems.get(runPlatform());
const screen = systemModule === undefined ? null : await import(systemModule);

/** The module of the system; a system without one fails with the operation that it lacks. */
function system(operation) {
  if (screen === null) throw new PlatformOperationNotImplemented(operation, runPlatform());
  return screen;
}

/** The process number of the application that is active now. */
export function frontmostApp() {
  return system("frontmost application").frontmostProcess();
}

/** The windows of the ordinary layer on the screen, front to back: `{owner, pid, frame}`. */
function windowList() {
  return system("window list").windowList();
}

/**
 * The place of the front window of process pid in a window list ordered front to back: the number of windows in front of
 * it. It fails when the process has no window in the list.
 */
export function placeIn(list, pid) {
  const place = list.findIndex((item) => item.pid === pid);
  assert.ok(place >= 0, `process ${pid} has no window in the window list`);
  return place;
}

/**
 * The number of windows of other processes behind the front window of process pid in a window list ordered front to back,
 * without the windows of the processes in except. It fails when the process has no window in the list.
 */
export function behindIn(list, pid, except = []) {
  const place = placeIn(list, pid);
  return list.slice(place + 1).filter((item) => item.pid !== pid && !except.includes(item.pid)).length;
}

/** The number of windows of other processes behind the front window of process pid on the screen, without those of except. */
export function windowsBehind(pid, except = []) {
  return behindIn(windowList(), pid, except);
}

/** The place of the front window of process pid among the windows of the ordinary layer on the screen. */
export function windowPlace(pid) {
  return placeIn(windowList(), pid);
}
