// Verifies that the check of the debug build builds the native test library that the compiled tests link. The cases of the features and
// tags of the debug apps are platform/unix/host-debug-check.test.mjs, which runs on macOS and Linux.
import test from "node:test";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";

const root = resolve(import.meta.dirname, "../..");
const frontends = ["copy-frontend-wailsv3", "copy-frontend-tauriv2", "copy-frontend-mygo", "copy-frontend-gpuikit"];

// The dry run of `target` for `system`: SYSTEM selects the commands of a system on any host.
function dryRun(system, target, ...skipped) {
  const options = ["build-native", ...skipped].flatMap((name) => ["-o", name]);
  const result = spawnSync("make", ["-n", ...options, `SYSTEM=${system}`, target], { cwd: root, encoding: "utf8", timeout: 20000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, `${system} ${target}:\n${result.stderr}`);
  return result.stdout;
}

test("the debug check builds the native test library that the compiled tests link", { timeout: 60000 }, () => {
  // On macOS the Go host tests also load the callback fixtures, which exist only for macOS.
  assert.match(dryRun("Darwin", "check-host-debug", ...frontends), /build-host-test build-host-callback-abi build-host-callback-worker$/m);
  assert.match(dryRun("Linux", "check-host-debug", ...frontends), /^(?:\S*\/)?make -C packages\/native \S+ build-host-test$/m);
});
