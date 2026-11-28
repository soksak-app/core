// The rules of a declared settings section are drawn by the section renderer of settings-pages.js from the rules of the declaration, not by a
// page function that names the section (docs/spec/settings.md#controls). The line and the fix button of a rule are the same for any section.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-size-declared",
  project: "prj-a",
  setup: async () => ({
    common: { sidebarMinWidth: 120, sidebarMaxWidth: 480, sidebarWidth: 600 },
    projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }],
  }),
});
const pages = await import("../settings-pages.js");

const slider = (key, label, extra = {}) => ({ component: "Slider", key, label, scope: "global", default: 120, min: 80, max: 800, step: 10, unit: "pt", ...extra });

test("the settings pages declare no sizeGroup, so no page function draws the size group", () => {
  assert.equal(pages.sizeGroup, undefined, "settings-pages.js still exports sizeGroup");
});

test("a section with a declared inRange rule draws its line and fix button, whatever its id", async () => {
  await openSettingsTab(ctx);
  const item = {
    id: "probe-size", label: "프로브", description: "선언 규칙 시험.",
    rules: [{ rule: "inRange", key: "sidebarWidth", min: "sidebarMinWidth", max: "sidebarMaxWidth", fix: true }],
    items: [slider("sidebarMinWidth", "최소 폭", { max: 400 }), slider("sidebarMaxWidth", "최대 폭", { min: 200 }), slider("sidebarWidth", "처음 폭")],
  };
  const el = pages.ruledSection("workspace", item);
  assert.equal(el.dataset.group, "probe-size");
  assert.ok(document.body.textContent.includes("처음 폭 600pt가 범위 120–480pt 밖이다."), "no range line of the declared rule");
  assert.ok(el.textContent.includes("범위 안으로 맞추기"), "no fix button in the declared section");
});

test("the workspace size section draws its rows from the declared items of sidebar-size", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const group = document.querySelector('[data-group="sidebar-size"]');
  assert.ok(group !== null, "no sidebar-size group");
  const keys = [...group.querySelectorAll("[data-row]")].map((row) => row.dataset.row);
  assert.deepEqual(keys, ["sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"]);
});

test("a change of a ruled key draws its section again with the line and the fix button, and no other row", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  // The first width is valid first, so the next change must draw the violated rule.
  await ctx.run("core.settings.change", { key: "sidebarWidth", value: 300, scope: "common" });
  const before = document.querySelector('[data-group="sidebar-size"]');
  const kept = document.querySelector('[data-row="projectTabs"]');
  assert.ok(before !== null && kept !== null, "the workspace page shows the size group and the row projectTabs");
  assert.ok(!before.textContent.includes("범위 안으로 맞추기"), "a valid first width must show no fix button");
  await ctx.run("core.settings.change", { key: "sidebarWidth", value: 700, scope: "common" });
  const after = document.querySelector('[data-group="sidebar-size"]');
  assert.notEqual(after, before, "the size group was not drawn again");
  assert.equal(document.querySelector('[data-row="projectTabs"]'), kept, "a row of another key was drawn again");
  assert.ok(after.textContent.includes("범위 안으로 맞추기"), "the redrawn size group has no fix button");
  assert.ok(document.body.textContent.includes("처음 폭 700pt가 범위 120–480pt 밖이다."), "the redrawn size group has no range line");
});
