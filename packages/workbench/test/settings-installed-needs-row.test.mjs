// The installed list row of a plugin shows the badge `<id> Needs` for each id that its status needs lists, and the case
// library-plugins-installed-needs has db installed with lone in its registry version, which is available and not installed
// (docs/spec/settings.md#menu, docs/spec/installation.md#plugin-states).
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateState, needingLone, pluginsStateSequence, sidecarsOutdated } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("library-plugins-installed-needs");
// The plugin state after the install of db, whose registry version names lone, and the services and the update state of the catalog module.
wire.declareReply("pluginsState", needingLone(pluginsStateSequence[1]));
wire.declareReply("sidecarsOutdated", sidecarsOutdated);
wire.declareReply("appUpdateState", appUpdateState);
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

// A row whose status gives no needs list shows no Needs badge, and a row that lists one id shows exactly that badge (docs/spec/settings.md#plugins).
const { pluginRow } = await import("../settings-plugins.js");
// The commands of the declared InstalledList item of workbench.json, by position: install, update, enable, disable and open.
const ROW_COMMANDS = ["core.plugins.install", "core.plugins.update", "core.plugins.enable", "core.plugins.disable", "core.settings-tab.plugin"];
const needsRow = (needs) => ({
  id: "tty", name: "터미널", package: "@x/tty", description: "터미널 표면.", state: "loaded", maker: "soksak", categories: [], updated: "2026-11-01",
  installed: { version: "1.2.0", enabled: true }, latest: "1.2.0", incompatible: false, sidecars: [], dependencies: [], needs,
});
const requiredBadges = (row) => [...pluginRow(row, ROW_COMMANDS).querySelectorAll(".set-badge")].map((el) => el.textContent).filter((text) => text.endsWith(" 필요"));

test("a row whose status gives a null needs list shows no 필요 badge", () => {
  assert.deepEqual(requiredBadges(needsRow(null)), [], "a null needs list draws a 필요 badge");
});

test("a row that lists one needed id shows exactly the badge of that id", () => {
  assert.deepEqual(requiredBadges(needsRow(["lone"])), ["lone 필요"]);
});
