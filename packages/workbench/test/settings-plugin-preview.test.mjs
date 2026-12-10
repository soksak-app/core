// The plugin page before installation (docs/spec/settings.md#plugin-page): the card row with the letter icon, the name, the meta line
// <package or key> · v<latest> and the install button, which names a required plugin that is not installed; the row requires with a badge for
// each dependency, in id order; and the line under the box. The host calls are answered by the page-wire case settings-plugin-preview.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { pluginsStatePadPreview } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("settings-plugin-preview");
// The plugin state of the page is declared by the catalog module (support/plugin-catalog.mjs).
wire.declareReply("pluginsState", pluginsStatePadPreview);
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const ctx = await startSettingsTab(null, { connect: false });
const { pluginOperations } = await import("../installed-plugins.js");
await pluginOperations.refresh();

const section = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"] > .set-group');

test("the card row shows the letter icon, the name, the meta line and the install button with the required plugin", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "pad" });
  const card = section().querySelector(':scope > .set-box > .set-plugin-preview[data-row="install"]');
  assert.ok(card, "the page has no card row");
  assert.equal(card.querySelector(".mark")?.textContent, "패");
  assert.equal(card.querySelector(".set-row__name")?.textContent, "패드");
  assert.equal(card.querySelector(".set-plugin-row__head .set-plugin-meta")?.textContent, "@x/pad · v1.2.0");
  const install = card.querySelector('[data-expose="core.settings-tab.plugins.action"]');
  assert.deepEqual([install?.textContent, install?.dataset.variant, install?.dataset.command, JSON.parse(install?.dataset.params ?? "null")],
    ["고스트와 함께 설치", "primary", "core.plugins.install", { plugin: "pad" }]);
  assert.ok(install.querySelector("svg"), "the install button has no plus icon");
});

test("the row 필요 names each dependency with 있음 when installed and 함께 설치됨 when it installs with the plugin", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "pad" });
  const needs = section().querySelector(':scope > .set-box > .set-row[data-row="requires"]');
  assert.ok(needs, "the page has no row 필요");
  assert.deepEqual([...needs.querySelectorAll(".set-need")].map((el) => [el.firstChild.textContent, el.querySelector(".set-badge")?.textContent,
    el.querySelector(".set-badge")?.dataset.tone]), [["고스트", "함께 설치됨", "warn"], ["터미널", "있음", "ok"]]);
});

test("a plugin without dependencies shows 없음 in the row 필요, and the line under the box", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "ghost" });
  const needs = section().querySelector(':scope > .set-box > .set-row[data-row="requires"]');
  assert.equal(needs?.querySelector(".set-row__control")?.textContent, "없음");
  const install = section().querySelector('.set-plugin-preview[data-row="install"] [data-expose="core.settings-tab.plugins.action"]');
  assert.equal(install?.textContent, "설치");
  const after = section().querySelector(":scope > .set-box + p.set-group__note");
  assert.equal(after?.textContent, "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.");
});

test("the card row shows the badge 공식 after the name of a plugin whose maker is soksak", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "ghost" });
  const badge = section().querySelector('.set-plugin-preview[data-row="install"] .set-plugin-row__head .set-badge');
  assert.equal(badge?.textContent, "공식", "the card row has no 공식 badge after its name");
});
