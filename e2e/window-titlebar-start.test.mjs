// Checks the first row of the window of a start: the title bar row of each host stands at the declared chrome height, chrome-h, which is
// 38 points. The native window of each host draws its row at that height, so the check
// reads the element core.chrome.bar of the started window (docs/spec/native-surfaces.md#title-bar-height).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";

// The chrome-h of the declared chrome metrics, 38 points: the first row of a start is that height in every host.
const CHROME_HEIGHT = 38;

for (const app of Object.values(APPS)) {
  test(`${app.name}: the first row of a start is the declared chrome height`, { timeout: 90000 }, async (t) => {
    console.info(`START ${app.name}: first row of a start`);
    const s = await open(t, app);
    await s.presented();
    const bar = await s.rect("core.chrome.bar");
    assert.equal(bar.height, CHROME_HEIGHT, `${app.name}: the first row is ${bar.height} points high, want ${CHROME_HEIGHT}`);
  });
}
