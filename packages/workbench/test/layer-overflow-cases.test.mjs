// The shared cases of the overflow of the layer buttons of the status bar (docs/spec/cases/layer-overflow.json,
// docs/spec/plugins.md#layers, Status bar overflow): overflowLayers of the page gives the drawn items for the room of the bar, as mygo
// and gpuikit do.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { overflowLayers } from "../layer-status.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layer-overflow.json", import.meta.url), "utf8"));

// contract: layer-overflow.every-case
test("every case of layer-overflow.json folds the layer buttons by the room of the bar", () => {
  for (const { name, room, gap, fold, lump, layers, returns } of CASES.cases) {
    assert.deepEqual(overflowLayers({ layers, room, gap, fold, lump }), returns, name);
  }
});
