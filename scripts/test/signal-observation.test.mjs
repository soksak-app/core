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

test("the signal end lines of an output are read where a line starts with the marker, and an unreadable one is named", () => {
  const output = [
    "thread 'a' panicked at file.rs:1:1:",
    'SOKSAK-SIGNAL-END {"pid":12,"signal":9}',
    "    SOKSAK-SIGNAL-END {inside",
    "✔ the SOKSAK-SIGNAL-END lines of an output (0.3ms)",
    "SOKSAK-SIGNAL-END {broken",
  ].join("\n");
  const ends = signalEnds(output);
  assert.equal(ends.length, 2);
  const [first, second] = ends;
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

test("the processes of a reading are the tree of the runner with its arguments and the largest others by their names only", () => {
  const rows = [
    { pid: 1, ppid: 0, pgid: 1, residentKb: 10, state: "running", name: "launchd", command: "/sbin/launchd" },
    { pid: 10, ppid: 1, pgid: 10, residentKb: 2048, state: "running", name: "node", command: "/usr/local/bin/node scripts/test-hosts.mjs --host tauriv2" },
    { pid: 11, ppid: 10, pgid: 11, residentKb: 1024, state: "running", name: "sok", command: "/work/target/debug/sok mcp install" },
    { pid: 20, ppid: 1, pgid: 20, residentKb: 4096, state: "running", name: "Large App", command: "/Applications/Large App.app/Contents/MacOS/Large App --session 42" },
  ];
  assert.deepEqual(processLines(rows, 10), [
    "processes: 4 alive; the tree of the runner (2):",
    "  pid 10 ppid 1 pgid 10 2.0 MiB running node scripts/test-hosts.mjs --host tauriv2",
    "  pid 11 ppid 10 pgid 11 1.0 MiB running sok mcp install",
    "the 2 largest others by resident size:",
    "  pid 20 4.0 MiB Large App",
    "  pid 1 0.0 MiB launchd",
  ]);
});

test("a process whose command holds the name of the account names it <user>", () => {
  // The name stands in a folder outside the home folder: on a Linux runner `/home/<name>` is the home folder, which the sanitizer
  // names `~` before it reads the name of the account (F1939). The account is a fixture name, so the case does not depend on the name
  // of the account that runs it.
  const row = { pid: 2, ppid: 0, pgid: 2, residentKb: 1024, state: "running", name: "tool", command: "/opt/tool /srv/fixture-account/file" };
  assert.equal(processLines([row], 2, { account: "fixture-account" })[1], "  pid 2 ppid 0 pgid 2 1.0 MiB running tool /srv/<user>/file");
  // A name of at most two characters stays, because it stands inside other words of a command.
  assert.equal(sanitize("/opt/tool /srv/ab/file", 400, { account: "ab" }), "/opt/tool /srv/ab/file");
});

// A record that CI keeps as an artifact holds no secret of the person: no command line of another program, and no value of the arguments
// of the tree of the runner that may be a secret (docs/operations/examples.md#signal-ends).
test("a record writes no command line of another program and redacts each value of the tree that may be a secret", async () => {
  const secrets = ["s3cr3t-key", "t0ken-value", "hunter2", "pw@", "eyJhbGciOi", "sk-live-123"];
  const rows = [
    { pid: 10, ppid: 1, pgid: 10, residentKb: 2048, state: "running", name: "node",
      command: "/usr/local/bin/node runner.mjs API_KEY=s3cr3t-key --token t0ken-value --password=hunter2 https://user:pw@example.com/x" },
    { pid: 11, ppid: 10, pgid: 11, residentKb: 1024, state: "running", name: "curl",
      command: "/usr/bin/curl -H 'Authorization: Bearer eyJhbGciOi' --header=X-Key:sk-live-123 https://example.com" },
    { pid: 20, ppid: 1, pgid: 20, residentKb: 4096, state: "running", name: "agent", command: "/opt/agent --api-key sk-live-123 --password hunter2" },
  ];
  const lines = [];
  const recorder = signalRecorder({
    write: (line) => lines.push(line), file: undefined, root: 10,
    probes: { memory: () => "fine", processes: () => rows, kernel: () => [], kernelCommand: () => "log show" },
  });
  recorder.announceKill({ name: "t", pgid: 11, reason: "limit", limitMs: 1000, elapsedMs: 1000, targets: ["/usr/bin/curl --token t0ken-value"] });
  await recorder.observe({ name: "t", pid: 12, pgid: 12, signal: 9, command: "sok [\"mcp\", \"install\", \"--key\", \"s3cr3t-key\"]", startedMs: 0, endedMs: 1 });
  const text = lines.join("\n");
  for (const secret of secrets) assert.ok(!text.includes(secret), `the record holds ${secret}:\n${text}`);
  assert.ok(!text.includes("/opt/agent"), "the record holds the command line of another program");
  assert.match(text, /pid 20 4\.0 MiB agent/);
  assert.match(text, /API_KEY=<redacted> --token <redacted> --password=<redacted> https:\/\/<redacted>@example\.com\/x/);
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
