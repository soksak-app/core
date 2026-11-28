// The installed list row of a plugin shows the badge `<id> 필요` for each id that its status needs lists, and the case
// library-plugins-installed-needs has db installed with lone in its registry version, which is available and not installed
// (docs/spec/settings.md#menu, docs/spec/installation.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";

selectPageWire("library-plugins-installed-needs");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
await pluginOperations.refresh();
await pluginOperations.refreshOutdated();
await appUpdate.refresh();

test("the installed list row of db shows the badge lone 필요 from its status needs", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const badges = [...document.querySelectorAll("#settingsTab .set-badge")].map((el) => el.textContent);
  assert.deepEqual(badges.filter((text) => text.endsWith(" 필요")), ["lone 필요"]);
});
