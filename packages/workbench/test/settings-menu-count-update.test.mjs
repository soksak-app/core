// The count of the menu item nav:installed follows the rule of the settings design (settings-36, the installed item of the menu): a warn badge
// with the problem title when a plugin has a problem, else an acc badge with the update title when a plugin has an update, else the plain count
// (docs/spec/settings.md#menu). The host calls are answered by the page-wire case library-plugins-list, whose tty has the update 0.2.0
// and whose lone is available and not installed.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateState, installDb, pluginsStateSequence } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("library-plugins-list-settings-menu-count-update");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { start: "settings-start",  connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
// The install and the update state of the plugin page are declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsRun:install", installDb);
wire.declareReply("appUpdateState", appUpdateState);
wire.declareReply("pluginsState", pluginsStateSequence);
const installing = pluginOperations.run("install", "db");
wire.release();
await installing;
await pluginOperations.refreshOutdated();
await appUpdate.refresh();
await pluginOperations.refresh();

test("the item 설치됨 shows the acc badge 업데이트 <n> while a plugin has an update and none has a problem", async () => {
  await openSettingsTab(ctx);
  const item = document.querySelector('#settingsTab [data-key="nav:installed"]');
  const count = item.querySelector(".set-badge, .set-count");
  assert.deepEqual([count?.className, count?.dataset.tone, count?.textContent, count?.title], ["set-badge", "acc", "1", "업데이트 1"]);
});
