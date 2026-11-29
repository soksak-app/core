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

// A re-record keeps a page variable name of the case only at one value: a name that two steps of the case use for two values is kept at
// the first value and named afresh at the second.
test("a kept page variable name keeps one value in a re-record, so a second step with another value gets its own name", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "generated-names-kept-fixture";
  try {
    const FIRST = "3ab82088-ad81-4609-aefb-a4c39027b65b";
    const SECOND = "1731b8d6-9e93-4e61-9f27-2019cc97b54b";
    const batch = (cid) => ({ action: "batch", events: [{ event: "workbench.project.operation", cids: [cid] }] });
    const kase = {
      name: "generated-names-kept-fixture",
      replay: true,
      variables: { "generated-1": { type: "string", example: `p${FIRST}.1`, source: "page" } },
      steps: [
        { call: { name: "log", payload: batch("$generated-1") } }, { reply: { result: null } },
        { call: { name: "log", payload: batch("$generated-1") } }, { reply: { result: null } },
      ],
    };
    const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: () => ({ result: null }) });
    wire.match(wire.onTheWire({ name: "log", payload: batch(`p${FIRST}.1`) }));
    wire.match(wire.onTheWire({ name: "log", payload: batch(`p${SECOND}.1`) }));
    const kept = wire.keptSteps(kase.steps, 0);
    assert.notEqual(kept[2].call.payload.events[0].cids[0], "$generated-1", "the second step with another value keeps the name of the first value");
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});
