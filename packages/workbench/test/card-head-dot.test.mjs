// The header of a card begins with the accent dot cardHeadDot of the components spec, of the step u-3 (6px) in the accent colour, as the design
// .card-h draws it (docs/design/settings-projects-plugins.html); no chrome metric declares its size.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the card header draws the accent dot at the step u-3", () => {
  assert.equal(declared["card-head-dot"], undefined, "a chrome metric card-head-dot is declared beside the step of the spec");
  const rule = css.match(/\n\.chrome__dot\{([^}]*)\}/)?.[1] ?? "";
  assert.ok(rule.includes("width:var(--u-3)") && rule.includes("height:var(--u-3)"), `the dot rule does not read the step u-3: ${rule}`);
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
