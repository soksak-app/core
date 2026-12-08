// The case of the test runner (scripts/test-runner.mjs) that needs a child that outlives its parent, which only macOS and Linux have:
// Node on Windows puts each child that it starts without detached into a job of its own that ends the child when Node exits, so there no
// child of a test process outlives it. Its folder declares it for macOS and Linux (docs/spec/verification.md#process-groups).
import assert from "node:assert/strict";
import test from "node:test";
import { runTests } from "../../../test-runner.mjs";

test("a process that outlives its test process is ended at that exit, and the failure names it", async () => {
  // The child inherits the output pipes, so the output closes only when the child ends. The child is unreferenced, so the test process
  // exits with 0 while the child runs.
  const source = `const child = require("node:child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "inherit" }); child.unref(); console.log("left");`;
  const { results } = await runTests({
    tests: [{ name: "outlives", command: process.execPath, args: ["-e", source], timeoutMs: 20000 }],
    write: () => {}, heartbeatMs: 50, concurrency: 1, defaultTimeoutMs: 20000,
  });
  const result = results.get("outlives");
  assert.equal(result.status, "fail", result.detail);
  // A runner that waited for the end of the output instead of the exit would end the test at its limit, as a timeout.
  assert.match(result.detail, /^left running after exit: pid \d+ /, result.detail);
});
