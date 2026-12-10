// The SOKSAK logo is the first element of the window tool row on every screen, and it is the element core.chrome.projects, which runs
// core.projects.browse (docs/spec/external-sidebars.md#window-tools). The logo icon is the brand-logo icon that the workbench ships.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
const { document } = dom.window;

test("the SOKSAK logo is the first element of the window tool row and carries core.chrome.projects", () => {
  const row = document.querySelector(".chrome-bar");
  // The first item of the row is the lead of the generated chromeBar, which holds the logo.
  const first = row.querySelector(":scope > :not(.chrome-bar__drag)")?.querySelector(":scope > [data-expose]");
  assert.equal(first?.dataset.expose, "core.chrome.projects", "the first element of the row is not the logo");
  assert.equal(first.tagName, "BUTTON", "the logo is no button");
  assert.ok(first.querySelector("svg[viewBox]"), "the logo carries no brand-logo icon");
  assert.equal(document.querySelector('[data-expose="core.brand"]'), null, "the logo still carries the obsolete name core.brand");
});
