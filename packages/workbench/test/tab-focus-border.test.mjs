// Only the card shows the focus: the active tab of the focused card draws no border in the focus color, as the active tab of every
// other card. The active tab is the design .tab.on of Main.dc.html: the fill bg and a border of the theme width in rule, drawn inside
// the tab, so it takes no room from its name (docs/spec/example-model.md#card-tabs, F2177-1, which supersedes F1798-405).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { JSDOM } from "jsdom";

test("the active tab of the focused card draws no focus border, and every active tab draws the rule border on bg", { timeout: 5000 }, async () => {
  const css = await readFile(new URL("../app.css", import.meta.url), "utf8");
  const card = (focused) => `<article class="card" data-card-id="card" data-focused="${focused}"><header class="chrome"><div class="tab" data-active="true"></div>` +
    `<div class="tab" data-active="false"></div></header></article>`;
  const dom = new JSDOM(`<style>${css}</style>${card(true)}${card(false)}`);
  try {
    const [focused, inactive, other] = [...dom.window.document.querySelectorAll(".tab")].filter((_, i) => i !== 3);
    const style = (el) => dom.window.getComputedStyle(el);
    for (const [tab, which] of [[focused, "the focused card"], [other, "another card"]]) {
      assert.doesNotMatch(style(tab).boxShadow, /var\(--focus\)/, `the active tab of ${which} draws the focus border`);
      assert.equal(style(tab).boxShadow, "inset 0 0 0 var(--bw) var(--rule)", `the active tab of ${which} does not draw the rule border`);
      assert.equal(style(tab).getPropertyValue("background"), "var(--bg)", `the active tab of ${which} does not fill bg`);
    }
    assert.doesNotMatch(style(inactive).boxShadow, /var\(--(focus|rule)\)/, "an inactive tab draws a border");
    const rules = [...dom.window.document.querySelector("style").sheet.cssRules];
    assert.ok(!rules.some((rule) => rule.selectorText?.includes(".tab") && /var\(--focus\)/.test(rule.cssText)), "a tab rule uses the focus color");
  } finally {
    dom.window.close();
  }
});

test("a focused window sidebar takes the focus border as a focused card does", { timeout: 5000 }, async () => {
  const css = await readFile(new URL("../app.css", import.meta.url), "utf8");
  // A window sidebar has no card class: its frame is the sidebar-window rule, and the focus rule keys on its card identity.
  // JSDOM keeps no color that reads a var(), so the test checks the focus rule of the sheet: the frame matches its selector.
  const dom = new JSDOM(`<style>${css}</style><article class="sidebar-window" data-card-id="side" data-focused="true"></article>`);
  try {
    dom.window.document.documentElement.setAttribute("data-focus-ind", "border");
    const frame = dom.window.document.querySelector("article");
    const rules = [...dom.window.document.querySelector("style").sheet.cssRules].filter((rule) => rule.style?.getPropertyValue("border-color") === "var(--focus)" && rule.selectorText.startsWith(":root[data-focus-ind=border] "));
    const covers = rules.some((rule) => frame.matches(rule.selectorText.slice(":root[data-focus-ind=border] ".length)));
    assert.ok(covers, "the focus rule of a window sidebar is not the rule of its card identity");
  } finally {
    dom.window.close();
  }
});
