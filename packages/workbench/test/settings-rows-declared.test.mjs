// The setting rows of the core pages are the items of the sections of settingsPages, the one declaration of the pages, so the search,
// the page Behavior and the groups of core.settings-tab.nav name what the pages draw (docs/spec/settings.md#search).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const menuPages = declaration.settingsMenu.find((group) => group.id === "settings").pages;
// The keyed items of the core pages of the menu group settings: each is a row of the search, with its key or, without one, its command.
const items = declaration.settingsPages.filter((page) => menuPages.includes(page.id)).flatMap((page) => page.sections.flatMap((section) =>
  section.items.filter((item) => item.key !== undefined || item.command !== undefined).map((item) => ({ page: page.id, section, item }))));

const ctx = await startSettingsTab(null, {
  wireCase: "settings-rows-declared",
  project: "fixture",
  setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
});
const { ALL_ROWS, matchingRowKeys } = await import("../settings-rows.js");

test("each search row of a core page has the label, the description and the section label that the page declares", () => {
  for (const { page, section, item } of items) {
    const key = item.key ?? item.command;
    const row = ALL_ROWS.find((entry) => entry.key === key);
    assert.ok(row, `no search row for ${page} ${key}`);
    assert.deepEqual({ page: row.page, label: row.label, description: row.description ?? null, group: row.group },
      { page, label: item.label, description: item.description ?? null, group: section.label }, `the search row of ${page} ${key}`);
  }
  assert.equal(ALL_ROWS.length, items.length);
});

test("a search for the drawn label or description of each core row matches that row", () => {
  for (const { item } of items) {
    const key = item.key ?? item.command;
    assert.ok(matchingRowKeys(item.label).includes(key), `the label ${item.label} does not match ${key}`);
    if (item.description) assert.ok(matchingRowKeys(item.description).includes(key), `the description of ${key} does not match it`);
  }
});

test("the search result of the drawn label 사이드바 순서 shows the workspace row of the side list", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.find", { query: "사이드바 순서" });
  assert.ok(document.querySelector('[data-row="sidebarOrder"]'), "the result draws no row of sidebarOrder");
  await ctx.run("core.settings-tab.find", { query: "" });
});

test("the page 동작 draws one group per declared section, and a dependent row is disabled while its parent is off", async () => {
  const behavior = declaration.settingsPages.find((page) => page.id === "behavior");
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "common" });
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  const drawn = [...document.querySelectorAll("section.set-group[data-group]")].map((el) => el.dataset.group);
  assert.deepEqual(drawn, behavior.sections.map((section) => section.id));
  for (const [parent, child] of [["memorySaver", "memorySaverDelay"], ["autoDismissProblemToasts", "problemToastDismissSeconds"]]) {
    await ctx.run("core.settings.change", { key: parent, value: false, scope: "common" });
    const control = document.querySelector(`[data-row="${child}"] input, [data-row="${child}"] button`);
    assert.ok(control, `the page draws no control of ${child}`);
    assert.equal(control.disabled, true, `${child} is enabled while ${parent} is off`);
    await ctx.run("core.settings.change", { key: parent, value: true, scope: "common" });
  }
});

test("core.settings-tab.nav takes each declared section id of a page as its group and scrolls that group", async () => {
  await openSettingsTab(ctx);
  // jsdom has no layout, so it has no scrollIntoView; the scrolled element is recorded here, and its drawn position is left to a window check.
  const scrolled = [];
  globalThis.Element.prototype.scrollIntoView = function scrollIntoView() { scrolled.push(this.dataset.group); };
  // The page agents reads the setup parts from the host at its draw, which the page-wire cases of its own tests answer, so it is left out here.
  for (const page of declaration.settingsPages.filter((entry) => menuPages.includes(entry.id) && entry.id !== "agents")) {
    for (const section of page.sections) {
      await ctx.run("core.settings-tab.nav", { page: page.id, group: section.id });
      assert.equal(scrolled.at(-1), section.id, `nav to ${page.id} ${section.id} scrolled no group of that id`);
    }
  }
  await assert.rejects(ctx.run("core.settings-tab.nav", { page: "behavior", group: "card" }), /unknown group "card" of page "behavior"/);
});
