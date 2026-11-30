// The page-wire reader answers a clock request with the reading of the run and writes no step for it, so no case holds a clock request: a
// replay refuses a case with a clock step, answers a clock request with the fixed reading REPLAY_CLOCK, and a recording answers it with the
// live readings and writes nothing (packages/plugin-api/wire-case.js match).
import assert from "node:assert/strict";
import test from "node:test";
import { REPLAY_CLOCK, createWire } from "../wire-case.js";

const SHAPE = { subject: "page", identity: "name", params: "payload", noticeData: "payload", callLabel: "a host call", logName: "log", logActions: ["clock", "batch"], kinds: ["call", "reply", "notice"] };
const CLOCK = { name: "log", payload: { action: "clock" } };

function withRecording(value, run) {
  const previous = process.env.PAGE_WIRE_RECORD;
  if (value === undefined) delete process.env.PAGE_WIRE_RECORD;
  else process.env.PAGE_WIRE_RECORD = value;
  try {
    return run();
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
}

test("a replay refuses a case that holds a clock step", () => {
  const kase = { name: "clock-step-fixture", replay: true, steps: [{ call: CLOCK }, { reply: { result: { ts_us: 1, mono_ns: 1 } } }] };
  withRecording(undefined, () => assert.throws(() => createWire(kase.name, kase, SHAPE), /holds a log clock step, which the reader refuses/));
});

test("a replay answers a clock request with the fixed reading and takes no step", () => {
  const kase = { name: "clock-replay-fixture", replay: true, steps: [{ call: { name: "ping" } }, { reply: { result: null } }] };
  withRecording(undefined, () => {
    const wire = createWire(kase.name, kase, SHAPE);
    assert.deepEqual(wire.match(wire.onTheWire(CLOCK)), { reply: { result: REPLAY_CLOCK }, index: -1 });
    assert.equal(wire.match(wire.onTheWire({ name: "ping" })).index, 0, "the clock request took the step of the next call");
  });
});

test("a recording answers a clock request with the live readings and writes no step", () => {
  const kase = { name: "clock-record-fixture", replay: true, steps: [] };
  withRecording(kase.name, () => {
    const wire = createWire(kase.name, kase, { ...SHAPE, recordReplies: {} });
    const before = Date.now() * 1000;
    const { reply, index } = wire.match(wire.onTheWire(CLOCK));
    assert.equal(index, -1);
    assert.ok(reply.result.ts_us >= before && Number.isInteger(reply.result.mono_ns), `the reply ${JSON.stringify(reply)} is not a live reading`);
    assert.deepEqual(wire.recorded ?? [], [], "the recording wrote a step for the clock request");
  });
});
