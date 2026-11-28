// The Cmd+F shortcut of the settings tab: the command core.settings-tab.find.focus focuses the settings search field
// (docs/spec/settings.md#search, docs/spec/exposure.md#keyboard-shortcuts).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-find-focus" });
await openSettingsTab(ctx);

test("the find focus command focuses the settings search field while the settings tab is shown", async () => {
  await ctx.run("core.settings-tab.find.focus", {});
  const field = document.querySelector('[data-expose="core.settings-tab.find"]');
  assert.ok(field, "the settings tab has a search field");
  assert.equal(document.activeElement, field, "the search field holds the focus after the command");
});
