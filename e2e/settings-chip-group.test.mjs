// Checks the settings chip group while the settings tab is in front (docs/spec/settings.md#opening-and-closing): the chip Settings and its
// close control stand in one row of the title bar, the close control directly after the chip. Neither host names the group, so the
// check reads the two elements core.settings-tab.chip and core.settings-tab.close. The surface bg4 and the border line2 of the group
// are not read here: the window-check interface has no computed-style reading of a workbench element, so their colours stay with the
// unit tests of each host.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, settingsShown } from "./fixture.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: the settings chip and its close control stand in one group while the settings tab is in front`, { timeout: 90000 }, async (t) => {
    console.info(`START ${app.name}: settings chip group`);
    const s = await open(t, app);
    await fresh(s);
    await s.run("core.settings.open");
    await settingsShown(s, `${app.name}: the settings tab did not open`);
    await s.presented();
    const chip = await s.rect("core.settings-tab.chip");
    const close = await s.rect("core.settings-tab.close");
    const chipMiddle = chip.y + chip.height / 2, closeMiddle = close.y + close.height / 2;
    assert.ok(Math.abs(chipMiddle - closeMiddle) <= 1, `${app.name}: the close control is ${closeMiddle} and the chip ${chipMiddle} on the vertical middle, not one row`);
    const gap = close.x - (chip.x + chip.width);
    assert.ok(gap >= -1 && gap < chip.height, `${app.name}: the close control starts ${gap} points after the chip, not in its group`);
  });
}
