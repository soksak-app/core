// The head of a core page takes its title and its description from the declaration in settingsPages, and the count placeholder <N> of a
// description is the catalog count (docs/spec/settings.md#page-head, docs/spec/settings.md#declarations).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-page-head-declared" });
await openSettingsTab(ctx);
const { DECLARED_PAGES } = await import("../settings-rows.js");

/** The text of the title and the description of the page head. */
const head = () => ({
  title: document.querySelector(".set-head__title")?.textContent ?? null,
  description: document.querySelector(".set-head__desc")?.textContent ?? null,
});

test("the head of the browse page takes its title from the declaration", async () => {
  const page = DECLARED_PAGES.find((item) => item.id === "browse");
  const saved = page.title;
  page.title = "선언 제목 시험";
  try {
    await ctx.run("core.settings-tab.nav", { page: "browse" });
    assert.equal(head().title, "선언 제목 시험");
  } finally {
    page.title = saved;
  }
});

test("the head of the browse page replaces the count placeholder of its declared description", async () => {
  const page = DECLARED_PAGES.find((item) => item.id === "browse");
  const saved = page.description;
  page.description = "목록 <N>개 시험.";
  try {
    await ctx.run("core.settings-tab.nav", { page: "workspace" });
    await ctx.run("core.settings-tab.nav", { page: "browse" });
    const desc = head().description;
    assert.match(desc, /^목록 \d+개 시험\.$/, `the head shows ${JSON.stringify(desc)}`);
  } finally {
    page.description = saved;
  }
});
