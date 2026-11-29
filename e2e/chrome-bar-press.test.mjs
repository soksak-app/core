// Checks that a press of the pointer on an element of the title bar runs its command rather than dragging the window
// (docs/spec/external-sidebars.md#window-tools): the close control of the settings chip closes the settings tab, and the soksak logo
// shows the project home. Each press is a native pointer event at the centre of the element.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, settingsShown } from "./fixture.mjs";

/** Presses the pointer at the centre of the element name and returns the point and the rectangle as text. */
async function pressCentre(s, name) {
  const rect = await s.rect(name);
  const x = rect.x + rect.width / 2;
  const y = rect.y + rect.height / 2;
  await s.pointer(x, y, "move");
  await s.pointer(x, y, "down");
  await s.pointer(x, y, "up");
  return `${x},${y} of ${JSON.stringify(rect)}`;
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a pointer press on the close control of the settings chip closes the settings tab`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: settings chip close press`);
    const s = await open(t, app);
    await fresh(s);
    await s.run("core.settings.open");
    await settingsShown(s, `${app.name}: the settings tab did not open`);
    await s.presented();
    const at = await pressCentre(s, "core.settings-tab.close");
    // The status core.settings-tab is null while the window has no settings tab (docs/spec/settings.md#status).
    await s.until("core.settings-tab", (value) => value === null, `${app.name}: a press at ${at} on core.settings-tab.close did not close the settings tab`);
  });
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a pointer press on the soksak logo shows the project home`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: logo press`);
    const s = await open(t, app);
    await fresh(s);
    await s.presented();
    assert.equal((await s.get("core.screen")).screen, "workspace", `${app.name}: the check starts on the workspace`);
    const at = await pressCentre(s, "core.chrome.projects");
    await s.until("core.screen", (value) => value.screen === "home", `${app.name}: a press at ${at} on core.chrome.projects did not show the project home`);
  });
}
