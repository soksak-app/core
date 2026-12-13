// The menu group of plugins lists every installed plugin, whether or not it declares settings or accounts, and the items Installed and
// Browse show their counts (docs/spec/settings.md#menu). The host calls are answered by the page-wire case library-plugins-list, as the plugin state test uses it.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateState, installDb, pluginsStateSequence, sidecarsOutdated } from "./support/plugin-catalog.mjs";

// The case is selected before the settings modules are imported, because the plugin state reads the host when it is imported.
const wire = selectPageWire("library-plugins-list-settings-menu-plugins");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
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

// contract: settings.menu.lists-every-installed-plugin
test("the menu lists every installed plugin by id, with the badge of a disabled one", async () => {
  await openSettingsTab(ctx);
  const items = [...document.querySelectorAll('[data-expose="core.settings-tab.plugin-item"]')];
  const shown = items.map((el) => [el.dataset.key, el.querySelector('[data-expose="core.settings-tab.dot"]') !== null, el.textContent.endsWith("꺼짐")]);
  assert.deepEqual(shown, [
    ["plugin:db", true, false],
    ["plugin:kept", true, false],
    ["plugin:plain", false, true],
    ["plugin:tty", true, false],
  ]);
});
