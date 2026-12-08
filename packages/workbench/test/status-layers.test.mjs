// The shared cases of the layer icons of the status bar (docs/spec/cases/status-layers.json, docs/spec/external-sidebars.md#layer-icons).
// layerIcons of packages/workbench/status-layers.js runs them, and the mygo and gpuikit workbenches run the same cases, so a case is one
// statement that the three workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { layerIcons } from "../status-layers.js";

const table = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/status-layers.json", import.meta.url), "utf8"));

for (const kase of table.cases) {
  test(`layer icons: ${kase.name}`, () => {
    const measure = {
      icon: (tab, form) => {
        const width = kase.widths[tab]?.[form];
        assert.equal(typeof width, "number", `the case gives no width of the ${form} icon of ${tab}`);
        return width;
      },
      chip: (text) => {
        const width = kase.chips[text];
        assert.equal(typeof width, "number", `the case gives no width of the chip ${text}`);
        return width;
      },
    };
    assert.deepEqual(layerIcons({ layers: kase.layers, measure, gap: kase.gap, width: kase.width }), kase.returns);
  });
}
