// The process table of the platform (docs/spec/verification.md#process-table): real processes that the test starts and ends.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { processes, workingDirectory } from "../platform/platform.mjs";

// The cases of a table that only macOS and Linux have, a zombie and command lines longer than Windows takes, are in process-cases.mjs.

test("the resident size, the CPU time, the executable and the working directory of this process are read", { timeout: 20000 }, () => {
  const own = processes({ residentKb: true, cpuSeconds: true, executable: true }).find((row) => row.pid === process.pid);
  assert.ok(own.residentKb > 1024, `resident ${own.residentKb} KB`);
  assert.ok(own.cpuSeconds > 0 && own.cpuSeconds < process.cpuUsage().user / 1e6 + process.cpuUsage().system / 1e6 + 1, `cpu ${own.cpuSeconds} s`);
  assert.equal(own.executable, process.execPath);
  assert.equal(workingDirectory(process.pid), process.cwd());
  const ended = spawnSync("/usr/bin/true");
  assert.equal(workingDirectory(ended.pid), null);
});

