// The core update row of Installed runs the release and the update commands of the PluginHead item, positions 4 and 5, and the
// dependency install of a plugin row runs the install command of the InstalledList item, position 1 (docs/spec/settings.md#special-components).
// The host calls are answered by the page-wire case library-app-update-operations, whose first state read finds the release 0.0.9.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import declaration from "../workbench.json" with { type: "json" };
import { appUpdateAvailable, pluginsStateCore008 } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("library-app-update-operations");
// The plugin state of the core 0.0.8 and its update state, which offers the release 0.0.9 (support/plugin-catalog.mjs).
wire.declareReply("pluginsState", pluginsStateCore008);
wire.declareReply("appUpdateState", appUpdateAvailable);
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
const { commandOf } = await import("../commands.js");
await pluginOperations.refresh();
await pluginOperations.refreshOutdated();
await appUpdate.refresh();

const installed = declaration.settingsPages.find((page) => page.id === "installed");
const [head] = installed.sections[0].items;
head.commands = ["core.settings.set", "core.settings.reset", "core.settings.debug", "core.settings.open", "core.settings.close", "core.settings.change"];

test("the core update row runs the release and the update commands of the PluginHead item", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const named = (expose) => commandOf(document.querySelector(`#settingsTab [data-expose="${expose}"]`)).name;
  assert.equal(named("core.settings-tab.plugins.app-release"), "core.settings.open");
  assert.equal(named("core.settings-tab.plugins.app-update"), "core.settings.close");
});

test("the dependency install of a plugin row runs the install command of the InstalledList item", async () => {
  const { pluginRow } = await import("../settings-plugins.js");
  const item = { id: "db", name: "DB", description: "", package: "plugin-db", state: "loaded", installed: { version: "1.0.0", enabled: true },
    latest: "1.0.0", incompatible: false, sidecars: [], needs: ["tty"] };
  const row = pluginRow(item, ["core.settings.sets.create", "core.settings.sets.update", "core.settings.sets.row", "core.settings.sets.delete", "core.settings-tab.undo", "core.settings-tab.back"]);
  const install = row.querySelector('[data-expose="core.settings-tab.plugins.action"]');
  assert.equal(install.textContent, "tty 설치");
  assert.equal(commandOf(install).name, "core.settings.sets.create");
});
