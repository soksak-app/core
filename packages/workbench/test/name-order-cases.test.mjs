// The names of a list that is sorted by name stand in the order of the shared cases (docs/spec/settings.md#installed).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { compareNames } from "../name-order.js";

const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/name-order.json", import.meta.url), "utf8"));
assert.ok(cases.length > 0, "name-order.json has no case");

// contract: settings.plugins.name-order
test("the plugin names stand in the order of the cases", () => {
  for (const { name, sorted } of cases) assert.deepEqual(sorted.toReversed().toSorted(compareNames), sorted, name);
});
