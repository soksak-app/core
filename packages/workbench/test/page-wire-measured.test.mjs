// The fields that the page measures are matched as a non-negative number, and the generated identifiers of a run are page variables
// that bind to the first value on replay and must stay the same after it (docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import test from "node:test";
import { createWire } from "@soksak/plugin-api/wire-case";
import { SHAPE } from "./runtime/page-wire.js";

const OPERATION = "p0d6b3c1a-2f4e-4a7b-9c1d-5e6f7a8b9c0d.1";
const DOCUMENT = "4f19c177-b0bc-4991-9f93-d9efc4a800a1";
const CASE = {
  name: "measured-fixture",
  replay: true,
  variables: {
    "generated-1": { type: "string", example: OPERATION, source: "page" },
    "generated-2": { type: "string", example: DOCUMENT, source: "page" },
  },
  steps: [
    { call: { name: "log", payload: { action: "batch", events: [{ event: "workbench.command", level: "debug", start: "$generated-2", fields: { name: "core.settings.debug", micros: "<measured>", ok: true }, cids: ["$generated-1"] }] } } },
    { reply: { result: null } },
    { call: { name: "log", payload: { action: "policy", classes: { call: "trace" }, cids: ["$generated-1"] } } },
    { reply: { result: null } },
  ],
};

/**
 * Creates a reader of the case without a recording, so each check judges the replay of the case also when the batch sets PAGE_WIRE_RECORD
 * for every case of its run.
 */
function createReplayWire(name, kase, shape) {
  const saved = process.env.PAGE_WIRE_RECORD;
  delete process.env.PAGE_WIRE_RECORD;
  try {
    return createWire(name, kase, shape);
  } finally {
    if (saved !== undefined) process.env.PAGE_WIRE_RECORD = saved;
  }
}

/** Plays the calls of a page in the order given and returns the failures that the reader kept. */
async function play(calls) {
  const wire = createReplayWire("measured-fixture", CASE, SHAPE);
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

/** The batch of the page with the measured duration and the identifiers of the run. */
const batch = ({ micros, document = DOCUMENT, operation = OPERATION }) => ({
  name: "log",
  payload: { action: "batch", events: [{ event: "workbench.command", level: "debug", start: document, fields: { name: "core.settings.debug", micros, ok: true }, cids: [operation] }] },
});
const policy = (operation = OPERATION) => ({ name: "log", payload: { action: "policy", classes: { call: "trace" }, cids: [operation] } });

test("the same case passes with two different measured durations", async () => {
  assert.deepEqual(await play([batch({ micros: 9081 }), policy()]), []);
  assert.deepEqual(await play([batch({ micros: 7262 }), policy()]), []);
});

test("a measured field must be a non-negative number", async () => {
  assert.notDeepEqual(await play([batch({ micros: -1 }), policy()]), []);
  assert.notDeepEqual(await play([batch({ micros: "9081" }), policy()]), []);
});

test("a generated identifier binds to its first value and stays the same after it", async () => {
  const other = "p1e7c2d4b-3a5f-4b8c-8d2e-6f7a8b9c0d1e.2";
  assert.deepEqual(await play([batch({ micros: 1 }), policy()]), []);
  assert.notDeepEqual(await play([batch({ micros: 1 }), policy(other)]), []);
});

// The count of the events that a window gates is measured: the frames that the window draws in a run decide it.
const GATED_CASE = {
  name: "measured-gated-count",
  replay: true,
  steps: [
    { call: { name: "log", payload: { action: "batch", events: [{ event: "workbench.log.gated", level: "info", start: DOCUMENT, fields: { class: "frame", level: "debug", count: "<measured>" } }] } } },
    { reply: { result: null } },
  ],
};
const gatedBatch = (count) => ({ name: "log", payload: { action: "batch", events: [{ event: "workbench.log.gated", level: "info", start: DOCUMENT, fields: { class: "frame", level: "debug", count } }] } });

/** Plays one gated batch of the page against the gated case and returns the failure that the reader kept, or none. */
async function playGated(count) {
  const wire = createReplayWire("measured-gated-count", GATED_CASE, SHAPE);
  const outcome = wire.match(wire.onTheWire(gatedBatch(count)));
  if (outcome.error) return [outcome.error.message];
  try {
    await wire.finish();
    return [];
  } catch (error) {
    return [error.message];
  }
}

test("a gated count of the log is a measured value: the same case passes with two different counts", async () => {
  assert.deepEqual(await playGated(3), []);
  assert.deepEqual(await playGated(1), []);
});

test("a gated count must be a non-negative number", async () => {
  assert.notDeepEqual(await playGated(-1), []);
  assert.notDeepEqual(await playGated("3"), []);
});

// A time that the run produces is matched like a measured duration: the case holds the marker, and each run sends its own number.
const OPENED_CASE = {
  name: "measured-last-opened",
  replay: true,
  steps: [
    { call: { name: "workspace", payload: { kind: "patch", id: "prj-one", patch: { lastOpened: "<measured>" } } } },
    { reply: { result: null } },
  ],
};

test("a lastOpened time of the run matches the measured marker with any non-negative number", async () => {
  for (const lastOpened of [1732700000000, 1732700999999]) {
    const wire = createWire("measured-last-opened", OPENED_CASE, SHAPE);
    wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "patch", id: "prj-one", patch: { lastOpened } } }));
    await wire.finish();
  }
});
