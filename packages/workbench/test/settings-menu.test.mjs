// The menu of the settings tab follows the menu of the settings design (docs/spec/settings.md#menu): the search field with its icon on top,
// the group labels, one item per page with its icon at the start and its count or badge at the end, and the plugin items with a chevron.
// The stylesheets of index.html are applied in their order, and the rules that reach the mounted menu are read from the document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";
import { platformKey } from "./support/platform-keys.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const ctx = await startSettingsTab(null, { wireCase: "settings-menu" });
// The page modules are imported after startSettingsTab selects the case settings-start: a module that reads the host when it loads,
// such as performance.js, would otherwise load without the host (test/runtime/index.js).
const { createSettingsChip } = await import("../settings-chip.js");
for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}
const chip = createSettingsChip(document.getElementById("settingsChip"), document.getElementById("settingsTab"),
  { mount: ctx.core.mountSettingsTab, front: ctx.core.settingsTabFront, open: ctx.core.settingsTabFront });
await ctx.run("core.settings.open");
assert.equal(chip.draw().front, true, "the settings tab is not in front");
await ctx.run("core.settings-tab.nav", { page: "look" });
const menu = () => document.querySelector("#settingsTab > .set-menu");

test("the menu has the width and the padding of the design and starts at the top of the tab", () => {
  // The tab is settingsTab, a row of the menu, which keeps set-menu-w (settingsMenu), and the main column.
  assert.equal(getComputedStyle(document.getElementById("settingsTab")).display, "flex");
  // The menu is settingsMenu of the spec; jsdom does not expand a shorthand of several var() values, so the padding is read as written.
  const rule = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules]).find((item) => item.selectorText === ".set-menu");
  assert.equal(rule.style.getPropertyValue("padding"), "var(--set-menu-pad-y) var(--set-menu-pad-x)");
  const style = getComputedStyle(menu());
  assert.equal(style.gap, "var(--set-menu-gap)");
  assert.equal(style.flexDirection, "column");
  const chrome = declaration.chrome;
  assert.deepEqual(
    ["set-menu-w", "set-menu-pad-y", "set-menu-pad-x", "set-menu-gap", "set-menu-item-h", "set-menu-item-pad-start", "set-menu-icon"].map((name) => chrome[name]),
    ["204px", "10px", "8px", "1px", "30px", "10px", "16px"],
    "the menu tokens are not the lengths of the design",
  );
});

test("the search field stands on top with the search icon inside its start", () => {
  const first = menu().firstElementChild;
  assert.equal(first.className, "set-search-c", "the search field of the menu is not the Search of the design");
  // The box core.settings-tab.search-box holds the icon at its start and the field after it (F1987-7.87); settings-search-design.test.mjs holds its padding and its gap.
  assert.equal(first.dataset.expose, "core.settings-tab.search-box");
  assert.equal(getComputedStyle(first).height, "var(--field-h)");
  const glyph = first.firstElementChild;
  assert.ok(glyph.classList.contains("set-search-icon") && glyph.querySelector("svg"), "the search field has no icon at its start");
  const field = first.querySelector('input[data-expose="core.settings-tab.find"]');
  assert.equal(field.previousElementSibling, glyph);
  assert.equal(field.placeholder, "설정 찾기");
  // The Search of the design is an input of type text, without the clear control of a search input (docs/spec/settings.md#controls).
  assert.equal(field.type, "text");
});

test("the group labels stand apart from the search field and the items", () => {
  const labels = [...menu().querySelectorAll(".set-menu__label")];
  assert.deepEqual(labels.map((label) => label.textContent), ["설정", "플러그인"]);
  // jsdom drops a shorthand of several var() values from the computed style, so the padding is read from the rule of the label.
  const rule = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules]).find((each) => each.selectorText === ".set-menu__label");
  assert.equal(rule?.style.padding, "var(--u-6) var(--set-menu-item-pad-start) var(--u-2) var(--set-menu-item-pad-start)");
  for (const label of labels) {
    const style = getComputedStyle(label);
    assert.equal(style.margin, "0px", "a label keeps the margin of a paragraph");
    assert.equal(style.fontSize, "var(--text-small)");
    assert.equal(style.fontWeight, "var(--weight-strong)");
  }
});

// The group label is settingsMenuLabel of docs/spec/components/settings.json, a paragraph of no element name, so its one rule is the
// generated block of the component (docs/spec/settings.md#menu, F1987-7.24).
test("the rule of a group label is the generated block of settingsMenuLabel", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin settingsMenuLabel "));
  const end = css.findIndex((line) => line.includes("generated:end settingsMenuLabel "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsMenuLabel");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-menu__label\s*\{/.test(line));
  assert.equal(rules.length, 1, "one rule draws the group label");
  assert.ok(rules[0].index > start && rules[0].index < end, "the rule of the group label lies in the generated block");
  for (const label of menu().querySelectorAll(".set-menu__label")) assert.equal(label.tagName, "P");
});

test("each page item has the height of the design, its page icon at the start and its count at the end", () => {
  const items = [...menu().querySelectorAll('[data-expose="core.settings-tab.nav"]')];
  const pages = [...declaration.settingsMenu.find((group) => group.id === "settings").pages, "installed", "browse"];
  assert.deepEqual(items.map((item) => item.dataset.key), pages.map((page) => `nav:${page}`));
  // The item is settingsMenuItem of the spec; jsdom does not expand a shorthand of several var() values, so the padding is read as written.
  const rule = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules]).find((each) => each.selectorText === "button.set-menu-item");
  assert.equal(rule.style.getPropertyValue("padding"), "0 var(--u-4) 0 var(--set-menu-item-pad-start)");
  assert.equal(rule.style.getPropertyValue("border"), "0px", "an item has a border");
  for (const item of items) {
    const style = getComputedStyle(item);
    assert.equal(style.height, "var(--set-menu-item-h)", `${item.dataset.key} has no item height`);
    const glyph = item.firstElementChild;
    assert.equal(glyph?.tagName.toLowerCase(), "svg", `${item.dataset.key} has no icon at its start`);
    assert.equal(getComputedStyle(glyph).width, "var(--set-menu-icon)");
  }
  const look = items.find((item) => item.dataset.key === "nav:look");
  assert.equal(look.dataset.on, "true");
  assert.equal(getComputedStyle(look).fontWeight, "var(--weight-strong)", "the shown page is not bold");
  const browse = items.find((item) => item.dataset.key === "nav:browse");
  assert.equal(browse.lastElementChild.className, "set-menu-item__end", "the count does not stand in the end of the item");
  assert.equal(getComputedStyle(browse.lastElementChild).marginInlineStart, "auto", "the end does not stand at the end");
});

test("the icons of the menu are the declared design icons", () => {
  const menuPages = declaration.settingsPages.filter((page) => page.icon);
  for (const page of menuPages) {
    assert.ok(declaration.icons[page.icon], `the page ${page.id} names no declared icon`);
  }
  for (const name of ["settings-installed", "search", "chevron"]) {
    assert.ok(declaration.icons[name], `the icon ${name} is not declared`);
  }
});

test("the search field of the menu shows the key of core.settings-tab.find.focus as its hint in the key text of the platform", () => {
  const first = menu().firstElementChild;
  assert.equal(first.querySelector(".set-kbd")?.textContent, platformKey("⌘F", "Ctrl+F"));
});
