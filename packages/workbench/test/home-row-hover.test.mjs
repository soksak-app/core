// The row of the project home takes the hover background when it is not selected, as the design launcher does (docs/design/settings-projects-plugins.html,
// .ln-row:hover:not(.hi)). The hover background is bg4, the value of the design rule (F1290-22-10).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

// The declaration blocks whose selector names the hover of a row.
function hoverRules() {
  return [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .filter(([, selector]) => selector.includes(".home-row:hover") || selector.includes(".home-row:not([data-selected=true]):hover"))
    .map(([, selector, body]) => ({ selector: selector.trim(), body }));
}

test("an unselected row takes the chip hover background on hover", () => {
  const rule = hoverRules().find(({ body }) => body.includes("background:var(--bg4)"));
  assert.ok(rule, "home.css has a hover background of the rows that the design shows");
  // The selected row keeps acc-soft: its rule has the same weight and follows the hover rule (homeRow, F1987-34.21).
  assert.ok(css.indexOf(".home-row.home-row--selected{background:var(--acc-soft)}") > css.indexOf(rule.selector), "the selected rule follows the hover rule");
});
