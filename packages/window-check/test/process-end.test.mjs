// The end of a process that is not a child of the caller is the exit event that `sok process wait` reports (process-end.mjs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { fileURLToPath } from "node:url";
import { builtSok } from "@soksak/client/testing/sok-build";
import { untilProcessEnd } from "../process-end.mjs";

// A process that runs until its standard input ends.
async function waitingProcess(t) {
  const child = spawn(process.execPath, [fileURLToPath(new URL("../fixtures/wait-stdin.mjs", import.meta.url))], { stdio: ["pipe", "ignore", "ignore"] });
  t.after(() => child.kill("SIGKILL"));
  await once(child, "spawn");
  return child;
}

test("the wait ends when the process ends, by the exit event that sok reports", { timeout: 60000 }, async (t) => {
  const sok = builtSok();
  const child = await waitingProcess(t);
  let ended = false;
  const waiting = untilProcessEnd({ sok, pid: child.pid, limitMs: 60000 }).then(() => { ended = true; });
  // sok waits while the process runs: the end of a request through sok that runs after the wait started is no proof, so the test
  // ends the process and judges that the wait ended after that end.
  const exited = once(child, "exit");
  child.stdin.end();
  await exited;
  await waiting;
  assert.equal(ended, true);
});

test("a process that has already ended ends the wait at once", { timeout: 60000 }, async () => {
  // Without a standard input the waiting process ends at once.
  const child = spawn(process.execPath, [fileURLToPath(new URL("../fixtures/wait-stdin.mjs", import.meta.url))], { stdio: "ignore" });
  await once(child, "exit");
  await untilProcessEnd({ sok: builtSok(), pid: child.pid, limitMs: 60000 });
});

test("a process that does not end within the limit fails the wait with ELIMIT and ends the wait of sok", { timeout: 60000 }, async (t) => {
  const child = await waitingProcess(t);
  await assert.rejects(untilProcessEnd({ sok: builtSok(), pid: child.pid, limitMs: 300 }),
    (error) => error.code === "ELIMIT" && error.message === `process ${child.pid} did not end in 0.3s`);
  assert.equal(child.exitCode, null, "the limit of the wait ended the process");
});

test("the wait refuses a missing sok and an invalid pid or limit", async () => {
  await assert.rejects(untilProcessEnd({ sok: "", pid: 1, limitMs: 1 }), /no sok/);
  await assert.rejects(untilProcessEnd({ sok: "sok", pid: 0, limitMs: 1 }), /not a process ID/);
  await assert.rejects(untilProcessEnd({ sok: "sok", pid: 1, limitMs: 0 }), /limit/);
});
