import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { urlPath } from "../url-path.mjs";

test("default callback outputs include the independent shared-host fixture and explicit outputs remain isolated", async () => {
  const { hostCallbackOutputPaths } = await import("../check-host-callbacks.mjs");
  const defaults = hostCallbackOutputPaths();
  for (const [key, path] of Object.entries({
    output: "packages/host/wailsv3/src/platform/darwin/bindings/callback_bindings.go",
    puregoOutput: "packages/host/mygo/src/platform/darwin/nativecallback/callback_bindings.go",
    typesOutput: "packages/host/go/src/platform/darwin/abi/callback_types.go",
    handlersOutput: "packages/host/go/src/platform/darwin/callback_handlers.go",
    fixtureOutput: "packages/host/go/tests/platform/darwin/standalone/bindings/callback_bindings.go",
    fixturePuregoOutput: "packages/host/go/tests/platform/darwin/standalone/nativecallback/callback_bindings.go",
  })) {
    assert.equal(resolve(defaults[key]), resolve(urlPath(new URL(`../../${path}`, import.meta.url))));
  }
  const isolated = join(tmpdir(), "fixture_callbacks.go");
  assert.deepEqual(hostCallbackOutputPaths({ output: isolated }), {
    output: isolated, puregoOutput: undefined, typesOutput: undefined, handlersOutput: undefined, fixtureOutput: undefined, fixturePuregoOutput: undefined,
  });
});

test("the Go binding checks run with the macOS builds that compile Go, and no Linux build and no native library build runs them", { timeout: 60000 }, () => {
  // The CI native job and the Tauri release job install no Go, so a gofmt that their build runs fails them. The two checks compare
  // the generated darwin bindings with the darwin headers, so they belong to the builds of macOS; the Linux Go bindings are written
  // by hand through purego and are judged by the tests of the Linux module. SYSTEM selects the commands of a system on any host.
  const goTargets = ["build-wailsv3", "build-wailsv3-release", "test-wailsv3", "build-mygo", "build-mygo-release", "test-mygo", "test-hosts", "test-native"];
  const checks = (system, target) => {
    const result = spawnSync("make", ["-n", "--no-print-directory", `SYSTEM=${system}`, target], { cwd: urlPath(new URL("../..", import.meta.url)), encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return ["check-host-callbacks.mjs", "check-host-api.mjs"].filter((script) => result.stdout.includes(`scripts/${script}`));
  };
  for (const system of ["Darwin", "Linux"]) {
    for (const target of ["build-native", "build-tauriv2", "build-tauriv2-release", "test-tauriv2", "check-release-tauriv2"]) {
      assert.deepEqual(checks(system, target), [], `${target} runs a Go binding check on ${system}`);
    }
  }
  for (const target of goTargets) {
    assert.deepEqual(checks("Darwin", target), ["check-host-callbacks.mjs", "check-host-api.mjs"], `${target} omits a Go binding check on Darwin`);
    assert.deepEqual(checks("Linux", target), [], `${target} runs a check of the darwin bindings on Linux`);
  }
});
