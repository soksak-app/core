// The shared cases of Browse and of the page before installation (docs/spec/cases/settings-plugin-preview.json, docs/spec/settings.md#browse,
// docs/spec/settings.md#plugin-page) run against the settings tab of the page: the window reads the plugin state of the file, each case of
// rows compares the row of Browse at its position, each case of pages the page that core.settings-tab.plugin opens, and the refusal the
// answer of core.settings-tab.plugin for a plugin that the state does not list. The host calls are answered by the page-wire case
// settings-plugin-preview-cases.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-plugin-preview.json", import.meta.url), "utf8"));
const wire = selectPageWire("settings-plugin-preview-cases");
wire.declareReply("pluginsState", { result: file.state });
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations } = await import("../installed-plugins.js");
await pluginOperations.refresh();

const section = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"] > .set-group');
const text = (el) => el?.textContent ?? null;
const badges = (root) => [...root.querySelectorAll(".set-badge")].map((el) => [el.textContent, el.dataset.tone]);

// contract: settings.plugins.page-before-installation
test("every case of rows of settings-plugin-preview.json shows the row of 찾아보기", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "browse" });
  const rows = [...document.querySelectorAll('#settingsTab [data-expose="core.settings-tab.browse-row"]')].map((name) => name.closest(".set-plugin-row"));
  for (const { name, plugin, position, title, badges: wanted, about, meta, action } of file.rows) {
    const row = rows[position];
    assert.ok(row, `${name}: 찾아보기 shows no row at ${position}`);
    const head = row.querySelector(".set-plugin-row__head");
    const actions = row.querySelector(".set-plugin-row__actions");
    const button = actions.querySelector('[data-expose="core.settings-tab.plugins.action"]');
    const badge = actions.querySelector(".set-badge");
    assert.deepEqual({
      plugin: row.dataset.plugin,
      title: text(head.querySelector('[data-expose="core.settings-tab.browse-row"]')),
      badges: badges(head),
      about: text(head.querySelector('[data-expose="core.settings-tab.plugins.about"]')),
      meta: text([...head.querySelectorAll(".set-caption:not([data-expose])")].at(-1)),
      action: button ? [button.textContent, button.dataset.variant] : [text(badge), badge?.dataset.tone],
    }, { plugin, title, badges: wanted, about, meta, action }, name);
  }
});

// contract: settings.plugins.page-before-installation
test("every case of pages of settings-plugin-preview.json shows the page before installation", async () => {
  for (const { name, plugin, title, badges: wanted, meta, install, info, needs, note } of file.pages) {
    await openSettingsTab(ctx);
    await ctx.run("core.settings-tab.nav", { page: "browse" });
    await ctx.run("core.settings-tab.plugin", { plugin });
    const box = section().querySelector(":scope > .set-box");
    const card = box.querySelector('.set-plugin-preview[data-row="install"]');
    const requires = box.querySelector('.set-row[data-row="requires"]');
    const need = [...requires.querySelectorAll(".set-need")];
    assert.deepEqual({
      title: text(card.querySelector(".set-row__name")),
      badges: badges(card.querySelector(".set-plugin-row__head")),
      meta: text(card.querySelector(".set-plugin-meta")),
      install: text(card.querySelector('[data-expose="core.settings-tab.plugins.action"]')),
      info: ["category", "maker", "installs", "updated", "sidecars", "contributes"].map((key) => {
        const row = box.querySelector(`.set-row[data-row="${key}"]`);
        return [text(row?.querySelector(".set-row__name")), text(row?.querySelector(".set-row__desc"))];
      }),
      needs: need.length === 0 ? text(requires.querySelector(".set-row__control")) : need.map((el) => [el.firstChild.textContent, text(el.querySelector(".set-badge"))]),
      note: text(section().querySelector(":scope > .set-box + p.set-group__note")),
    }, { title, badges: wanted, meta, install, info, needs, note }, name);
  }
});

// contract: settings.plugins.page-before-installation
test("the refusal of settings-plugin-preview.json refuses a plugin that the plugin state does not list", async () => {
  const { params, code, error } = file.refusal;
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "browse" });
  await assert.rejects(ctx.run("core.settings-tab.plugin", params), (refused) => {
    assert.deepEqual([refused.code, refused.message], [code, error]);
    return true;
  });
  assert.equal((await ctx.status("core.settings-tab")).page, "browse");
});
