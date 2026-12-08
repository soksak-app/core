// Checks the settings chip of the title bar while the settings tab is in front: the chip stands at the height of a line of the base text
// with the step u-1 above and below it, 24 points at the size 13, and its close control is the icon box of size-control with u-2 on each
// side, a square of 20 points (docs/spec/settings.md#opening-and-closing, docs/spec/host-parity.md#the-scale). The horizontal padding
// u-6 (12 points) and the gap u-3 (6 points) lie inside the chip, which has no element of its own for its icon and label, so a rect read
// does not measure them and this check does not judge them.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, settingsShown } from "./fixture.mjs";

// The chip height and the close square at the size 13, from the steps of the scale (heightOf and iconBoxOf of scale.js).
const CHIP_HEIGHT = 24;
const CLOSE_SIDE = 20;

for (const app of Object.values(APPS)) {
  test(`${app.name}: the settings chip stands at the declared height and its close control is the declared square`, { timeout: 90000 }, async (t) => {
    console.info(`START ${app.name}: settings chip padding`);
    const s = await open(t, app);
    await fresh(s);
    await s.run("core.settings.open");
    await settingsShown(s, `${app.name}: the settings tab did not open`);
    await s.presented();
    const chip = await s.rect("core.settings-tab.chip");
    const close = await s.rect("core.settings-tab.close");
    assert.equal(chip.height, CHIP_HEIGHT, `${app.name}: the settings chip is ${chip.height} points high, want ${CHIP_HEIGHT}`);
    assert.equal(close.width, CLOSE_SIDE, `${app.name}: the close control is ${close.width} points wide, want ${CLOSE_SIDE}`);
    assert.equal(close.height, CLOSE_SIDE, `${app.name}: the close control is ${close.height} points high, want ${CLOSE_SIDE}`);
  });
}
