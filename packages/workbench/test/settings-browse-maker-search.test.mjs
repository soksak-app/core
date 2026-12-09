// The search of Browse finds a catalog plugin by its maker, and its placeholder names the maker
// (docs/spec/settings.md#browse). The catalog entry pad has the maker soksak and no soksak in its name, id or description.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { pluginsStateBrowse } from "./support/plugin-catalog.mjs";
let startSettingsTab, openSettingsTab;

const wire = selectPageWire("settings-browse-preview-settings-browse-maker-search");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs"));
wire.declareReply("pluginsState", pluginsStateBrowse);
const { pluginOperations } = await import("../installed-plugins.js");
await pluginOperations.refresh();
const ctx = await startSettingsTab(null, { connect: false });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

test("the search field of Browse names the maker in its placeholder", () => {
  const placeholder = document.querySelector('#settingsTab [data-expose="core.settings-tab.browse-search"]')?.placeholder;
  assert.equal(placeholder, "이름, 기능, 만든 이로 찾기", `the placeholder is ${placeholder}`);
});

test("a query of a maker finds the catalog plugin of that maker", async () => {
  await ctx.run("core.settings-tab.browse", { query: "soksak", hideInstalled: false });
  const page = document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]')?.textContent ?? "";
  assert.match(page, /패드/, "the query soksak does not find the plugin 패드 whose maker is soksak");
});

test("a query of a package name finds the catalog plugin of that package", async () => {
  await ctx.run("core.settings-tab.browse", { query: "@x/ghost", hideInstalled: false });
  const page = document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]')?.textContent ?? "";
  assert.match(page, /고스트/, "the query @x/ghost, the package of 고스트, does not find 고스트");
  assert.doesNotMatch(page, /패드/, "the query @x/ghost finds 패드, whose package is @x/pad");
});
