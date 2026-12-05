import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const packageRoot = fileURLToPath(new URL("../", import.meta.url));

function runNativeTarget(target) {
  return new Promise((resolve, reject) => {
    const child = spawn("make", [target], { cwd: packageRoot, stdio: "inherit" });
    child.once("error", reject);
    child.once("exit", (code, signal) => {
      if (code === 0) {
        resolve();
      } else {
        reject(new Error(`make ${target} exited ${code ?? signal}`));
      }
    });
  });
}

// The test target of the Makefile names the tests of the system that runs it: the process identity test on each system, and the
// packed-package relocation test on macOS only, because the package declares os darwin and its release file holds the macOS build.
test("the native test target of the system that runs it passes", { timeout: 240_000 }, () =>
  runNativeTarget("test"));

// pnpm runs the prepare of every workspace project on every system, so the prepare itself honors the os field of package.json.
test("the prepare of the package builds nothing on a system other than Darwin and states the declared os", { timeout: 10_000 }, () => {
  const folder = mkdtempSync(join(tmpdir(), "process-identity-prepare-"));
  try {
    const output = execFileSync("make", ["build-on-darwin", "SYSTEM=Linux", `BUILD=${join(folder, "build")}`, `LIBDIR=${join(folder, "lib")}`],
      { cwd: packageRoot, encoding: "utf8" });
    assert.equal(output, "process-identity: package.json declares os darwin, so prepare builds nothing on Linux\n");
    assert.deepEqual(readdirSync(folder), []);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
