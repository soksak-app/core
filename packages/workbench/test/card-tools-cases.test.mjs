// The shared cases of the tool row of a card head and the close button of its tabs (docs/spec/cases/card-tools.json,
// docs/spec/example-model.md#card-tools). The workbenches of mygo and gpuikit run the same file, so a case is one statement of the row
// that the three workbenches meet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as cardTools from "../card-tools.js";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/card-tools.json", import.meta.url), "utf8"));

for (const kase of file.rows) {
  // contract: card.tools.cases-give-the-tools-and-the-tab-closes
  test(`card tools: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(typeof cardTools.cardToolRow, "function", "card-tools.js exports cardToolRow");
    const { fullscreen, owned, can, leads, leader } = kase;
    assert.deepEqual(cardTools.cardToolRow({ fullscreen, owned, can, leads, leader }), kase.returns);
  });
}

for (const kase of file.tabCloses) {
  // contract: card.tools.cases-give-the-tools-and-the-tab-closes
  test(`tab close: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(typeof cardTools.tabCloseShown, "function", "card-tools.js exports tabCloseShown");
    assert.equal(cardTools.tabCloseShown({ owned: kase.owned, closable: kase.closable }), kase.returns);
  });
}
