// The workspace page takes its sections from settingsPages: the folder of the projects is its own section, as its group is (docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const workspace = declaration.settingsPages.find((page) => page.id === "workspace");

const ctx = await startSettingsTab(null, {
  wireCase: "settings-workspace-declared",
  project: "fixture",
  setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
});

test("the workspace page declares the folder of the projects as its own section", () => {
  const folder = workspace.sections.find((section) => section.items.some((item) => item.component === "Folder"));
  assert.ok(folder, "no section holds the Folder item");
  assert.equal(folder.id, "project-folder");
  assert.equal(folder.items.length, 1);
});

test("the workspace page draws one group per declared section, in order", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const drawn = [...document.querySelectorAll("section.set-group[data-group]")].map((el) => el.dataset.group);
  assert.deepEqual(drawn, workspace.sections.map((section) => section.id));
});
