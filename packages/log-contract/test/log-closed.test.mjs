// The forms of log.closed that the hosts store for an exit request pass the audit against the event catalog
// (docs/spec/events.json): each source that the description names is a value of the field source, and windows and ready are
// numbers.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { auditLog } from "../index.js";

const catalog = JSON.parse(readFileSync(new URL("../../../docs/spec/events.json", import.meta.url), "utf8"));
const line = (seq, event, fields) => JSON.stringify({
  ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level: "info", class: catalog.events[event].class, layer: "host", event, fields,
});
const open = line(1, "log.open", { schema: catalog.schema, pid: 7, role: "host", boot: "b1" });

test("every exit-request source that the hosts store passes the audit of log.closed", () => {
  const forms = [
    { cause: "exit-request", source: "framework", event_type: 13, windows: 0, ready: 0 },
    { cause: "exit-request", source: "framework", windows: 2, ready: 2 },
    { cause: "exit-request", source: "menu", event_type: 10, windows: 1, ready: 1 },
    { cause: "exit-request", source: "host", request: "quit-command", windows: 1, ready: 1 },
    { cause: "exit-request", source: "apple-event", sender_pid: 9, sender: "com.example.sender", windows: 1, ready: 1 },
    { cause: "exit-request", source: "signal", signal: 15, sender_pid: 9, windows: 1, ready: 1 },
  ];
  const text = [open, ...forms.map((fields, i) => line(i + 2, "log.closed", fields))].join("\n");
  assert.deepEqual(auditLog("host-b1.jsonl", text, catalog), []);
});

test("a log.closed whose source is no named source is a finding", () => {
  const text = [open, line(2, "log.closed", { cause: "exit-request", source: "elsewhere", windows: 0, ready: 0 })].join("\n");
  assert.match(auditLog("host-b1.jsonl", text, catalog)[0].message, /log\.closed: data\/source must be equal to one of the allowed values/);
});

test("a log.closed whose windows or ready is no number is a finding", () => {
  const text = [open, line(2, "log.closed", { cause: "exit-request", source: "framework", windows: "0", ready: 0 })].join("\n");
  assert.match(auditLog("host-b1.jsonl", text, catalog)[0].message, /log\.closed: data\/windows must be number/);
});
