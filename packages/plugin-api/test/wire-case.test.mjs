// Checks the reader of the wire cases (packages/plugin-api/wire-case.js): the shape of a reader names the actions of its log stream, and
// a shape that names a log stream without its actions is refused, because its log calls would be matched in the order of the other calls
// (docs/spec/cases/view-wire/README.md, docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../wire-case.js";

const CASE = { name: "log-stream-fixture", replay: true, steps: [{ call: { command: "probe.read", params: null } }, { reply: { result: null } }] };
const SHAPE = { subject: "view", identity: "command", params: "params", noticeData: "data", callLabel: "a command", logName: "runtime.log", kinds: ["call", "reply", "notice"] };

test("a reader shape that names a log stream without its actions is refused", () => {
  assert.throws(() => createWire("log-stream-fixture", CASE, SHAPE), {
    name: "TypeError",
    message: "createWire requires the shape member logActions, the actions of the log stream runtime.log, as a non-empty array, found undefined",
  });
});

// A recording answers a call with the reply that the shape declares for it, never with the reply that the case it writes holds
// (docs/spec/cases/page-wire/README.md#reader-semantics).
const RECORD_CASE = {
  name: "record-declared-reply-fixture",
  replay: true,
  steps: [
    { call: { name: "sidecarSend", payload: { body: { session: { creation: "6f1c2a7e-0b1d-4c55-9a3e-2d7f8b9c0e11" } } } } },
    { reply: { result: { session: "ses-old" } } },
  ],
};
const PAGE_SHAPE = { subject: "page", identity: "name", params: "payload", noticeData: "payload", callLabel: "a host call", logName: "log", logActions: ["clock", "batch"], kinds: ["call", "reply", "notice"] };

test("a recording answers a call with the declared reply of its shape, not with the reply that the case holds", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = RECORD_CASE.name;
  try {
    const declared = { result: { session: "ses-declared" } };
    const wire = createWire(RECORD_CASE.name, RECORD_CASE, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: (key) => (key === "sidecarSend" ? declared : undefined) });
    const outcome = wire.match(wire.onTheWire({ name: "sidecarSend", payload: { body: { session: { creation: "19f613d4-5d61-42bf-86f1-1d17d5c3fbf3" } } } }));
    assert.equal(outcome.error, undefined);
    assert.deepEqual(outcome.reply, declared);
    assert.deepEqual(wire.recorded.at(-1).reply, declared);
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// A recording keeps the variables of each call of the case by its own order: a call that the page sends at another time than the case holds it
// (a log flush of the batcher, for example) keeps the variables of its own call, not those of the step at the same index.
test("a recording keeps the variables of each call by its call order, not by the index of the step", () => {
  const sentCreation = "19f613d4-5d61-42bf-86f1-1d17d5c3fbf3";
  const kase = {
    name: "record-order-fixture",
    replay: true,
    variables: { "creation-1": { type: "string", example: "6f1c2a7e-0b1d-4c55-9a3e-2d7f8b9c0e11", source: "page" } },
    steps: [
      { call: { name: "log", payload: { action: "batch", events: [] } } },
      { reply: { result: null } },
      { call: { name: "sidecarSend", payload: { body: { session: { creation: "$creation-1" } } } } },
      { reply: { result: { session: "ses-1", creation: "$creation-1" } } },
    ],
  };
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = kase.name;
  try {
    // The replies of the calls are declared by the shape; the variables of the case are kept where the recorded values match them.
    const declared = { "sidecarSend": { result: { session: "ses-1", creation: "6f1c2a7e-0b1d-4c55-9a3e-2d7f8b9c0e11" } } };
    const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: (key) => declared[key] });
    // The page sends the open of its session before the batch flush, so the recorded order differs from the case at index 1.
    wire.match(wire.onTheWire({ name: "sidecarSend", payload: { body: { session: { creation: sentCreation } } } }));
    wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [] } }));
    assert.deepEqual(wire.keptSteps(kase.steps, 0), [
      { call: { name: "sidecarSend", payload: { body: { session: { creation: "$creation-1" } } } } },
      { reply: { result: { session: "ses-1", creation: "$creation-1" } } },
      { call: { name: "log", payload: { action: "batch", events: [] } } },
      { reply: { result: null } },
    ]);
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// The host answers a clock request with its clock readings (packages/host/go/src/event_relay.go viewPageCommand). A recording writes the
// readings of a clock request that no case holds as <measured> and answers the page with the readings of the time of the answer, and a
// replay answers a <measured> clock reading of the case the same way.
const CLOCK_CASE = { name: "clock-measured-fixture", replay: true, steps: [] };
const CLOCK_REQUEST = { name: "log", payload: { action: "clock" } };
const withCase = (kase, env, body) => {
  const previous = process.env.PAGE_WIRE_RECORD;
  if (env) process.env.PAGE_WIRE_RECORD = kase.name;
  else delete process.env.PAGE_WIRE_RECORD;
  try {
    return body(createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {} }));
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
};

test("a recording answers a clock request with live readings and writes no step for it", () => {
  const { outcome, recorded } = withCase(CLOCK_CASE, true, (wire) => {
    const result = wire.match(wire.onTheWire(CLOCK_REQUEST));
    return { outcome: result, recorded: wire.recorded };
  });
  assert.equal(outcome.error, undefined);
  assert.equal(Number.isInteger(outcome.reply.result.ts_us) && outcome.reply.result.ts_us > 0, true);
  assert.equal(Number.isInteger(outcome.reply.result.mono_ns) && outcome.reply.result.mono_ns >= 0, true);
  assert.deepEqual(recorded, []);
});

test("a case that holds a clock step is refused, since no case holds the clock request of the page process", () => {
  const kase = { name: "clock-held-fixture", replay: true, steps: [{ call: CLOCK_REQUEST }, { reply: { result: { ts_us: "<measured>", mono_ns: "<measured>" } } }] };
  assert.throws(() => withCase(kase, false, () => undefined), /clock-held-fixture.*clock/);
});

// A recording replaces the case that it writes, so the stale clock steps of that case are not read as a refusal of the recording.
test("a recording of a case that holds a clock step is accepted, and the clock request is answered without a step", () => {
  const kase = { name: "clock-recorded-fixture", replay: true, steps: [{ call: CLOCK_REQUEST }, { reply: { result: { ts_us: "<measured>", mono_ns: "<measured>" } } }] };
  const outcome = withCase(kase, true, (wire) => wire.match(wire.onTheWire(CLOCK_REQUEST)));
  assert.equal(outcome.error, undefined);
  assert.equal(Number.isInteger(outcome.reply.result.ts_us) && outcome.reply.result.ts_us > 0, true);
});

test("a replay answers the clock request with the one fixed reading", () => {
  const kase = { name: "clock-replay-fixture", replay: true, steps: [] };
  const outcome = withCase(kase, false, (wire) => wire.match(wire.onTheWire(CLOCK_REQUEST)));
  assert.equal(outcome.error, undefined);
  assert.deepEqual(outcome.reply, { result: { ts_us: 1767225600000000, mono_ns: 1000000000 } });
  assert.deepEqual(withCase(kase, false, (wire) => wire.match(wire.onTheWire(CLOCK_REQUEST))).reply, outcome.reply);
});

// The host answers a batch of page log events with no reply (packages/host/go/src/event_relay.go, the batch lines are written to the
// surface log and the answer carries none), so a recording answers a batch that no case holds with a null result.
const BATCH_REQUEST = { name: "log", payload: { action: "batch", events: [] } };
test("a recording answers a log batch that no case holds with a null result", () => {
  const { outcome, recorded } = withCase(CLOCK_CASE, true, (wire) => ({ outcome: wire.match(wire.onTheWire(BATCH_REQUEST)), recorded: wire.recorded }));
  assert.equal(outcome.error, undefined);
  assert.deepEqual(outcome.reply, { result: null });
  assert.deepEqual(recorded, [{ call: BATCH_REQUEST }, { reply: { result: null } }]);
});

// A host value that a reply holds is named by the host variable of the case that has its example, so a recording writes the variable and not the
// value (docs/spec/cases/page-wire/README.md, host variables).
test("a recording names a reply value that equals the example of a host variable with that variable", () => {
  const HOST_CASE = { name: "host-value-named", replay: true,
    variables: { "clock-ts-us": { type: "integer", example: 1791000000000456, source: "host" } },
    steps: [{ call: { name: "clockRead", payload: {} } }, { reply: { result: { ts_us: 1791000000000456 } } }] };
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = HOST_CASE.name;
  try {
    // The recording answers from the reply that the test declares for the call, not from the reply that the case holds.
    const declaredReply = (key) => (key === "clockRead" ? { result: { ts_us: 1791000000000456 } } : undefined);
    const wire = createWire(HOST_CASE.name, HOST_CASE, { ...PAGE_SHAPE, recordReplies: {}, declaredReply });
    const outcome = wire.match(wire.onTheWire({ name: "clockRead", payload: {} }));
    assert.deepEqual(outcome.reply, { result: { ts_us: 1791000000000456 } }, "the page receives the example value of the host variable");
    assert.deepEqual(wire.keptSteps(HOST_CASE.steps, 0)[1], { reply: { result: { ts_us: "$clock-ts-us" } } }, "the recorded reply keeps the host variable");
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// The clock request belongs to the page process, not to a test, so no case holds it: the reader answers it with the clock reading and
// consumes no step, and a recording writes no step for it (docs/spec/cases/page-wire/README.md, log stream).
test("a clock request takes no step of the case and is answered with the fixed clock of a replay", () => {
  const kase = { name: "clock-free-fixture", replay: true, steps: [
    { call: { name: "log", payload: { action: "batch", events: [] } } }, { reply: { result: null } },
  ] };
  const wire = createWire(kase.name, kase, PAGE_SHAPE);
  const clock = wire.match(wire.onTheWire({ name: "log", payload: { action: "clock" } }));
  assert.equal(clock.error, undefined);
  assert.deepEqual(clock.reply, { result: { ts_us: 1767225600000000, mono_ns: 1000000000 } });
  const batch = wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [] } }));
  assert.equal(batch.error, undefined, "the clock request consumed the batch step of the case");
  assert.deepEqual(batch.reply, { result: null });
});

test("a recording writes no step for a clock request", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "clock-unrecorded-fixture";
  try {
    const kase = { name: "clock-unrecorded-fixture", replay: true, steps: [] };
    const wire = createWire(kase.name, kase, PAGE_SHAPE);
    const clock = wire.match(wire.onTheWire({ name: "log", payload: { action: "clock" } }));
    assert.equal(clock.error, undefined);
    assert.equal(typeof clock.reply.result.ts_us, "number", "the recording did not answer the clock with a live reading");
    assert.deepEqual(wire.recorded, []);
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// The page reports its clock request as the event workbench.log.clock in the first batch of its process, so the batch that carries the
// report depends on which test of the process sent the request first. The reader takes the report out of each batch it sends or records.
test("a log batch with the clock report of the page matches the case batch without it", () => {
  const gated = { ts_us: 1, mono_ns: 2, start: "s", level: "info", event: "workbench.log.gated", fields: { class: "call", level: "info", count: 2 } };
  const report = { ts_us: 1, mono_ns: 2, start: "s", level: "info", event: "workbench.log.clock", fields: { trip_us: 0, resolution_us: 1 } };
  const kase = { name: "clock-report-fixture", replay: true, steps: [
    { call: { name: "log", payload: { action: "batch", events: [gated] } } }, { reply: { result: null } },
  ] };
  const wire = createWire(kase.name, kase, PAGE_SHAPE);
  const outcome = wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [report, gated] } }));
  assert.equal(outcome.error, undefined, "the clock report of the page was matched against the case");
  assert.deepEqual(outcome.reply, { result: null });
});

// A recording answers a declared reply that holds a page variable with the identifier that the page sent for it, since the declared reply
// names the variable of the identifier and a recording writes the variable in the case (docs/spec/cases/page-wire/README.md#reader-semantics).
test("a recording answers a declared reply with the identifier that the page sent, and keeps the variable in the case", () => {
  const sentCreation = "19f613d4-5d61-42bf-86f1-1d17d5c3fbf3";
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = RECORD_CASE.name;
  try {
    const declared = { result: { session: "ses-declared", creation: "$generated-1" } };
    const wire = createWire(RECORD_CASE.name, RECORD_CASE, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: (key) => (key === "sidecarSend" ? declared : undefined) });
    const outcome = wire.match(wire.onTheWire({ name: "sidecarSend", payload: { body: { session: { creation: sentCreation } } } }));
    assert.equal(outcome.error, undefined);
    assert.deepEqual(outcome.reply, { result: { session: "ses-declared", creation: sentCreation } });
    assert.deepEqual(wire.recorded.at(-1).reply, { result: { session: "ses-declared", creation: "$generated-1" } });
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// A seeded value that the test gives the reader (seedVariable) is written as its variable in a recording, and the page receives its value.
test("a recording writes a seeded value as its variable and answers the page with the value", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = RECORD_CASE.name;
  try {
    const wire = createWire(RECORD_CASE.name, RECORD_CASE, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: (key) => (key === "projectOpen" ? { result: { root: "/work/one" } } : undefined) });
    wire.seedVariable("root-prj-one", { type: "string", example: "/work/one" });
    const outcome = wire.match(wire.onTheWire({ name: "projectOpen", payload: { root: "/work/one" } }));
    assert.equal(outcome.error, undefined);
    assert.deepEqual(outcome.reply, { result: { root: "/work/one" } });
    assert.deepEqual(wire.recorded.at(-2).call.payload, { root: "$root-prj-one" });
    assert.deepEqual(wire.recorded.at(-1).reply, { result: { root: "$root-prj-one" } });
    assert.deepEqual(wire.recordedVariables["root-prj-one"], { type: "string", example: "/work/one", source: "page" });
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});

// The log batch has no fixed place among the calls (docs/spec/cases/page-wire/README.md#reader-semantics), so a log step that follows the
// steps of a start is not played by the start: the start has reached its length when the cursor moved over that log step only.
test("a log step that follows the steps of a start does not make the start fail to reach its length", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  delete process.env.PAGE_WIRE_RECORD;
  try {
    const LOG_CASE = {
      name: "log-start-fixture",
      replay: true,
      steps: [
        { call: { name: "sidecarSend", payload: {} } },
        { reply: { result: null } },
        { call: { name: "log", payload: { action: "batch", events: [] } } },
        { reply: { result: null } },
      ],
    };
    const wire = createWire(LOG_CASE.name, LOG_CASE, PAGE_SHAPE);
    assert.equal(wire.reachesStart(2), false, "the start reached its length before its steps were played");
    const outcome = wire.match(wire.onTheWire({ name: "sidecarSend", payload: {} }));
    assert.equal(outcome.error, undefined);
    assert.equal(wire.reachesStart(2), true, "the log step that follows the start made the start fail to reach its length");
  } finally {
    if (previous !== undefined) process.env.PAGE_WIRE_RECORD = previous;
  }
});

// A page that calls once more than its case holds: the first call past the last step is refused, and each later call of the page is
// refused with that same refusal, so the page cannot keep asking with new failures (F1617).
test("a refused call stops the reader: every later call gets the same refusal and the failure is kept once", () => {
  const kase = { name: "call-past-last-step", replay: true, steps: [{ call: { name: "ask", payload: { a: 1 } } }, { reply: { result: 1 } }] };
  const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {} });
  assert.equal(wire.match(wire.onTheWire({ name: "ask", payload: { a: 1 } })).error, undefined);
  const first = wire.match(wire.onTheWire({ name: "ask", payload: { a: 1 } })).error;
  assert.match(first.message, /after the last step of the case/);
  for (let call = 0; call < 3; call += 1) {
    assert.equal(wire.match(wire.onTheWire({ name: "ask", payload: { a: 1 } })).error, first);
  }
  assert.throws(() => wire.finish(), (error) => error.message.split("after the last step").length === 2);
});

// A run that selects its tests (--test-name-pattern, --test-only) plays only the steps of the tests it runs: the steps after them are not a
// failure, while the steps that it played still match in order (shape.selectedRun).
const SELECTED_CASE = {
  name: "selected-run-fixture",
  replay: true,
  steps: [
    { call: { name: "first", payload: {} } },
    { reply: { result: null } },
    { call: { name: "second", payload: {} } },
    { reply: { result: null } },
  ],
};

test("a selected run finishes without the steps of the tests that it did not run", () => {
  const wire = createWire(SELECTED_CASE.name, SELECTED_CASE, { ...PAGE_SHAPE, recordReplies: {}, selectedRun: true });
  assert.equal(wire.match(wire.onTheWire({ name: "first", payload: {} })).error, undefined);
  wire.finish();
});

test("a selected run still fails a played step that the case does not hold in its order", () => {
  const wire = createWire(SELECTED_CASE.name, SELECTED_CASE, { ...PAGE_SHAPE, recordReplies: {}, selectedRun: true });
  assert.equal(wire.match(wire.onTheWire({ name: "second", payload: {} })).error, undefined);
  wire.match(wire.onTheWire({ name: "first", payload: {} }));
  assert.throws(() => wire.finish(), /after the last step/);
});

test("a whole run fails the steps that it did not play", () => {
  const wire = createWire(SELECTED_CASE.name, SELECTED_CASE, { ...PAGE_SHAPE, recordReplies: {} });
  wire.match(wire.onTheWire({ name: "first", payload: {} }));
  assert.throws(() => wire.finish(), /2 steps of the case were not played/);
});

// A log batch gathers the events of the tests that ran, so a selected run matches its events in order with the events of the case.
test("a selected run matches the events of a log batch with the events of the case in order", () => {
  const ev = (event) => ({ level: "info", event });
  const kase = {
    name: "selected-log-fixture",
    replay: true,
    steps: [
      { call: { name: "log", payload: { action: "batch", events: [ev("a"), ev("b"), ev("c")] } } },
      { reply: { result: null } },
    ],
  };
  const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {}, selectedRun: true });
  assert.equal(wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [ev("b")] } })).error, undefined);
  assert.equal(wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [ev("c")] } })).error, undefined);
  wire.match(wire.onTheWire({ name: "log", payload: { action: "batch", events: [ev("a")] } }));
  assert.throws(() => wire.finish());
});
