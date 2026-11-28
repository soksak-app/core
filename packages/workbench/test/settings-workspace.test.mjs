// The workspace page follows the spec: the row projectOpening lists its three values and is global, the section project-folder is drawn in both
// scopes, and the three sidebar widths keep the scopes common and project (docs/spec/settings.md#workspace).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-workspace",
  project: "prj-a",
  setup: async () => ({ common: {}, projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }] }),
});

/** The status entry of the control of a key. */
async function controlOf(key) {
  const { controls } = await ctx.status("core.settings-tab");
  const entry = controls.find((control) => control.key === key);
  assert.ok(entry, `no control for ${key}`);
  return entry;
}

test("the row 열기 방식 lists its three values and takes no press in project scope", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const box = document.querySelector('.set-select[data-set="projectOpening"]');
  assert.deepEqual(JSON.parse(box.dataset.options), ["windows", "tabs", "replace"], "the Select 열기 방식 lists other choices");
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  assert.equal((await controlOf("projectOpening")).disabled, true, "the row 열기 방식 takes a press in project scope");
  await ctx.run("core.settings-tab.scope", { scope: "common" });
});

test("the row 열기 방식 is the Select of the design", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "common" });
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const shown = document.querySelector('[data-expose="core.settings-tab.select-value"][data-key="projectOpening"]');
  assert.ok(shown, "the row 열기 방식 draws no Select");
  assert.equal(shown.textContent, "별도 창");
});

test("the group 프로젝트 폴더 is drawn in both scopes with its description", async () => {
  await openSettingsTab(ctx);
  for (const scope of ["common", "project"]) {
    await ctx.run("core.settings-tab.scope", { scope });
    await ctx.run("core.settings-tab.nav", { page: "workspace" });
    assert.ok(document.body.textContent.includes("새 프로젝트와 Git 저장소 가져오기가 시작하는 폴더. 모든 프로젝트에 적용된다."), `scope ${scope}: the group 프로젝트 폴더 has no description`);
  }
  await ctx.run("core.settings-tab.scope", { scope: "common" });
});

test("the button 찾아보기 of the folder row is global", async () => {
  await openSettingsTab(ctx);
  for (const [scope, disabled] of [["common", false], ["project", true]]) {
    await ctx.run("core.settings-tab.scope", { scope });
    await ctx.run("core.settings-tab.nav", { page: "workspace" });
    const { controls } = await ctx.status("core.settings-tab");
    const choose = controls.find((control) => control.name === "core.settings-tab.choose-folder");
    assert.ok(choose, `scope ${scope}: the button 찾아보기 is not drawn`);
    assert.equal(choose.disabled, disabled, `scope ${scope}: the button 찾아보기 disabled state`);
  }
  await ctx.run("core.settings-tab.scope", { scope: "common" });
});

test("the three sidebar widths are global: disabled in project scope", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  for (const key of ["sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"]) {
    assert.equal((await controlOf(key)).disabled, true, `the width ${key} takes a press in project scope`);
  }
  await ctx.run("core.settings-tab.scope", { scope: "common" });
});
