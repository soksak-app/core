// The macOS implementation of the platform operations of platform/platform.mjs. The selector loads this module only when an operation runs
// for the platform `darwin`. The published application zip holds the bundle `soksak.app` (docs/spec/hosts.md).
import { join } from "node:path/posix";

/** The Wails and the Tauri host show the workbench in a main page, and so does a gpuikit window on macOS (docs/spec/hosts.md#gpuikit-host). */
export function mainPageApplications() {
  return ["wailsv3", "tauriv2", "gpuikit"];
}

/** The extension of the release file of an application: the zip of the bundle. */
export function releaseExtension() {
  return "zip";
}

/** The bundle of an application zip extracted into `folder`. */
export function applicationBundle(folder) {
  return join(folder, "soksak.app");
}

/** The application and the command line `sok` of the bundle `bundle`, both in its Contents/MacOS. */
export function applicationExecutables(bundle, host) {
  const folder = join(bundle, "Contents", "MacOS");
  return { application: join(folder, `sok-${host}`), sok: join(folder, "sok") };
}

/** Extracts `zip` with ditto, as the application update does. */
export async function extractApplication(zip, folder, run) {
  await run("ditto", ["-x", "-k", zip, folder]);
}

/** The quit item of the application menu has the key equivalent Command+Q, which host.menu writes as `cmd+q`. */
export function quitKeys() {
  return { menu: "cmd+q", key: { key: "q", text: "q", modifiers: ["command"] } };
}

/** lockf(1) takes the lock once no process holds it and runs `true`; a lock held after `seconds` ends it with another status. */
export async function waitForLockRelease(lock, seconds, run) {
  await run("lockf", ["-s", "-t", String(seconds), lock, "true"]);
}
