// The page Installed is drawn from its declaration in workbench.json: the section of the page with its label and description, the
// PluginHead item, which draws the update lines and the toolbar, and the InstalledList item, which draws the rows and the card that opens
// Browse (docs/spec/settings.md#special-components).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import declaration from "../workbench.json" with { type: "json" };

const ctx = await startSettingsTab(null, { wireCase: "settings-installed-declared" });
await openSettingsTab(ctx);

const installed = declaration.settingsPages.find((page) => page.id === "installed");
const kept = structuredClone(installed.sections);
const shown = async () => {
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const group = document.querySelector('.set-group[data-group="installed"]');
  return {
    name: group?.querySelector(".set-group__name")?.textContent ?? null,
    description: group?.querySelector(".set-group__desc")?.textContent ?? null,
    search: group?.querySelector('[data-expose="core.settings-tab.search"]') !== null && group !== null,
    filter: group?.querySelector('[data-expose="core.settings-tab.filter"]') !== null && group !== null,
    browse: group?.querySelector('[data-expose="core.settings-tab.nav"]') !== null && group !== null,
  };
};

test("the page Installed shows the label and the description of its declared section", async (t) => {
  t.after(() => { installed.sections = structuredClone(kept); });
  installed.sections[0].label = "선언된 묶음";
  installed.sections[0].description = "선언된 설명.";
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const page = await shown();
  assert.equal(page.name, "선언된 묶음");
  assert.equal(page.description, "선언된 설명.");
  assert.equal(page.search && page.filter && page.browse, true, "the declared items draw no toolbar or card");
});

test("the page Installed draws the toolbar only while its declaration has the PluginHead item", async (t) => {
  t.after(() => { installed.sections = structuredClone(kept); });
  installed.sections[0].items = installed.sections[0].items.filter((item) => item.component !== "PluginHead");
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const page = await shown();
  assert.deepEqual({ search: page.search, filter: page.filter, browse: page.browse }, { search: false, filter: false, browse: true });
});

test("the declared page Installed shows the section of the design with the toolbar and the card", async () => {
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const page = await shown();
  assert.deepEqual(page, {
    name: "설치된 플러그인",
    description: "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다.",
    search: true, filter: true, browse: true,
  });
});

// The update control of the window opens the page Installed at its update list: core.plugins.show-updates selects the filter updates
// (docs/spec/settings.md#plugins).
test("core.plugins.show-updates opens the page Installed at the filter updates", async (t) => {
  t.after(() => ctx.run("core.settings-tab.filter", { filter: "all" }));
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await ctx.run("core.plugins.show-updates");
  const tab = await ctx.status("core.settings-tab");
  assert.deepEqual({ page: tab.page, filter: tab.filter }, { page: "installed", filter: "updates" });
});
