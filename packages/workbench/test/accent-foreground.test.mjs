// The shared cases of the text color on an accent (docs/spec/cases/accent-foreground.json, docs/spec/settings.md#controls).
// AccentForeground of packages/workbench-mygo runs the same file, so a case is one statement that both workbenches meet.
// The two text colors and the luminance threshold are the declared chrome values acc-fg-dark, acc-fg-light and acc-fg-threshold.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { accentForeground } from "../accent-foreground.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/accent-foreground.json", import.meta.url), "utf8")).cases;
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const look = { dark: declared["acc-fg-dark"], light: declared["acc-fg-light"], threshold: Number(declared["acc-fg-threshold"]) };

for (const kase of cases) {
  test(`accent foreground: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(accentForeground(kase.accent, look), kase.returns);
  });
}

test("the text colors and the threshold are the look passed in, not literals of the module", () => {
  const other = { dark: "#000000", light: "#eeeeee", threshold: 0.4 };
  assert.equal(accentForeground("#ffffff", other), "#000000", "a white accent does not take the dark color of the look");
  assert.equal(accentForeground("#000000", other), "#eeeeee", "a black accent does not take the light color of the look");
});
