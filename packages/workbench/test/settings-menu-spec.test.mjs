// The side menu of the settings tab is the .c-nav of the design, settingsMenu of docs/spec/components/settings.json: one column of the
// search field, then the label and the items of each group, set-menu-w wide on the card fill with the rule line at its end, that scrolls
// in the height of the tab, whose rule is the generated block (docs/spec/settings.md#menu, F1987-7.37).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { menu, menuGroup } = await import("../settings-components.js");
const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");

test("the menu is settingsMenu: the search field, then the labels and the items in one column", () => {
  const search = document.createElement("input");
  const items = [document.createElement("button"), document.createElement("button")];
  const nav = menu(search, [menuGroup("설정", items)]);
  assert.equal(nav.tagName, "NAV");
  assert.equal(nav.className, "set-menu");
  assert.equal(nav.getAttribute("aria-label"), "설정 메뉴");
  assert.deepEqual([...nav.children].map((child) => child.className || child.tagName), ["INPUT", "set-menu__label", "BUTTON", "BUTTON"]);
  assert.match(source, /settingsMenuElement\(document\.createElement\("nav"\)\)/, "menu draws the menu with settingsMenu");
});

test("the rule of the menu is the generated block of settingsMenu", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin settingsMenu "));
  const end = css.findIndex((line) => line.includes("generated:end settingsMenu "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsMenu");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-menu(__group)?\s*[{,]/.test(line));
  assert.equal(rules.length, 1, "no hand rule names .set-menu or .set-menu__group");
  assert.ok(rules[0].index > start && rules[0].index < end);
  for (const declaration of ["flex-direction:column", "gap:var(--set-menu-gap)", "padding:var(--set-menu-pad-y) var(--set-menu-pad-x)", "width:var(--set-menu-w)",
    "border-right:var(--bw) solid var(--rule)", "background:var(--card)", "height:var(--fill)", "overflow:auto"]) {
    assert.ok(rules[0].line.includes(declaration), `.set-menu declares ${declaration}`);
  }
});
