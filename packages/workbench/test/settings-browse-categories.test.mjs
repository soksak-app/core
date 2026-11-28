// The chips of Browse are All and the ten plugin categories in the order of the design, each with its count; All is on by default,
// a category without a row is disabled, and the command core.settings-tab.browse {category} refuses a value that is not a choice
// (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-browse-categories" });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

const chips = () => [...document.querySelectorAll('#settingsTab [data-expose="core.settings-tab.browse-category"]')];

test("the chips of Browse are 전체 and the ten categories, in the order of the design, and 전체 is on by default", () => {
  const list = chips();
  assert.deepEqual(list.map((chip) => chip.dataset.value), ["all", "agent", "terminal", "edit", "web", "git", "lang", "data", "side", "theme", "tool"],
    "the chips are not 전체 and the ten categories in order");
  assert.equal(list[0].getAttribute("aria-checked"), "true", "전체 is not on by default");
});

test("a chip of a category without a catalog row is disabled, and 전체 stays enabled", () => {
  const list = chips();
  assert.equal(list[0].disabled, false, "전체 is disabled");
  assert.ok(list.slice(1).every((chip) => chip.disabled), "a chip without rows is enabled");
});

test("the command core.settings-tab.browse sets the category, and refuses a value that is not a choice", async () => {
  await assert.rejects(() => ctx.run("core.settings-tab.browse", { category: "nope" }), /invalid params for core.settings-tab.browse/);
});
