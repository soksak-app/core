// The Linux implementation of the platform operations of platform/platform.mjs. The selector loads this module only when an operation runs
// for the platform `linux`. The application zip of Linux holds the folder `soksak` with the executable of the application and `sok`
// (docs/spec/plugins.md#window-checks-of-a-plugin).
import { join } from "node:path";

/** The application folder of an application zip extracted into `folder`. */
export function applicationBundle(folder) {
  return join(folder, "soksak");
}

/** The application and the command line `sok` of the application folder `application`. */
export function applicationExecutables(application, host) {
  return { application: join(application, `sok-${host}`), sok: join(application, "sok") };
}

/** Extracts `zip` with unzip of Info-ZIP, which restores the mode of each entry, so the executables keep their execute bits. */
export async function extractApplication(zip, folder, run) {
  await run("unzip", ["-q", zip, "-d", folder]);
}

/** The quit item of the application menu has the key equivalent `cmd+q`, which is Control+Q on Linux. */
export function quitKeys() {
  return { menu: "cmd+q", key: { key: "q", text: "q", modifiers: ["control"] } };
}

/**
 * flock(1) of util-linux takes a shared lock once no process holds the lock and runs `true`; a lock held after `seconds` ends it with
 * status 1.
 */
export async function waitForLockRelease(lock, seconds, run) {
  await run("flock", ["--shared", "--wait", String(seconds), lock, "true"]);
}
