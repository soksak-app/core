// The cases of process behaviors that only macOS and Linux have: an end by a signal, a member of a process group that a signal ends,
// a zombie, a command line longer than Windows takes and the runnable time of a process (docs/spec/verification.md#process-table,
// docs/spec/verification.md#process-groups). The system owners test/platform/darwin/system/process-cases.test.mjs and
// test/platform/linux/system/process-cases.test.mjs import this module, so a run on Windows, which has none of them, does not select them.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { availableParallelism } from "node:os";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { countPerformanceCpuTime, processes } from "../platform/platform.mjs";
import { groupMembers, killGroup, processRuns, terminateGroup } from "../process-group.mjs";
import { runProcess } from "../stall-sample.mjs";

const WAIT = fileURLToPath(new URL("../fixtures/wait-stdin.mjs", import.meta.url));
const ZOMBIE_HOLDER = fileURLToPath(new URL("../fixtures/zombie-holder.pl", import.meta.url));

/** Resolves with the process id of the zombie that the holder keeps; the holder ends with the test. */
async function zombie(t) {
  const holder = spawn("perl", [ZOMBIE_HOLDER], { stdio: ["ignore", "pipe", "inherit"] });
  t.after(() => holder.kill("SIGKILL"));
  let text = "";
  holder.stdout.setEncoding("utf8");
  for await (const chunk of holder.stdout) {
    text += chunk;
    if (text.includes("\n")) break;
  }
  const pid = Number(text.trim());
  assert.ok(Number.isInteger(pid) && pid > 0, `the zombie holder printed no process id: ${JSON.stringify(text)}`);
  return pid;
}

// The member ignores SIGTERM and prints its pid after it installed the handler, so the pid is read only when SIGTERM cannot end it. It
// runs while it reads its input, which the leader holds open.
const MEMBER_SOURCE = "process.on('SIGTERM', () => {}); console.log(process.pid); process.stdin.resume();";
// The leader ignores SIGTERM and starts the member, which inherits the group of the leader and the stdout of the leader. The leader runs
// while its member runs, because it holds the input pipe of the member.
const LEADER_SOURCE = `process.on('SIGTERM', () => {}); require('node:child_process').spawn(process.execPath, ['-e', ${JSON.stringify(MEMBER_SOURCE)}], { stdio: ['pipe', 'inherit', 'ignore'] });`;

test("does not report a member that already received SIGKILL again at the exit of the leader", { timeout: 20000 }, async (t) => {
  const leader = spawn(process.execPath, ["-e", LEADER_SOURCE], { detached: true, stdio: ["ignore", "pipe", "inherit"] });
  const pgid = leader.pid;
  t.after(() => killGroup(pgid));
  leader.stdout.setEncoding("utf8");
  let text = "";
  for await (const chunk of leader.stdout) {
    text += chunk;
    if (text.includes("\n")) break;
  }
  const memberPid = Number(text.trim());
  assert.ok(Number.isInteger(memberPid) && memberPid > 0, `the member printed no process id: ${JSON.stringify(text)}`);
  const exited = once(leader, "exit");
  // Injected fault: after the first SIGKILL the group answers its probe as running and lists the member as running, which is the state
  // that a member shows while the kernel ends it. The order is fixed by the code: `afterKill` turns on before the exit event of the leader
  // is delivered, because that event is delivered by the event loop after this function returns.
  let afterKill = false;
  const send = (group, signal) => {
    if (signal === 0 && afterKill) return;
    process.kill(-group, signal);
  };
  const members = (group) => {
    const rows = groupMembers(group).filter((member) => member.pid !== memberPid || !afterKill);
    if (afterKill) rows.push({ pid: memberPid, state: "running" });
    return rows;
  };
  const records = [];
  const { ended, kill } = terminateGroup(pgid, { exited, report: (record) => records.push(record) }, send, members);
  kill("second-cancellation");
  afterKill = true;
  await ended;
  const [, signal] = await exited;
  assert.equal(signal, "SIGKILL");
  assert.deepEqual(records.map((record) => record.reason), ["second-cancellation"], JSON.stringify(records));
  assert.ok(records[0].running.some((member) => member.pid === memberPid), JSON.stringify(records));
});

test("the process table is read whole while other processes carry commands larger than a read buffer", { timeout: 20000 }, (t) => {
  // Three processes carry arguments of 450 KB each. The 450 KB are five arguments of 90 KB, because a single argument of a Linux
  // exec is limited to 128 KiB (MAX_ARG_STRLEN) and a longer one fails the spawn with E2BIG.
  const argument = "x".repeat(90 * 1024);
  const large = Array.from({ length: 3 }, () => spawn(process.execPath, [WAIT, ...Array(5).fill(argument)], { stdio: ["pipe", "ignore", "ignore"] }));
  t.after(() => { for (const child of large) child.kill("SIGKILL"); });
  const rows = processes({ command: true });
  for (const child of large) {
    const row = rows.find((entry) => entry.pid === child.pid);
    assert.equal(row?.command, [process.execPath, WAIT, ...Array(5).fill(argument)].join(" "), `the row of pid ${child.pid}`);
  }
  const own = rows.find((row) => row.pid === process.pid);
  assert.deepEqual([own.ppid, own.state], [process.ppid, "running"]);
});

test("a child that exited and was not reaped is a zombie of the group of its parent", { timeout: 20000 }, async () => {
  // The parent forks a child that exits at once, prints its pid and waits on its input without reaping it, so the child stays a
  // zombie until the parent ends. A shell reaps its background jobs, so the parent is perl, which reaps only through wait.
  const parent = spawn("perl", ["-e", "$| = 1; my $child = fork(); exit 0 if $child == 0; print \"$child\\n\"; <STDIN>;"],
    { stdio: ["pipe", "pipe", "inherit"], detached: true });
  const [data] = await once(parent.stdout, "data");
  const child = Number(String(data).trim());
  let row;
  // The child ends after the shell printed its pid, and no event tells this process when the child of another process ends, so the
  // test reads the table until the child is a zombie; it passes the states running and exiting on the way.
  for (;;) {
    row = processes().find((entry) => entry.pid === child);
    if (row === undefined || row.state === "zombie") break;
    await new Promise((resolve) => setImmediate(resolve));
  }
  parent.stdin.end();
  await once(parent, "exit");
  assert.deepEqual(row && [row.ppid, row.pgid, row.state], [parent.pid, parent.pid, "zombie"]);
});

test("a process that has ended and waits to be reaped does not run, although the system accepts signal 0 for it", { timeout: 20000 }, async (t) => {
  const pid = await zombie(t);
  // kill(pid, 0) answers success for a zombie, which made the fixture registry test read an ended pack as alive (F819).
  assert.doesNotThrow(() => process.kill(pid, 0));
  assert.equal(processRuns(pid), false);
});

test("the runnable time of processes, which holds their CPU time and their wait for a CPU, and their CPU time on the performance cores are read", { timeout: 30000 }, async (t) => {
  // Twice as many children as CPUs run for 600 ms each, so the system cannot run them all at once and some wait for a CPU; each
  // prints a line when it started and runs when a line comes on its input, prints a line when its run ends and then waits on its
  // input, so its count covers the run and its row is read while it lives.
  const busy = "process.stdout.write('started\\n'); process.stdin.once('data', () => { const end = Date.now() + 600; while (Date.now() < end); "
    + "process.stdout.write('ran\\n'); });";
  const children = Array.from({ length: 2 * availableParallelism() }, () => spawn(process.execPath, ["-e", busy], { stdio: ["pipe", "pipe", "inherit"] }));
  t.after(() => { for (const child of children) child.kill("SIGKILL"); });
  await Promise.all(children.map((child) => once(child.stdout, "data")));
  const pids = new Set(children.map((child) => child.pid));
  const count = countPerformanceCpuTime([...pids]);
  let performance;
  try {
    for (const child of children) child.stdin.write("run\n");
    await Promise.all(children.map((child) => once(child.stdout, "data")));
    performance = count.read();
  } finally {
    count.close();
  }
  const rows = processes({ cpuSeconds: true, runnableSeconds: true }).filter((row) => pids.has(row.pid));
  assert.equal(rows.length, children.length);
  assert.deepEqual(new Set(performance.keys()), pids);
  for (const row of rows) {
    assert.ok(row.cpuSeconds > 0.05, `pid ${row.pid} used ${row.cpuSeconds} s of CPU time`);
    // The count covers the run, and the CPU time of the table also holds the start of the process.
    assert.ok(performance.get(row.pid) >= 0 && performance.get(row.pid) <= row.cpuSeconds + 0.01,
      `pid ${row.pid}: ${performance.get(row.pid)} s on the performance cores of ${row.cpuSeconds} s`);
    // The runnable time holds the time on a CPU; the CPU time is read before it, so it may be ahead by the time of one read.
    assert.ok(row.runnableSeconds >= row.cpuSeconds - 0.01 && row.runnableSeconds < 30,
      `pid ${row.pid} was runnable ${row.runnableSeconds} s and used ${row.cpuSeconds} s of CPU time`);
  }
  const waited = rows.reduce((sum, row) => sum + row.runnableSeconds - row.cpuSeconds, 0);
  assert.ok(waited > 0.1, `the children waited ${waited} s for a CPU together`);
});

test("a process ended by a signal of another sender is not reported as ended at its limit", async () => {
  const { error } = await runProcess(process.execPath, ["-e", 'process.stderr.write("held\\n"); process.kill(process.pid, "SIGKILL");'], { limitMs: 5000 });
  assert.match(error.message, /^ended by SIGKILL; standard error: held$/);
});
