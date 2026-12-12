// The shared cases of the folding of the layers of the status bar (docs/spec/cases/layer-status.json, docs/spec/plugins.md#layers):
// foldLayers of the page gives the layers that keep a button of their own and the waiting rooms of the idle layers, as mygo and gpuikit do.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { foldLayers } from "../layer-status.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layer-status.json", import.meta.url), "utf8"));

// contract: layer-status.every-case
test("every case of layer-status.json folds the layers of the status bar", () => {
  for (const { name, layers, returns } of CASES.cases) {
    const folded = foldLayers(layers);
    assert.deepEqual({ layers: folded.layers.map((layer) => layer.tab), rooms: folded.rooms.map(({ room, layers: idle }) => ({ room,
      tabs: idle.map((layer) => layer.tab) })) }, returns, name);
  }
});
