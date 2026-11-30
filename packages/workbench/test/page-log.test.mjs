// The records of the page (docs/spec/diagnostics.md#forms, docs/spec/logging.md#writers): a failure and an observation of the
// page are the events `workbench.record.error` and `workbench.record.info` with the fields `where` and `text`, queued without waiting
// and relayed to the host in a batch through the call `log`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { host, selectPageWire } from "@soksak/runtime";
import { withoutClock } from "./support/records.mjs";

// The batcher of the page is made when the page log is imported, and it is made only when a host exists. The case of the first test is
// selected before the import; the next tests select their own case (docs/spec/cases/page-wire/README.md).
let wire = selectPageWire("page-log-record-failure");
const { reportRecord, flushEvents } = await import("../page-log.js");
const { logGate } = await import("../log-gate.js");
// The events below the level error are stored only in the debug state (docs/spec/settings.md, the section of core.settings.debug), which these tests
// examine, so the state of every class at trace is set here.
logGate.set({ lifecycle: "trace", input: "trace", call: "trace", io: "trace", frame: "trace" });

// The events of the batches that the page sent, without the clock statement of the first batch.
const events = () => wire.calls.filter(({ name, payload }) => name === "log" && payload.action === "batch")
  .flatMap(({ payload }) => withoutClock(payload).events);

test("a failure is the event workbench.record.error with the place and the text, and the wait ends when it was relayed", async () => {
  await reportRecord("error", "surface probe mount failed: x");
  assert.equal(wire.calls.some(({ name }) => name === "report"), false, "the host call report is not used any more");
  const [event] = events();
  assert.equal(event.event, "workbench.record.error");
  assert.equal(event.level, "error");
  assert.deepEqual(event.fields, { where: "surface probe mount failed", text: "x" });
  assert.ok(Number.isInteger(event.ts_us) && event.ts_us > 1.7e15);
  await wire.finish();
});

test("a line without a place has the place workbench, an observation is the event workbench.record.info, and the order is kept", async () => {
  wire = selectPageWire("page-log-record-batch");
  reportRecord("info", "focus moved to probe");
  reportRecord("error", "second: failure\nsecond line");
  await reportRecord("info", "third");
  assert.deepEqual(events().map((event) => [event.event, event.fields.where, event.fields.text]), [
    ["workbench.record.info", "workbench", "focus moved to probe"],
    ["workbench.record.error", "second", "failure\nsecond line"],
    ["workbench.record.info", "workbench", "third"],
  ]);
  assert.equal(wire.calls.filter(({ name }) => name === "log").length, 1, "the records of one turn travel in one call");
  await wire.finish();
});

test("a relay that fails is reported on the console with the number of records, and the next record is still relayed", async () => {
  wire = selectPageWire("page-log-relay-failure");
  // The first batch fails at a host whose connection ended, and the next batch is relayed.
  wire.declareReply("log:batch", [{ error: "host closed" }, { result: null }]);
  const errors = [];
  const original = console.error;
  console.error = (...args) => errors.push(args.join(" "));
  try {
    await reportRecord("error", "a: lost");
    await reportRecord("info", "b: kept");
  } finally {
    console.error = original;
  }
  assert.deepEqual(errors, ["page event batch of 1 events failed: host closed"]);
  assert.equal(events().at(-1).fields.text, "kept");
  await wire.finish();
});

const { captureConsole, emitEvent } = await import("../page-log.js");

test("emitEvent queues an event of a plugin with its level, name and fields in the batch of the turn", async () => {
  wire = selectPageWire("page-log-emit-event");
  emitEvent("debug", "plugin.fixture.input", { key: "a", surface: "tab-1" });
  emitEvent("warn", "plugin.fixture.slow", { us: 9 });
  await flushEvents();
  assert.deepEqual(events().map((event) => [event.level, event.event, event.fields]), [
    ["debug", "plugin.fixture.input", { key: "a", surface: "tab-1" }],
    ["warn", "plugin.fixture.slow", { us: 9 }],
  ]);
  assert.equal(wire.calls.filter(({ name }) => name === "log").length, 1);
  await wire.finish();
});

// A console is the output of code that does not use the entrance of the records: console.error is stored at the level warn, so
// it is in the log and does not fail a window check, as it did not before it was recorded. The entrance `log.error` is for errors.
test("captureConsole records what the page writes to its console and keeps the console working", async () => {
  wire = selectPageWire("page-log-capture-console");
  const written = [];
  const target = { error: (...a) => written.push(["error", a]), warn: (...a) => written.push(["warn", a]),
    info: (...a) => written.push(["info", a]), log: (...a) => written.push(["log", a]), debug: (...a) => written.push(["debug", a]) };
  captureConsole(target);
  captureConsole(target);
  target.error("failed:", { code: 7 }, new Error("boom"));
  target.warn("careful");
  target.info("note", 1);
  target.log("plain");
  target.debug(undefined, null, "d");
  await flushEvents();
  assert.deepEqual(written.map(([kind]) => kind), ["error", "warn", "info", "log", "debug"], "the original methods still ran once each");
  assert.deepEqual(events().map((event) => [event.level, event.event, event.fields.text]), [
    ["warn", "workbench.console.error", 'failed: {"code":7} Error: boom'],
    ["warn", "workbench.console.warn", "careful"],
    ["info", "workbench.console.info", "note 1"],
    ["info", "workbench.console.log", "plain"],
    ["debug", "workbench.console.debug", "undefined null d"],
  ]);
  await wire.finish();
});

test("a failed relay is reported on the original console and does not become a console event again", async () => {
  wire = selectPageWire("page-log-failed-relay-console");
  // The first batch fails at a host whose connection ended, and the next batch is relayed.
  wire.declareReply("log:batch", [{ error: "host closed" }, { result: null }]);
  const reported = [];
  const target = { error: (...a) => reported.push(a.join(" ")), warn() {}, info() {}, log() {}, debug() {} };
  const original = console.error;
  console.error = (...a) => reported.push(a.join(" "));
  try {
    captureConsole(target);
    emitEvent("info", "plugin.fixture.x", {});
    await flushEvents();
    // The refused batch is counted, and the next batch of this test states the count, so the count does not reach the next test.
    emitEvent("info", "plugin.fixture.y", {});
    await flushEvents();
  } finally {
    console.error = original;
  }
  assert.equal(events().some((event) => event.event === "workbench.console.error"), false);
  assert.deepEqual(events().filter(({ event }) => event === "workbench.log.dropped").map(({ fields }) => fields.count), [1], "the refused batch is counted once");
  assert.ok(reported.some((line) => line.includes("page event batch of 1 events failed: host closed")));
  await wire.finish();
});

test("every host call is the event workbench.call with its name, arguments, duration and outcome, except the calls of the log itself and the queries of the debug timeline", async () => {
  wire = selectPageWire("page-log-host-call-events");
  // The replies of the calls that the test makes through the host transport, as the case holds them.
  wire.declareReply("good", { result: null });
  wire.declareReply("bad", { error: "refused" });
  wire.declareReply("logQuery", { result: null });
  wire.declareReply("overlayUpdate", { result: null });
  wire.declareReply("overlayPlace", { result: { x: 0, y: 0, w: 0, h: 0 } });
  wire.declareReply("big", { result: null });
  const { settlingCalls } = await import("../host-calls.js");
  // The transport of the calls is the host of the page. A flush after each call sends the events of that call in their own batch.
  const wrapped = settlingCalls((name, payload, options) => host.call(name, payload, options));
  await wrapped.call("good", { a: 1 });
  await flushEvents();
  await assert.rejects(wrapped.call("bad"), /refused/);
  await flushEvents();
  await wrapped.call("log", { action: "batch", events: [] });
  await wrapped.call("logQuery", { order: "desc", limit: 500 });
  await wrapped.call("overlayUpdate", { id: "debug", html: "<p></p>" });
  await wrapped.call("overlayPlace", { id: "debug", rect: { x: 0, y: 0, w: 1, h: 1 } });
  await wrapped.call("big", { text: "x".repeat(5000) });
  await flushEvents();
  const seen = events().filter(({ event }) => event === "workbench.call");
  assert.deepEqual(seen.map(({ level, fields }) => [level, fields.name, fields.args, fields.ok, fields.error, fields.truncated]), [
    ["debug", "good", '[{"a":1}]', true, undefined, false],
    ["warn", "bad", "[]", false, "-32603: refused", false],
    ["debug", "big", JSON.stringify([{ text: "x".repeat(5000) }]).slice(0, 1024), true, undefined, true],
  ]);
  for (const { fields } of seen) assert.ok(Number.isInteger(fields.micros) && fields.micros >= 0);
  await wire.finish();
});

test("a host call that the policy does not store is not built into an event, and the page reports the count as workbench.log.gated", async () => {
  wire = selectPageWire("page-log-gated-calls");
  const { settlingCalls } = await import("../host-calls.js");
  const { logGate } = await import("../log-gate.js");
  const policy = { lifecycle: "trace", input: "trace", call: "warn", io: "trace", frame: "trace" };
  logGate.set(policy);
  try {
    const wrapped = settlingCalls((name) => (name === "bad" ? Promise.reject(new Error("refused")) : Promise.resolve()));
    // The arguments of a call are serialized for the event only for a call that the gate stores: a getter shows how often they were
    // read. The check of the wrapper that refuses a number JSON cannot carry reads them once for each call.
    let read = 0;
    const watched = { get a() { read += 1; return 1; } };
    await wrapped.call("good", watched);
    await wrapped.call("good", watched);
    await assert.rejects(wrapped.call("bad", { b: 2 }), /refused/);
    await flushEvents();
    await flushEvents();
    const seen = events().filter(({ event }) => event === "workbench.call" || event === "workbench.log.gated");
    // The report of the count leaves each second and at a flush; its sum is the exact number of the calls that the gate refused.
    const gatedCount = seen.filter(({ event }) => event === "workbench.log.gated").reduce((sum, { fields }) => sum + fields.count, 0);
    assert.equal(gatedCount, 2);
    assert.ok(seen.filter(({ event }) => event === "workbench.log.gated").every(({ level, fields }) => level === "info" && fields.class === "call" && fields.level === "debug"));
    assert.deepEqual(seen.filter(({ event }) => event === "workbench.call").map(({ level, fields }) => [level, fields.name]), [["warn", "bad"]]);
    assert.equal(read, 2, "the arguments of a call that the gate does not store were serialized for the event");
  } finally {
    logGate.set({ lifecycle: "trace", input: "trace", call: "trace", io: "trace", frame: "trace" });
  }
  await wire.finish();
});

test("the start of a document of the workbench is the event workbench.start with the origin of the document clock and its address", async () => {
  wire = selectPageWire("page-log-start");
  const { recordWorkbenchStart } = await import("../page-log.js");
  recordWorkbenchStart({ href: "app://workbench/index.html?window=w1" }, 1791500000000.5);
  await flushEvents();
  assert.deepEqual(events().map((event) => [event.level, event.event, event.fields]), [
    ["info", "workbench.start", { started_at: 1791500000000.5, url: "app://workbench/index.html?window=w1" }],
  ]);
  await wire.finish();
});

test("the text of a console call is cut at 8192 bytes while it is serialized, and the event says truncated", async () => {
  wire = selectPageWire("page-log-console-truncation");
  const target = { error() {}, warn() {}, info() {}, log() {}, debug() {} };
  captureConsole(target);
  const reads = { count: 0 };
  const array = new Proxy(new Array(1_000_000).fill(1), {
    get(source, key, receiver) {
      if (typeof key === "string" && /^\d+$/.test(key)) reads.count += 1;
      return Reflect.get(source, key, receiver);
    },
  });
  target.log("é".repeat(10000));
  target.info(array);
  target.debug("short");
  await flushEvents();
  const [text, structure, short] = events().map((event) => event.fields);
  assert.equal(text.truncated, true);
  assert.ok(Buffer.byteLength(text.text) <= 8192 && Buffer.byteLength(text.text) >= 8190, `${Buffer.byteLength(text.text)} bytes`);
  assert.equal(structure.truncated, true);
  assert.ok(Buffer.byteLength(structure.text) <= 8192, `${Buffer.byteLength(structure.text)} bytes`);
  assert.ok(reads.count < 8192, `${reads.count} elements were read`);
  assert.deepEqual(short, { text: "short" });
  await wire.finish();
});

test("a console argument that JSON cannot serialize is recorded as a marker with its reason, not as [object Object]", async () => {
  wire = selectPageWire("page-log-console-unserializable");
  const target = { error() {}, warn() {}, info() {}, log() {}, debug() {} };
  captureConsole(target);
  const cyclic = {};
  cyclic.self = cyclic;
  target.log("state", cyclic);
  await flushEvents();
  // The reason is the message of the TypeError that the bounded serializer throws for a cycle.
  assert.deepEqual(events().map((event) => event.fields.text), ['state {"unserializable":"Converting circular structure to JSON"}']);
  await wire.finish();
});

test("eventAdmits judges an event as the writers do: the events that pass every gate are admitted under a closed policy", async () => {
  wire = selectPageWire("page-log-admits");
  const { eventAdmits } = await import("../page-log.js");
  logGate.set({ lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" });
  try {
    assert.deepEqual(["workbench.start", "workbench.log.clock", "workbench.fixture.step"].map((event) => eventAdmits("info", event)),
      [true, true, true]);
    assert.equal(eventAdmits("debug", "workbench.layout.change"), false);
    assert.equal(eventAdmits("error", "workbench.command"), true);
  } finally {
    logGate.set({ lifecycle: "trace", input: "trace", call: "trace", io: "trace", frame: "trace" });
  }
  await wire.finish();
});
