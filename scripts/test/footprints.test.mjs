import assert from "node:assert/strict";
import test from "node:test";

import { footprintOf, SETTLE_RULE, settledFootprints, settleStep, settleWaitMs } from "../footprints.mjs";

const MB = 1024 * 1024;

/** The judgement of the readings of a settle test, each as { footprints, framesBefore, frames } after the first, in order. */
function judge(list, readings) {
  let previous = null;
  return list.map(({ footprints, framesBefore, frames }, index) => {
    const outcome = settleStep({ previous, framesBefore, frames, footprints: new Map(footprints), reading: index + 1, readings });
    previous = { footprints: new Map(footprints), frames };
    return outcome;
  });
}

test("footprints settle when two readings 5 seconds apart differ by less than 1,024 KB and the reading is 3 seconds after the last frame", () => {
  assert.deepEqual(SETTLE_RULE, { intervalMs: 5000, bytes: 1024 * 1024, quietMs: 3000 });
  assert.deepEqual(judge([
    { footprints: [[10, 100 * MB], [20, 50 * MB]], framesBefore: [340], frames: [340] },
    { footprints: [[10, 102 * MB], [20, 50 * MB]], framesBefore: [340], frames: [340] },
    // The third reading follows a frame of its last 3 seconds, so it is not after the last frame although its footprints are close.
    { footprints: [[10, 102.5 * MB], [20, 50.2 * MB]], framesBefore: [340], frames: [341] },
    { footprints: [[10, 102.6 * MB], [20, 50.3 * MB]], framesBefore: [341], frames: [341] },
  ], 5), ["again", "again", "again", "settled"]);
});

test("the waits of the settle rule are 3 seconds after the frames reading and 5 seconds after the frames reading of the reading before", () => {
  // The waits of a run whose footprint readings take no time: 3 s, then 2 s and 3 s for each next reading.
  assert.deepEqual([0, 1000, 3000, 4000].map((now) => settleWaitMs({ wait: "quiet", since: 0, now })), [3000, 2000, 0, 0]);
  assert.deepEqual([3000, 4000, 5000, 6000].map((now) => settleWaitMs({ wait: "interval", since: 0, now })), [2000, 1000, 0, 0]);
  assert.equal(settleWaitMs({ wait: "interval", since: 10_000, now: 13_000 }), 2000);
  assert.throws(() => settleWaitMs({ wait: "later", since: 0, now: 0 }), /the settle wait is quiet or interval, not "later"/);
});

test("a window whose frames is null counts no frame in the settle rule", () => {
  assert.deepEqual(judge([
    { footprints: [[10, 4 * MB]], framesBefore: [null], frames: [null] },
    { footprints: [[10, 4 * MB]], framesBefore: [null], frames: [null] },
  ], 24), ["again", "settled"]);
});

test("footprints that do not settle within their readings fail with the last two readings", async () => {
  assert.throws(() => judge([
    { footprints: [[10, 2 * MB]], framesBefore: [null], frames: [null] },
    { footprints: [[10, 4 * MB]], framesBefore: [null], frames: [null] },
    { footprints: [[10, 6 * MB]], framesBefore: [null], frames: [null] },
  ], 3), /the footprints did not settle within 3 readings 5 s apart; pid 10: 4096 KB then 6144 KB; frames null then null in the last 3 s/);
  await assert.rejects(settledFootprints({ readFootprints: null, readFrames: null, readings: 1 }), /settledFootprints needs at least 2 readings, not 1/);
});

test("the peak of a footprint reading is never below the footprint of the same reading", () => {
  // One rusage reading of CI gave a lifetime peak 16 KB below the footprint: the kernel raises the balance before it raises the peak.
  assert.deepEqual(footprintOf({ footprintBytes: 34794752, peakFootprintBytes: 34778368 }), { bytes: 34794752, peakBytes: 34794752 });
  assert.deepEqual(footprintOf({ footprintBytes: 1000, peakFootprintBytes: 5000 }), { bytes: 1000, peakBytes: 5000 });
});
