// Checks the record of the verification of the drawn plane (docs/spec/surface-composition.md#failure-behavior): a pass is an
// info line, a failure an error line that names each failed row, and an unchanged line is written once.
import assert from "node:assert/strict";
import { test } from "node:test";
import { verificationRecorder } from "../page-layout.js";

const pass = (name) => ({ name, ok: true, note: "" });
const fail = (name, note) => ({ name, ok: false, note });

// contract: verify.failure-is-recorded
test("a failed verification is an error record written once until its line changes", () => {
  const written = [];
  const recorder = verificationRecorder({
    log: (line) => written.push(["info", line]),
    report: (line) => written.push(["error", line]),
  });
  recorder.write([pass("V0"), { name: "V8", skipped: true, note: "no transform" }]);
  recorder.write([fail("V0", "a gap"), pass("V1"), fail("T5", "an empty card")]);
  recorder.write([fail("V0", "a gap"), pass("V1"), fail("T5", "an empty card")]);
  recorder.write([pass("V0"), pass("V1")]);
  assert.deepEqual(written, [
    ["info", "verify: 1 pass"],
    ["error", "verify: 2 fail — V0 (a gap) · T5 (an empty card)"],
    ["info", "verify: 2 pass"],
  ]);
});
