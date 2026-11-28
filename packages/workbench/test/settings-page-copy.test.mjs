// The settings menu takes every page's icon from settingsPages, and the declaration has no second copy of the pages in rows.pages
// (docs/spec/settings.md#menu).
import { test } from "node:test";
import assert from "node:assert/strict";
import declaration from "../workbench.json" with { type: "json" };

test("the declaration has no rows.pages copy of the settings pages", () => {
  assert.equal(declaration.rows.pages, undefined);
});

test("every page that the settings menu lists declares its icon in settingsPages", () => {
  for (const group of declaration.settingsMenu) {
    for (const id of group.pages) {
      const page = declaration.settingsPages.find((item) => item.id === id);
      assert.ok(page?.icon, `settingsMenu lists the page ${id}, whose settingsPages entry has no icon`);
    }
  }
});
