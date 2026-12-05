import assert from "node:assert/strict";
import { homedir, userInfo } from "node:os";
import test from "node:test";

import { KERNEL_LINES, keptLines, processLines, sanitize, signalEnds, signalName, signalRecorder, usageText } from "../signal-observation.mjs";

test("a signal is named by its name, whether it is given as its name or its number", () => {
  assert.equal(signalName(9), "SIGKILL");
  assert.equal(signalName("SIGTERM"), "SIGTERM");
  assert.equal(signalName(999), "signal 999");
});

test("a text of the system names neither the home folder nor the account and is cut at its length", () => {
  const text = sanitize(`${homedir()}/bin/tool --user ${userInfo().username}\tend`, 400);
  assert.equal(text.includes(homedir()), false);
  assert.equal(text.includes("\t"), false);
  assert.ok(text.startsWith("~/bin/tool --user "), text);
  assert.equal(sanitize("x".repeat(300), 10), `${"x".repeat(9)}…`);
});

test("the SOKSAK-SIGNAL-END lines of an output are read wherever a line holds them, and an unreadable one is named", () => {
  const output = [
    "thread 'a' panicked at file.rs:1:1:",
    'SOKSAK-SIGNAL-END {"pid":12,"signal":9}',
    "    SOKSAK-SIGNAL-END {broken",
  ].join("\n");
  const [first, second] = signalEnds(output);
  assert.deepEqual(first, { pid: 12, signal: 9 });
  assert.equal(second.line, "{broken");
  assert.match(second.error, /JSON/);
  assert.deepEqual(signalEnds("no line\n"), []);
});

test("the usage of a process is stated from wait4 of its parent, from the samples of the runner, or as not sampled", () => {
  assert.equal(usageText({ source: "wait4", peak_resident_bytes: 3 << 20, user_seconds: 1, system_seconds: 0.5 }),
    "peak resident 3.0 MiB, CPU 1.000 s user + 0.500 s system (wait4 of its parent)");
  assert.equal(usageText({ source: "samples", samples: 0, intervalMs: 1000 }), "not sampled: the process ended before the first sample, every 1.000 s");
  assert.equal(usageText({ source: "samples", samples: 2, intervalMs: 1000, lastSampleMs: 2000, peakFootprintBytes: 1 << 20, cpuSeconds: 0.25, error: "no table" }),
    "peak footprint 1.0 MiB, CPU 0.250 s (2 samples of the runner, the last 2.000 s after the start); a sample failed: no table");
  assert.equal(usageText(null), "not known");
});

test("the kernel lines that name the pid are kept before the latest others, in their order, up to the limit", () => {
  const lines = [...Array.from({ length: 60 }, (_, index) => `other ${index}`), "process 4242 killed", "process 42420 other"];
  const kept = keptLines(lines, 4242);
  assert.equal(kept.length, KERNEL_LINES);
  assert.equal(kept.at(-2), "process 4242 killed");
  assert.equal(kept.at(-1), "process 42420 other");
  assert.equal(kept[0], "other 22");
  assert.deepEqual(keptLines(["a", "b"], 1), ["a", "b"]);
});

test("the processes of a reading are the tree of the runner and the largest others", () => {
  const rows = [
    { pid: 1, ppid: 0, pgid: 1, residentKb: 10, state: "running", command: "launchd" },
    { pid: 10, ppid: 1, pgid: 10, residentKb: 2048, state: "running", command: "runner" },
    { pid: 11, ppid: 10, pgid: 11, residentKb: 1024, state: "running", command: "test" },
    { pid: 20, ppid: 1, pgid: 20, residentKb: 4096, state: "running", command: "large" },
  ];
  // The command of a row is sanitized, so a command that holds the name of the account, such as `runner` on a CI runner, names it
  // `<user>`.
  assert.deepEqual(processLines(rows, 10), [
    "processes: 4 alive; the tree of the runner (2):",
    `  pid 10 ppid 1 pgid 10 2.0 MiB running ${sanitize("runner")}`,
    `  pid 11 ppid 10 pgid 11 1.0 MiB running ${sanitize("test")}`,
    "the 2 largest others by resident size:",
    `  pid 20 ppid 1 pgid 20 4.0 MiB running ${sanitize("large")}`,
    `  pid 1 ppid 0 pgid 1 0.0 MiB running ${sanitize("launchd")}`,
  ]);
});

test("a process whose command holds the name of the account names it <user>", { skip: userInfo().username.length <= 2 && "the sanitizer keeps a name of at most two characters" }, () => {
  const row = { pid: 2, ppid: 0, pgid: 2, residentKb: 1024, state: "running", command: `/opt/${userInfo().username}/tool` };
  assert.equal(processLines([row], 2)[1], "  pid 2 ppid 0 pgid 2 1.0 MiB running /opt/<user>/tool");
});

test("a reading of the system that fails is stated as not read, and the record still names the signal and the sender", async () => {
  const lines = [];
  const recorder = signalRecorder({
    write: (line) => lines.push(line), file: undefined, root: 10,
    probes: { memory: async () => { throw new Error("no memory"); }, processes: () => { throw new Error("no table"); }, kernel: async () => { throw new Error("no log"); } },
  });
  await recorder.observe({ name: "t", pid: 7, pgid: 7, signal: 9, command: "sok", startedMs: 1000, endedMs: 3500, usage: null });
  assert.deepEqual(lines.slice(0, 6), [
    "SIGNAL t: pid 7 ended by SIGKILL 2.500s after its start (sok)",
    "  sender: not the runner, which recorded no kill of pid 7 or the group 7; the system or another process sent it",
    "  usage: not known",
    "  memory: not read: no memory",
    "  processes: not read: no table",
    "  system log: not read: no log",
  ]);
});
