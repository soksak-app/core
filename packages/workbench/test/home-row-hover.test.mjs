// The row of the project home takes the hover background when it is not selected, as the design launcher does (settings-36 11,
// .ln-row:hover:not(.hi)). The hover background is the hover token of the chips, because the theme has no row-level token.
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
  const rule = hoverRules().find(({ body }) => body.includes("background:var(--chip-hover)"));
  assert.ok(rule, "home.css has a hover background of the rows that the design shows");
  assert.ok(rule.selector.includes(":not([data-selected=true])"), `the hover background skips the selected row: ${rule.selector}`);
});
