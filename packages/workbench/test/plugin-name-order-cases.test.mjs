// The order of two plugin names in the pages Installed and Browse (docs/spec/settings.md#plugins): the shared cases
// docs/spec/cases/plugin-name-order.json, which the mygo and gpuikit workbenches run as well.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { byPluginName } from "../plugin-name-order.js";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/plugin-name-order.json", import.meta.url), "utf8"));

for (const each of file.cases) {
  test(`plugin name order: ${each.name}`, () => {
    const rows = each.order.toReversed().map((name) => ({ name }));
    assert.deepEqual(rows.toSorted(byPluginName).map((row) => row.name), each.order);
  });
}
