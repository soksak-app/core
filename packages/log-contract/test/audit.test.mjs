// The audit of the logs that tests leave (docs/spec/logging.md#checking).
import assert from "node:assert/strict";
import test from "node:test";

import { join } from "node:path";

import { auditLog, auditLogs, composeCatalogs, parseLog, processOf } from "../index.js";

const objectFields = (properties = {}, required = Object.keys(properties)) => ({
  $schema: "https://json-schema.org/draft/2020-12/schema",
  type: "object",
  properties,
  required,
});
const catalog = {
  schema: 3,
  events: {
    "log.open": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ schema: { type: "number" }, pid: { type: "number" }, role: { type: "string" }, boot: { type: "string" } }) },
    "log.dropped": { layer: "host", class: "lifecycle", level: "warn", fields: objectFields({ from_seq: { type: "number" }, to_seq: { type: "number" }, count: { type: "number" } }) },
    "native.input.key_down": { layer: "native", class: "input", level: "info", fields: objectFields({ keyCode: { type: "number" } }) },
    "native.input.text": { layer: "native", class: "input", level: "info", cids: "required", fields: objectFields({ keyCode: { type: "number" } }) },
    "page.terminal.send": { layer: "page", class: "input", level: "info", fields: objectFields() },
    "sidecar.probe.pty_write": { layer: "sidecar", class: "io", level: "info", fields: objectFields({ hex: { type: "string" } }) },
    "native.record.error": { layer: "native", class: "lifecycle", level: "error", fields: objectFields({ where: { type: "string" }, text: { type: "string" } }) },
    "log.policy": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ source: { type: "string" }, classes: { type: "object" } }) },
  },
  chains: { key: ["native.input.key_down", "page.terminal.send", "sidecar.probe.pty_write"] },
};

// The class of a line is the class that the catalog declares for its event; a test passes `class: undefined` to omit it.
// A line of the layer page or plugin names its page and a line of the layer workbench its start unless the test gives the
// member itself, also to leave it out.
const line = (seq, event, fields = {}, extra = {}) => JSON.stringify({
  ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level: "info", class: catalog.events[event]?.class, layer: "host", event, fields,
  ...(["page", "plugin"].includes(extra.layer) && !("page" in extra) ? { page: "1791948729050" } : {}),
  ...(extra.layer === "workbench" && !("start" in extra) ? { start: "1791948729050" } : {}), ...extra,
});
const open = line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" });
// The policy that stores every level, as the debug switch sets it; without it the default policy, which stores only
// error, is in force.
const debugOn = (seq) => line(seq, "log.policy", { source: "file", classes: { lifecycle: "trace", input: "trace", call: "trace", io: "trace", frame: "trace" } });

test("a log with declared events, consecutive seq and a complete chain passes", () => {
  const text = [
    open,
    line(2, "native.input.key_down", { keyCode: 36 }, { cids: ["b1.1"] }),
    line(3, "page.terminal.send", {}, { cids: ["b1.1"], layer: "page" }),
    line(4, "sidecar.probe.pty_write", { hex: "0d" }, { cids: ["b1.1"], layer: "sidecar" }),
  ].join("\n");
  assert.deepEqual(auditLog("host-b1.jsonl", text, catalog), []);
});

test("a declared event whose line has no class or another class, and a declared event marked undeclared, are findings", () => {
  const findings = auditLog("host-b1.jsonl", [
    open,
    line(2, "native.input.key_down", { keyCode: 1 }, { class: undefined }),
    line(3, "native.input.key_down", { keyCode: 1 }, { class: "io" }),
    line(4, "native.input.key_down", { keyCode: 1 }, { undeclared: true }),
    line(5, "native.input.key_down", { keyCode: 1 }),
  ].join("\n"), catalog);
  assert.deepEqual(findings, [
    { line: 2, message: "event native.input.key_down has no class, the catalog declares input" },
    { line: 3, message: "event native.input.key_down has the class io, the catalog declares input" },
    { line: 4, message: "event native.input.key_down is marked undeclared but the catalog declares it" },
  ]);
});

test("an undeclared event is accepted only when the line says undeclared and has no class", () => {
  const findings = auditLog("host-b1.jsonl", [
    open,
    line(2, "host.test.event", {}, { undeclared: true }),
    line(3, "host.test.event", {}, { undeclared: true, class: "call" }),
    line(4, "host.test.event", {}),
  ].join("\n"), catalog);
  assert.deepEqual(findings, [
    { line: 3, message: "event host.test.event is undeclared, so it has no class, found call" },
    { line: 4, message: "event host.test.event is not declared" },
  ]);
});

test("the main file holds error, warn and info, and the debug file holds debug and trace", () => {
  const debugLine = (seq, level) => line(seq, "native.input.key_down", { keyCode: 1 }, { level });
  const debugOpen = line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" });
  assert.deepEqual(auditLog("host-b1.jsonl", [open, debugLine(2, "warn"), debugLine(3, "error")].join("\n"), catalog), []);
  assert.deepEqual(auditLog("host-b1.debug.jsonl.2", [debugOpen, debugLine(2, "debug"), debugLine(3, "trace")].join("\n"), catalog), []);
  assert.deepEqual(auditLog("host-b1.jsonl.1", [open, debugLine(2, "debug"), debugLine(3, "trace")].join("\n"), catalog), [
    { line: 2, message: "the level debug belongs to the debug file, and this is a file of the channel other" },
    { line: 3, message: "the level trace belongs to the debug file, and this is a file of the channel other" },
  ]);
  // log.open and log.rotated start every file at the level info, so they are in the file of either channel.
  assert.deepEqual(auditLog("host-b1.debug.jsonl", [debugOpen, debugLine(2, "info")].join("\n"), catalog), [
    { line: 2, message: "the level info belongs to the main file, and this is a file of the channel debug" },
  ]);
});

test("an undeclared event of the layer plugin has the class lifecycle and is accepted only with it", () => {
  const findings = auditLog("host-b1.jsonl", [
    open,
    line(2, "plugin.probe.other", {}, { undeclared: true, layer: "plugin", class: "lifecycle" }),
    line(3, "plugin.probe.other", {}, { undeclared: true, layer: "plugin", class: "call" }),
    line(4, "plugin.probe.other", {}, { undeclared: true, layer: "plugin" }),
  ].join("\n"), catalog);
  assert.deepEqual(findings, [
    { line: 3, message: "event plugin.probe.other is undeclared in the layer plugin, so it has the class lifecycle, found call" },
    { line: 4, message: "event plugin.probe.other is undeclared in the layer plugin, so it has the class lifecycle, found none" },
  ]);
});

test("an undeclared event, a missing field and a field of the wrong type are reported with the line", () => {
  const text = [
    open,
    line(2, "native.input.unknown", {}),
    line(3, "native.input.key_down", {}),
    line(4, "native.input.key_down", { keyCode: "36" }),
  ].join("\n");
  const findings = auditLog("host-b1.jsonl", text, catalog);
  assert.deepEqual(findings.map((f) => f.line), [2, 3, 4]);
  assert.match(findings[0].message, /event native.input.unknown is not declared/);
  assert.match(findings[1].message, /fields do not match the schema of native\.input\.key_down: data must have required property 'keyCode'/);
  assert.match(findings[2].message, /fields do not match the schema of native\.input\.key_down: data\/keyCode must be number/);
});

test("an event that the writer stored cut holds its head and the size before the cut, and the audit does not ask for the declared fields", () => {
  const cut = (seq, extra, fields = { head: '{"keyCode":' }) => line(seq, "native.input.key_down", fields, extra);
  assert.deepEqual(auditLog("host-b1.jsonl", [open, cut(2, { truncated: 2097152 })].join("\n"), catalog), []);
  const findings = auditLog("host-b1.jsonl", [
    open,
    cut(2, { truncated: 0 }),
    cut(3, { truncated: "big" }),
    cut(4, { truncated: 2097152 }, {}),
    cut(5, { truncated: 2097152 }, { head: 7 }),
  ].join("\n"), catalog);
  assert.deepEqual(findings.map((f) => f.line), [2, 3, 4, 5]);
  assert.match(findings[0].message, /truncated must be a positive integer/);
  assert.match(findings[1].message, /truncated must be a positive integer/);
  assert.match(findings[2].message, /fields of a truncated event must hold the string head/);
  assert.match(findings[3].message, /fields of a truncated event must hold the string head/);
});

test("a gap of seq is a finding unless log.dropped names the range", () => {
  const gap = [open, line(2, "native.input.key_down", { keyCode: 1 }), line(5, "native.input.key_down", { keyCode: 2 })].join("\n");
  assert.match(auditLog("f.jsonl", gap, catalog)[0].message, /seq 5 follows seq 2/);
  const explained = [open, line(2, "native.input.key_down", { keyCode: 1 }),
    line(3, "log.dropped", { from_seq: 4, to_seq: 4, count: 1 }), line(5, "native.input.key_down", { keyCode: 2 })].join("\n");
  assert.deepEqual(auditLog("f.jsonl", explained, catalog), []);
});

test("a declared chain with a missing hop is a finding for its correlation identifier", () => {
  const text = [
    open,
    debugOn(2),
    line(3, "native.input.key_down", { keyCode: 36 }, { cids: ["b1.1"] }),
    line(4, "page.terminal.send", {}, { cids: ["b1.1"], layer: "page" }),
  ].join("\n");
  const findings = auditLog("host-b1.jsonl", text, catalog);
  assert.equal(findings.length, 1);
  assert.match(findings[0].message, /chain key of b1.1 lacks sidecar.probe.pty_write/);
});

test("a chain ends at an error event that carries its correlation identifier", () => {
  // The key reached no later layer because it failed; the error with the identifier is the record of its end.
  const text = [
    open,
    debugOn(2),
    line(3, "native.input.key_down", { keyCode: 2 }, { cids: ["b1.1"] }),
    line(4, "native.record.error", { where: "input method", text: "input method did not answer" }, { cids: ["b1.1"], layer: "native", level: "error" }),
    line(5, "native.input.key_down", { keyCode: 3 }, { cids: ["b1.2"] }),
  ].join("\n");
  const findings = auditLogs([{ file: "host-b1.jsonl", text }], catalog, () => true);
  assert.deepEqual(findings.map(({ line, message }) => [line, message]), [[5, "chain key of b1.2 lacks page.terminal.send"]]);
});

test("a chain does not ask for a hop whose class and level the policy in force of the process does not store", () => {
  // The person narrowed the policy, so the debug hop is not stored; a key before the change still needs it.
  const gated = {
    ...catalog,
    events: {
      ...catalog.events,
      "page.terminal.send": { layer: "page", class: "input", level: "debug", fields: objectFields() },
      "log.policy": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ source: { type: "string" }, classes: { type: "object" } }) },
    },
    chains: { key: ["native.input.key_down", "page.terminal.send"] },
  };
  const info = { lifecycle: "info", input: "info", call: "info", io: "info", frame: "info" };
  const text = [
    open,
    debugOn(2),
    line(3, "native.input.key_down", { keyCode: 2 }, { cids: ["b1.1"] }),
    line(4, "log.policy", { source: "file", classes: info }, { class: "lifecycle" }),
    line(5, "native.input.key_down", { keyCode: 3 }, { cids: ["b1.2"] }),
  ].join("\n");
  const findings = auditLogs([{ file: "host-b1.jsonl", text }], gated);
  assert.deepEqual(findings.map(({ line, message }) => [line, message]), [[3, "chain key of b1.1 lacks page.terminal.send"]]);
});

test("a process that recorded no policy is judged by the default policy, which stores only error", () => {
  const gated = {
    ...catalog,
    events: { ...catalog.events, "page.terminal.send": { layer: "page", class: "input", level: "info", fields: objectFields() } },
    chains: { key: ["native.input.key_down", "page.terminal.send"] },
  };
  const text = [open, line(2, "native.input.key_down", { keyCode: 2 }, { cids: ["b1.1"] })].join("\n");
  assert.deepEqual(auditLogs([{ file: "host-b1.jsonl", text }], gated), []);
});

test("a hop declared with several levels is not asked for when the policy in force does not store one of them", () => {
  // A call is stored at debug when it succeeds and at warn when it is refused; a policy at info stores only the refusal.
  const gated = {
    ...catalog,
    events: {
      ...catalog.events,
      "page.terminal.send": { layer: "page", class: "input", level: ["debug", "warn"], fields: objectFields() },
      "log.policy": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ source: { type: "string" }, classes: { type: "object" } }) },
    },
    chains: { key: ["native.input.key_down", "page.terminal.send"] },
  };
  const info = { lifecycle: "info", input: "info", call: "info", io: "info", frame: "info" };
  const text = [
    open,
    line(2, "log.policy", { source: "file", classes: info }, { class: "lifecycle" }),
    line(3, "native.input.key_down", { keyCode: 3 }, { cids: ["b1.2"] }),
  ].join("\n");
  assert.deepEqual(auditLogs([{ file: "host-b1.jsonl", text }], gated), []);
  // A policy that comes into force while the chain runs, between its first and its last event, also leaves the hop out.
  const during = [
    open,
    line(2, "native.input.key_down", { keyCode: 3 }, { cids: ["b1.3"] }),
    line(3, "log.policy", { source: "file", classes: info }, { class: "lifecycle" }),
    line(4, "native.input.text", { keyCode: 3 }, { cids: ["b1.3"] }),
  ].join("\n");
  assert.deepEqual(auditLogs([{ file: "host-b1.jsonl", text: during }], { ...gated, chains: { key: ["native.input.key_down", "page.terminal.send", "native.input.text"] } }), []);
});

test("the policy that a change of diagnostics.log brings is in force from the change, before the host records it", () => {
  // The page puts the policy of the setting in its gate when the setting changes; the host records log.policy after it.
  const gated = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.settings.change": { layer: "workbench", class: "input", level: "info", fields: objectFields({ actor: { type: "string" }, keys: { type: "string" } }) },
      "page.terminal.send": { layer: "page", class: "input", level: "debug", fields: objectFields() },
      "log.policy": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ source: { type: "string" }, classes: { type: "object" } }) },
    },
    chains: { settings: ["workbench.settings.change", "page.terminal.send"] },
  };
  const info = { lifecycle: "info", input: "info", call: "info", io: "info", frame: "info" };
  const text = [
    open,
    line(2, "workbench.settings.change", { actor: "core.settings.set", keys: "mode,diagnostics.log" }, { cids: ["p1.1"], layer: "workbench", class: "input" }),
    line(3, "log.policy", { source: "file", classes: info }, { class: "lifecycle", cids: ["p1.1"] }),
  ].join("\n");
  assert.deepEqual(auditLogs([{ file: "host-b1.jsonl", text }], gated), []);
});

test("a policy is in force from the change of a rotated file whose cids it carries when page time is later", () => {
  const callChain = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.settings.change": { layer: "workbench", class: "call", level: "info", fields: objectFields({ actor: { type: "string" }, keys: { type: "string" } }) },
      "workbench.call": { layer: "workbench", class: "call", level: ["debug", "warn"], fields: objectFields() },
      "host.binding.call": { layer: "host", class: "call", level: ["debug", "warn"], fields: objectFields() },
      "log.policy": catalog.events["log.policy"],
    },
    chains: { settings: ["workbench.settings.change", "workbench.call", "host.binding.call"] },
  };
  const debug = { lifecycle: "info", input: "error", call: "debug", io: "error", frame: "error" };
  const error = { lifecycle: "info", input: "error", call: "error", io: "error", frame: "error" };
  const firstGeneration = lines(
    line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }, { ts_us: 1001 }),
    line(2, "log.policy", { source: "file", classes: debug }, { ts_us: 2000 }),
    line(3, "workbench.settings.change", { actor: "core.settings.set", keys: "diagnostics.log" }, { layer: "workbench", class: "call", cids: ["p1.1"], ts_us: 5000 }),
  );
  const currentGeneration = lines(
    line(4, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }, { ts_us: 3000 }),
    line(5, "log.policy", { source: "file", classes: error }, { ts_us: 4000, cids: ["p1.1"] }),
    line(6, "log.policy", { source: "file", classes: debug }, { ts_us: 6000 }),
  );
  assert.deepEqual(auditLogs([
    { file: "host-7-b1.jsonl.1", text: firstGeneration },
    { file: "host-7-b1.jsonl", text: currentGeneration },
  ], callChain), []);
});

test("same seq in another process cannot hide a missing workbench.call", () => {
  const callChain = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.settings.change": { layer: "workbench", class: "call", level: "info", fields: objectFields({ actor: { type: "string" }, keys: { type: "string" } }) },
      "workbench.call": { layer: "workbench", class: "call", level: "debug", fields: objectFields() },
      "host.binding.call": { layer: "host", class: "call", level: "debug", fields: objectFields() },
      "log.policy": catalog.events["log.policy"],
    },
    chains: { settings: ["workbench.settings.change", "workbench.call", "host.binding.call"] },
  };
  const debug = { lifecycle: "info", input: "error", call: "debug", io: "error", frame: "error" };
  const error = { lifecycle: "info", input: "error", call: "error", io: "error", frame: "error" };
  const host = lines(
    line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }),
    line(2, "log.policy", { source: "file", classes: debug }),
    line(3, "workbench.settings.change", { actor: "core.settings.set", keys: "diagnostics.log" }, { layer: "workbench", class: "call", cids: ["p1.1"] }),
  );
  const other = lines(
    line(1, "log.open", { schema: 3, pid: 8, role: "host", boot: "b2" }, { ts_us: 1001 }),
    line(2, "native.input.key_down", { keyCode: 1 }),
    line(3, "log.policy", { source: "file", classes: error }, { ts_us: 1003 }),
  );
  assert.deepEqual(auditLogs([
    { file: "host-7-b1.jsonl", text: host },
    { file: "host-8-b2.jsonl", text: other },
  ], callChain).map(({ line, message }) => [line, message]), [[3, "chain settings of p1.1 lacks workbench.call"]]);
});

test("a missing call remains a finding when the policy that the change brings stores it", () => {
  const callChain = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.settings.change": { layer: "workbench", class: "call", level: "info", fields: objectFields({ actor: { type: "string" }, keys: { type: "string" } }) },
      "workbench.call": { layer: "workbench", class: "call", level: "debug", fields: objectFields() },
      "host.binding.call": { layer: "host", class: "call", level: "debug", fields: objectFields() },
      "log.policy": catalog.events["log.policy"],
    },
    chains: { settings: ["workbench.settings.change", "workbench.call", "host.binding.call"] },
  };
  const debug = { lifecycle: "info", input: "error", call: "debug", io: "error", frame: "error" };
  const error = { lifecycle: "info", input: "error", call: "error", io: "error", frame: "error" };
  const text = lines(
    line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }, { ts_us: 1001 }),
    line(2, "log.policy", { source: "file", classes: error }, { ts_us: 2000 }),
    line(3, "workbench.settings.change", { actor: "core.settings.set", keys: "diagnostics.log" }, { layer: "workbench", class: "call", cids: ["p1.1"], ts_us: 5000 }),
    line(4, "log.policy", { source: "file", classes: debug }, { ts_us: 4000, cids: ["p1.1"] }),
    line(5, "log.policy", { source: "file", classes: error }, { ts_us: 6000 }),
  );
  assert.deepEqual(auditLogs([{ file: "host-7-b1.jsonl", text }], callChain).map(({ line, message }) => [line, message]), [
    [3, "chain settings of p1.1 lacks workbench.call"],
  ]);
});

test("a policy is placed at the change whose cids it carries, so changes without a policy and policies of gated changes move no pair", () => {
  const callChain = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.settings.change": { layer: "workbench", class: "call", level: "info", fields: objectFields({ actor: { type: "string" }, keys: { type: "string" } }) },
      "workbench.call": { layer: "workbench", class: "call", level: ["debug", "warn"], fields: objectFields() },
      "host.binding.call": { layer: "host", class: "call", level: ["debug", "warn"], fields: objectFields() },
      "log.policy": catalog.events["log.policy"],
    },
    chains: { settings: ["workbench.settings.change", "workbench.call", "host.binding.call"] },
  };
  const debug = { lifecycle: "debug", input: "error", call: "debug", io: "error", frame: "error" };
  const error = { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" };
  const change = (seq, actor, cid, ts_us) =>
    line(seq, "workbench.settings.change", { actor, keys: "diagnostics.log,terminal.shell" }, { layer: "workbench", class: "call", cids: [cid], ts_us });
  const call = (seq, cid, ts_us) => [
    line(seq, "workbench.call", {}, { layer: "workbench", class: "call", level: "warn", cids: [cid], ts_us }),
    line(seq + 1, "host.binding.call", {}, { class: "call", level: "warn", cids: [cid], ts_us: ts_us + 1 }),
  ];
  const text = lines(
    line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }, { ts_us: 1001 }),
    line(2, "log.policy", { source: "file", classes: debug }, { ts_us: 2000 }),
    // Two reloads of the fixture list diagnostics.log with its stored value, so no policy follows them.
    change(3, "diagnostics.fixture", "p1.3", 3000),
    ...call(4, "p1.3", 3010),
    change(6, "diagnostics.fixture", "p2.3", 4000),
    ...call(7, "p2.3", 4010),
    // A change to error stores its record under debug and brings the policy error.
    change(9, "core.settings.set", "p3.2", 5000),
    line(10, "log.policy", { source: "file", classes: error }, { ts_us: 5016, cids: ["p3.2"] }),
    // The change to debug runs under error, which does not store its record; its policy is stored.
    line(11, "log.policy", { source: "file", classes: debug }, { ts_us: 6000, cids: ["p4.2"] }),
    // The change to error stores its record under debug; the policy error that it brings stores no workbench.call of it.
    change(12, "core.settings.set", "p5.2", 7000),
    line(13, "log.policy", { source: "file", classes: error }, { ts_us: 7016, cids: ["p5.2"] }),
    // A later change to debug runs under error, which does not store its record.
    line(14, "log.policy", { source: "file", classes: debug }, { ts_us: 9000, cids: ["p6.2"] }),
    // A reload of the fixture that leaves diagnostics.log as stored brings no policy.
    change(15, "diagnostics.fixture", "p7.3", 9500),
    ...call(16, "p7.3", 9510),
    // A reload of the fixture that returns diagnostics.log to error stores its record under debug and brings the policy
    // error, which stores no workbench.call of it.
    change(18, "diagnostics.fixture", "p8.4", 10000),
    line(19, "log.policy", { source: "file", classes: error }, { ts_us: 10006, cids: ["p8.4"] }),
    // The change to debug of the next check runs under error, which does not store its record.
    line(20, "log.policy", { source: "file", classes: debug }, { ts_us: 12000, cids: ["p9.2"] }),
    // The batch of the page reaches the writer after the watch applied the policy, so the policy of a change to error
    // takes the seq before the change that brought it.
    line(21, "log.policy", { source: "file", classes: error }, { ts_us: 13010, cids: ["p10.2"] }),
    change(22, "core.settings.set", "p10.2", 13000),
  );
  assert.deepEqual(auditLogs([{ file: "host-7-b1.jsonl", text }], callChain), []);
});

test("an event of the layer page or plugin names the page that wrote it, and an event of another layer names none", () => {
  const text = [
    open,
    line(2, "page.terminal.send", {}, { layer: "page", page: "1791948729050" }),
    line(3, "page.terminal.send", {}, { layer: "page", page: undefined }),
    line(4, "page.terminal.send", {}, { layer: "page", page: "" }),
    line(5, "native.input.key_down", { keyCode: 2 }, { layer: "native", page: "1791948729050" }),
  ].join("\n");
  assert.deepEqual(auditLog("host-b1.jsonl", text, catalog).map(({ line, message }) => [line, message]), [
    [3, "an event of the layer page names the document that wrote it in page"],
    [4, "an event of the layer page names the document that wrote it in page"],
    [5, "page names the writing document only on an event of the layer page or plugin, not native"],
  ]);
});

test("an event of the layer workbench names the start of the workbench in start, and a plugin event names its page or its workbench start", () => {
  const record = { where: "w", text: "t" };
  const text = [
    line(1, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }),
    line(2, "workbench.record.info", record, { class: "lifecycle", layer: "workbench", start: "S1" }),
    line(3, "workbench.record.info", record, { class: "lifecycle", layer: "workbench", start: undefined }),
    line(4, "workbench.record.info", record, { class: "lifecycle", layer: "workbench", start: "S1", page: "P1" }),
    line(5, "plugin.probe.saved", {}, { class: "lifecycle", layer: "plugin", page: undefined, start: "S1" }),
    line(6, "plugin.probe.saved", {}, { class: "lifecycle", layer: "plugin", page: "P1" }),
    line(7, "plugin.probe.saved", {}, { class: "lifecycle", layer: "plugin", page: "P1", start: "S1" }),
    line(8, "plugin.probe.saved", {}, { class: "lifecycle", layer: "plugin", page: undefined }),
    line(9, "page.terminal.send", {}, { layer: "page", start: "S1" }),
    line(10, "native.input.key_down", { keyCode: 2 }, { layer: "native", start: "S1" }),
  ].join("\n");
  const workbench = { ...catalog, events: { ...catalog.events,
    "workbench.record.<level>": { layer: "workbench", class: "lifecycle", level: ["error", "info"], fields: objectFields({ where: { type: "string" }, text: { type: "string" } }) },
    "plugin.probe.saved": { layer: "plugin", class: "lifecycle", level: "info", fields: objectFields() } } };
  assert.deepEqual(auditLog("host-b1.jsonl", text, workbench).map(({ line, message }) => [line, message]), [
    [3, "an event of the layer workbench names the document that wrote it in start"],
    [4, "page names the writing document only on an event of the layer page or plugin, not workbench"],
    [7, "an event of the layer plugin names the document that wrote it in one of page and start, found both"],
    [8, "an event of the layer plugin names the document that wrote it in page or start"],
    [9, "start names the writing document only on an event of the layer workbench or plugin, not page"],
    [10, "start names the writing document only on an event of the layer workbench or plugin, not native"],
  ]);
});

test("a file of the event schema 2 is rejected with the file name and the number", () => {
  const earlier = line(1, "log.open", { schema: 2, pid: 1, role: "host", boot: "b" });
  assert.throws(() => parseLog("e.jsonl", earlier), /e\.jsonl: schema 2 is not 3/);
});

test("a file whose first line is not log.open, or whose schema is unknown, is rejected with the file name and the value", () => {
  assert.throws(() => parseLog("a.jsonl", line(1, "native.input.key_down", { keyCode: 1 })), /a\.jsonl: the first line is not log\.open/);
  const other = line(1, "log.open", { schema: 9, pid: 1, role: "host", boot: "b" });
  assert.throws(() => parseLog("b.jsonl", other), /b\.jsonl: schema 9 is not 3/);
  assert.throws(() => parseLog("c.jsonl", `${open}\n{not json`), /c\.jsonl:2: not JSON/);
  // A file of the earlier schema is rejected: it has no mono_ns and the reader keeps no code for it.
  const earlier = line(1, "log.open", { schema: 1, pid: 1, role: "host", boot: "b" });
  assert.throws(() => parseLog("d.jsonl", earlier), /d\.jsonl: schema 1 is not 3/);
});

test("a catalog from the earlier catalog grammar is rejected and a catalog of the grammar 3 is read", () => {
  assert.throws(() => auditLog("host-b1.jsonl", open, { ...catalog, schema: 2 }), /event catalog schema is 2; expected 3/);
  assert.deepEqual(auditLog("host-b1.jsonl", open, catalog), []);
});

test("a line without mono_ns, or with a mono_ns that is not a positive integer, is a finding", () => {
  const withMono = (seq, mono) => JSON.stringify({ ts_us: 1000 + seq, ...(mono === undefined ? {} : { mono_ns: mono }), seq, level: "info", class: "lifecycle", layer: "host", event: "log.dropped", fields: { from_seq: 1, to_seq: 1, count: 1 } });
  const findings = auditLog("host-b1.jsonl", [open, withMono(2), withMono(3, "1"), withMono(4, 1.5), withMono(5, 0), withMono(6, 7)].join("\n"), catalog);
  assert.deepEqual(findings.map((f) => f.line), [2, 3, 4, 5]);
  for (const finding of findings) assert.match(finding.message, /mono_ns must be a positive integer/);
});

test("an event that the catalog declares with cids required is a finding without cids, with an empty list, or with a value that is not a string", () => {
  const text = [
    open,
    line(2, "native.input.text", { keyCode: 1 }),
    line(3, "native.input.text", { keyCode: 1 }, { cids: [] }),
    line(4, "native.input.text", { keyCode: 1 }, { cids: [7] }),
    line(5, "native.input.text", { keyCode: 1 }, { cids: ["b1.1"] }),
  ].join("\n");
  const findings = auditLog("host-b1.jsonl", text, catalog);
  assert.deepEqual(findings.filter((f) => /requires cids/.test(f.message)).map((f) => f.line), [2, 3, 4]);
  assert.match(findings.find((f) => f.line === 2).message, /event native\.input\.text requires cids/);
});

test("the golden lines and the golden catalog pass the audit", async () => {
  const { readFileSync } = await import("node:fs");
  const read = (name) => readFileSync(new URL(`../../../docs/spec/cases/log-contract/${name}`, import.meta.url), "utf8");
  const golden = JSON.parse(read("catalog.json"));
  for (const name of ["key.jsonl", "dropped.jsonl"]) {
    assert.deepEqual(auditLog(name, read(name), golden), [], name);
  }
});

test("sampler memory records match one strict role-shaped event schema", async () => {
  const { readFileSync } = await import("node:fs");
  // A reading row holds the footprint and its parts (docs/spec/performance-trace.md); a failed reading holds the error alone.
  const eventCatalog = JSON.parse(readFileSync(new URL("../../../docs/spec/events.json", import.meta.url), "utf8"));
  const records = [
    { rss_host_kb: 100, footprint_kb: 110, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { error: "host memory unavailable" },
    { role: "sidecar", name: "vt", pid: 20, rss_kb: 30, footprint_kb: 40, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { role: "sidecar", name: "vt", pid: 20, error: "process ended" },
    { role: "page", window: "window-a", pid: 21, rss_kb: 31, footprint_kb: 41, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { role: "page", window: "window-a", error: "window facts unavailable" },
    { role: "page", window: "window-a", pid: 0, error: "web process has not started" },
    { role: "document", window: "window-a", surface: "surface-a", document: "page", pid: 22, rss_kb: 32, footprint_kb: 42, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { role: "document", window: "window-a", surface: "surface-a", document: "page", pid: 0, error: "web process has not started" },
  ];
  const rows = records.map((fields, index) => JSON.stringify({
    ts_us: 1000 + index,
    mono_ns: 5_000_000 + index,
    seq: index + 2,
    level: "debug",
    class: "call",
    layer: "host",
    event: "host.sampler.memory",
    fields,
  }));
  const header = JSON.stringify({
    ts_us: 1000,
    mono_ns: 5_000_001,
    seq: 1,
    level: "info",
    class: "lifecycle",
    layer: "host",
    event: "log.open",
    fields: { schema: 3, pid: 7, role: "host", boot: "b1" },
  });
  assert.deepEqual(auditLog("host-b1.debug.jsonl", [header, ...rows].join("\n"), eventCatalog), []);

  const malformed = [
    { role: "page", pid: 21, rss_kb: 31, footprint_kb: 41, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { role: "document", window: "window-a", document: "page", pid: 22, error: "missing surface" },
    { role: "document", window: "window-a", surface: "surface-a", pid: 22, rss_kb: 32, footprint_kb: 42, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { error: "failed", rss_host_kb: 100, footprint_kb: 110, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0 },
    { role: "document", window: "window-a", surface: "surface-a", document: "page", pid: 22, rss_kb: 32, footprint_kb: 42, internal_kb: 50, compressed_kb: 5, purgeable_kb: 1, graphics_kb: 2, media_kb: 0, network_kb: 0, neural_kb: 0, error: "conflicting state" },
  ];
  const malformedRows = malformed.map((fields, index) => JSON.stringify({
    ts_us: 2000 + index,
    mono_ns: 6_000_000 + index,
    seq: index + 2,
    level: "debug",
    class: "call",
    layer: "host",
    event: "host.sampler.memory",
    fields,
  }));
  assert.equal(auditLog("host-b1.debug.jsonl", [header, ...malformedRows].join("\n"), eventCatalog).length, malformed.length);
});

test("a family name with a placeholder declares every event of the family, and a layer outside the catalog is left to its own catalog", () => {
  const family = {
    schema: 3,
    layers: ["host", "workbench"],
    events: {
      "log.open": catalog.events["log.open"],
      "workbench.record.<level>": { layer: "workbench", class: "lifecycle", level: "info", fields: objectFields({ where: { type: "string" }, text: { type: "string" } }) },
      "workbench.trace.<event>": { layer: "workbench", class: "call", level: "debug", fields: objectFields() },
    },
  };
  const text = [
    open,
    line(2, "workbench.record.error", { where: "w", text: "t" }, { layer: "workbench", class: "lifecycle" }),
    line(3, "workbench.trace.command", { name: "x" }, { layer: "workbench", class: "call" }),
    line(4, "workbench.trace.sidecar.send", {}, { layer: "workbench", class: "call" }),
    line(5, "plugin.terminal.send", { n: 1 }, { layer: "plugin" }),
    line(6, "workbench.record.error", { where: "w" }, { layer: "workbench", class: "lifecycle" }),
    line(7, "workbench.unknown.thing", {}, { layer: "workbench" }),
  ].join("\n");
  assert.deepEqual(auditLog("host-b1.jsonl", text, family), [
    { line: 6, message: "fields do not match the schema of workbench.record.error: data must have required property 'text'" },
    { line: 7, message: "event workbench.unknown.thing is not declared" },
  ]);
});

test("an optional field is checked only when present, and a type with | accepts each of its parts", () => {
  const optional = {
    schema: 3,
    events: {
      "log.open": catalog.events["log.open"],
      "log.rotated": { layer: "host", class: "lifecycle", level: "info", fields: objectFields({ bytes: { type: "number" }, removed: { type: ["string", "null"] }, note: { type: "string" } }, ["bytes"]) },
    },
  };
  const text = [
    open,
    line(2, "log.rotated", { bytes: 1, removed: null }, { class: "lifecycle" }),
    line(3, "log.rotated", { bytes: 1, removed: "host-1.jsonl.5" }, { class: "lifecycle" }),
    line(4, "log.rotated", { bytes: 1 }, { class: "lifecycle" }),
    line(5, "log.rotated", { bytes: 1, removed: 7 }, { class: "lifecycle" }),
    line(6, "log.rotated", { bytes: 1, note: 3 }, { class: "lifecycle" }),
  ].join("\n");
  assert.deepEqual(auditLog("host-b1.jsonl", text, optional), [
    { line: 5, message: "fields do not match the schema of log.rotated: data/removed must be string,null" },
    { line: 6, message: "fields do not match the schema of log.rotated: data/note must be string" },
  ]);
});

const lines = (...items) => `${items.join("\n")}\n`;
const generation = (first, last, boot = "b1") => lines(
  line(first, "log.open", { schema: 3, pid: 7, role: "host", boot }),
  ...Array.from({ length: last - first }, (_, index) => line(first + 1 + index, "native.input.key_down", { keyCode: 1 })),
);

test("seq continues across the rotated generations of one process, and a missing generation is a finding", () => {
  const whole = [{ file: "host-1-2.jsonl.1", text: generation(1, 3) }, { file: "host-1-2.jsonl", text: generation(4, 6) }];
  assert.deepEqual(auditLogs(whole, catalog), []);
  const lost = [{ file: "host-1-2.jsonl.2", text: generation(1, 3) }, { file: "host-1-2.jsonl", text: generation(7, 9) }];
  assert.deepEqual(auditLogs(lost, catalog), [{ file: "host-1-2.jsonl", line: 1, message: "seq 7 follows seq 3" }]);
});

test("seq continues across the main file and the debug file of one process", () => {
  const main = lines(open, line(2, "native.input.key_down", { keyCode: 1 }), line(4, "native.input.key_down", { keyCode: 3 }));
  const debug = lines(line(3, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }), line(5, "native.input.key_down", { keyCode: 4 }, { level: "debug" }));
  assert.deepEqual(auditLogs([{ file: "host-1-2.jsonl", text: main }, { file: "host-1-2.debug.jsonl", text: debug }], catalog), []);
  const short = lines(line(3, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" }), line(6, "native.input.key_down", { keyCode: 4 }, { level: "debug" }));
  assert.deepEqual(auditLogs([{ file: "host-1-2.jsonl", text: main }, { file: "host-1-2.debug.jsonl", text: short }], catalog), [
    { file: "host-1-2.debug.jsonl", line: 2, message: "seq 6 follows seq 4" },
  ]);
});

test("the files of different processes have separate seq, and a file name outside the pattern is an error", () => {
  const host = { file: "host-1-2.jsonl", text: generation(1, 3) };
  const sidecar = { file: "probe-3-4.jsonl", text: generation(1, 2, "b2") };
  assert.deepEqual(auditLogs([host, sidecar], catalog), []);
  assert.throws(() => auditLogs([{ file: "other.log", text: generation(1, 2) }], catalog), /other\.log: not an event file name/);
});

test("an error event is a finding with its file and line unless the caller declares it", () => {
  const errorLine = (seq) => line(seq, "native.input.key_down", { keyCode: 1 }, { level: "error" });
  const text = lines(open, errorLine(2), errorLine(3));
  const logs = [{ file: "host-1-2.jsonl", text }];
  assert.deepEqual(auditLogs(logs, catalog), [
    { file: "host-1-2.jsonl", line: 2, message: "undeclared error native.input.key_down: {\"keyCode\":1}" },
    { file: "host-1-2.jsonl", line: 3, message: "undeclared error native.input.key_down: {\"keyCode\":1}" },
  ]);
  assert.deepEqual(auditLogs(logs, catalog, (file, entry) => entry.line === 2).map((f) => f.line), [3]);
});

test("the chains of the files of one configuration folder join, so a hop in a sidecar file completes a chain of the host file", () => {
  const host = lines(open,
    debugOn(2),
    line(3, "native.input.key_down", { keyCode: 36 }, { cids: ["b1.1"] }),
    line(4, "page.terminal.send", {}, { cids: ["b1.1"], layer: "page" }));
  const sidecar = lines(line(1, "log.open", { schema: 3, pid: 8, role: "probe", boot: "b2" }),
    line(2, "sidecar.probe.pty_write", { hex: "0d" }, { cids: ["b1.1"], layer: "sidecar" }));
  assert.deepEqual(auditLogs([{ file: "host-1-2.jsonl", text: host }, { file: "probe-3-4.jsonl", text: sidecar }], catalog), []);
  assert.deepEqual(auditLogs([{ file: "host-1-2.jsonl", text: host }], catalog), [
    { file: "host-1-2.jsonl", line: 3, message: "chain key of b1.1 lacks sidecar.probe.pty_write" },
  ]);
});

test("an entrance of calls that the catalog declares with a result has ok, micros and an error of the form <code>: <text> only when ok is false", () => {
  const withResult = {
    ...catalog,
    events: {
      ...catalog.events,
      "host.binding.call": {
        layer: "host", class: "call", level: ["debug", "warn"], result: true,
        fields: objectFields({ name: { type: "string" }, ok: { type: "boolean" }, micros: { type: "number" }, error: { type: "string" } }, ["name", "ok", "micros"]),
      },
    },
  };
  const call = (seq, fields) => line(seq, "host.binding.call", { name: "windowNew", micros: 12, ...fields }, { class: "call" });
  assert.deepEqual(auditLog("host-b1.jsonl", [
    open,
    call(2, { ok: true }),
    call(3, { ok: false, error: "-32603: the request is refused" }),
    call(4, { ok: false, error: "-32602: bad: params" }),
  ].join("\n"), withResult), []);
  const findings = auditLog("host-b1.jsonl", [
    open,
    call(2, { ok: true, error: "-32603: x" }),
    call(3, { ok: false }),
    call(4, { ok: false, error: "the request is refused" }),
    call(5, { ok: false, error: ": no code" }),
    call(6, { ok: true, micros: -1 }),
    call(7, { ok: true, micros: 1.5 }),
  ].join("\n"), withResult);
  assert.deepEqual(findings.map((f) => f.line), [2, 3, 4, 5, 6, 7]);
  assert.match(findings[0].message, /ok is true, so error must be absent/);
  assert.match(findings[1].message, /ok is false, so error is required/);
  assert.match(findings[2].message, /error must be <code>: <text>/);
  assert.match(findings[3].message, /error must be <code>: <text>/);
  assert.match(findings[4].message, /micros must be a non-negative integer/);
  assert.match(findings[5].message, /micros must be a non-negative integer/);
});

test("the chain of an operation of the workbench is complete when its call and the host record carry its identifiers, in any file", () => {
  const operations = {
    ...catalog,
    events: {
      ...catalog.events,
      "workbench.plugin.operation": { layer: "workbench", class: "call", level: "info", cids: "required", fields: objectFields({ action: { type: "string" }, plugin: { type: "string" } }) },
      "workbench.call": { layer: "workbench", class: "call", level: ["debug", "warn"], fields: objectFields({ name: { type: "string" } }) },
      "host.binding.call": { layer: "host", class: "call", level: ["debug", "warn"], fields: objectFields({ name: { type: "string" } }) },
    },
    chains: { plugin: ["workbench.plugin.operation", "workbench.call", "host.binding.call"] },
  };
  const start = (seq, cid) => line(seq, "workbench.plugin.operation", { action: "install", plugin: "tty" }, { cids: [cid], layer: "workbench", class: "call" });
  const call = (seq, cid) => line(seq, "workbench.call", { name: "pluginsRun" }, { cids: [cid], layer: "workbench", level: "debug", class: "call" });
  const binding = (seq, cid) => line(seq, "host.binding.call", { name: "plugins_run" }, { cids: [cid], level: "debug", class: "call" });
  const debugOpen = (seq) => line(seq, "log.open", { schema: 3, pid: 7, role: "host", boot: "b1" });
  // The start of an operation is stored at the level info (the main file); its calls are stored at the level debug (the debug file).
  const complete = [
    { file: "host-b1.jsonl", text: [open, debugOn(2), start(3, "p1.1")].join("\n") },
    { file: "host-b1.debug.jsonl", text: [debugOpen(4), call(5, "p1.1"), binding(6, "p1.1")].join("\n") },
  ];
  assert.deepEqual(auditLogs(complete, operations), []);
  // The host record is missing for the second operation, which the audit finds across the two files.
  const findings = auditLogs([
    { file: "host-b1.jsonl", text: [open, debugOn(2), start(3, "p1.1"), start(4, "p1.2")].join("\n") },
    { file: "host-b1.debug.jsonl", text: [debugOpen(5), call(6, "p1.1"), call(7, "p1.2"), binding(8, "p1.1")].join("\n") },
  ], operations);
  assert.deepEqual(findings.map(({ message }) => message), ["chain plugin of p1.2 lacks host.binding.call"]);
});

// The chain extension of a sidecar catalog and the lifecycle events of the layer sidecar (docs/spec/logging.md#sidecar-catalogs).
const extensionFixture = async (name) => {
  const { readFileSync } = await import("node:fs");
  return readFileSync(new URL(`../../../docs/spec/cases/log-contract/extension/${name}`, import.meta.url), "utf8");
};
const extensionCatalog = async () => composeCatalogs(JSON.parse(await extensionFixture("base.json")), JSON.parse(await extensionFixture("alpha.json")));
const extensionLogs = async (...names) => Promise.all(names.map(async (file) => ({ file, text: await extensionFixture(file) })));

test("catalog composition rejects a base catalog without its declared layers", { timeout: 5000 }, async () => {
  const base = JSON.parse(await extensionFixture("base.json"));
  delete base.layers;
  assert.throws(() => composeCatalogs(base), /base event catalog: layers must be an array/);
});

test("a chain extension of a sidecar catalog is complete when its events follow the request that names the sidecar, in any file", async () => {
  const catalog = await extensionCatalog();
  assert.deepEqual(auditLogs(await extensionLogs("host-1-2.jsonl", "alpha-3-4.jsonl"), catalog), []);
});

test("a chain extension reports the sidecar event that a request naming the sidecar lacks, with the file and line of the request", async () => {
  const catalog = await extensionCatalog();
  assert.deepEqual(auditLogs(await extensionLogs("host-1-2.jsonl", "alpha-idle-3-4.jsonl"), catalog), [
    { file: "host-1-2.jsonl", line: 3, message: "chain input of b1.1 lacks sidecar.alpha.write after host.sidecar.request of alpha" },
  ]);
});

test("a chain extension does not flag the cids of a request that names another sidecar", async () => {
  const catalog = await extensionCatalog();
  assert.deepEqual(auditLogs(await extensionLogs("host-other-1-2.jsonl", "alpha-idle-3-4.jsonl"), catalog), []);
});

test("an extension that names an unknown chain, an event outside the chain or an undeclared event is an error, not a finding", async () => {
  const base = JSON.parse(await extensionFixture("base.json"));
  const alpha = JSON.parse(await extensionFixture("alpha.json"));
  const withExtension = (extension) => composeCatalogs(base, { ...alpha, extends: [extension] });
  const good = alpha.extends[0];
  assert.throws(() => withExtension({ ...good, chain: "output" }), /sidecar alpha: the extension names the chain output, which the catalog does not declare/);
  assert.throws(() => withExtension({ ...good, after: "workbench.call" }), /sidecar alpha: the extension follows workbench\.call, which is not an event of the chain input/);
  assert.throws(() => withExtension({ ...good, after: "native.input.key_down" }), /sidecar alpha: the extension follows native\.input\.key_down, which has no field name/);
  assert.throws(() => withExtension({ ...good, events: ["sidecar.alpha.read"] }), /sidecar alpha: the extension names sidecar\.alpha\.read, which the catalog does not declare/);
  assert.throws(() => withExtension({ ...good, events: [] }), /sidecar alpha: the extension of the chain input lists no events/);
});

test("the lifecycle events of the layer sidecar that a sidecar catalog declares pass, and a field the catalog requires is a finding", async () => {
  const catalog = await extensionCatalog();
  assert.deepEqual(auditLogs(await extensionLogs("alpha-3-4.jsonl"), catalog), []);
  const text = (await extensionFixture("alpha-3-4.jsonl")).replace(',"reason":"disk full"', "");
  const missing = auditLogs([{ file: "alpha-3-4.jsonl", text }], catalog);
  assert.equal(missing.length, 1);
  assert.equal(missing[0].file, "alpha-3-4.jsonl");
  assert.equal(missing[0].line, 5);
  assert.match(missing[0].message, /fields do not match the schema of log\.dropped: data must have required property 'reason'/);
  const undeclared = (await extensionFixture("alpha-3-4.jsonl")).replaceAll("sidecar.alpha.start", "sidecar.alpha.begin");
  assert.deepEqual(auditLogs([{ file: "alpha-3-4.jsonl", text: undeclared }], catalog).map(({ message }) => message), [
    "event sidecar.alpha.begin is not declared", "event sidecar.alpha.begin is not declared",
  ]);
});

test("a sidecar catalog is refused when it names no sidecar, owns another layer, declares a foreign event or contradicts a shared lifecycle event", async () => {
  const base = JSON.parse(await extensionFixture("base.json"));
  const alpha = JSON.parse(await extensionFixture("alpha.json"));
  const compose = (change) => composeCatalogs(base, { ...alpha, ...change });
  assert.throws(() => compose({ sidecar: undefined }), /sidecar catalog: the member sidecar must name the sidecar/);
  assert.throws(() => compose({ layers: ["sidecar", "host"] }), /sidecar alpha: layers must be \["sidecar"\]/);
  assert.throws(() => compose({ events: { ...alpha.events, "sidecar.beta.write": alpha.events["sidecar.alpha.write"] } }), /sidecar alpha: event sidecar\.beta\.write does not start with sidecar\.alpha\./);
  assert.throws(() => compose({ events: { ...alpha.events, "host.sidecar.request": { ...alpha.events["sidecar.alpha.write"], layer: "host" } } }), /sidecar alpha: event host\.sidecar\.request has the layer host, not sidecar/);
  assert.throws(() => compose({ events: { ...alpha.events, "log.rotated": { ...alpha.events["log.rotated"], fields: objectFields({ bytes: { type: "number" } }) } } }), /sidecar alpha: event log\.rotated differs from the declaration of the base catalog/);
});

test("document field truncation is audited as the declared bounded envelope", { timeout: 5000 }, () => {
  const declaration = { ...catalog, events: { ...catalog.events,
    "plugin.probe.payload": { layer: "plugin", class: "io", level: "info", fields: objectFields({ body: { type: "object" } }) },
  } };
  const fields = { head: '{"body":', truncated: true };
  const event = line(3, "plugin.probe.payload", fields, { layer: "plugin", class: "io" });
  assert.deepEqual(auditLog("host-b1.jsonl", [open, debugOn(2), event].join("\n"), declaration), []);
});

test("document field truncation keeps the surface and session that the host writer stores in the fields", { timeout: 5000 }, () => {
  const declaration = { ...catalog, events: { ...catalog.events,
    "plugin.probe.payload": { layer: "plugin", class: "io", level: "info", fields: objectFields({ body: { type: "object" } }) },
  } };
  for (const fields of [{ head: '{"body":', truncated: true, surface: "tab-1" },
    { head: '{"body":', truncated: true, surface: "tab-1", session: "s-1" }]) {
    const event = line(3, "plugin.probe.payload", fields, { layer: "plugin", class: "io" });
    assert.deepEqual(auditLog("host-b1.jsonl", [open, debugOn(2), event].join("\n"), declaration), [],
      `the envelope with host identifiers was refused: ${JSON.stringify(fields)}`);
  }
  for (const fields of [{ head: "x", truncated: true, surface: 1 }, { head: "x", truncated: true, surface: "" }]) {
    const event = line(3, "plugin.probe.payload", fields, { layer: "plugin", class: "io" });
    assert.ok(auditLog("host-b1.jsonl", [open, debugOn(2), event].join("\n"), declaration).length > 0,
      `an envelope with an invalid identifier was accepted: ${JSON.stringify(fields)}`);
  }
});

test("document field truncation cannot hide malformed metadata or ordinary fields", { timeout: 5000 }, () => {
  const declaration = { ...catalog, events: { ...catalog.events,
    "plugin.probe.payload": { layer: "plugin", class: "io", level: "info", fields: objectFields({ body: { type: "object" } }) },
  } };
  for (const fields of [{ head: 7, truncated: true }, { head: "x".repeat(4097), truncated: true },
    { head: "", truncated: true }, { head: "x", truncated: true, extra: 1 }, { truncated: true },
    { head: "x", truncated: false }, {}]) {
    const event = line(3, "plugin.probe.payload", fields, { layer: "plugin", class: "io" });
    assert.ok(auditLog("host-b1.jsonl", [open, debugOn(2), event].join("\n"), declaration).length > 0,
      `invalid fields were accepted: ${JSON.stringify(fields)}`);
  }
  const host = line(3, "native.input.key_down", { head: "x", truncated: true });
  assert.ok(auditLog("host-b1.jsonl", [open, debugOn(2), host].join("\n"), catalog).length > 0);
});

test("the process of an event file is read from a path that the platform joined", () => {
  assert.equal(processOf(join("run", "logs", "host-1-2.jsonl")), "host-1-2");
  assert.equal(processOf(join("run", "logs", "host-1-2.debug.jsonl.3")), "host-1-2");
});
