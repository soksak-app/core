// The scope of a core page follows its declaration: a page declared with scope "global" shows only the badge global-only, and the
// keys that a page can override come from its declared items (docs/spec/settings.md#page-head, docs/spec/settings.md#declarations).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-page-scope-declared",
  project: "prj-a",
  setup: async () => ({
    common: {},
    projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }],
  }),
});
await openSettingsTab(ctx);
const { DECLARED_PAGES } = await import("../settings-rows.js");

/** The text of the scope control of the page head, or the badge in its place. */
const scopeText = () => document.querySelector(".set-head__scope")?.textContent ?? "";

test("a page declared with scope global shows the badge global-only while a project is selected", async () => {
  const page = DECLARED_PAGES.find((item) => item.id === "sets");
  const saved = page.scope;
  page.scope = "global";
  try {
    await ctx.run("core.settings-tab.nav", { page: "sets" });
    assert.ok(scopeText().includes("전역 전용"), `the head shows ${JSON.stringify(scopeText())}`);
  } finally {
    if (saved === undefined) delete page.scope; else page.scope = saved;
  }
});
