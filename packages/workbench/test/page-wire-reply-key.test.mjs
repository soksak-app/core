// A recording answers a call with the reply that the case records for the same call name and discriminator. The discriminator of a
// call is its payload action, or its payload kind when it has no action (docs/spec/cases/page-wire/README.md#reader-semantics).
// A recorded reply of one kind never answers a call of another kind.
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "@soksak/plugin-api/wire-case";
import { declareRecordedReply, SHAPE } from "./runtime/page-wire.js";

const CASE = {
  name: "reply-key-fixture",
  replay: true,
  steps: [
    { call: { name: "workspace", payload: { kind: "snapshot" } } },
    { reply: { result: { common: {} } } },
    { call: { name: "workspace", payload: { kind: "settings", id: null, patch: { left: false }, remove: [] } } },
    { reply: { result: null, held: true } },
  ],
};

/** Opens the case in recording mode for its own name and returns the outcome of the settings call. */
function recordedOutcomeOfSettingsCall() {
  declareRecordedReply("workspace:settings", { result: null });
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE.name;
  try {
    const wire = createWire(CASE.name, CASE, SHAPE);
    const sent = wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } });
    wire.match(sent);
    const settings = wire.onTheWire({ name: "workspace", payload: { kind: "settings", id: null, patch: { left: false }, remove: [] } });
    return wire.match(settings);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
}

test("a recorded settings write is answered with its own held reply, not the reply of another kind", () => {
  const outcome = recordedOutcomeOfSettingsCall();
  assert.equal(outcome.error, undefined, "the settings call was refused");
  assert.equal(outcome.reply.held, true, "the settings call was answered without the held reply of its case");
});
