// The flush calls of the log stream (`clock` and `batch`) are matched in their own order, and the other calls keep the order of the
// case. A flush is sent when the page timer of the batcher fires, so the same case must pass whether a batch leaves before or after
// a call such as `policy` (docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "../../plugin-api/wire-case.js";
import { SHAPE } from "./runtime/page-wire.js";

const hostClock = { ts_us: 1_791_000_000_000_000, mono_ns: 5_000_000_000 };
const CASE = {
  name: "log-order-fixture",
  replay: true,
  steps: [
    { call: { name: "performance", payload: { action: "on" } } }, { reply: { result: null } },
    { call: { name: "log", payload: { action: "policy", classes: { call: "trace" } } } }, { reply: { result: null } },
    { call: { name: "log", payload: { action: "clock" } } }, { reply: { result: hostClock } },
    { call: { name: "log", payload: { action: "batch", events: [] } } }, { reply: { result: null } },
    { call: { name: "setMenuLanguage", payload: "ko" } }, { reply: { result: null } },
  ],
};

/** Plays the calls in the order of the page and returns the failures that the reader kept. */
async function play(calls) {
  const wire = createWire("log-order-fixture", CASE, SHAPE);
  for (const call of calls) {
    const outcome = wire.match(wire.onTheWire(call));
    if (outcome.error) break;
  }
  try {
    await wire.finish();
    return [];
  } catch (error) {
    return [error.message];
  }
}

test("a batch that leaves before the policy call matches the same case as one that leaves after it", async () => {
  const policy = { name: "log", payload: { action: "policy", classes: { call: "trace" } } };
  const clock = { name: "log", payload: { action: "clock" } };
  const batch = { name: "log", payload: { action: "batch", events: [] } };
  const performance = { name: "performance", payload: { action: "on" } };
  const menu = { name: "setMenuLanguage", payload: "ko" };
  assert.deepEqual(await play([performance, policy, clock, batch, menu]), []);
  assert.deepEqual(await play([performance, clock, batch, policy, menu]), []);
});
