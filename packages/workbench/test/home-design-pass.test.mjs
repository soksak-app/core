// The project home draws the values of the design launcher (settings-36 11.html, renderLauncher and the .ln rules): the brand
// mark in the accent, the column on the bg1 background, the list and the row lines in the rule token, the selected row in
// the acc-soft tint, the hover of an unselected row in bg4, the notes in fg2, and the open badge as the shared Badge.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The comments of the stylesheet are removed, so a comment before a selector is not read as part of it.
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const components = readFileSync(new URL("../components-home.js", import.meta.url), "utf8");

/** The declaration block of the rule whose selector list holds the exact selector. */
function ruleOf(selector) {
  const rule = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
  assert.ok(rule, `home.css has a rule for ${selector}`);
  return rule[2];
}

const cases = [
  ["the brand mark takes the accent of the design (.ln-brand .ico), not the warning", ".home__logo", "color:var(--rail)"],
  ["the launcher column is on bg1 of the design (.ln background)", "#home", "background:var(--bg1)"],
  ["the list border is the rule line of the design (.ln-list)", ".home__list", "border:var(--bw) solid var(--rule)"],
  ["the row separator is the rule line of the design (.ln-row+.ln-row)", ".home-row", "border-top:var(--bw) solid var(--rule)"],
  ["the selected row has the accent tint acc-soft of the design (.ln-row.hi)", ".home-row[data-selected=true]", "background:var(--acc-soft)"],
  ["the hover of an unselected row is bg4 of the design (.ln-row:hover:not(.hi))", ".home-row:not([data-selected=true]):hover", "background:var(--bg4)"],
  ["the no-result note is fg2 of the design (.ln-empty)", ".home-no-results", "color:var(--fg2)"],
  ["the path row of a typed path is fg2 of the design (.ln-empty)", ".home-path", "color:var(--fg2)"],
];

for (const [name, selector, declaration] of cases) {
  test(name, () => {
    assert.ok(ruleOf(selector).replace(/\s+/g, "").includes(declaration.replace(/\s+/g, "")), `${selector} declares ${declaration}`);
  });
}

test("the open badge is the shared Badge component in the acc tone, not a text style (.c-badge)", () => {
  assert.match(components, /import \{[^}]*\bbadge\b[^}]*\} from "\.\/settings-components\.js"/, "components-home.js imports the shared badge");
  assert.match(components, /badge\("열림", "acc"\)/, "the open badge is badge(열림, acc)");
  assert.doesNotMatch(css, /\.home-row__badge/, "home.css has no text style of the open badge");
});
