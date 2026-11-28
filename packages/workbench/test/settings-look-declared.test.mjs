// The look page draws its sections from settingsPages: the preview is the first section, each section has the description of its
// group, and textSize is global (docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const look = declaration.settingsPages.find((page) => page.id === "look");
const groups = declaration.rows.groups.look;

const ctx = await startSettingsTab(null, {
  project: "fixture",
  setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
});

test("the look page declares its preview as the first section", () => {
  assert.equal(look.sections[0].id, "preview");
  assert.equal(look.sections[0].items[0].component, "LookPreview");
});

test("each declared section of the look page has the description of its group", () => {
  for (const section of look.sections.filter((item) => item.id !== "preview")) {
    const group = groups.find((item) => item.id === section.id);
    assert.ok(group, `no group ${section.id}`);
    assert.equal(section.description, group.description, `section ${section.id} has no description`);
  }
});

test("textSize is declared global, as its row is", () => {
  const item = look.sections.flatMap((section) => section.items).find((entry) => entry.key === "textSize");
  assert.equal(item.scope, "global");
});

test("the look page draws one group per declared section, the preview first", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const drawn = [...document.querySelectorAll('[data-expose="core.settings-tab.pane"] [data-group], .set-pane [data-group]')].map((el) => el.dataset.group);
  assert.deepEqual(drawn, look.sections.map((section) => section.id));
});
