// The name of a theme swatch draws its default state in fg2, as the design .c-theme-n does, and the chosen swatch draws its name in fg at
// weight 600 (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The comments of the stylesheet are removed, so a comment before a selector is not read as part of it.
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of the rule whose selector list holds the exact selector. */
function ruleOf(selector) {
  const rule = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
  assert.ok(rule, `settings.css has a rule for ${selector}`);
  return rule[2].replace(/\s+/g, "");
}

test("the name of a theme swatch is fg2 and the name of the chosen swatch is fg at weight 600", () => {
  // The name inherits the color and the weight of the generated swatch settingsThemeSwatch (F1987-40.03).
  assert.ok(ruleOf("button.set-theme").includes("color:var(--fg2)"), "the name of a swatch is not fg2");
  const chosen = ruleOf('button.set-theme[aria-checked="true"]');
  assert.ok(chosen.includes("color:var(--fg)") && chosen.includes("font-weight:var(--weight-strong)"), "the name of the chosen swatch is not fg at weight-strong, 600");
});

// A ghost Button draws its label in fg2 and the hovered one in fg, as the design .c-btn.ghost and .c-btn.ghost:hover do
// (docs/spec/settings.md#controls).
test("a ghost button is fg2 and the hovered ghost button is fg", () => {
  assert.ok(ruleOf('button.set-btn[data-variant="ghost"]').includes("color:var(--fg2)"), "the ghost button is not fg2");
  assert.ok(ruleOf('button.set-btn[data-variant="ghost"]:hover:not(:disabled)').includes("color:var(--fg)"), "the hovered ghost button is not fg");
});
