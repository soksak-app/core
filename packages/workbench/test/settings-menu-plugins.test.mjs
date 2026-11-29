// The menu group of plugins with settings lists the loaded and enabled plugins that declare settings or accounts, and no other plugin
// (docs/spec/settings.md#menu). The host calls are answered by the page-wire case library-plugins-list, as the plugin state test uses it.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateState, installDb, pluginsStateSequence, sidecarsOutdated } from "./support/plugin-catalog.mjs";

// The case is selected before the settings modules are imported, because the plugin state reads the host when it is imported.
const wire = selectPageWire("library-plugins-list-settings-menu-plugins");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { start: "settings-start",  connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
// The install and the update state of the plugin page are declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsRun:install", installDb);
wire.declareReply("appUpdateState", appUpdateState);
wire.declareReply("pluginsState", pluginsStateSequence);
wire.declareReply("sidecarsOutdated", sidecarsOutdated);
const installing = pluginOperations.run("install", "db");
wire.release();
await installing;
await pluginOperations.refreshOutdated();
await appUpdate.refresh();
await pluginOperations.refresh();

test("the menu lists no installed plugin that declares no setting or account", async () => {
  await openSettingsTab(ctx);
  const keys = [...document.querySelectorAll('[data-expose="core.settings-tab.plugin-item"]')].map((el) => el.dataset.key);
  assert.ok(!keys.includes("plugin:db"), `the menu lists plugin:db, which declares no setting or account: ${keys}`);
});
