// The name field of a set editor shows the line core.settings-tab.text-error under the field while its text is empty, and the store keeps the
// previous name when the empty text is committed (docs/spec/settings.md#sidebar-sets).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-set-name",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "Alpha" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [] });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "sets" });
await ctx.run("core.settings.sets.create", { scope: "common" });
const setId = document.querySelector('input[data-set$=".title"]').dataset.set.slice(0, -".title".length);
await ctx.run("core.settings-tab.edit", { set: setId });

const field = () => document.querySelector(`input[data-set="${setId}.title"]`);
const lineShown = () => document.body.textContent.includes("이름이 필요하다.");

test("an empty name shows the line 이름이 필요하다. under the field", () => {
  field().value = "";
  field().dispatchEvent(new window.Event("input", { bubbles: true }));
  assert.ok(lineShown(), "the empty name shows no line");
  field().value = "작업";
  field().dispatchEvent(new window.Event("input", { bubbles: true }));
  assert.ok(!lineShown(), "a name shows no line");
});

test("committing an empty name keeps the stored name", async () => {
  field().value = "";
  field().dispatchEvent(new window.Event("change", { bubbles: true }));
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.ok(document.querySelector(".set-set__title")?.textContent.includes("새 세트"), "the stored name changed");
});
