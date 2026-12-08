import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import test from "node:test";

import { processRuns } from "../process-group.mjs";

// The case of a zombie, which only macOS and Linux have, is in process-cases.mjs.

test("a running process runs and an absent process does not", { timeout: 20000 }, async (t) => {
  const holder = spawn(process.execPath, ["-e", "setTimeout(() => {}, 60000);"], { stdio: "ignore" });
  t.after(() => holder.kill("SIGKILL"));
  await once(holder, "spawn");
  assert.equal(processRuns(holder.pid), true);
  holder.kill("SIGKILL");
  await once(holder, "exit");
  assert.equal(processRuns(holder.pid), false);
});
