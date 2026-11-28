// A recording answers the n-th call of a name with the n-th reply that the case holds for that name, so a case whose calls of one name
// have different replies, such as a success and then a refusal, records both (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../../plugin-api/wire-case.js";
import { SHAPE } from "./runtime/page-wire.js";

const CASE = "reply-order-record";

test("a recording answers each call of one name with the reply of its own occurrence in the case", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const kase = { name: CASE, description: "A case with two replies to one call name.", replay: true, steps: [
      { call: { name: "syncSurfaces", payload: { n: 1 } } }, { reply: { result: { ticket: 1 } } },
      { call: { name: "syncSurfaces", payload: { n: 2 } } }, { reply: { error: "refused" } },
    ] };
    const wire = createWire(CASE, kase, SHAPE);
    const first = wire.match(wire.onTheWire({ name: "syncSurfaces", payload: { n: 1 } }));
    const second = wire.match(wire.onTheWire({ name: "syncSurfaces", payload: { n: 2 } }));
    assert.deepEqual(first.reply, { result: { ticket: 1 } });
    assert.deepEqual(second.reply, { error: "refused" });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});
