// The process table of Windows (docs/spec/verification.md#process-table) on the live system: this process and the processes that the
// test starts and ends, read through kernel32, ntdll and shell32.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import test from "node:test";
import { processes, workingDirectory } from "../../../../platform/windows/processes.mjs";

test("the row of this process holds its parent, its name, its arguments, its executable and its figures, and no process group", () => {
  const own = processes({ command: true, executable: true, residentKb: true, cpuSeconds: true, footprintBytes: true, peakFootprintBytes: true })
    .find((row) => row.pid === process.pid);
  assert.ok(own !== undefined, `the table holds pid ${process.pid}`);
  assert.deepEqual([own.ppid, own.pgid, own.state, own.name], [process.ppid, null, "running", "node.exe"]);
  // The test runner starts this file with its own options and with the path as it was given, so the command starts with the
  // executable of Node, without the quotes of the command line, and ends with a path of this file.
  assert.ok(own.command.startsWith(`${process.execPath} `) && own.command.endsWith("processes.test.mjs"), own.command);
  assert.equal(own.executable, process.execPath);
  assert.ok(own.residentKb > 1024, `resident ${own.residentKb} KB`);
  const usage = process.cpuUsage();
  assert.ok(own.cpuSeconds > 0 && own.cpuSeconds < usage.user / 1e6 + usage.system / 1e6 + 1, `cpu ${own.cpuSeconds} s`);
  assert.ok(own.footprintBytes > 1024 * 1024 && own.peakFootprintBytes >= own.footprintBytes,
    `footprint ${own.footprintBytes} and peak ${own.peakFootprintBytes}`);
});

test("a command line near the limit of Windows and an argument with spaces is read as its arguments joined by spaces", { timeout: 20000 }, async (t) => {
  // CreateProcessW takes a command line of at most 32767 characters with its NUL; the argument fills it but for the executable and
  // the other arguments, so the read takes the whole line that the system keeps.
  const argument = "x".repeat(32000);
  const child = spawn(process.execPath, ["-e", "process.stdin.resume()", "a b", argument], { stdio: ["pipe", "ignore", "ignore"] });
  t.after(() => child.kill());
  await once(child, "spawn");
  const row = processes({ command: true }).find((entry) => entry.pid === child.pid);
  assert.equal(row?.command, [process.execPath, "-e", "process.stdin.resume()", "a b", argument].join(" "));
  assert.equal(row.ppid, process.pid);
});

test("the working directory of this process is read, and a process that ended has none", () => {
  assert.equal(workingDirectory(process.pid), process.cwd());
  const ended = spawnSync(process.execPath, ["-e", ""]);
  assert.equal(workingDirectory(ended.pid), null);
  assert.equal(processes().some((row) => row.pid === ended.pid), false);
});

test("a protected system process answers its name in parentheses and no figures", () => {
  // System (pid 4) runs no program of a user address space, so the system gives no command line and no executable file of it.
  const system = processes({ command: true, executable: true }).find((row) => row.pid === 4);
  assert.deepEqual(system, { pid: 4, ppid: 0, pgid: null, state: "running", name: "System", command: "(System)", executable: null });
});

test("the runnable time is an error that names what Windows does not give", () => {
  assert.throws(() => processes({ runnableSeconds: true }),
    { message: "runnableSeconds is not readable on Windows: the system gives no time that the threads of a process waited for a CPU" });
});
