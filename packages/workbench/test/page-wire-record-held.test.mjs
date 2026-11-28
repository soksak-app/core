// A reply that the test releases is recorded with "held": true, because the test holds it until its release (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../../plugin-api/wire-case.js";
import { SHAPE } from "./runtime/page-wire.js";

const CASE = "held-record";
const SHAPE_WITH_REPLY = { ...SHAPE, recordReplies: { "workspace:snapshot": { result: { common: {}, projects: [] } } } };

test("a recorded reply that the test releases is recorded with held true", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = createWire(CASE, { name: CASE, description: "A recording of one held reply.", replay: true, steps: [] }, SHAPE_WITH_REPLY);
    const outcome = wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } }));
    assert.equal(outcome.error, undefined);
    wire.release();
    assert.deepEqual(wire.recorded.at(-1), { reply: { result: { common: {}, projects: [] }, held: true } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a release marks the reply that the test holds, not a reply answered before the notice", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = createWire(CASE, { name: CASE, description: "A recording of a reply held after a notice.", replay: true, steps: [] }, SHAPE_WITH_REPLY);
    assert.equal(wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } })).error, undefined);
    wire.recordNotice({ event: "workspace-changed" });
    assert.equal(wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } })).error, undefined);
    wire.release();
    const replies = wire.recorded.filter((step) => "reply" in step).map((step) => step.reply.held ?? false);
    assert.deepEqual(replies, [false, true], "the held reply is the one after the notice");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});
