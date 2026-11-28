// The select core.settings-tab.browse-sort of Browse has the choices updated and name, defaults to name, and the command
// core.settings-tab.browse {sort} sets it and refuses another value (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { start: "settings-start", });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

const sortBox = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.browse-sort"]');

test("the select 정렬 of Browse has the choices updated and name, and name by default", () => {
  const box = sortBox();
  assert.ok(box, "Browse has no select 정렬");
  assert.deepEqual([...box.options].map((option) => option.value), ["updated", "name"], "the choices are not updated and name");
  assert.equal(box.value, "name", "the default sort is not name");
});

test("the command core.settings-tab.browse sets the sort, and refuses a value that is not a choice", async () => {
  await ctx.run("core.settings-tab.browse", { sort: "updated" });
  assert.equal(sortBox().value, "updated", "the command does not set the sort");
  await assert.rejects(() => ctx.run("core.settings-tab.browse", { sort: "popular" }), /invalid params for core.settings-tab.browse/);
});
