// A disabled Stepper dims its box at .5, .c-stepper.is-disabled of the design, and a step at its bound at .35, .c-step:disabled, which
// draws inside the dimmed box too (docs/design/settings-projects-plugins.html:228-231, docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

/** The declarations of the rule whose selector is exactly selector. */
function declarationsOf(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(?:^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`));
  assert.ok(match, `no rule for ${selector}`);
  return match[1];
}

test("a disabled Stepper dims its box at the alpha step alpha-5", () => {
  assert.match(declarationsOf('.set-stepper[aria-disabled="true"]'), /opacity:var\(--alpha-5\)/);
});

test("a bound step dims at the alpha step alpha-7, .35 of the design, in a disabled box too", () => {
  assert.match(declarationsOf("button.set-step:disabled"), /opacity:var\(--alpha-7\)/);
});
