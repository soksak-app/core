// The active tab of the focused card draws its border in the focus color of the ring of the card, and the active tab of another card
// draws none, so the keyboard, the ring and the tab border show one focus (docs/spec/example-model.md#card-tabs).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { JSDOM } from "jsdom";

test("the active tab of the focused card takes the focus border, and another card's active tab takes none", { timeout: 5000 }, async () => {
  const css = await readFile(new URL("../app.css", import.meta.url), "utf8");
  const card = (focused) => `<article class="card" data-card-id="card" data-focused="${focused}"><header class="chrome"><div class="tab" data-active="true"></div>` +
    `<div class="tab" data-active="false"></div></header></article>`;
  const dom = new JSDOM(`<style>${css}</style>${card(true)}${card(false)}`);
  try {
    const [ringed, inactive, other] = [...dom.window.document.querySelectorAll(".tab")].filter((_, i) => i !== 3);
    const shadow = (el) => dom.window.getComputedStyle(el).boxShadow;
    assert.match(shadow(ringed), /var\(--focus\)/, "the active tab of the focused card has no border in the focus color");
    assert.doesNotMatch(shadow(inactive), /var\(--focus\)/, "an inactive tab of the focused card takes the focus border");
    assert.doesNotMatch(shadow(other), /var\(--focus\)/, "the active tab of another card takes the focus border");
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
