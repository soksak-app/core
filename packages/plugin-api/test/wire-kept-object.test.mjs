// A re-record keeps the variable of a chosen object payload with the object that the page sent. The example of the kept variable is the
// payload itself, never the reference to the variable (packages/plugin-api/wire-case.js keptSteps).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../wire-case.js";

const SHAPE = { subject: "page", identity: "name", params: "payload", noticeData: "payload", callLabel: "a host call", logName: "log", logActions: ["clock", "batch"], kinds: ["call", "reply", "notice"], chosenPayloads: { setTheme: "theme" } };

test("a kept object payload variable holds the object that the page sent, not its reference", () => {
  const previous = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "kept-object-fixture";
  try {
    const kase = {
      name: "kept-object-fixture",
      replay: true,
      variables: {
        "theme-1": { type: "object", example: { mode: "dark" }, source: "page" },
      },
      steps: [
        { call: { name: "setTheme", payload: "$theme-1" } }, { reply: { result: null } },
      ],
    };
    const wire = createWire(kase.name, kase, { ...SHAPE, recordReplies: {}, declaredReply: () => ({ result: null }) });
    wire.match(wire.onTheWire({ name: "setTheme", payload: { mode: "light" } }));
    const kept = wire.keptSteps(kase.steps, 0);
    assert.equal(kept[0].call.payload, "$theme-1", "the call keeps the variable of the chosen payload");
    assert.deepEqual(wire.keptValues["theme-1"], { mode: "light" }, "the kept variable holds the object that the page sent");
  } finally {
    if (previous === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = previous;
  }
});
