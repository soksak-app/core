// The generic renderer of a declared core page draws the rules of a section: the line of the violated rule and its fix button, the
// same as the section renderer of the core pages (docs/spec/settings.md#controls). The rules are the declaration's, not a page's.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-declared-rules",
  project: "prj-a",
  setup: async () => ({
    common: { sidebarMinWidth: 120, sidebarMaxWidth: 480, sidebarWidth: 600 },
    projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }],
  }),
});

test("the declared renderer draws the line and the fix button of a violated rule in the workspace size section", async () => {
  await openSettingsTab(ctx);
  const { declaredPageOf } = await import("../settings-declared.js");
  const group = declaredPageOf("workspace").find((el) => el.dataset.group === "sidebar-size");
  assert.ok(group, "the declared workspace page has no sidebar-size section");
  assert.ok(document.body.textContent.includes("처음 폭 600pt가 범위 120–480pt 밖이다."), "no line of the violated rule in the tab error display");
  assert.ok(group.textContent.includes("범위 안으로 맞추기"), "the section shows no fix button for its violated rule");
});
