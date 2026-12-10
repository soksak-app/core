// The settings tab holds the menu at its left and the content beside it, and a wide row gives its control the whole row, so the theme
// swatches fill the width of the pane (docs/spec/settings.md#menu, docs/spec/settings.md#rows). The stylesheets of index.html are applied
// in their order to the document of the window, and the rules that reach the mounted elements are read from it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-tab-layout" });
// The page modules are imported after startSettingsTab selects the case settings-start: a module that reads the host when it loads,
// such as performance.js, would otherwise load without the host (test/runtime/index.js).
const { createSettingsChip } = await import("../settings-chip.js");
for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}
// The chip shows the container of the tab and mounts the content into it, as the tab strip of index.html does.
const chip = createSettingsChip(document.getElementById("settingsChip"), document.getElementById("settingsTab"),
  { mount: ctx.core.mountSettingsTab, front: ctx.core.settingsTabFront, open: ctx.core.settingsTabFront });
await ctx.run("core.settings.open");
assert.equal(chip.draw().front, true, "the settings tab is not in front");
await ctx.run("core.settings-tab.nav", { page: "look" });

test("the settings tab places the menu and the content in two columns", () => {
  const tab = document.getElementById("settingsTab");
  assert.deepEqual([...tab.children].map((el) => el.className), ["set-menu", "set-main"], "the tab does not hold the menu and the content");
  // The tab is settingsTab, a row: the menu keeps its width and the main column takes the rest beside it.
  const style = getComputedStyle(tab);
  assert.equal(style.display, "flex", "the tab stacks the menu above the content");
  assert.notEqual(style.flexDirection, "column", "the tab stacks the menu above the content");
  // jsdom computes no flex shorthand, so the rule of settingsMain is read from settings.css.
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  assert.match(css, /^\.set-main\{[^}]*flex:1 1 0/m, "the main column does not take the rest of the tab");
});

test("the control of a wide row takes the whole row", () => {
  const grid = document.querySelector('.set-row-wide[data-row="theme"] .set-themes');
  assert.ok(grid, "the page 모양 has no theme swatch grid");
  // The control of settingsRowWide stands in its main part, which is as wide as the row, so the marks wrap after it.
  const main = grid.parentElement;
  assert.equal(main.className, "set-row-wide__main");
  assert.equal(main.parentElement.className, "set-row-wide__control");
  // The token fill is the whole length (workbench.json), and the page sets it on the root from that declaration.
  assert.equal(getComputedStyle(main).width, "var(--fill)", "the swatch grid is as wide as its swatches, so it has one column");
  assert.equal(JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome.fill, "100%");
});
