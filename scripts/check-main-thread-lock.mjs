// Checks that each Go test package whose tests call InstallMainThread keeps its main goroutine on the main thread.
//
// InstallMainThread of packages/host/go/tests/platform starts the main-thread protocol of the native library on the calling thread,
// which must be the main thread of the process. The Go runtime runs every init function on the main thread, and the main goroutine
// stays on that thread only while it is locked there, so a test package whose TestMain calls InstallMainThread needs an init of its
// test files that calls runtime.LockOSThread; without it the main goroutine moves to another thread at random, and the start of the
// protocol fails before any test runs (docs/spec/verification.md#main-thread-of-a-go-test).
//
//   node scripts/check-main-thread-lock.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname } from "node:path";
import { pathToFileURL } from "node:url";
import { urlPath } from "./url-path.mjs";

// A call of InstallMainThread, with or without a package qualifier; its definition `func InstallMainThread()` is no call.
const CALL = /(?<!func\s)\bInstallMainThread\(\)/;
// An init function whose body calls runtime.LockOSThread.
const LOCK = /\bfunc init\(\)\s*\{[^}]*\bruntime\.LockOSThread\(\)/;

/**
 * Returns the findings of the Go test files files, each {path, source}: one for each package directory in which a test file calls
 * InstallMainThread and no test file has an init that calls runtime.LockOSThread, `<dir>: <file> calls InstallMainThread, and no
 * init of the test files of the package calls runtime.LockOSThread`, in the order of the directories.
 */
export function mainThreadLockFindings(files) {
  const packages = new Map();
  for (const { path, source } of files) {
    if (!path.endsWith("_test.go")) continue;
    const dir = dirname(path);
    if (!packages.has(dir)) packages.set(dir, { calls: [], locked: false });
    const entry = packages.get(dir);
    if (CALL.test(source)) entry.calls.push(path);
    if (LOCK.test(source)) entry.locked = true;
  }
  return [...packages].filter(([, entry]) => entry.calls.length > 0 && !entry.locked).sort(([a], [b]) => a.localeCompare(b))
    .map(([dir, entry]) => `${dir}: ${entry.calls[0]} calls InstallMainThread, and no init of the test files of the package calls runtime.LockOSThread`);
}

function main() {
  const root = urlPath(new URL("../", import.meta.url));
  const paths = execFileSync("git", ["ls-files", "-z", "--", "*_test.go"], { cwd: root, encoding: "utf8" }).split("\0").filter(Boolean);
  const findings = mainThreadLockFindings(paths.map((path) => ({ path, source: readFileSync(root + path, "utf8") })));
  if (findings.length > 0) {
    console.error(`Main-thread lock check failed: ${findings.length} findings\n${findings.join("\n")}`);
    process.exit(1);
  }
  console.log(`Main-thread lock check passed: ${paths.length} Go test files`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main();
