// The card that Installed shows below its rows, which opens Browse, is a dashed box with the metrics of the design: a line on the token
// line, a radius of 10 points, 14 points above, 12 points above and below and 14 points at the start and the end, and 12 points between its
// two parts (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the browse card takes its box from the declared metrics and the dashed line token", () => {
  const rule = css.match(/(?:^|\})\s*\.set-browse-card\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-browse-card");
  assert.match(rule, /display:\s*flex\s*;/, "the card is not a flex box");
  assert.match(rule, /flex-direction:\s*row\s*;/, "the title and the button are not side by side");
  assert.match(rule, /justify-content:\s*space-between\s*;/, "the title and the button do not sit at the two ends");
  assert.match(rule, /align-items:\s*center\s*;/, "the title and the button are not centred");
  assert.match(rule, /gap:\s*var\(--set-browse-card-gap\)\s*;/, "the gap is not set-browse-card-gap");
  assert.match(rule, /margin-top:\s*var\(--set-browse-card-mt\)\s*;/, "the space above is not set-browse-card-mt");
  assert.match(rule, /padding:\s*var\(--set-browse-card-pad-y\)\s+var\(--set-browse-card-pad-x\)\s*;/, "the padding is not set-browse-card-pad-y and set-browse-card-pad-x");
  assert.match(rule, /border:\s*var\(--bw\)\s+dashed\s+var\(--line2\)\s*;/, "the border is not a dashed line of the line2 token");
  assert.match(rule, /border-radius:\s*var\(--set-browse-card-r\)\s*;/, "the radius is not set-browse-card-r");
});

test("the declared browse card metrics hold the design values", () => {
  assert.equal(declared.chrome["set-browse-card-gap"], "12px", "set-browse-card-gap is not 12px");
  assert.equal(declared.chrome["set-browse-card-mt"], "14px", "set-browse-card-mt is not 14px");
  assert.equal(declared.chrome["set-browse-card-pad-y"], "12px", "set-browse-card-pad-y is not 12px");
  assert.equal(declared.chrome["set-browse-card-pad-x"], "14px", "set-browse-card-pad-x is not 14px");
  assert.equal(declared.chrome["set-browse-card-r"], "10px", "set-browse-card-r is not 10px");
});
