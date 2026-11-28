// The pin and remove buttons of a project row are the design's small icon button (settings-36 11.html, .c-btn.sm.icon at 24px,
// and .ln-ra): the box is act-w by button-sm-h, and the icon strokes with home-icon-stroke, as the design's 16-point icons do.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The comments of the stylesheet are removed, so a comment before a selector is not read as part of it.
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declaration block of the rule whose selector list holds the exact selector. */
function ruleOf(selector) {
  const rule = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
  assert.ok(rule, `home.css has a rule for ${selector}`);
  return rule[2];
}

test("the pin button of a row is act-w by button-sm-h, the design's .c-btn.sm.icon", () => {
  assert.match(ruleOf(".home-row .home-row__pin"), /width:var\(--act-w\)/);
  assert.match(ruleOf(".home-row .home-row__pin"), /height:var\(--button-sm-h\)/);
});

test("the remove button of a row is act-w by button-sm-h, the design's .c-btn.sm.icon", () => {
  assert.match(ruleOf(".home-row .home-row__remove"), /width:var\(--act-w\)/);
  assert.match(ruleOf(".home-row .home-row__remove"), /height:var\(--button-sm-h\)/);
});

test("the row button icons stroke with home-icon-stroke of the design (1.6), not the act stroke", () => {
  assert.match(ruleOf(".home-row .home-row__pin svg"), /stroke-width:var\(--home-icon-stroke\)/);
  assert.match(ruleOf(".home-row .home-row__remove svg"), /stroke-width:var\(--home-icon-stroke\)/);
});
