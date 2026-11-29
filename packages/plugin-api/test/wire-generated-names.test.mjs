// A recording names a generated identifier with a variable that the case does not declare for another value: a case that composes a
// start case holds the start variables, and a fresh name that repeats one of them would bind the start value to the new identifier
// (packages/plugin-api/wire-case.js nameGenerated, docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../wire-case.js";

const PAGE_SHAPE = { subject: "page", identity: "name", params: "payload", noticeData: "payload", callLabel: "a host call", logName: "log", logActions: ["clock", "batch"], kinds: ["call", "reply", "notice"] };
const OPERATION = "3ab82088-ad81-4609-aefb-a4c39027b65b";
const BARE = "1731b8d6-9e93-4e61-9f27-2019cc97b54b";

test("a fresh generated name does not repeat a variable that the case already declares for another value", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "generated-names-fixture";
  try {
    const kase = {
      name: "generated-names-fixture",
      replay: true,
      variables: { "generated-1": { type: "string", example: `p${OPERATION}.1`, source: "page" } },
      steps: [],
    };
    const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: () => ({ result: null }) });
    wire.match(wire.onTheWire({ name: "sidecarSend", payload: { body: { session: { creation: BARE } } } }));
    assert.equal(wire.recordedVariables["generated-1"], undefined, "the fresh name of the bare identity repeats the declared variable generated-1");
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});
