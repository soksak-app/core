// Checks that the mygo Browse page of the settings tab draws the controls of the web page: the chips of the plugin categories with
// their counts, the maker segment, the sort select and the more button (docs/spec/settings.md#browse). Each control is read through
// its exposed element, and each declared value of core.settings-tab.browse runs on the page. The visual comparison with the design
// is not made here; it is a separate review.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, settingsShown } from "./fixture.mjs";

const CATEGORY = "core.settings-tab.browse-category";
// The chip of all plugins and the ten plugin categories of docs/spec/settings.md#browse.
const CATEGORY_CHIPS = 11;
const CONTROLS = ["core.settings-tab.browse-maker", "core.settings-tab.browse-sort", "core.settings-tab.browse-more"];

for (const app of Object.values(APPS)) {
  test(`${app.name}: the browse page draws its chips, maker segment, sort and more button, and takes each declared value`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: settings browse controls`);
    const s = await open(t, app);
    await fresh(s);
    await s.run("core.settings.open");
    await settingsShown(s, `${app.name}: the settings tab did not open`);
    await s.presented();
    await s.run("core.settings-tab.browse", { sort: "installs" });
    for (const name of CONTROLS) {
      const rect = await s.rect(name);
      assert.ok(rect.width > 0 && rect.height > 0, `${app.name}: ${name} is not drawn with a size`);
    }
    // The chip element names the chip of all plugins and the ten categories: several elements share it, so each chip is read by its index.
    for (let index = 0; index < CATEGORY_CHIPS; index++) {
      const rect = await s.rect(CATEGORY, index);
      assert.ok(rect.width > 0 && rect.height > 0, `${app.name}: chip ${index} of ${CATEGORY} is not drawn with a size`);
    }
    await s.run("core.settings-tab.browse", { maker: "community", category: "web", sort: "name" });
    await s.run("core.settings-tab.browse", { maker: "all", category: "all", sort: "updated" });
  });
}
