// Compares which declared elements every host draws in one state of a window: a card that holds a new tab whose surface reports an
// activity. Each workbench draws the activity icon before each tab of a card, each space tab and each project tab that has an activity
// (docs/spec/activity.md#drawing), and every other element that the spec declares for the state, so an element that one host draws is
// drawn by every host. The new tab is a tab of the layout probe fixture (e2e/fixtures/layout-probe), whose status layoutprobe.activity
// is the activity of its tab, as a terminal reports `running` while its program runs. The positions of the elements are the matter of
// e2e/design-hosts.test.mjs; this check reads whether each one is drawn and, for an element that every host draws with the same
// text, its width and height, which agree within SIZE_TOLERANCE when the hosts draw the same declared typography (F2166).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, holdCovered, open, requiresAll } from "@soksak/window-check/app.mjs";
import { presenceDifferences, presenceOf, sizeDifferences, sizesOf } from "@soksak/window-check/element-presence.mjs";
import { fresh } from "./fixture.mjs";

/** Opens a new tab in the card of the start tab, sets its activity to running and reads the presence of every declared element. */
async function presence(t, s) {
  const { surface, plugin } = await fresh(s);
  // An inactive application shows its window behind the frontmost window, where its image regions do not draw and no frame is
  // presented (docs/spec/native-surfaces.md#image-regions).
  s.cleanup(await holdCovered(s));
  const card = (await s.get("core.grid")).cards.find((entry) => entry.tabs.some((tab) => tab.tab === surface)).id;
  const { tab } = await s.run("core.card.add-tab", { card, plugin });
  await s.until("layoutprobe.activity", (current) => current === null, `tab ${tab} did not register layoutprobe.activity`, { surface: tab });
  await s.run("layoutprobe.activity", { value: "running" }, tab);
  s.cleanup(() => s.run("layoutprobe.activity", { value: null }, tab));
  const project = await s.get("core.project");
  await s.until("core.activity", (state) => state.tabs[tab] === "running"
    && state.projects[project.id]?.spaces[project.activeSpaceId]?.activity === "running"
    && state.projects[project.id]?.activity === "running", `core.activity did not report the running tab ${tab}`);
  await s.presented();
  const read = await presenceOf(s);
  t.diagnostic(`${s.app.name}: ${Object.values(read).filter((state) => state === "drawn").length} of ${Object.keys(read).length} elements drawn`);
  return { presence: read, sizes: sizesOf(await s.request("exposure.snapshot")) };
}

if (requiresAll(process.env)) test("every host draws each declared element that another host draws beside a running tab", { timeout: 600000 }, async (t) => {
  const byApp = {};
  const sizes = {};
  const stops = [];
  // A host that stops before its reading is reported, and the other hosts are still compared.
  for (const app of Object.values(APPS)) {
    try {
      ({ presence: byApp[app.name], sizes: sizes[app.name] } = await presence(t, await open(t, app)));
    } catch (error) {
      stops.push(`${app.name}: ${error.message}`);
    }
  }
  const differences = presenceDifferences(byApp);
  differences.push(...sizeDifferences(sizes));
  for (const line of [...stops, ...differences]) t.diagnostic(line);
  assert.deepEqual({ stops, differences }, { stops: [], differences: [] });
});
