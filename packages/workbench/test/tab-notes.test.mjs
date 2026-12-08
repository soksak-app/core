// The shared cases of the note of a tab (docs/spec/cases/tab-notes.json, docs/spec/activity.md#note). tabNote of
// packages/workbench/activity.js runs them, and the mygo and gpuikit workbenches run the same cases, so a case is one statement that
// the three workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { tabNote } from "../activity.js";

const table = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/tab-notes.json", import.meta.url), "utf8"));

for (const kase of table.cases) {
  test(`note of a tab: ${kase.name}`, () => {
    assert.deepEqual(tabNote(kase.plugin, kase.tab, kase.statuses), kase.returns);
  });
}
