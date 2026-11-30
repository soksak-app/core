// Checks that a layout changed before a reload remains in the reloaded page (docs/spec/projects.md#persistence).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, START_PLUGIN } from "./fixture.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: a reload keeps a tab that was closed just before it closed`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    // The start layout holds one tab, so the check adds the tab that it closes.
    const start = (await s.get("core.grid")).cards.find((card) => card.focused);
    await s.run("core.card.add-tab", { card: start.id, plugin: START_PLUGIN });
    const tabs = (await s.get("core.grid")).cards.flatMap((card) => card.tabs ?? []);
    assert.ok(tabs.length > 1, `the fixture space has fewer than two tabs: ${JSON.stringify(tabs)}`);
    const closed = tabs.at(-1);
    await s.run("core.tab.close", { tab: closed.tab });
    const before = (await s.get("core.window.workbench")).start;
    await s.run("host.window.reload");
    await s.until("core.window.workbench", (workbench) => workbench.start !== before && workbench.readyState === "complete",
      "the workbench did not start again");
    const after = (await s.get("core.grid")).cards.flatMap((card) => card.tabs ?? []).map((tab) => tab.tab);
    assert.ok(!after.includes(closed.tab), `the closed tab ${closed.tab} returned after the reload: ${JSON.stringify(after)}`);
  });
}
