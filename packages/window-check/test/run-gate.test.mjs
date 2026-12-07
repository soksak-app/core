// The end gate of a window check: the records of level error and warn, the notices of each window and the captures that a person
// reviews (run-gate.mjs).
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";

import { judgeNotices, judgeRecords, keepCapture, noticeDeclarations, recordDeclarations } from "../run-gate.mjs";

// Events in the form that the writers of the application store them (docs/spec/logging.md#event).
const event = (seq, level, name, fields, layer = name.split(".")[0]) => ({ ts_us: 1791000000000000 + seq, seq, level, layer, event: name, fields });
const WARN_CALL = event(4, "warn", "workbench.call", { name: "core.notices.close", ok: false, micros: 120, error: "-32602: notice n-1 is not shown" });
const ERROR_RECORD = event(5, "error", "host.record.error", { where: "page asset", text: "/missing.js: not found" });
const INFO = event(6, "info", "host.test.start", { name: "a check", run: "r" });

test("a record of level error or warn that the check did not declare fails it, and info records are not judged", () => {
  const { lines, undeclared, missing } = judgeRecords([WARN_CALL, ERROR_RECORD, INFO], []);
  assert.deepEqual(lines, [
    'warn workbench workbench.call: {"name":"core.notices.close","ok":false,"micros":120,"error":"-32602: notice n-1 is not shown"}',
    "error host page asset: /missing.js: not found",
  ]);
  assert.deepEqual(undeclared, lines);
  assert.deepEqual(missing, []);
});

test("a stall record of a host is reported and fails no check, and a declared stall record is still matched", () => {
  const events = [
    event(1, "warn", "host.stall", { late_ms: 1049, watch_late_ms: 7, moment: "/logs/stall-moment-1-2.txt" }),
    event(2, "warn", "host.stall.sampled", { path: "/logs/stall-host-1-2.txt", sample_ms: 2335 }),
    event(3, "warn", "host.stall.dump", { path: "/logs/stall-3.txt" }),
    event(4, "warn", "host.stall.settle", { path: "/logs/stall-3.txt", state: "{}" }),
  ];
  const plain = judgeRecords(events, []);
  assert.equal(plain.lines.length, 4);
  assert.deepEqual(plain.undeclared, []);
  const declared = judgeRecords(events, recordDeclarations([{ event: "host.stall.dump", match: /stall-3/, reason: "the check asks for the dump" }]));
  assert.deepEqual(declared.missing, []);
});

test("a declared record passes, and a declaration that no record matched is missing", () => {
  const declared = recordDeclarations([
    { event: "workbench.call", match: /notice n-1 is not shown/, reason: "the check closes a notice that is no longer shown" },
    { event: "host.record.error", match: /missing\.js/, reason: "the check asks for an asset that the plugin does not ship" },
    { event: "host.record.warn", match: /never written/, reason: "a declaration that no record of the check holds" },
  ]);
  const { undeclared, missing } = judgeRecords([WARN_CALL, ERROR_RECORD, INFO], declared);
  assert.deepEqual(undeclared, []);
  assert.deepEqual(missing, ["host.record.warn /never written/ (a declaration that no record of the check holds)"]);
});

test("a declaration holds only records of its own event name", () => {
  const declared = recordDeclarations([{ event: "host.record.error", match: /not shown/, reason: "the wrong event name for the warn" }]);
  const { undeclared, missing } = judgeRecords([WARN_CALL], declared);
  assert.equal(undeclared.length, 1);
  assert.equal(missing.length, 1);
});

test("a declaration needs the event name and a reason", () => {
  assert.throws(() => recordDeclarations([{ match: /x/, reason: "the check causes it" }]), /full event name/);
  assert.throws(() => recordDeclarations([{ event: "host.record.error", match: /x/ }]), /needs a reason/);
  assert.throws(() => recordDeclarations([{ event: "host.record.error", match: "x", reason: "the check causes it" }]), /match must be a RegExp/);
  assert.throws(() => recordDeclarations([]), /nonempty list/);
  assert.throws(() => noticeDeclarations([{ kind: "bad", reason: "the check causes it" }]), /needs a kind/);
});

// Entries in the form of the status core.notices (docs/spec/notifications.md#commands-and-statuses).
const ENTRY = { id: "n-1", kind: "error", title: "저장하지 못했습니다", text: "probeclose.save left the tab modified", source: { kind: "tab" }, count: 1, read: false, window: "main" };

test("a notice that the check did not declare fails it, and a declared notice that no window showed is missing", () => {
  assert.deepEqual(judgeNotices([ENTRY], []), { undeclared: ["main: error 저장하지 못했습니다: probeclose.save left the tab modified"], missing: [] });
  const declared = noticeDeclarations([
    { kind: "error", match: /left the tab modified/, reason: "the save of the probe leaves the tab modified" },
    { kind: "warning", reason: "a warning that the check never shows" },
  ]);
  assert.deepEqual(judgeNotices([ENTRY], declared), { undeclared: [], missing: ["warning (a warning that the check never shows)"] });
});

test("a capture is kept in the evidence folder with its row in the index, and the private still folder is removed", (t) => {
  const root = mkdtempSync(join(tmpdir(), "soksak-run-gate-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const still = join(root, "config", "logs", "captures", "still-1", "still.png");
  mkdirSync(dirname(still), { recursive: true });
  writeFileSync(still, Buffer.from([0x89, 0x50, 0x4e, 0x47]));
  const evidence = join(root, "run");
  const path = keepCapture(evidence, { source: still, test: "mygo a check / with marks", app: "mygo", window: "main", shows: "the grid of two cards", when: "end", own: true });
  assert.ok(path.startsWith(join(evidence, "captures")));
  assert.match(path, /-mygo-mygo-a-check-with-marks-main-end\.png$/);
  assert.deepEqual(readFileSync(path), Buffer.from([0x89, 0x50, 0x4e, 0x47]));
  assert.equal(existsSync(dirname(still)), false);
  const rows = readFileSync(join(evidence, "captures.jsonl"), "utf8").trim().split("\n").map((line) => JSON.parse(line));
  assert.deepEqual(rows, [{ test: "mygo a check / with marks", app: "mygo", window: "main", path, shows: "the grid of two cards", when: "end" }]);
  assert.throws(() => keepCapture("relative", { source: still, test: "x", app: "mygo", window: "main", shows: "x", when: "end", own: false }), /absolute evidence folder/);
});

test("a declaration may name the events under which the hosts store the same record", () => {
  const declared = recordDeclarations([{ event: ["workbench.record.error", "host.record.error"], match: /missing\.js/,
    reason: "a host stores the record of its workbench under its own layer" }]);
  assert.deepEqual(judgeRecords([ERROR_RECORD], declared), { lines: ["error host page asset: /missing.js: not found"], undeclared: [], missing: [] });
});
