// The workspace page takes its sidebar and size sections from settingsPages: the size rules are declared section rules, the shortcut line
// is not drawn, and the opening choice is a Select (docs/spec/settings.md#pages, docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const workspace = declaration.settingsPages.find((page) => page.id === "workspace");

const ctx = await startSettingsTab(null, {
  project: "prj-a",
  setup: async () => ({
    common: { sidebarMinWidth: 120, sidebarMaxWidth: 480, sidebarWidth: 190 },
    projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }],
  }),
});

test("the size section declares its two rules over its Slider items", () => {
  const size = workspace.sections.find((section) => section.id === "sidebar-size");
  assert.deepEqual(size.rules, [
    { rule: "minBelowMax", min: "sidebarMinWidth", max: "sidebarMaxWidth" },
    { rule: "inRange", key: "sidebarWidth", min: "sidebarMinWidth", max: "sidebarMaxWidth", fix: true },
  ]);
});

test("the opening choice is declared as a Select", () => {
  const project = workspace.sections.find((section) => section.id === "project");
  const opening = project.items.find((item) => item.key === "projectOpening");
  assert.equal(opening.component, "Select");
});

test("the workspace page draws no shortcut line", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  assert.equal(document.body.textContent.includes("⌘B"), false, "the workspace page draws the shortcut line");
});

test("the size rules draw no line while the widths are valid", async () => {
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  assert.equal(document.body.textContent.includes("밖이다."), false, "a range line shows for a valid width");
  assert.equal(document.body.textContent.includes("범위 안으로 맞추기"), false, "a fix button shows for a valid width");
});
