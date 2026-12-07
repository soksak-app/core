// The shared cases of the values of the rows of the look page (docs/spec/cases/settings-row-values.json,
// docs/spec/settings.md#scope-of-a-control) run against the settings tab of the page: the window shows no project, each case begins the
// settings with the stored common settings of the case, and the value that the control of each key of the case shows in the controls of
// core.settings-tab is compared with the case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-row-values.json", import.meta.url), "utf8"));
const ctx = await startSettingsTab(null, { wireCase: "settings-row-values-cases" });
await openSettingsTab(ctx);

/**
 * The value that the control of each of keys shows in the controls of core.settings-tab: the theme of the selected swatch, the state of a
 * switch, the value of a Select and the value of the segment that is on, a value of the declaration of the row.
 */
async function shownRows(keys) {
  const { controls } = await ctx.status("core.settings-tab");
  const rows = {};
  for (const control of controls) {
    if (control.name === "core.settings-tab.theme" && control.on) rows.theme = control.key.replace(/^theme:/, "");
    if (!keys.includes(control.key)) continue;
    if (control.name === "core.settings-tab.set") rows[control.key] = control.on;
    if (control.name === "core.settings-tab.choice" && control.on !== false) rows[control.key] = declaredValue(control.key, control.value ?? control.label);
  }
  return rows;
}

/** The declared value of the row of key whose text is text: the value of the choice of the look page whose text it is. */
function declaredValue(key, text) {
  const item = declaration.settingsPages.find((page) => page.id === "look").sections.flatMap((section) => section.items).find((each) => each.key === key);
  const choice = item?.values?.find((each) => String(each.value) === text);
  if (choice === undefined) throw new Error(`the look page declares no choice ${text} of ${key}`);
  return choice.value;
}

// contract: settings.rows.show-the-stored-value
test("every case of settings-row-values.json shows the value of each row", async () => {
  for (const { name, common, rows } of file.cases) {
    ctx.settings.beginSettings({ common: structuredClone(common), projects: [] }, null);
    await ctx.run("core.settings-tab.nav", { page: "look" });
    assert.deepEqual(await shownRows(Object.keys(rows)), rows, name);
  }
});
