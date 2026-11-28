// The sets page draws no group title: the design's renderSets has the set rows and the button New set and no title above them
// (docs/spec/settings.md#sidebar-sets).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-sets-no-title" });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "sets" });

test("the sets page draws no group title 세트 and keeps the button 새 세트", () => {
  const titles = [...document.querySelectorAll(".set-group__name")].map((el) => el.textContent);
  assert.ok(!titles.includes("세트"), `the sets page draws the group title 세트, titles ${JSON.stringify(titles)}`);
  const buttons = [...document.querySelectorAll("button")].map((el) => el.textContent);
  assert.ok(buttons.includes("새 세트"), "the sets page has no button 새 세트");
});
