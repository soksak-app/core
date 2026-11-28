// The select core.settings-tab.browse-sort of Browse has the choices installs, updated and name, defaults to installs, and the command
// core.settings-tab.browse {sort} sets it and refuses another value (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-browse-sort" });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

const sortBox = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.browse-sort"]');

test("the select 정렬 of Browse has the choices installs, updated and name, and installs by default", () => {
  const box = sortBox();
  assert.ok(box, "Browse has no select 정렬");
  assert.deepEqual(JSON.parse(box.dataset.options), ["installs", "updated", "name"], "the choices are not installs, updated and name");
  assert.equal(box.value, "installs", "the default sort is not installs");
});

test("the command core.settings-tab.browse sets the sort, and refuses a value that is not a choice", async () => {
  await ctx.run("core.settings-tab.browse", { sort: "updated" });
  assert.equal(sortBox().value, "updated", "the command does not set the sort");
  await ctx.run("core.settings-tab.browse", { sort: "installs" });
  assert.equal(sortBox().value, "installs", "the command does not set installs");
  await assert.rejects(() => ctx.run("core.settings-tab.browse", { sort: "popular" }), /invalid params for core.settings-tab.browse/);
});
