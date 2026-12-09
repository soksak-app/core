// The shared cases of the body of a card (docs/spec/cases/empty-card.json, docs/spec/example-model.md#empty-card). The workbenches of
// mygo and gpuikit run the same file, so a case is one statement of the empty state that the three workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { emptyCardBody } from "../card-tools.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/empty-card.json", import.meta.url), "utf8")).cases;

for (const kase of cases) {
  // contract: card.empty.cases-give-the-body
  test(`empty card: ${kase.name}`, { timeout: 5000 }, () => {
    assert.deepEqual(emptyCardBody(kase.card), kase.returns);
  });
}
