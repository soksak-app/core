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

// The workbench keeps the last line that it wrote for its life (docs/spec/surface-composition.md#failure-behavior): a boundary run
// between two verifications of the same line lets nothing write that line again, so the writer offers no way to forget it.
// contract: verify.same-line-across-runs-is-recorded-once
test("the same line after a layout run is not written again", () => {
  const written = [];
  const recorder = verificationRecorder({
    log: (line) => written.push(["info", line]),
    report: (line) => written.push(["error", line]),
  });
  recorder.write([pass("V0"), fail("T5", "an empty card")]);
  assert.equal("forget" in recorder, false, "the writer of the verification line can forget its last line at a run");
  recorder.write([pass("V0"), fail("T5", "an empty card")]);
  assert.deepEqual(written, [["error", "verify: 1 fail — T5 (an empty card)"]]);
});
