// The shared cases of the questions about modified surfaces before an operation that ends them (docs/spec/cases/modified-settle.json,
// docs/spec/plugins.md#tab-reports). The workbenches of mygo and gpuikit run the same file, so a case is one statement of the questions
// and their order that the three workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as modifiedSettle from "../modified-settle.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/modified-settle.json", import.meta.url), "utf8")).cases;

for (const kase of cases) {
  test(`modified settle: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(typeof modifiedSettle.modifiedQuestions, "function", "modified-settle.js exports modifiedQuestions");
    assert.deepEqual(modifiedSettle.modifiedQuestions(kase.spaces, kase.saves, kase.modified, kase.kept), kase.returns);
  });
}
