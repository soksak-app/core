// Without a problem or an update, the menu item nav:installed shows the folder count of the plugin state as plain text, which counts the plugin
// folders of plugins/, not the installed rows (docs/spec/settings.md#menu). The host calls are answered by the page-wire case
// settings-menu-count-folders, whose state lists one installed plugin and two plugin folders.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { pluginsStateFolders } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("settings-menu-count-folders");
// The plugin state of the page is declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsState", pluginsStateFolders);
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations } = await import("../installed-plugins.js");
await pluginOperations.refresh();

// contract: settings.menu.shows-the-plugin-counts
test("the item 설치됨 shows the folder count of the plugin state as plain text while no plugin has a problem or an update", async () => {
  await openSettingsTab(ctx);
  const item = document.querySelector('#settingsTab [data-key="nav:installed"]');
  const count = item.querySelector(".set-badge, .set-count");
  assert.deepEqual([count?.className, count?.textContent], ["set-count", "2"]);
  const browse = document.querySelector('#settingsTab [data-key="nav:browse"] .set-count');
  assert.equal(browse?.textContent, "3", "the catalog holds the plugins of the registry");
});
