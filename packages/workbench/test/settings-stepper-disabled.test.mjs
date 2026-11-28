// A disabled Stepper dims its box at the disabled opacity of an input, .set-stepper.is-disabled (docs/spec/settings.md#controls).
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

test("a disabled Stepper dims its box at the disabled input opacity", () => {
  assert.match(declarationsOf(".set-stepper--disabled"), /opacity:\s*var\(--set-input-disabled-opacity\)\s*;/);
});

test("a bound step inside a disabled Stepper takes no opacity of its own: the box's .5 is the only dimming", () => {
  assert.match(declarationsOf(".set-stepper--disabled .set-step:disabled"), /opacity:\s*var\(--set-step-in-disabled-opacity\)\s*;/);
});
