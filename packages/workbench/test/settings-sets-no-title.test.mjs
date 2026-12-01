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

// The set rows stand on the page without the card of a group, and the new set button stands at its own width at the start of the line under
// them, as the design's .sets (docs/spec/settings.md#sidebar-sets).
test("the set rows stand outside a card and the button 새 세트 keeps its own width", () => {
  const sets = document.querySelector(".sets");
  assert.ok(sets, "the sets page draws no .sets");
  assert.equal(sets.closest(".set-box"), null, "the set rows stand in the card of a group");
  const create = [...sets.querySelectorAll("button")].find((el) => el.textContent === "새 세트");
  assert.ok(create, "the list has no button 새 세트");
  assert.notEqual(create.parentElement, sets, "the button 새 세트 is an item of the column, which stretches it across the list");
  assert.equal(getComputedStyle(create.parentElement).display, "block", "the line of the button 새 세트 is not a block, in which the button keeps its own width");
});
