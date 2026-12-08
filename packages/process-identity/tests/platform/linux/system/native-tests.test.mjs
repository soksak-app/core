// The native tests of the package on Linux, which the test target of the Makefile names for the system that runs it: the process identity test
// (make/platform/linux/linux.mk). The package builds and tests nothing on Windows (make/platform/windows/windows.mk).
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

const packageRoot = fileURLToPath(new URL("../../../../", import.meta.url));

test("the native test target of Linux passes", { timeout: 240_000 }, () => new Promise((resolve, reject) => {
  const child = spawn("make", ["test"], { cwd: packageRoot, stdio: "inherit" });
  child.once("error", reject);
  child.once("exit", (code, signal) => (code === 0 ? resolve() : reject(new Error(`make test exited ${code ?? signal}`))));
}));
