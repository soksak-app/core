// The core update row of Installed and its notices (docs/spec/settings.md#plugins). The host calls are answered by the page-wire case
// library-app-update-operations, whose first state read finds the release 0.0.9 for the running core 0.0.8.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateAvailable, pluginsStateCore008 } from "./support/plugin-catalog.mjs";

// The case is selected before the settings modules are imported, because the plugin state reads the host when it is imported.
const wire = selectPageWire("library-app-update-operations-settings-plugins-app");
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { start: "settings-start",  connect: false });
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
// The update state of the core that the plugin page reads is declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("appUpdateState", appUpdateAvailable);
wire.declareReply("pluginsState", pluginsStateCore008);
await pluginOperations.refresh();
await pluginOperations.refreshOutdated();
await appUpdate.refresh();

test("the Installed page shows the core update row with its release and its update button, and a notice for each incompatible plugin", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const app = document.querySelector('[data-expose="core.settings-tab.plugins.app"]');
  assert.ok(app, "the core update row is not drawn");
  // The row is a plugin row: the lead with the name, the badge and the meta line, and the actions (docs/spec/settings.md#plugins).
  assert.equal(app.querySelector(".set-plugin-meta")?.textContent, "core · v0.0.8", "the meta line does not show the running core");
  assert.equal(app.querySelector(".set-plugin-row__name")?.textContent, "core", "the name of the row is not core");
  const badges = [...app.querySelectorAll(".set-badge")].map((el) => [el.textContent, el.dataset.tone ?? el.className]);
  assert.ok(badges.some(([text]) => text === "업데이트 0.0.9"), "the badge does not show the available core");
  assert.ok(app.querySelector(".set-plugin-row__lead") && app.querySelector(".set-plugin-row__actions"), "the row has no lead or no actions");
  assert.equal(app.querySelector('[data-expose="core.settings-tab.plugins.app-release"]')?.textContent, "릴리스 페이지", "the release link is not labelled 릴리스 페이지");
  assert.equal(app.querySelector('[data-expose="core.settings-tab.plugins.app-release"]')?.dataset.command, "core.app.release", "the link of the row does not run core.app.release");
  assert.equal(app.querySelector('[data-expose="core.settings-tab.plugins.app-update"]')?.dataset.command, "core.app.update", "the button of the row does not run core.app.update");
  const notices = [...document.querySelectorAll('[data-expose="core.settings-tab.plugins.incompatible"]')];
  assert.ok(notices.length > 0, "no notice of an incompatible plugin is drawn");
});
