// The PluginHead and the InstalledList of the page Installed run the commands that their items declare, by position: the head 1 search,
// 2 filter, 3 update-all, 4 release, 5 app-update and 6 replace, the list 1 install, 2 update, 3 enable, 4 disable, 5 open and 6 browse
// (docs/spec/settings.md#special-components). The host calls are answered by the page-wire case library-plugins-list, which holds a
// held update of tty, outdated sidecars and an update of tty.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import declaration from "../workbench.json" with { type: "json" };
import { appUpdateState, installDb, pluginsStateSequence, sidecarsOutdated } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("library-plugins-list");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
const { commandOf } = await import("../commands.js");
// The install, the outdated services and the update state of the plugin page are declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsRun:install", installDb);
wire.declareReply("sidecarsOutdated", sidecarsOutdated);
wire.declareReply("appUpdateState", appUpdateState);
wire.declareReply("pluginsState", pluginsStateSequence);
const installing = pluginOperations.run("install", "db");
wire.release();
await installing;
await pluginOperations.refreshOutdated();
await appUpdate.refresh();
await pluginOperations.refresh();

const installed = declaration.settingsPages.find((page) => page.id === "installed");
const [head, list] = installed.sections[0].items;
head.commands = ["core.settings.set", "core.settings.reset", "core.settings.debug", "core.settings.open", "core.settings.close", "core.settings.change"];
list.commands = ["core.settings.sets.create", "core.settings.sets.update", "core.settings.sets.row", "core.settings.sets.delete", "core.settings-tab.undo", "core.settings-tab.back"];
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "installed" });
const pane = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]');
const commands = (expose) => [...pane().querySelectorAll(`[data-expose="${expose}"]`)].map((el) => commandOf(el).name);

test("the toolbar and the sidecar rows of Installed run the commands of the PluginHead item", () => {
  assert.deepEqual(commands("core.settings-tab.search"), ["core.settings.set"]);
  assert.deepEqual([...new Set(commands("core.settings-tab.filter"))], ["core.settings.reset"]);
  assert.deepEqual(commands("core.settings-tab.plugins.update-all"), ["core.settings.debug"]);
  assert.deepEqual([...new Set(commands("core.settings-tab.plugins.replace"))], ["core.settings.change"]);
});

test("the plugin rows and the card of Installed run the commands of the InstalledList item", () => {
  assert.deepEqual(commands("core.settings-tab.plugins.action"), ["core.settings.sets.update"], "the update of tty runs no declared command");
  assert.deepEqual([...new Set(commands("core.settings-tab.plugins.switch"))].sort(), ["core.settings.sets.delete", "core.settings.sets.row"]);
  assert.deepEqual([...new Set(commands("core.settings-tab.plugin"))], ["core.settings-tab.undo"]);
  assert.deepEqual(commands("core.settings-tab.plugins.end"), ["core.settings.sets.update"], "the held update of tty runs no declared command");
  const card = [...pane().querySelectorAll('[data-expose="core.settings-tab.nav"]')].map((el) => commandOf(el).name);
  assert.deepEqual(card, ["core.settings-tab.back"], "the card that opens Browse runs no declared command");
});
