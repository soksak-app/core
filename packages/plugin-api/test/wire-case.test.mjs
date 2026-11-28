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
