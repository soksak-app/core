import assert from "node:assert/strict";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, watch, writeFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn, spawnSync } from "node:child_process";
import test from "node:test";

import { EVENT_PREFIX } from "../test-event-reporter.mjs";
import { processes, usageFields } from "@soksak/window-check/platform/platform.mjs";
import { groupKind, groupStartOptions, joinGroup, killGroup, processRuns, processTable, stopGroup } from "@soksak/window-check/process-group.mjs";
import { processFolderRoot } from "../platform/platform.js";
import { pathInside } from "../temporary-folder.mjs";
import { eventWatchdog, runTests } from "../test-runner.mjs";
import { unlockFolder } from "./fixtures/platform/read-only-folder.mjs";

// The program of the test process whose temporary folder holds a read-only folder that the runner cannot remove.
const LOCKED_TEMPORARY = fileURLToPath(new URL("./fixtures/test-runner/locked-temporary.mjs", import.meta.url));
const node = (name, source, extra = {}) => ({ name, command: process.execPath, args: ["-e", source], timeoutMs: 5000, ...extra });
const sleeping = (ms) => `setTimeout(() => {}, ${ms})`;

async function run(tests, options = {}) {
  const lines = [];
  const outcome = await runTests({ tests, write: (line) => lines.push(line), heartbeatMs: 50, ...options });
  return { ...outcome, lines };
}

test("each test reports its start, its end and its elapsed time, and a failure carries its output", async () => {
  const { results, lines } = await run([
    node("a::passes", "process.exit(0)"),
    node("a::fails", "console.log('the detail'); process.exit(3)"),
  ], { concurrency: 1 });
  assert.equal(results.get("a::passes").status, "pass");
  assert.equal(results.get("a::fails").status, "fail");
  assert.match(lines.find((line) => line.startsWith("RUN  a::passes")), /^RUN  a::passes \(1 running, limit 5\.000s\)$/);
  assert.match(lines.find((line) => line.startsWith("PASS a::passes")), /^PASS a::passes \d+\.\d{3}s$/);
  assert.match(lines.find((line) => line.startsWith("FAIL a::fails")), /^FAIL a::fails \d+\.\d{3}s exit 3$/);
  assert.ok(lines.includes("  the detail"), `the output of the failed test is missing: ${JSON.stringify(lines)}`);
});

test("a test over its own limit is killed and reported as a timeout without holding the others", async () => {
  const { results, lines } = await run([
    node("slow", sleeping(60000), { timeoutMs: 300 }),
    node("quick", "process.exit(0)"),
  ], { concurrency: 2 });
  assert.equal(results.get("slow").status, "timeout");
  assert.equal(results.get("quick").status, "pass");
  // The quick test starts while the hanging test is in flight; the running count of its RUN line shows it.
  assert.match(lines.find((line) => line.startsWith("RUN  quick")), /^RUN  quick \(2 running, limit 5\.000s\)$/);
  assert.match(lines.find((line) => line.startsWith("TIME slow")), /^TIME slow \d+\.\d{3}s exceeded 0\.300s and was killed$/);
});

test("the pool runs at most `concurrency` tests at once and runs them in parallel", async () => {
  const tests = ["a", "b", "c", "d"].map((name) => node(name, sleeping(300)));
  const { lines } = await run(tests, { concurrency: 2 });
  const running = lines.filter((line) => line.startsWith("RUN  ")).map((line) => Number(/\((\d+) running/.exec(line)[1]));
  // The running counts of the RUN lines show the overlap; elapsed time depends on the machine load.
  assert.equal(Math.max(...running), 2);
});

test("a heartbeat names the tests in flight with their running time", async () => {
  // The heartbeat timer is due at 50 ms and the limit timer at 1000 ms; timers of one loop run in the order they are due, so the heartbeat comes first.
  const { lines } = await run([node("long", sleeping(60000), { timeoutMs: 1000 })], { concurrency: 1 });
  const beat = lines.find((line) => line.startsWith("RUNNING 1 test"));
  assert.ok(beat, `no heartbeat: ${JSON.stringify(lines)}`);
  assert.match(beat, /long \d+\.\d{3}s/);
});

test("a test without a runner limit that runs past the heartbeat is named by a RUNNING line until it exits", async () => {
  // A listing has no runner limit (scripts/test-discovery.mjs), so only the heartbeat shows that it still waits.
  const { results, lines } = await run([node("listing", sleeping(400), { timeoutMs: undefined })], { concurrency: 1 });
  const beat = lines.find((line) => line.startsWith("RUNNING 1 test"));
  assert.ok(beat, `no heartbeat: ${JSON.stringify(lines)}`);
  assert.match(beat, /: listing \d+\.\d{3}s$/, beat);
  assert.equal(results.get("listing").status, "pass", results.get("listing").detail);
});

test("the summary counts the results and lists the slowest tests, slowest first", async () => {
  const { lines, slowest, results } = await run([
    node("fast", sleeping(10)), node("middle", sleeping(150)), node("slowest", sleeping(300)),
  ], { concurrency: 3, slowCount: 2 });
  // The order follows the measured elapsed times of the results, which depend on the machine load.
  const measured = [...results].sort(([, a], [, b]) => b.elapsedMs - a.elapsedMs).slice(0, 2).map(([name]) => name);
  assert.deepEqual(slowest.map((item) => item.name), measured);
  assert.ok(slowest[0].elapsedMs >= slowest[1].elapsedMs, JSON.stringify(slowest));
  assert.match(lines.at(-1), /^TOTAL 3 tests: 3 pass, 0 fail, 0 timeout in \d+\.\d{3}s$/);
  assert.ok(lines.some((line) => line.startsWith("SLOWEST ")));
});

test("a limit above ten minutes, a limit that is not an integer and an empty list are refused", async () => {
  await assert.rejects(runTests({ tests: [node("x", "0", { timeoutMs: 600001 })], concurrency: 1, write() {} }), /600000/);
  await assert.rejects(runTests({ tests: [node("x", "0", { timeoutMs: 1.5 })], concurrency: 1, write() {} }), /x: timeoutMs must be an integer/);
  await assert.rejects(runTests({ tests: [], concurrency: 1, write() {} }), /no tests/);
});

test("a run with a folder gives each test its identifier, stores the output of every test and writes a manifest", async (t) => {
  const { mkdtempSync, readFileSync, readdirSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const folder = mkdtempSync(join(tmpdir(), "run-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const { results } = await run([
    node("a/passes.test.mjs", "console.log('seen ' + process.env.SOKSAK_RUN_ID + ' in ' + process.env.SOKSAK_RUN_FOLDER)"),
    node("a/fails.test.mjs", "console.error('the detail'); process.exit(3)"),
  ], { concurrency: 1, run: { id: "20261011T000000-1", folder } });
  assert.equal(results.get("a/passes.test.mjs").status, "pass");
  assert.match(results.get("a/passes.test.mjs").output, new RegExp(`seen 20261011T000000-1 in ${folder.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`));
  const manifest = JSON.parse(readFileSync(join(folder, "manifest.json"), "utf8"));
  assert.equal(manifest.schema, 1);
  assert.equal(manifest.run, "20261011T000000-1");
  assert.ok(Number.isInteger(manifest.finished_us) && manifest.finished_us >= manifest.started_us, JSON.stringify(manifest));
  assert.deepEqual(manifest.tests.map((item) => [item.name, item.status]), [["a/passes.test.mjs", "pass"], ["a/fails.test.mjs", "fail"]]);
  for (const item of manifest.tests) {
    assert.ok(item.ended_us >= item.started_us && item.started_us >= manifest.started_us, JSON.stringify(item));
    assert.ok(readdirSync(folder).includes(item.output), `${item.output} is not stored`);
  }
  assert.equal(readFileSync(join(folder, manifest.tests[0].output), "utf8"), `seen 20261011T000000-1 in ${folder}\n`);
  assert.match(readFileSync(join(folder, manifest.tests[1].output), "utf8"), /^the detail\n$/);
});

test("a manifest names a test that is still running, so a run that stops leaves the test it stopped in", async (t) => {
  const { mkdtempSync, readFileSync, existsSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const folder = mkdtempSync(join(tmpdir(), "run-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const lines = [];
  let during = null;
  // A heartbeat line names the test in flight, and the runner saves the manifest before it starts the test, so the manifest is read at the first heartbeat.
  const pending = runTests({
    tests: [node("slow", sleeping(60000), { timeoutMs: 1500 })], concurrency: 1,
    write: (line) => {
      lines.push(line);
      if (during === null && line.startsWith("RUNNING 1 test")) {
        assert.ok(existsSync(join(folder, "manifest.json")), "the run wrote no manifest while its test was running");
        during = JSON.parse(readFileSync(join(folder, "manifest.json"), "utf8"));
      }
    },
    heartbeatMs: 50, run: { id: "r-1", folder },
  });
  await pending;
  assert.ok(during, `no heartbeat while the test was running: ${JSON.stringify(lines)}`);
  assert.deepEqual(during.tests.map((item) => [item.name, item.status]), [["slow", "running"]]);
  assert.equal(during.finished_us, null);
  assert.equal(JSON.parse(readFileSync(join(folder, "manifest.json"), "utf8")).tests[0].status, "timeout");
});

// A fixture test file of node --test in a temporary folder. The file runs under the environment of this test run without NODE_TEST_CONTEXT,
// which would make node --test skip it (the same variable that node-tests.test.mjs removes).
async function nodeTestFile(source) {
  const { mkdtempSync, writeFileSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const folder = mkdtempSync(join(tmpdir(), "runner-handle-"));
  const file = join(folder, "handle.test.mjs");
  writeFileSync(file, source);
  return { folder, file };
}

test("a test file that leaves a timer open after its tests pass is ended at its limit, and the timeout names the process that remains", async () => {
  const { rmSync } = await import("node:fs");
  const { file, folder } = await nodeTestFile('import test from "node:test";\ntest("passes", () => {});\nsetInterval(() => {}, 1000);\n');
  try {
    const { results } = await run([
      // The test file runs without the context of this test run; spawn leaves out a variable whose value is undefined.
      { name: "handle", command: process.execPath, args: ["--test", file], env: { NODE_TEST_CONTEXT: undefined }, timeoutMs: 4000 },
    ], { concurrency: 1, defaultTimeoutMs: 4000 });
    const result = results.get("handle");
    assert.equal(result.status, "timeout", result.output);
    assert.match(result.detail, /^exceeded 4\.000s and was killed; left running: pid \d+ .*handle\.test\.mjs$/, result.detail);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

/**
 * Ends the group whose leader wrote its pid to pidFile through killGroup, which treats the EPERM refusal of a group that holds only zombies
 * as an ended group; a file that was never written means the group never started.
 */
function endRecordedGroup(pidFile, send) {
  let pgid;
  try { pgid = Number(readFileSync(pidFile, "utf8")); } catch (error) { if (error.code === "ENOENT") return; throw error; }
  killGroup(pgid, send);
}

test("the cleanup of a recorded group ends a group that macOS refuses with EPERM because only zombies remain", { timeout: 5000 }, (t) => {
  const folder = mkdtempSync(join(tmpdir(), "runner-recorded-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const pidFile = join(folder, "pid");
  // A group id that no process uses, so the process table lists no running member of it.
  copyFileSync(fileURLToPath(new URL("./fixtures/test-runner/unused-group-id", import.meta.url)), pidFile);
  const refuse = () => { throw Object.assign(new Error("kill EPERM"), { code: "EPERM" }); };
  assert.doesNotThrow(() => endRecordedGroup(pidFile, refuse));
});

test("a group at its limit is ended and its leftovers named while other processes carry long commands", { timeout: 20000 }, async (t) => {
  // Three processes outside the group of the test carry commands of 30 KB each, as five arguments of 6 KB; the names of the leftovers
  // come only from the members of the group. The size is one that every system starts: Windows limits a command line to 32767
  // characters. A command larger than the read buffer of the process table is the case of
  // packages/window-check/test/processes.test.mjs, which owns the read of the table. The cleanup ends the three and the group of the
  // test process, which a runner that stops the group and fails to read the table leaves stopped. Each of the three writes a line when it
  // runs, and the run starts after the three lines, so the commands are in the table when the test process starts.
  const argument = "x".repeat(6 * 1024);
  const folder = mkdtempSync(join(tmpdir(), "runner-large-"));
  const pidFile = join(folder, "pid");
  const large = Array.from({ length: 3 }, () => spawn(process.execPath, ["-e", "process.stdout.write('running\\n'); setInterval(() => {}, 1000)", ...Array.from({ length: 5 }, () => argument)], { stdio: ["ignore", "pipe", "ignore"] }));
  t.after(() => {
    for (const child of large) child.kill("SIGKILL");
    endRecordedGroup(pidFile);
    rmSync(folder, { recursive: true, force: true });
  });
  await Promise.all(large.map((child) => new Promise((resolve, reject) => {
    child.stdout.once("data", resolve);
    child.once("error", reject);
    child.once("exit", (code, signal) => reject(new Error(`a process with large arguments ended before it ran: ${code ?? signal}`)));
  })));
  const source = `require("node:fs").writeFileSync(${JSON.stringify(pidFile)}, String(process.pid)); require("node:child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" }); setInterval(() => {}, 1000);`;
  const { results } = await run([{ ...node("large", source), timeoutMs: 2000 }], { concurrency: 1 });
  const result = results.get("large");
  assert.equal(result.status, "timeout", result.detail);
  assert.match(result.detail, /^exceeded 2\.000s and was killed; left running: pid \d+ .*setInterval/, result.detail);
});

test("a group at its limit is ended with the descendants that run in a group of their own, and the timeout names them", { timeout: 20000 }, async (t) => {
  // The test process starts a child in a new process group, as `runTests` does for each test it runs, and then waits. Ending the group of
  // the test process alone would leave that child with parent 1.
  const folder = mkdtempSync(join(tmpdir(), "runner-escaped-"));
  const pidFile = join(folder, "pid");
  t.after(() => {
    endRecordedGroup(pidFile);
    rmSync(folder, { recursive: true, force: true });
  });
  const source = `const child = require("node:child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)", "escaped"], { detached: true, stdio: "ignore" }); require("node:fs").writeFileSync(${JSON.stringify(pidFile)}, String(child.pid)); setInterval(() => {}, 1000);`;
  const { results } = await run([{ ...node("escapes", source), timeoutMs: 2000 }], { concurrency: 1 });
  const result = results.get("escapes");
  assert.equal(result.status, "timeout", result.detail);
  const escaped = readFileSync(pidFile, "utf8");
  assert.match(result.detail, new RegExp(`^exceeded 2\\.000s and was killed; left running: .*pid ${escaped} .*escaped`), result.detail);
});

test("a process outside the group that the process table lists as a child of the test process is ended with the group only in a process group", { timeout: 20000 }, async (t) => {
  // The table that the runner reads names a process of this test as a child of the test process, outside its group. In a process group
  // that process left the group, and the runner ends and names it. A job object holds every descendant of its members, and Windows keeps
  // the parent pid of a process after that parent ended and gives the pid to a new process, so there such a process is no descendant of
  // the test, and the runner neither stops nor ends it (docs/spec/verification.md#process-groups).
  const folder = mkdtempSync(join(tmpdir(), "runner-outsider-"));
  const pidFile = join(folder, "pid");
  const outsider = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)", "outsider"], { stdio: "ignore" });
  const outsiderEnd = new Promise((resolve) => outsider.once("exit", (code, signal) => resolve(signal ?? code)));
  t.after(() => {
    outsider.kill("SIGKILL");
    endRecordedGroup(pidFile);
    rmSync(folder, { recursive: true, force: true });
  });
  const readTable = () => {
    const leader = Number(readFileSync(pidFile, "utf8"));
    return processTable().map((row) => (row.pid === outsider.pid ? { ...row, ppid: leader } : row));
  };
  const source = `require("node:fs").writeFileSync(${JSON.stringify(pidFile)}, String(process.pid)); setInterval(() => {}, 1000);`;
  const { results } = await run([{ ...node("outsider", source), timeoutMs: 2000 }], { concurrency: 1, processTable: readTable });
  const result = results.get("outsider");
  assert.equal(result.status, "timeout", result.detail);
  if (groupKind() === "job object") {
    assert.equal(result.detail, "exceeded 2.000s and was killed");
    assert.ok(processRuns(outsider.pid), "the runner ended a process outside the job of the test");
  } else {
    assert.match(result.detail, new RegExp(`^exceeded 2\\.000s and was killed; left running: pid ${outsider.pid} .*outsider`), result.detail);
    assert.equal(await outsiderEnd, "SIGKILL");
  }
});

// Node on Windows puts each child that it starts without detached into a job of its own that ends the child when Node exits, so there no
// child of a test process outlives it; the run reports the case as skipped with this reason.
const ONLY_NODE_CHILD = groupKind() === "job object"
  && "Node on Windows ends each child that it started without detached when it exits, so no child outlives its test process";

test("a process that outlives its test process is ended at that exit, and the failure names it", { skip: ONLY_NODE_CHILD }, async () => {
  // The child inherits the output pipes, so the output closes only when the child ends. The child is unreferenced, so the test process
  // exits with 0 while the child runs.
  const source = `const child = require("node:child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "inherit" }); child.unref(); console.log("left");`;
  const { results } = await run([
    { name: "outlives", command: process.execPath, args: ["-e", source], timeoutMs: 20000 },
  ], { concurrency: 1, defaultTimeoutMs: 20000 });
  const result = results.get("outlives");
  assert.equal(result.status, "fail", result.detail);
  // A runner that waited for the end of the output instead of the exit would end the test at its limit, as a timeout.
  assert.match(result.detail, /^left running after exit: pid \d+ /, result.detail);
});

test("a process named VCTIP.EXE that outlives its test process is ended with the group and is no leftover, and a process of another name is one", { timeout: 60000 }, async (t) => {
  // The MSVC linker starts its telemetry process VCTIP.EXE for the whole session of the user, and a link of a test can start it in the
  // group (docs/spec/verification.md#process-groups). Copies of the Node of the run, named VCTIP.EXE and linger.exe, stand for it and for
  // a process that the test left. Each test process starts its copy and exits while the copy runs: Node on Windows ends at its exit each
  // child that it started without detached, so there the copy starts detached, which keeps it in the job of the group; in a process group
  // a detached child would leave the group, so there it starts without detached.
  const folder = mkdtempSync(join(tmpdir(), "runner-telemetry-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const detached = groupKind() === "job object";
  const outliving = (name) => {
    const copy = join(folder, name);
    copyFileSync(process.execPath, copy);
    const pidFile = join(folder, `${name}.pid`);
    const source = `const child = require("node:child_process").spawn(${JSON.stringify(copy)}, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore", detached: ${detached} });
      require("node:fs").writeFileSync(${JSON.stringify(pidFile)}, String(child.pid)); child.unref();`;
    return { item: { name, command: process.execPath, args: ["-e", source], timeoutMs: 20000 }, pidFile };
  };
  const telemetry = outliving("VCTIP.EXE");
  const other = outliving("linger.exe");
  const { results, lines } = await run([telemetry.item, other.item], { concurrency: 1, defaultTimeoutMs: 20000 });
  const telemetryPid = Number(readFileSync(telemetry.pidFile, "utf8"));
  const otherPid = Number(readFileSync(other.pidFile, "utf8"));
  assert.equal(results.get("VCTIP.EXE").status, "pass", results.get("VCTIP.EXE").detail);
  assert.ok(!processRuns(telemetryPid), "the runner left VCTIP.EXE running");
  const kill = lines.find((line) => line.startsWith("KILL VCTIP.EXE "));
  assert.match(kill ?? "", new RegExp(`; it ends the test process \\d+; pid ${telemetryPid} .*VCTIP\\.EXE.* \\(the telemetry process of the MSVC linker, no leftover\\)$`), JSON.stringify(lines));
  assert.equal(results.get("linger.exe").status, "fail", results.get("linger.exe").detail);
  assert.match(results.get("linger.exe").detail, new RegExp(`^left running after exit: pid ${otherPid} `), results.get("linger.exe").detail);
  assert.ok(!processRuns(otherPid), "the runner left linger.exe running");
});

test("a test that writes its stacks at its own limit is a timeout whose output keeps the stacks, and it receives no signal", async () => {
  // The process ends itself at its limit with its stacks, as a Go test binary with -test.timeout does; its limit starts with the process,
  // after the runner's. A signal from the runner during that write ends a Go runtime with no stacks, so the process records any signal.
  const source = `process.on("SIGQUIT", () => console.log("signalled")); process.on("SIGTERM", () => console.log("signalled"));
    setTimeout(() => { console.log("goroutine 1 [the stacks]"); process.exit(2); }, 1000); console.log("waiting"); ${sleeping(60000)}`;
  const { results, lines } = await run([node("hangs", source, { timeoutMs: 1000, stacksAtLimit: true })], { concurrency: 1 });
  const result = results.get("hangs");
  assert.equal(result.status, "timeout", result.detail);
  assert.match(result.output, /^goroutine 1 \[the stacks\]$/m, result.output);
  assert.doesNotMatch(result.output, /signalled/, result.output);
  assert.match(lines.find((line) => line.startsWith("TIME hangs")), /^TIME hangs \d+\.\d{3}s exceeded 1\.000s and ended itself with its stacks$/);
});

test("a test that writes its stacks at its own limit and fails before that limit is a failure", async () => {
  const source = `setTimeout(() => process.exit(1), 100); ${sleeping(60000)}`;
  const { results } = await run([node("fails", source, { timeoutMs: 1000, stacksAtLimit: true })], { concurrency: 1 });
  const result = results.get("fails");
  assert.equal(result.status, "fail", result.detail);
  assert.equal(result.detail, "exit 1");
});

test("a test that does not end itself at its own limit is ended at the stack limit after it", async () => {
  const source = `process.on("SIGQUIT", () => console.log("signalled")); ${sleeping(60000)}`;
  const { results } = await run([node("ignores", source, { timeoutMs: 500, stacksAtLimit: true })], { concurrency: 1 });
  const result = results.get("ignores");
  assert.equal(result.status, "timeout", result.detail);
  assert.match(result.detail, /^exceeded 0\.500s and did not end itself with its stacks within 10\.000s; it was killed$/, result.detail);
  assert.doesNotMatch(result.output, /signalled/, result.output);
});

// Blocks the event loop of the runner from the start of a test that writes its process id to `marker` and exits until the test exited
// and `ms` passed, as a runner whose own process stalls, so the limit of the test passes while its exit waits for the runner. The loop of
// this process is the loop that is blocked, so no event can end the wait: it reads the marker and then the process table until the
// process no longer runs, and `ms` is the stall that the check sets as its input. On macOS and Linux the process stays a zombie until the
// runner reaps it; on Windows the table leaves out a process that ended, whose handle the runner holds until it takes the exit.
async function stalledRun(item, marker, ms) {
  const pending = run([item], { concurrency: 1 });
  const start = performance.now();
  let pid = "";
  while (pid === "") pid = existsSync(marker) ? readFileSync(marker, "utf8") : "";
  while (processRuns(Number(pid))) {}
  while (performance.now() - start < ms) {}
  return pending;
}

test("a test that exited while the runner stalled past its limit has its own result, not a timeout", async () => {
  const folder = mkdtempSync(join(tmpdir(), "runner-stall-"));
  try {
    const marker = join(folder, "exited");
    const source = `require("node:fs").writeFileSync(${JSON.stringify(marker)}, String(process.pid)); process.exit(0)`;
    const { results } = await stalledRun(node("exits", source, { timeoutMs: 300 }), marker, 1000);
    const result = results.get("exits");
    assert.equal(result.status, "pass", result.detail);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test that writes its stacks at its own limit and passed while the runner stalled past that limit is a pass", async () => {
  // A process that ends itself at its own limit ends with its stacks and a failure status, so a passing exit came before that limit,
  // whenever the runner sees it.
  const folder = mkdtempSync(join(tmpdir(), "runner-stall-"));
  try {
    const marker = join(folder, "exited");
    const source = `require("node:fs").writeFileSync(${JSON.stringify(marker)}, String(process.pid)); process.exit(0)`;
    const { results } = await stalledRun(node("passes", source, { timeoutMs: 300, stacksAtLimit: true }), marker, 1000);
    const result = results.get("passes");
    assert.equal(result.status, "pass", result.detail);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("stacksAtLimit needs a limit of the test", async () => {
  await assert.rejects(run([{ name: "unlimited", command: process.execPath, args: ["-e", ""], stacksAtLimit: true }], { concurrency: 1 }),
    /unlimited: stacksAtLimit must be true and needs timeoutMs/);
});

test("a test over its limit is stopped before the process table is read, and its elapsed time is taken at the stop", async () => {
  // The runner reads the process table at the limit through its declared option processTable. The test process writes a counter to a
  // file every 10 ms, and this reader records the counter and the time at which the read began, then the counter again after its
  // 5 second read, as a read under load can take. An unchanged counter over the read shows that the test process was stopped when the
  // table was read, and an elapsed time taken after the read would end after its start.
  const directory = mkdtempSync(join(tmpdir(), "soksak-runner-table-"));
  const counterFile = join(directory, "counter");
  const reads = [];
  const slowTable = () => {
    const at = performance.now();
    const first = readFileSync(counterFile, "utf8");
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5000);
    reads.push([at, first, readFileSync(counterFile, "utf8")]);
    return processTable();
  };
  try {
    const before = performance.now();
    const source = `const fs = require("node:fs"); let n = 0; fs.writeFileSync(${JSON.stringify(counterFile)}, "0"); setInterval(() => fs.writeFileSync(${JSON.stringify(counterFile)}, String(++n)), 10)`;
    const { results } = await run([node("slow", source, { timeoutMs: 2000 })], { concurrency: 1, processTable: slowTable });
    const result = results.get("slow");
    assert.equal(result.status, "timeout", result.detail);
    const [read, first, last] = reads[0];
    assert.equal(last, first, `the test process advanced its counter from ${first} to ${last} while the process table was read`);
    assert.ok(result.elapsedMs <= read - before,
      `the elapsed time ${result.elapsedMs} ms ends after the read of the process table, ${read - before} ms after the start`);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// A group signal that the system refuses with EPERM, as macOS does for a group whose members have ended and remain as zombies.
const refusedWithEperm = () => { const error = new Error("kill EPERM"); error.code = "EPERM"; throw error; };

test("a refused group signal with no running member ends without error", () => {
  // The leader has ended and no process of its group remains, so the group has no running member.
  const { pid } = spawnSync(process.execPath, ["-e", ""]);
  assert.doesNotThrow(() => stopGroup(pid, refusedWithEperm));
  assert.doesNotThrow(() => killGroup(pid, refusedWithEperm));
});

test("a refused group signal with a running member names it", async () => {
  const live = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { ...groupStartOptions(), stdio: "ignore" });
  joinGroup(live);
  try {
    assert.throws(() => stopGroup(live.pid, refusedWithEperm), (error) => error.code === "EPERM" && new RegExp(`pid ${live.pid} `).test(error.message), "the refused signal does not name the running member");
  } finally {
    killGroup(live.pid);
  }
});

test("a refused group signal whose only member is exiting ends without error", () => {
  // The member reader returns one member of the group in state ?NE, a process that is trying to exit (ps(1) flag E). The group signal
  // is refused with EPERM, and the member is no running member, so the signal ends without error.
  const pgid = 424242;
  const members = () => [{ pid: pgid + 1, pgid, state: "?NE" }];
  assert.doesNotThrow(() => stopGroup(pgid, refusedWithEperm, members));
  assert.doesNotThrow(() => killGroup(pgid, refusedWithEperm, members));
});

test("a test process that exits and leaves no process in its group is ended without a read of the process table", async (t) => {
  // The group of the test process holds no process after its exit, so there is nothing to stop, name or end, and a read of the table of
  // every process of the system would only add its time to each test.
  // The table reader is the declared option processTable of runTests; the reader counts each read and returns the real table.
  const reads = [];
  const { results } = await run([node("quick", "process.exit(0)")], { concurrency: 1,
    processTable: () => { reads.push("read"); return processTable(); } });
  assert.equal(results.get("quick").status, "pass", results.get("quick").detail);
  assert.deepEqual(reads, [], "the end of an empty group read the process table");
});

test("a test file whose tests each pass within their own limits is not ended by the runner, though the tests together take longer", async () => {
  // Each test takes 600 ms under its own limit of 5000 ms, so the file takes about 1.2 s in total. The item declares no limit of its own.
  const directory = mkdtempSync(join(tmpdir(), "runner-file-"));
  try {
    const file = join(directory, "pair.test.mjs");
    const body = "() => new Promise((resolve) => setTimeout(resolve, 600))";
    writeFileSync(file, `import test from "node:test";\ntest("first", { timeout: 5000 }, ${body});\ntest("second", { timeout: 5000 }, ${body});\n`);
    // Without NODE_TEST_CONTEXT of this test, which would make node --test skip the file with a warning and run no test; spawn leaves
    // out a variable whose value is undefined.
    const { results } = await run([{ name: "pair", command: process.execPath, args: ["--test", file], env: { NODE_TEST_CONTEXT: undefined } }], { concurrency: 1 });
    const result = results.get("pair");
    assert.equal(result.status, "pass", result.detail);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// The reporter that writes each test event of a node --test file to the runner (scripts/test-event-reporter.mjs).
const EVENT_REPORTER = new URL("../test-event-reporter.mjs", import.meta.url).href;
// The file runs without NODE_TEST_CONTEXT, which would make node --test skip it (the same variable as nodeTestFile).
const eventsOf = (file, extra = {}) => ({ name: "events", command: process.execPath, env: { NODE_TEST_CONTEXT: undefined },
  args: ["--test", `--test-reporter=${EVENT_REPORTER}`, "--test-reporter-destination=stderr", file], ...extra });
// The statement that writes a test event line as the reporter does. The line is written with writeSync, because a write to a pipe on
// macOS is asynchronous and a process that blocks after it would keep the line.
const eventLine = (type, name) => `require("node:fs").writeSync(2, ${JSON.stringify(`${EVENT_PREFIX}${JSON.stringify({ type, name })}\n`)});`;
// Resolves when the output file of a test in the folder of the run holds `text`. The runner handles the event of a line before it
// appends the line to the output file, so a change of the file is the event source of a handled event. The runner creates the file
// while `runTests` is called, so the file exists here. The watch is of the file, not of its folder: a folder is watched with FSEvents,
// which starts its stream on another thread and does not report a change made before the stream started. libuv watches a file with
// kqueue and registers it in the next poll, so an append by a callback of the current poll is not reported; the runner appends only in
// the output callbacks of a poll, so a check in the check phase after the current poll and the watch from the next poll see every append.
function untilOutput(path, text) {
  return new Promise((resolve, reject) => {
    const check = () => {
      try {
        if (readFileSync(path, "utf8").includes(text)) { watcher.close(); resolve(); }
      } catch (error) {
        if (error.code !== "ENOENT") { watcher.close(); reject(error); }
      }
    };
    const watcher = watch(path, check);
    check();
    setImmediate(check);
  });
}

// The watchdog decision is a function of the instants it receives; the shell tests below use real timers with limits that the event gaps
// of the child cannot reach under load.
test("the event watchdog passes its limit only when no event arrived for the limit since its arm", () => {
  // Armed at the start of the process at 0 ms with a limit of 300 ms: it has not passed at 299 ms and has passed at 300 ms.
  assert.deepEqual(eventWatchdog({ armedAt: 0, lastEvent: "none", limitMs: 300, at: 299 }), { passed: false, remainingMs: 1 });
  assert.deepEqual(eventWatchdog({ armedAt: 0, lastEvent: "none", limitMs: 300, at: 300 }),
    { passed: true, reason: "no test event for 300 ms, the largest limit of a test; last event: none" });
  // An event at 250 ms re-arms it: the limit passes at 550 ms, and the reason names that event.
  assert.deepEqual(eventWatchdog({ armedAt: 250, lastEvent: "test:pass quick first", limitMs: 300, at: 549 }), { passed: false, remainingMs: 1 });
  assert.deepEqual(eventWatchdog({ armedAt: 250, lastEvent: "test:pass quick first", limitMs: 300, at: 550 }),
    { passed: true, reason: "no test event for 300 ms, the largest limit of a test; last event: test:pass quick first" });
});

test("events 299 ms apart keep the watchdog of a 300 ms limit from passing at any of five events", () => {
  // Each event re-arms the watchdog at its instant, so the check at the next event finds 299 ms since the last arm.
  let armedAt = 0;
  for (const at of [299, 598, 897, 1196, 1495]) {
    assert.equal(eventWatchdog({ armedAt, lastEvent: "test:pass step", limitMs: 300, at }).passed, false, `at ${at} ms`);
    armedAt = at;
  }
});

test("a test file whose test events stop for the event limit is ended at that limit, and the failure names the last event", { timeout: 30000 }, async () => {
  // The process writes one event and then blocks its main thread for 30 s, as a test that blocks the event loop does. The limit of 3 s
  // is longer than the start of the process and the gap between its event and the stop, so only the stop reaches it.
  const folder = mkdtempSync(join(tmpdir(), "runner-events-"));
  const source = `${eventLine("test:pass", "quick first")} Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 30000);`;
  try {
    const outcome = run([{ name: "events", command: process.execPath, args: ["-e", source], eventLimitMs: 3000 }],
      { concurrency: 1, run: { id: "stop", folder: join(folder, "run") } });
    const result = (await outcome).results.get("events");
    assert.equal(result.status, "timeout", result.output);
    assert.equal(result.detail, "no test event for 3000 ms, the largest limit of a test; last event: test:pass quick first");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test file that does not exit after its tests ended fails at the exit limit with a sample of its processes", { timeout: 60000 }, async (t) => {
  // The test passes, and the exit listener then blocks the main thread for 30 s, as a process that waits in its shutdown does. The exit
  // limit of 1 s starts at the summary, and the event limit of 20 s stays above it, so a runner without the exit limit does not end it.
  const { file, folder } = await nodeTestFile([
    'import test from "node:test";',
    'test("passes", () => {});',
    'process.on("exit", () => { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 30000); });',
  ].join("\n") + "\n");
  const runFolder = join(folder, "run");
  // The stacks of the platform (scripts/platform/platform.js) are replaced by a record that names the process it was taken of.
  const sampled = [];
  const stacks = async (pid, path) => { sampled.push(pid); writeFileSync(path, `Call graph:\n    stacks of process ${pid}\n`); return path; };
  try {
    const outcome = run([eventsOf(file, { eventLimitMs: 20000, exitLimitMs: 1000 })], { concurrency: 1, run: { id: "exit", folder: runFolder }, stacks });
    // The exit limit starts at the summary event and ends the process after its real 1 s; the test waits on the result of the run.
    await untilOutput(join(runFolder, "001-events.log"), '"type":"test:summary"');
    const result = (await outcome).results.get("events");
    assert.equal(result.status, "fail", `${result.status}: ${result.detail}`);
    const match = /^the file process did not exit within 1\.000s after its tests ended; last event: test:summary; samples: ([^;]+)(?:; left running: .+)?$/.exec(result.detail);
    assert.ok(match, result.detail);
    for (const path of match[1].split(", ")) {
      assert.ok(path.startsWith(`${runFolder}${sep}`), `${path} is not in the folder of the run`);
      assert.match(readFileSync(path, "utf8"), /Call graph:/, `${path} holds no thread stacks`);
    }
    assert.ok(sampled.length > 0, "no process of the file was sampled");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test with samplesAtLimit leaves the stacks of its processes and of their services at its limit", { timeout: 60000 }, async (t) => {
  // The test process writes a line and then waits. The service of the platform (scripts/platform/platform.js) is replaced by a process
  // of this check outside the group of the test, as the system starts a web content process outside it. The reading of a flock(2) wait
  // is replaced too: the test process waits in flock for a file whose lock another process of this check holds, outside the group.
  const folder = mkdtempSync(join(tmpdir(), "runner-samples-"));
  const runFolder = join(folder, "run");
  const service = spawn(process.execPath, ["-e", sleeping(60000)], { stdio: "ignore" });
  const holder = spawn(process.execPath, ["-e", sleeping(60000)], { stdio: "ignore" });
  const sampled = [];
  const read = [];
  const stacks = async (pid, path) => { sampled.push(pid); writeFileSync(path, `Call graph:\n    stacks of process ${pid}\n`); return path; };
  const services = async (pid) => pid === service.pid || pid === holder.pid ? [] : [{ pid: service.pid, label: `service.of.${pid}` }];
  const locks = async (pid, path) => {
    read.push([pid, path]);
    return pid === service.pid || pid === holder.pid ? null : { file: "/locked/file", holder: { pid: holder.pid, command: "sleep" } };
  };
  try {
    // The limit of 2 s is the real timeout of the test; the test waits on the result, which the limit ends with its samples.
    const outcome = run([node("waits", `console.log("waiting"); ${sleeping(60000)}`, { timeoutMs: 2000, samplesAtLimit: true })],
      { concurrency: 1, run: { id: "samples", folder: runFolder }, stacks, services, locks });
    const result = (await outcome).results.get("waits");
    assert.equal(result.status, "timeout", `${result.status}: ${result.detail}`);
    const match = /^exceeded 2\.000s and was killed; samples: ([^;]+); services: pid (\d+) service\.of\.(\d+) state (\S+); locks: pid (\d+) waits in flock for \/locked\/file held by pid (\d+) sleep state (\S+)$/.exec(result.detail);
    assert.ok(match, result.detail);
    assert.equal(Number(match[2]), service.pid, result.detail);
    assert.equal(match[4], "running", result.detail);
    assert.equal(match[5], match[3], "the test process waits in flock");
    assert.equal(Number(match[6]), holder.pid, "the holder of the lock is named");
    assert.equal(match[7], "running", result.detail);
    const paths = match[1].split(", ");
    for (const path of paths) {
      assert.ok(path.startsWith(`${runFolder}${sep}`), `${path} is not in the folder of the run`);
      assert.match(readFileSync(path, "utf8"), /Call graph:/, `${path} holds no thread stacks`);
    }
    assert.deepEqual(sampled, [Number(match[3]), holder.pid, service.pid], "the test process, the holder of its lock and its service are sampled");
    assert.deepEqual(read, sampled.map((pid, index) => [pid, paths[index]]), "the flock wait of each process is read from its own sample");
    assert.match(paths[1], new RegExp(`\\.limit-${match[3]}-holder-${holder.pid}\\.sample\\.txt$`), "the sample of the holder names it");
  } finally {
    service.kill("SIGKILL");
    holder.kill("SIGKILL");
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test file whose test events keep arriving is not ended at the event limit, though it runs longer than the limit", { timeout: 30000 }, async () => {
  // The process writes an event every 50 ms, 70 events in all, so it runs about 3.5 s, longer than the limit of 3 s; no gap between two
  // events reaches the limit, so the watchdog does not pass.
  const folder = mkdtempSync(join(tmpdir(), "runner-events-"));
  const source = [
    'const { writeSync } = require("node:fs");',
    "let step = 0;",
    "const timer = setInterval(() => {",
    `  writeSync(2, ${JSON.stringify(EVENT_PREFIX)} + JSON.stringify({ type: "test:pass", name: "step " + (step + 1) }) + "\\n");`,
    "  if (++step === 70) clearInterval(timer);",
    "}, 50);",
  ].join("\n");
  try {
    const outcome = run([{ name: "events", command: process.execPath, args: ["-e", source], eventLimitMs: 3000 }],
      { concurrency: 1, run: { id: "arrive", folder: join(folder, "run") } });
    const result = (await outcome).results.get("events");
    assert.equal(result.status, "pass", result.detail);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

// A test process that ends while a test runs: node --test reports the results of the earlier tests and no result, error or
// cancellation for the running test, so its summary counts fewer tests than started. The ending is the system signal of the
// file process, as a crash of a native module of a check (SIGSEGV) ends it.
const endsMidTest = (ending) => [
  'import test from "node:test";',
  'test("passes first", () => {});',
  `test("ends the process", async () => { await new Promise((resolve) => setTimeout(resolve, 20)); ${ending}; await new Promise((resolve) => setTimeout(resolve, 2000)); });`,
  'test("queued after", () => {});',
].join("\n") + "\n";

test("a test file whose process is killed while a test runs fails with the test that has no result and the signal", async () => {
  const { file, folder } = await nodeTestFile(endsMidTest('process.kill(process.pid, "SIGKILL")'));
  try {
    const { results } = await run([eventsOf(file, { eventLimitMs: 60_000 })], { concurrency: 1 });
    const result = results.get("events");
    assert.equal(result.status, "fail", result.output);
    // Windows ends a process without a signal: process.kill with SIGKILL terminates it with the exit code 1.
    const end = groupKind() === "job object" ? "exit 1" : "signal SIGKILL";
    assert.equal(result.detail, `the test process ended by ${end} while a test ran; started without a result: ends the process; queued without a start: queued after`);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test file whose process exits with status 0 while a test runs fails with the test that has no result", async () => {
  const { file, folder } = await nodeTestFile(endsMidTest("process.exit(0)"));
  try {
    const { results } = await run([eventsOf(file, { eventLimitMs: 60_000 })], { concurrency: 1 });
    const result = results.get("events");
    assert.equal(result.status, "fail", result.output);
    assert.equal(result.detail, "the test process ended by exit 0 while a test ran; started without a result: ends the process; queued without a start: queued after");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test file of suites, subtests, skipped, todo and filtered tests that ends by itself has a result for every started test", async () => {
  const { file, folder } = await nodeTestFile([
    'import { describe, it, test } from "node:test";',
    'describe("suite", () => { it("inner", () => {}); it.skip("skipped inner", () => {}); });',
    'test("parent", async (t) => { await t.test("child", () => {}); await t.test("child", () => {}); });',
    'test.todo("todo", () => {});',
    'test("filtered out", () => { throw new Error("runs only without the name pattern"); });',
    'test("times out", { timeout: 50 }, () => new Promise((resolve) => setTimeout(resolve, 1000)));',
  ].join("\n") + "\n");
  try {
    const item = eventsOf(file, { eventLimitMs: 60_000 });
    item.args.splice(item.args.indexOf("--test") + 1, 0, "--test-name-pattern=^(?!filtered)");
    const { results } = await run([item], { concurrency: 1 });
    const result = results.get("events");
    // The test over its own limit fails the file through the status of node --test, and no started test lacks a result.
    assert.equal(result.status, "fail", result.output);
    assert.equal(result.detail, "exit 1", result.output);
    assert.ok(!result.output.includes("runs only without the name pattern"), result.output);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

// A process that reports its test events counts the tests that it ran from the summary of its file: node --test counts every started
// test, and a skipped test did not run. A name pattern that matches no test leaves a file that ran no test and exits with 0.
test("a test file that ran no test passes with `no test ran`, and a run in which no file ran a test fails with a line that says so", async () => {
  const { file, folder } = await nodeTestFile('import test from "node:test";\ntest("a quit with a browser tab", () => {});\n');
  try {
    const item = eventsOf(file, { eventLimitMs: 60_000 });
    item.args.splice(item.args.indexOf("--test") + 1, 0, '--test-name-pattern="a');
    const { results, passed, lines } = await run([item], { concurrency: 1 });
    const result = results.get("events");
    assert.equal(result.status, "pass", result.output);
    assert.equal(result.tests, 0, result.output);
    assert.match(lines.find((line) => line.startsWith("PASS events")), /^PASS events \d+\.\d{3}s no test ran$/);
    assert.match(lines.find((line) => line.startsWith("TOTAL ")), /^TOTAL 0 tests ran in 1 file: 1 pass, 0 fail, 0 timeout in \d+\.\d{3}s$/);
    assert.equal(lines.at(-1), "FAIL no test ran in the 1 file of the run");
    assert.equal(passed, false);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("the total counts the tests that the files ran, not the files, and a run passes when a file ran a test", async () => {
  const ran = await nodeTestFile([
    'import { describe, it, test } from "node:test";',
    'test("one", () => {});',
    'test("two", () => {});',
    'test.skip("skipped", () => {});',
    'describe("suite", () => { it("inner", () => {}); });',
  ].join("\n") + "\n");
  const none = await nodeTestFile('import test from "node:test";\n');
  try {
    const { results, passed, lines } = await run([
      eventsOf(ran.file, { name: "ran", eventLimitMs: 60_000 }), eventsOf(none.file, { name: "none", eventLimitMs: 60_000 }),
    ], { concurrency: 2 });
    assert.equal(results.get("ran").tests, 3, results.get("ran").output);
    assert.equal(results.get("none").tests, 0, results.get("none").output);
    assert.match(lines.find((line) => line.startsWith("PASS ran")), /^PASS ran \d+\.\d{3}s$/);
    assert.match(lines.find((line) => line.startsWith("PASS none")), /^PASS none \d+\.\d{3}s no test ran$/);
    assert.match(lines.at(-1), /^TOTAL 3 tests ran in 2 files: 2 pass, 0 fail, 0 timeout in \d+\.\d{3}s$/);
    assert.equal(passed, true);
  } finally {
    rmSync(ran.folder, { recursive: true, force: true });
    rmSync(none.folder, { recursive: true, force: true });
  }
});

test("a run of processes that do not report their test events counts the processes and passes when each passes", async () => {
  const { results, passed, lines } = await run([node("a", "process.exit(0)")], { concurrency: 1 });
  assert.equal(results.get("a").tests, undefined);
  assert.match(lines.at(-1), /^TOTAL 1 tests: 1 pass, 0 fail, 0 timeout in \d+\.\d{3}s$/);
  assert.equal(passed, true);
  assert.equal((await run([node("b", "process.exit(3)")], { concurrency: 1 })).passed, false);
});

test("a run in which some processes report their test events and others do not is refused", async () => {
  await assert.rejects(runTests({ tests: [node("plain", "0"), node("events", "0", { eventLimitMs: 1000 })], concurrency: 1, write() {} }),
    /^TypeError: events: every test of a run reports its test events \(eventLimitMs\) or none does$/);
});

test("a process whose output holds a process warning of node fails with the warning", async () => {
  const warning = "(node:123) MaxListenersExceededWarning: Possible EventEmitter memory leak detected. 11 end listeners added to [TestsStream].";
  const { results } = await run([node("warns::node", `console.error(${JSON.stringify(warning)})`)], { concurrency: 1 });
  assert.equal(results.get("warns::node").status, "fail", results.get("warns::node").detail);
  assert.equal(results.get("warns::node").detail,
    "node printed MaxListenersExceededWarning: Possible EventEmitter memory leak detected. 11 end listeners added to [TestsStream].");
});

test("a process whose output holds a linker warning of an object newer than the link fails with the object and both versions", async () => {
  const newer = "ld: warning: object file (/tmp/go-link-1/000029.o) was built for newer 'macOS' version (27.0) than being linked (14.4)";
  const duplicate = "ld: warning: ignoring duplicate libraries: '-lobjc'";
  const { results } = await run([
    node("links::newer", `console.error(${JSON.stringify(newer)})`),
    node("links::duplicate", `console.error(${JSON.stringify(duplicate)})`),
  ], { concurrency: 1 });
  assert.equal(results.get("links::newer").status, "fail", results.get("links::newer").detail);
  assert.equal(results.get("links::newer").detail, "ld built /tmp/go-link-1/000029.o for macOS 27.0, newer than the macOS 14.4 of the link");
  assert.equal(results.get("links::duplicate").status, "pass", results.get("links::duplicate").detail);
});

// A command whose first run prepares its cache for 1.5 s, as the first use of a compiled model does, and whose later runs find it.
const preparing = (marker) => `const fs = require("node:fs"); if (!fs.existsSync(${JSON.stringify(marker)})) setTimeout(() => fs.writeFileSync(${JSON.stringify(marker)}, ""), 1500);`;

test("a build runs before its test in a process of its own under its own limit, so the limit of the test measures only the test", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "runner-build-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const marker = join(folder, "prepared");
  const { results, lines } = await run([node("cold", preparing(marker),
    { timeoutMs: 1000, build: { command: process.execPath, args: ["-e", `${preparing(marker)} console.log("built")`], timeoutMs: 5000 } })],
    { concurrency: 1, run: { id: "build-run", folder: join(folder, "run") } });
  assert.equal(results.get("cold").status, "pass", `${results.get("cold").detail} ${JSON.stringify(lines)}`);
  const marks = lines.filter((line) => /^(BUILD|BUILT|RUN|PASS|FAIL|TIME) /.test(line)).map((line) => line.split(" (")[0].replace(/ \d+\.\d{3}s.*$/, ""));
  assert.deepEqual(marks, ["BUILD cold", "BUILT cold", "RUN  cold", "PASS cold"]);
  assert.match(lines.find((line) => line.startsWith("BUILD cold")), /^BUILD cold \(limit 5\.000s\)$/);
  const manifest = JSON.parse(readFileSync(join(folder, "run", "manifest.json"), "utf8"));
  assert.equal(manifest.tests[0].build.status, "pass");
  assert.match(readFileSync(join(folder, "run", manifest.tests[0].output), "utf8"), /^built\n$/);
});

test("a build that fails or exceeds its limit is the result of its test, which does not run", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "runner-build-failure-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const ran = join(folder, "ran");
  const writes = `require("node:fs").writeFileSync(${JSON.stringify(ran)}, "")`;
  const { results, lines } = await run([
    node("broken", writes, { build: { command: process.execPath, args: ["-e", "console.error('compile failed'); process.exit(3)"], timeoutMs: 5000 } }),
    node("slow", writes, { build: { command: process.execPath, args: ["-e", sleeping(60000)], timeoutMs: 300 } }),
  ], { concurrency: 1 });
  assert.equal(results.get("broken").status, "fail");
  assert.match(results.get("broken").detail, /^the build ended \d+\.\d{3}s exit 3; the test did not run$/);
  assert.ok(lines.includes("  compile failed"), JSON.stringify(lines));
  assert.equal(results.get("slow").status, "timeout");
  assert.match(results.get("slow").detail, /^the build ended \d+\.\d{3}s exceeded 0\.300s and was killed; the test did not run$/);
  assert.equal(lines.some((line) => line.startsWith("RUN ")), false, JSON.stringify(lines));
  assert.equal(existsSync(ran), false, "a test whose build did not pass ran");
});

test("a build needs a command, its arguments and a limit of at most ten minutes", async () => {
  const build = (value) => run([node("x", "process.exit(0)", { build: value })], { concurrency: 1 });
  await assert.rejects(build({ command: process.execPath, args: [] }), /x: build\.timeoutMs must be an integer from 1 through 600000/);
  await assert.rejects(build({ command: process.execPath, args: [], timeoutMs: 600_001 }), /x: build\.timeoutMs must be an integer from 1 through 600000/);
  await assert.rejects(build({ args: [], timeoutMs: 1000 }), /x: build needs a command and args/);
});

// The temporary folder of a test process (docs/operations/examples.md#temporary-folders): the process writes to a folder of its own,
// which the runner removes when the group of the process ended, however it ended.
const writesTemporaryFolder = (then) =>
  `const fs = require('node:fs'); const path = require('node:path'); const os = require('node:os');
   const made = fs.mkdtempSync(path.join(os.tmpdir(), 'left-'));
   fs.writeFileSync(path.join(process.env.OUT, 'made'), made);
   ${then}`;

test("a test process killed at its limit leaves no folder that it made in its temporary folder", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-temporary-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const { results } = await run([node("killed", writesTemporaryFolder(sleeping(60000)), { timeoutMs: 1000, env: { OUT: out } })], { concurrency: 1 });
  assert.equal(results.get("killed").status, "timeout");
  const made = readFileSync(join(out, "made"), "utf8");
  assert.equal(existsSync(made), false, `the folder ${made} of the killed process remains`);
});

test("a test process that passes and leaves an entry in its temporary folder fails and names the entry", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-temporary-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const { results, lines } = await run([node("leaves", writesTemporaryFolder("process.exit(0)"), { env: { OUT: out } })], { concurrency: 1 });
  assert.equal(results.get("leaves").status, "fail");
  const made = readFileSync(join(out, "made"), "utf8");
  assert.equal(results.get("leaves").detail, `left in its temporary folder: ${basename(made)}`);
  assert.ok(lines.some((line) => /^FAIL leaves \d+\.\d{3}s left in its temporary folder: left-/.test(line)), JSON.stringify(lines));
  assert.equal(existsSync(made), false, `the folder ${made} remains after the run`);
});

// A temporary folder that the runner cannot remove names what it still holds, so the process that wrote into it is found from the entries.
test("a temporary folder that the runner cannot remove fails the test and names the entries that it holds", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-temporary-"));
  t.after(async () => {
    const made = readFileSync(join(out, "made"), "utf8");
    rmSync(out, { recursive: true, force: true });
    // The folder of the run, which holds the folder of the test that holds the locked folder. A process that ended before it wrote
    // its folder names none, and the folder of the folder of an empty path is the current folder, so pathInside refuses a folder
    // outside the folder of the temporary folders of the runs.
    const run = pathInside(dirname(dirname(made)), await processFolderRoot());
    unlockFolder(made, 0o700);
    rmSync(run, { recursive: true, force: true });
  });
  // The folder of the run holds the folder of the test, so the run also fails to remove its own folder and rejects after the report
  // with the error of that removal, which names the folder; the error code is the one of the system and of the lock (ENOTEMPTY on
  // macOS and EACCES on Linux for a user that the mode binds, EPERM for a folder with the immutable attribute).
  const lines = [];
  const rejected = await runTests({ tests: [{ name: "locked", command: process.execPath, args: [LOCKED_TEMPORARY], timeoutMs: 5000, env: { OUT: out } }],
    concurrency: 1, write: (line) => lines.push(line), heartbeatMs: 50 })
    .then(() => null, (error) => error);
  const reported = lines.find((line) => line.startsWith("FAIL locked "));
  assert.match(reported ?? "", /could not remove its temporary folder: .*; it holds /, JSON.stringify(lines));
  const made = readFileSync(join(out, "made"), "utf8");
  // The runner lists the entries with the separator of the system.
  assert.ok(reported.includes(join(basename(made), "entry")), reported);
  assert.ok(rejected?.message.includes(dirname(dirname(made))), `the run rejected with ${rejected?.message}`);
});

test("a test process keeps the configuration root of the window checks and writes no compile cache to its temporary folder", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-temporary-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const source = `const fs = require('node:fs'); const path = require('node:path'); const os = require('node:os');
    require('node:module').enableCompileCache();
    fs.writeFileSync(path.join(process.env.OUT, 'seen'), JSON.stringify({ root: process.env.SOKSAK_CONFIG_ROOT, temporary: os.tmpdir() }));`;
  const { results } = await run([node("cache", source, { env: { OUT: out } })], { concurrency: 1 });
  assert.equal(results.get("cache").status, "pass", results.get("cache").detail);
  const seen = JSON.parse(readFileSync(join(out, "seen"), "utf8"));
  assert.equal(seen.root, process.env.SOKSAK_CONFIG_ROOT ?? tmpdir());
  assert.notEqual(seen.temporary, tmpdir(), "the process wrote to the temporary folder of the runner");
});


// The home of a native test process (docs/operations/examples.md#temporary-folders): CFFIXED_USER_HOME moves the Caches folder of
// Core Foundation, where WebKit keeps the cache of a process without a bundle identifier, so each process gets a home in its temporary
// folder, which the runner removes when the group of the process ended.
test("a test process gets a home in its temporary folder, and the runner removes it with the folder", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-home-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const script = `const fs = require('node:fs'); const path = require('node:path');
   const home = process.env.CFFIXED_USER_HOME;
   fs.writeFileSync(path.join(process.env.OUT, 'seen'), JSON.stringify({ home, temporary: process.env.TMPDIR }));
   fs.mkdirSync(path.join(home, 'Library', 'Caches', 'probe', 'WebKit'), { recursive: true });`;
  const { results } = await run([node("home", script, { env: { OUT: out } })], { concurrency: 1 });
  assert.equal(results.get("home").status, "pass", results.get("home").detail);
  const seen = JSON.parse(readFileSync(join(out, "seen"), "utf8"));
  assert.ok(seen.home.startsWith(seen.temporary), `the home ${seen.home} is not in the temporary folder ${seen.temporary}`);
  assert.equal(existsSync(seen.home), false, `the home ${seen.home} remains after the run`);
});

test("a test process that passes with its home written fails with no leftover, and the run names nothing", async (t) => {
  const out = mkdtempSync(join(tmpdir(), "runner-home-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const script = `const fs = require('node:fs'); const path = require('node:path');
   fs.writeFileSync(path.join(process.env.OUT, 'seen'), process.env.CFFIXED_USER_HOME);
   fs.mkdirSync(path.join(process.env.CFFIXED_USER_HOME, 'Library'), { recursive: true });`;
  const { results } = await run([node("homewritten", script, { env: { OUT: out } })], { concurrency: 1 });
  assert.equal(results.get("homewritten").status, "pass", results.get("homewritten").detail);
  assert.equal(existsSync(readFileSync(join(out, "seen"), "utf8")), false);
});

// The record of the processes that a signal ends (docs/operations/examples.md#signal-ends). The memory state and the process table are
// read from the system; the kernel lines are given, so the test states which of them the record keeps.
const kernelLines = (pid) => [
  ...Array.from({ length: 50 }, (_, index) => `kernel line ${index} of another process`),
  `kernel: process ${pid}[node] was killed`,
];

test("a test process that another process kills with SIGKILL is recorded with the signal, the sender, its usage, the memory, the processes and the kernel lines, and on Windows ends with the exit code of the kill and no record", async () => {
  const folder = mkdtempSync(join(tmpdir(), "signal-end-"));
  const signalLog = join(folder, "signal-ends.log");
  const token = `outside-kill-${process.pid}-${Date.now()}`;
  let killed = null;
  // The samples that found the process: the kill is sent after the first of them, and a sample that runs before the runner sees the
  // end of the process still finds its pid, whose ended process no longer shows the command, so the record names as many samples as
  // found the pid.
  let found = 0;
  // The first sample that finds the process kills it from outside the runner, after the runner took the sample.
  const sample = () => {
    const rows = processes({ command: true, ...usageFields() });
    const row = rows.find((entry) => entry.command?.includes(token));
    if (rows.some((entry) => entry.pid === (killed ?? row?.pid))) found += 1;
    if (row !== undefined && killed === null) {
      killed = row.pid;
      setImmediate(() => process.kill(row.pid, "SIGKILL"));
    }
    return rows;
  };
  try {
    const { results, lines } = await run([node("outside", `/* ${token} */ ${sleeping(60000)}`, { timeoutMs: 60_000 })], {
      concurrency: 1, sample, sampleMs: 50, signalLog, signalProbes: { kernel: async ({ pid }) => kernelLines(pid) },
    });
    const result = results.get("outside");
    assert.equal(result.status, "fail", result.output);
    if (groupKind() === "job object") {
      // Windows has no signals: process.kill ends the process through TerminateProcess with the exit code 1, and no interface of the
      // system tells that end from an exit of the process with that code or names the process that sent it
      // (docs/operations/examples.md#signal-ends), so the result is the exit code and the runner writes no record.
      assert.ok(killed !== null, "no sample found the process");
      assert.equal(result.detail, "exit 1");
      assert.deepEqual(lines.filter((line) => /^(KILL|SIGNAL) /.test(line)), []);
      assert.equal(existsSync(signalLog), false);
      return;
    }
    assert.equal(result.detail, "signal SIGKILL");
    const start = lines.findIndex((line) => line.startsWith("SIGNAL outside: "));
    assert.ok(start >= 0, JSON.stringify(lines));
    const record = lines.slice(start, lines.findIndex((line) => line.startsWith("FAIL outside")));
    assert.match(record[0], new RegExp(`^SIGNAL outside: pid ${killed} ended by SIGKILL \\d+\\.\\d{3}s after its start \\(`));
    assert.equal(record[1], `  sender: not the runner, which recorded no kill of pid ${killed} or the group ${killed}; the system or another process sent it`);
    // The lifetime peak of the footprint is a figure of the macOS kernel only.
    assert.ok(found >= 1, "no sample found the process");
    assert.match(record[2], new RegExp(`^ {2}usage: (peak footprint \\d+\\.\\d MiB, )?peak resident \\d+\\.\\d MiB, peak resident of its group \\d+\\.\\d MiB, CPU \\d+\\.\\d{3} s \\(${found} samples of the runner, the last \\d+\\.\\d{3} s after the start\\)$`));
    assert.match(record[3], /^ {2}memory: (?!not read)/);
    assert.match(record[4], /^ {2}processes: \d+ alive; the tree of the runner \(\d+\):$/);
    assert.ok(record.some((line) => new RegExp(`^ {4}pid ${process.pid} `).test(line)), "the tree of the runner names the runner");
    const log = record.findIndex((line) => line.startsWith("  system log: "));
    assert.equal(record[log], `  system log: 40 of 51 kernel lines since ${record[log].split(" since ")[1].split(" ")[0]} that name the pid, a memory, code signing or other kill, or sok:`);
    // The line that names the pid is kept with the latest 39 others.
    assert.equal(record[log + 1], "    kernel line 11 of another process");
    assert.equal(record[log + 40], `    kernel: process ${killed}[node] was killed`);
    const kept = readFileSync(signalLog, "utf8");
    assert.match(kept, new RegExp(`^\\d{4}-\\d\\d-\\d\\dT[^ ]+ SIGNAL outside: pid ${killed} ended by SIGKILL`, "m"));
    assert.match(kept, /^\S+ {3}sender: not the runner/m);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a kill of the runner at a limit is announced with its reason, its limit and the elapsed time before it is sent, and the record names the runner as the sender", async () => {
  const folder = mkdtempSync(join(tmpdir(), "signal-end-"));
  const signalLog = join(folder, "signal-ends.log");
  try {
    const { results, lines } = await run([node("slow", sleeping(60000), { timeoutMs: 300 })], {
      concurrency: 1, signalLog, signalProbes: { kernel: async () => { throw new Error("the kernel log is not read for a kill of the runner"); } },
    });
    assert.equal(results.get("slow").status, "timeout");
    const kill = lines.findIndex((line) => line.startsWith("KILL slow "));
    const signal = lines.findIndex((line) => line.startsWith("SIGNAL slow: "));
    const time = lines.findIndex((line) => line.startsWith("TIME slow "));
    assert.ok(kill >= 0 && kill < signal && signal < time, JSON.stringify(lines));
    const pid = /^KILL slow group (\d+) /.exec(lines[kill])[1];
    assert.match(lines[kill], new RegExp(`^KILL slow group ${pid} with SIGKILL: exceeded 0\\.300s and was killed; limit 0\\.300s, elapsed 0\\.\\d{3}s; it ends the test process ${pid}$`));
    assert.match(lines[signal], new RegExp(`^SIGNAL slow: pid ${pid} ended by SIGKILL \\d+\\.\\d{3}s after its start`));
    assert.equal(lines[signal + 1], `  sender: the runner, which killed the group ${pid} of slow: exceeded 0.300s and was killed`);
    assert.ok(lines.includes("  system log: not read, because the runner sent the signal"), JSON.stringify(lines));
    const kept = readFileSync(signalLog, "utf8").split("\n");
    assert.ok(kept.some((line) => line.endsWith(lines[kill])), "the file holds the announcement");
    assert.ok(kept.findIndex((line) => line.endsWith(lines[kill])) < kept.findIndex((line) => line.endsWith(lines[signal])), "the announcement precedes the record");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a program that a test names with a SOKSAK-SIGNAL-END line is recorded with the usage that its parent read", async () => {
  const folder = mkdtempSync(join(tmpdir(), "signal-end-"));
  const signalLog = join(folder, "signal-ends.log");
  const now = Date.now() * 1000;
  const end = { pid: 424242, signal: 9, command: "sok skill print", started_us: now - 812_000, ended_us: now, elapsed_ms: 812, stdout_bytes: 0,
    usage: { source: "wait4", peak_resident_bytes: 12 << 20, user_seconds: 0.25, system_seconds: 0.125 } };
  try {
    const { results, lines } = await run([node("names", `console.log(${JSON.stringify(`SOKSAK-SIGNAL-END ${JSON.stringify(end)}`)}); process.exit(101)`)], {
      concurrency: 1, signalLog, signalProbes: { kernel: async () => [] },
    });
    assert.equal(results.get("names").status, "fail");
    const start = lines.findIndex((line) => line.startsWith("SIGNAL names: "));
    assert.equal(lines[start], "SIGNAL names: pid 424242 ended by SIGKILL 0.812s after its start (sok skill print)");
    assert.match(lines[start + 1], /^ {2}sender: not the runner, which recorded no kill of pid 424242 or the group \d+; the system or another process sent it$/);
    assert.equal(lines[start + 2], "  usage: peak resident 12.0 MiB, CPU 0.250 s user + 0.125 s system (wait4 of its parent)");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a line that names the SIGNAL-END marker inside other text, such as a test name that a reporter prints, writes no record", async () => {
  const folder = mkdtempSync(join(tmpdir(), "signal-end-"));
  const signalLog = join(folder, "signal-ends.log");
  const marker = ["SOKSAK", "SIGNAL", "END"].join("-");
  const printed = [`✔ the ${marker} lines of an output are read where a line starts with them (0.3ms)`, `  # Subtest: ${marker} {broken`];
  try {
    const { results, lines } = await run([node("names", `console.log(${JSON.stringify(printed.join("\n"))})`)], { concurrency: 1, signalLog, signalProbes: { kernel: async () => [] } });
    assert.equal(results.get("names").status, "pass");
    assert.deepEqual(lines.filter((line) => /^(KILL|SIGNAL) /.test(line)), []);
    assert.equal(existsSync(signalLog), false);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a run in which no process ends by a signal and the runner kills nothing writes no record", async () => {
  const folder = mkdtempSync(join(tmpdir(), "signal-end-"));
  const signalLog = join(folder, "signal-ends.log");
  try {
    const { lines } = await run([node("passes", sleeping(150)), node("fails", "process.exit(3)")], { concurrency: 2, sampleMs: 20, signalLog });
    assert.deepEqual(lines.filter((line) => /^(KILL|SIGNAL) /.test(line)), []);
    assert.equal(existsSync(signalLog), false);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a test process inherits no variable of git that names a repository, so a git command of the test acts in its own folder", async () => {
  // A git hook runs its commands with GIT_DIR and the other local variables of the repository that it acts in; a test that inherited
  // them and ran git init or git commit in its temporary folder would change that repository.
  const victim = mkdtempSync(join(tmpdir(), "soksak-runner-git-"));
  try {
    spawnSync("git", ["init", "-q", victim]);
    const before = readFileSync(join(victim, ".git", "config"), "utf8");
    const saved = { GIT_DIR: process.env.GIT_DIR, GIT_INDEX_FILE: process.env.GIT_INDEX_FILE, GIT_WORK_TREE: process.env.GIT_WORK_TREE };
    process.env.GIT_DIR = join(victim, ".git");
    process.env.GIT_INDEX_FILE = join(victim, ".git", "index");
    process.env.GIT_WORK_TREE = victim;
    let outcome;
    try {
      outcome = await run([node("a::git", [
        "const { execFileSync } = require('node:child_process'); const { mkdtempSync } = require('node:fs');",
        "const { join } = require('node:path'); const { tmpdir } = require('node:os');",
        "const own = mkdtempSync(join(tmpdir(), 'own-'));",
        "console.log(Object.keys(process.env).filter((name) => /^GIT_(DIR|INDEX_FILE|WORK_TREE)$/.test(name)).join(','));",
        "execFileSync('git', ['init', '-q', '--bare', own]); require('node:fs').rmSync(own, { recursive: true, force: true });",
      ].join(" "))], { concurrency: 1 });
    } finally {
      for (const [name, value] of Object.entries(saved)) if (value === undefined) delete process.env[name]; else process.env[name] = value;
    }
    assert.equal(outcome.results.get("a::git").status, "pass", outcome.lines.join("\n"));
    assert.equal(readFileSync(join(victim, ".git", "config"), "utf8"), before, "the repository named by the variables was changed");
  } finally {
    rmSync(victim, { recursive: true, force: true });
  }
});
