// The pin and remove buttons of a project row are the design's small icon button (docs/design/settings-projects-plugins.html, .c-btn.sm.icon at 24px,
// and .ln-ra): the box is act-w by button-sm-h, and the icon strokes with the named stroke home, as the design's 16-point icons do.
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
  assert.match(ruleOf("button.home-row__pin"), /width:var\(--act-w\)/);
  assert.match(ruleOf("button.home-row__pin"), /height:var\(--button-sm-h\)/);
});

test("the remove button of a row is act-w by button-sm-h, the design's .c-btn.sm.icon", () => {
  assert.match(ruleOf("button.home-row__remove"), /width:var\(--act-w\)/);
  assert.match(ruleOf("button.home-row__remove"), /height:var\(--button-sm-h\)/);
});

test("the row button icons stroke with the named stroke home of the design (1.6), not the act stroke", () => {
  const parts = readFileSync(new URL("../components-home.js", import.meta.url), "utf8");
  for (const name of ["homeRowPinElement", "homeRowRemoveElement"]) {
    const factory = parts.slice(parts.indexOf(`export function ${name}(`));
    assert.match(factory.slice(0, factory.indexOf("\n}")), /designIcon\(icon, "home"\)/, name);
  }
});

// The design draws the remove button with its close icon of the 16-point grid (docs/design/settings-projects-plugins.html, icon close
// `M4.5 4.5l7 7M11.5 4.5l-7 7`), which the declared icons name row-close; the declared close is drawn on the 24-point grid, so the
// home icon box of 16 points cut it and moved it to the lower right.
test("the remove button of a row draws the design's close icon of the 16-point grid", () => {
  const home = readFileSync(new URL("../home.js", import.meta.url), "utf8");
  const remove = home.match(/parts\.homeRowRemoveElement\(document, \{.*icon: '([^']+)'/);
  assert.ok(remove, "home.js draws the remove button of a row with a declared icon");
  assert.equal(remove[1], "row-close");
});
