// A recording answers a call with the reply that the test declares for its reply key, never with the reply that the case it writes holds
// for the call (docs/spec/cases/page-wire/README.md, Reader semantics). The reply of the case is replaced by the declared reply.
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../../plugin-api/wire-case.js";
import { declareRecordedReply, SHAPE } from "./runtime/page-wire.js";

const CASE = "reply-declared-record";

test("a recording answers a call with the declared reply of its key, not with the reply that the case holds", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const kase = { name: CASE, description: "A case with an old reply to one call name.", replay: true, steps: [
      { call: { name: "syncSurfaces", payload: { n: 1 } } }, { reply: { result: { ticket: "old" } } },
    ] };
    declareRecordedReply("syncSurfaces", { result: { ticket: "declared" } });
    const wire = createWire(CASE, kase, SHAPE);
    const outcome = wire.match(wire.onTheWire({ name: "syncSurfaces", payload: { n: 1 } }));
    assert.deepEqual(outcome.reply, { result: { ticket: "declared" } });
    assert.deepEqual(wire.recorded.at(-1).reply, { result: { ticket: "declared" } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});
