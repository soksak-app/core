// The header of a card begins with a dot of 7px in the accent colour, as the design .card-h draws it (docs/design/settings-projects-plugins.html), declared as card-head-dot.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the card header declares a 7px accent dot", () => {
  assert.equal(declared["card-head-dot"], "7px", "card-head-dot is not 7px");
  const rule = css.match(/\n\.chrome__dot\{([^}]*)\}/)?.[1] ?? "";
  assert.ok(rule.includes("width:var(--card-head-dot)") && rule.includes("height:var(--card-head-dot)"), `the dot rule does not read the declared size: ${rule}`);
  assert.ok(rule.includes("background:var(--rail)"), `the dot is not in the accent colour: ${rule}`);
});

test("the head of a content card begins with the dot", async () => {
  const dom = new JSDOM("<!doctype html><html><body></body></html>");
  globalThis.document = dom.window.document;
  try {
    const { cardHead } = await import("../components-card.js");
    const head = cardHead();
    assert.equal(head.firstElementChild?.className, "chrome__dot", "the head does not begin with the chrome__dot element");
  } finally {
    delete globalThis.document;
    dom.window.close();
  }
});
