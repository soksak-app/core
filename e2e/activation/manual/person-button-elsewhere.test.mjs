// A synthetic press reaches the page while a person holds a button in another application (docs/spec/exposure.md#methods): the
// delivery answers the buttons of the synthetic pointer through +[NSEvent pressedMouseButtons], so a double-click on the name of a
// group card begins its rename. The check needs a person: it waits until host.buttons reports a pressed button while the window of
// the check stays inactive, so the person presses and holds the trackpad or a mouse button in another application through the checks
// of every application, and each check delivers its clicks during that press. This file is selected explicitly; it is not part of the default window checks.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, START_PLUGIN } from "../../fixture.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: a double-click on a group name begins its rename while a person holds a button in another application`,
    { timeout: 600000 }, async (t) => {
      const s = await open(t, app, { inactive: true });
      await fresh(s);
      const { group } = await s.run("core.group.create", { card: (await s.get("core.layout")).leader, side: "right", plugin: START_PLUGIN });
      await s.until("core.grid", (grid) => grid.groups.some((item) => item.id === group), `the group ${group} was not created`);
      await s.presented();
      const name = await s.rect("core.group.name");
      const at = { x: Math.round(name.x + 12), y: Math.round(name.y + name.height / 2) };
      process.stderr.write(`${app.name}: press and hold the trackpad or the left button in another application\n`);
      await s.until("host.buttons", (value) => value.mask !== 0, "no person pressed a button");
      const state = await s.get("host.window");
      assert.equal(state.active, false, "the application became active, so the press of the person is not in another application");
      await s.pointer(at.x, at.y, "down");
      await s.pointer(at.x, at.y, "up");
      await s.pointer(at.x, at.y, "down", { clicks: 2 });
      await s.pointer(at.x, at.y, "up", { clicks: 2 });
      const rename = await s.get("core.rename");
      assert.ok(rename?.kind === "group" && rename.id === group, `the rename of ${group} had not begun: core.rename ${JSON.stringify(rename)}`);
      await s.run("core.rename.cancel");
    });
}
