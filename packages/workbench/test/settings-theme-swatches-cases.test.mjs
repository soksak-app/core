// The shared cases of the theme swatches (docs/spec/cases/settings-theme-swatches.json, docs/spec/settings.md#theme) run against the
// settings tab of the page: the window starts with the default settings and shows the look page in the common scope, and the cases run in
// order on it. Each case clicks the swatch of its theme, which runs the command that the binder marks on it, and compares the command, its
// parameters and the selected swatch after the write with the case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-theme-swatches.json", import.meta.url), "utf8"));
const ctx = await startSettingsTab(null, { wireCase: "settings-theme-swatches-cases" });
await openSettingsTab(ctx);

/** The swatches of the look page in their order. */
const swatches = () => [...document.querySelectorAll('[data-expose="core.settings-tab.theme"]')];
/** The theme names of the selected swatches. */
const selected = () => swatches().filter((el) => el.getAttribute("aria-checked") === "true").map((el) => el.dataset.key.replace(/^theme:/, ""));

// contract: settings.theme.swatches-choose-the-theme
test("every case of settings-theme-swatches.json runs core.settings.theme and selects the swatch of its theme", async () => {
  await ctx.run("core.settings-tab.nav", { page: "look" });
  assert.deepEqual(swatches().map((el) => el.dataset.key), file.themes.map((name) => `theme:${name}`));
  assert.deepEqual(selected(), [file.selected]);
  for (const { name, press, params, selected: after } of file.cases) {
    const swatch = swatches().find((el) => el.dataset.key === `theme:${press}`);
    assert.ok(swatch, `${name}: no swatch of ${press}`);
    assert.equal(swatch.dataset.command, "core.settings.theme", name);
    assert.deepEqual(JSON.parse(swatch.dataset.params), params, name);
    swatch.click();
    await ctx.registry.commandsEnded();
    assert.deepEqual(selected(), [after], name);
    assert.equal(ctx.settings.scopedValue("theme", "common"), after, name);
  }
});
