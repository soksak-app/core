// The set card of the settings page takes its padding from the declared metrics set-card-pad-y and set-card-pad-x, which hold the
// padding of the design's set row: 10 points at the top and the bottom and 12 points at the start and the end
// (docs/spec/settings.md#stored-sets-and-links).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the set card pads its box with the declared set card metrics", () => {
  const rule = css.match(/(?:^|\})\s*\.set-set\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-set");
  // The rule states each side, because jsdom does not expand a shorthand of several var() values for the tests that read the computed style.
  for (const [side, metric] of [["top", "y"], ["right", "x"], ["bottom", "y"], ["left", "x"]]) {
    assert.match(rule, new RegExp(`padding-${side}:\\s*var\\(--set-card-pad-${metric}\\)\\s*;`), `the set card does not take its ${side} padding from set-card-pad-${metric}`);
  }
});

test("the declared set card metrics hold the design padding of 10 points and 12 points", () => {
  assert.equal(declared.chrome["set-card-pad-y"], "10px", "set-card-pad-y is not 10px");
  assert.equal(declared.chrome["set-card-pad-x"], "12px", "set-card-pad-x is not 12px");
});
