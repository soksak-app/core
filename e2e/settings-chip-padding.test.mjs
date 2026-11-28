// Checks the settings chip of the title bar while the settings tab is in front: the chip stands at the declared chip height, 24 points
// (title-bar-chip-h), and its close control is the declared square of 20 points (title-bar-chip-x) (docs/spec/settings.md#opening-and-closing).
// The horizontal padding of 10 points (title-bar-chip-pad) and the gap of 6 points (title-bar-chip-gap) lie inside the chip, which has no
// element of its own for its icon and label, so a rect read does not measure them and this check does not judge them.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, settingsShown } from "./fixture.mjs";

// The declared chip height and close square, the title-bar keys of packages/workbench/workbench.json.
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
