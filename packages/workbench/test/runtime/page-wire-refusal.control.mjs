// The control of the refusal check of the runtime (F1482): this file fails under the check, and passes without it. Its only test passes
// over a refusal of the page-wire that the case with no steps keeps after the test finished the case, so the check at the end of the file
// is the only place that reports it. The file is not in the default suite glob; run it on its own with
// `node --test test/runtime/page-wire-refusal.control.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { selectPageWire } from "./index.js";

const wire = selectPageWire("page-wire-refusal-control");

test("a refusal that the test passes over is reported by the file", async () => {
  await wire.finish();
  let refused = false;
  try {
    wire.deliverNotice({ event: "accounts-changed", payload: {} });
  } catch {
    refused = true;
  }
  assert.equal(refused, true);
});
