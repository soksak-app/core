// A re-record keeps a page variable name of the case only where this run named the step with that name. A step whose identifier this run
// named with another variable takes that variable, so the example of a kept name is the value that its own step holds
// (packages/plugin-api/wire-case.js keptSteps).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../wire-case.js";

const PAGE_SHAPE = { subject: "page", identity: "name", params: "payload", noticeData: "payload", callLabel: "a host call", logName: "log", logActions: ["clock", "batch"], kinds: ["call", "reply", "notice"] };
const FIRST = "3ab82088-ad81-4609-aefb-a4c39027b65b";
const SECOND = "1731b8d6-9e93-4e61-9f27-2019cc97b54b";

const batch = (cid) => ({ action: "batch", events: [{ event: "workbench.project.operation", fields: { action: "open" }, cids: [cid] }] });

test("a kept page variable name stays at the step that this run named with it", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "kept-names-fixture";
  try {
    const kase = {
      name: "kept-names-fixture",
      replay: true,
      variables: {
        "generated-1": { type: "string", example: `p${FIRST}.1`, source: "page" },
        "generated-2": { type: "string", example: `p${FIRST}.2`, source: "page" },
      },
      steps: [
        { call: { name: "projectOpen", payload: { id: "prj-one", cids: ["$generated-1"] } } }, { reply: { result: null } },
        { call: { name: "log", payload: batch("$generated-2") } }, { reply: { result: null } },
        { call: { name: "log", payload: batch("$generated-2") } }, { reply: { result: null } },
      ],
    };
    const wire = createWire(kase.name, kase, { ...PAGE_SHAPE, recordReplies: {}, declaredReply: () => ({ result: null }) });
    // The page opens with the identifier FIRST, then logs FIRST, then logs SECOND under the same declared path.
    wire.match(wire.onTheWire({ name: "projectOpen", payload: { id: "prj-one", cids: [`p${FIRST}.2`] } }));
    wire.match(wire.onTheWire({ name: "log", payload: batch(`p${FIRST}.2`) }));
    wire.match(wire.onTheWire({ name: "log", payload: batch(`p${SECOND}.1`) }));
    const kept = wire.keptSteps(kase.steps, 0);
    assert.equal(kept[2].call.payload.events[0].cids[0], "$generated-1", "the log of the value that the open named keeps the name generated-2");
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});
