// The set card of the settings page takes its padding from the declared metrics set-card-pad-y and set-card-pad-x, which hold the
// padding of the design's set row: 10 points at the top and the bottom and 12 points at the start and the end
// (docs/spec/settings.md#stored-sets-and-links).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the set card pads its box with the declared set card metrics", () => {
  // The card is the generated settingsSetCard, whose rule pads it by the two metrics (F1987-40.05).
  const rule = css.match(/(?:^|\n)\.set-set\{([^}]*)\}/)?.[1];
  assert.ok(rule, "settings.css has no rule .set-set");
  assert.match(rule, /padding:var\(--set-card-pad-y\) var\(--set-card-pad-x\)[;}]?/, "the set card does not take its padding from set-card-pad-y and set-card-pad-x");
});

test("the declared set card metrics hold the design padding of 10 points and 12 points", () => {
  assert.equal(declared.chrome["set-card-pad-y"], "10px", "set-card-pad-y is not 10px");
  assert.equal(declared.chrome["set-card-pad-x"], "12px", "set-card-pad-x is not 12px");
});
