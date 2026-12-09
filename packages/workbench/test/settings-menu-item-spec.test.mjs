// An item of the settings menu is the .c-nav-i of the design, settingsMenuItem of docs/spec/components/settings.json: its icon, its page
// name and its end (.c-nav-i .end), on bg4 in fg under the pointer and bold in fg on acc-soft while it is the shown page, which draws no
// hover, whose rules are the generated block (docs/spec/settings.md#menu, F1987-7.38).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { settingsMenuItemElement } = await import("../settings-components.js");
const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");

test("a menu item is settingsMenuItem: its icon, its name and its end that holds the trailing parts", () => {
  const count = document.createElement("span");
  const item = settingsMenuItemElement(document, { name: "core.settings-tab.nav", label: "찾아보기", icon: "chevron", selected: true, end: [count] });
  assert.equal(item.className, "set-menu-item");
  assert.equal(item.dataset.on, "true");
  assert.equal(item.dataset.expose, "core.settings-tab.nav");
  assert.deepEqual([...item.children].map((child) => (child.tagName.toLowerCase() === "svg" ? "svg" : child.className)), ["svg", "set-menu-item__label", "set-menu-item__end"]);
  assert.equal(item.lastElementChild.firstElementChild, count, "the trailing part is not in the end of the item");
  assert.match(source, /settingsMenuItemElement\(document, \{ name: expose, label, icon: iconName, selected, end: trailing \}\)/, "navButton draws settingsMenuItem");
});

test("the rules of a menu item are the generated block of settingsMenuItem, and the shown item draws no hover", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin settingsMenuItem "));
  const end = css.findIndex((line) => line.includes("generated:end settingsMenuItem "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsMenuItem");
  assert.ok(!css.some((line) => /\.set-button--nav|^\.set-menu svg/.test(line)), "a hand rule still draws the menu item");
  const block = css.slice(start, end).join("\n");
  for (const rule of ["button.set-menu-item{", "background:none", "height:var(--set-menu-item-h)", "border-radius:var(--set-r)", "color:var(--fg2)",
    'button.set-menu-item[data-on="true"]{color:var(--fg);font-weight:var(--weight-strong);background:var(--acc-soft)}',
    'button.set-menu-item:hover:not([data-on="true"]){color:var(--fg);background:var(--bg4)}', ".set-menu-item__end{display:flex;align-items:center;margin-inline-start:auto}"]) {
    assert.ok(block.includes(rule), `the block settingsMenuItem holds ${rule}`);
  }
});
