import assert from "node:assert/strict";
import test from "node:test";
import { dormantSurfaceLayer } from "../dormant-surface.js";

test("a dormant surface keeps the layer of its future card or layer seat", () => {
  assert.equal(dormantSurfaceLayer({ id: "tab-card" }), 10, "a tab without a layer mark belongs to a card seat");
  assert.equal(dormantSurfaceLayer({ id: "tab-layer", layer: { shown: false } }), 20, "a hidden layer tab keeps a layer seat");
  assert.equal(dormantSurfaceLayer(null), 10, "a dormant section uses the card and sidebar layer");
});
