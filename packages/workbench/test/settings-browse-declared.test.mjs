// The page Browse is drawn from its declaration in workbench.json: the section of the page, whose group draws no description as the
// design draws none, the BrowseHead item, which draws the search, the segment, the sort, the switch and the count, and the BrowseRow
// item, which draws the catalog rows and the button of the next rows. Each component runs the commands that its item declares, by
// position (docs/spec/settings.md#special-components).
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { pluginsStateBrowsePreview } from "./support/plugin-catalog.mjs";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import declaration from "../workbench.json" with { type: "json" };

const wire = selectPageWire("settings-browse-preview");
// The plugin state of the page is declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsState", pluginsStateBrowsePreview);
const { pluginOperations } = await import("../installed-plugins.js");
const { commandOf } = await import("../commands.js");
await pluginOperations.refresh();
const ctx = await startSettingsTab(null, { connect: false });
await openSettingsTab(ctx);
// jsdom has no layout, so it has no scrollIntoView, and the Select that opens its list scrolls its highlighted option; the drawn position is
// left to a window check.
document.defaultView.Element.prototype.scrollIntoView = function scrollIntoView() {};

const browse = declaration.settingsPages.find((page) => page.id === "browse");
const kept = structuredClone(browse.sections);
const pane = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]');
const shown = async () => {
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await ctx.run("core.settings-tab.nav", { page: "browse" });
  const groups = [...pane().querySelectorAll(".set-group")];
  return {
    groups: groups.map((group) => ({
      name: group.querySelector(".set-group__name")?.textContent ?? null,
      description: group.querySelector(".set-group__desc")?.textContent ?? null,
    })),
    search: pane().querySelector('[data-expose="core.settings-tab.browse-search"]') !== null,
    rows: pane().querySelectorAll(".set-plugin-row[data-plugin]").length,
  };
};

test("the page Browse shows its declared section, whose group draws no description line", async () => {
  const page = await shown();
  assert.deepEqual(page.groups, [{ name: "플러그인 찾아보기", description: null }]);
  assert.equal(page.search, true, "the BrowseHead item draws no search");
  assert.ok(page.rows > 0, "the BrowseRow item draws no catalog row");
});

test("the page Browse shows the label of its declared section and only the items it declares", async (t) => {
  t.after(() => { browse.sections = structuredClone(kept); });
  browse.sections[0].label = "선언된 묶음";
  browse.sections[0].items = browse.sections[0].items.filter((item) => item.component !== "BrowseHead");
  const page = await shown();
  assert.deepEqual(page.groups, [{ name: "선언된 묶음", description: null }]);
  assert.equal(page.search, false, "the page draws the search without its BrowseHead item");
  assert.ok(page.rows > 0, "the BrowseRow item draws no catalog row");
});

test("the head and the rows of Browse run the commands that their items declare", async (t) => {
  t.after(() => { browse.sections = structuredClone(kept); });
  const [head, rows] = browse.sections[0].items;
  head.commands = ["core.settings-tab.search"];
  rows.commands = ["core.plugins.update", "core.settings-tab.nav", "core.settings-tab.filter"];
  await shown();
  const named = (expose) => commandOf(pane().querySelector(`[data-expose="${expose}"]`))?.name ?? null;
  assert.equal(named("core.settings-tab.browse-search"), "core.settings-tab.search", "the search runs no declared command");
  assert.equal(named("core.settings-tab.browse-maker"), "core.settings-tab.search", "the segment runs no declared command");
  assert.equal(named("core.settings-tab.browse-hide"), "core.settings-tab.search", "the switch runs no declared command");
  // The Select runs its command from the options of its open list.
  const sort = pane().querySelector('button.set-select[data-expose="core.settings-tab.browse-sort"]');
  sort.click();
  const option = pane().querySelector('.set-opt[data-expose="core.settings-tab.browse-sort"]');
  assert.equal(commandOf(option)?.name ?? null, "core.settings-tab.search", "the sort runs no declared command");
  sort.click();
  assert.equal(named("core.settings-tab.browse-row"), "core.settings-tab.nav", "the name runs no declared command");
  const install = [...pane().querySelectorAll('[data-expose="core.settings-tab.plugins.action"]')].find((el) => el.textContent === "설치");
  assert.ok(install, "the catalog fixture has no plugin that is not installed");
  assert.equal(commandOf(install).name, "core.plugins.update", "the install runs no declared command");
});
