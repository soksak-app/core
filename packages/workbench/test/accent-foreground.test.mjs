// The shared cases of the text color on an accent (docs/spec/cases/accent-foreground.json, docs/spec/settings.md#controls).
// AccentForeground of packages/workbench-mygo runs the same file, so a case is one statement that both workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { accentForeground } from "../accent-foreground.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/accent-foreground.json", import.meta.url), "utf8")).cases;

for (const kase of cases) {
// contract: theme.accent-foreground-by-the-shared-cases
  test(`accent foreground: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(accentForeground(kase.accent), kase.returns);
  });
}
