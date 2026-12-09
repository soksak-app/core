// The removal confirmation of a row of the project home has the error tint at 8 percent, as the design launcher does (docs/design/settings-projects-plugins.html,
// .ln-row.conf). The web error color is the token --no, which the error display path uses.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The comments of the generated blocks are taken out, so a selector is the text of its rule alone.
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

// The mix weight is a chrome metric, so the stylesheet reads it as a custom property (docs/spec/settings.md#layout-values).
test("the removal confirmation of a row has the error tint", () => {
  const rules = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].filter(([, selector]) => selector.trim() === ".home-row-confirm").map(([, , body]) => body);
  assert.ok(rules.some((body) => body.includes("background:color-mix(in srgb, var(--no) var(--home-confirm-mix), transparent)")),
    "the confirmation row takes the error tint with the mix weight home-confirm-mix");
  assert.equal(declared["home-confirm-mix"], "8%", "the mix weight of the confirmation row is 8 percent, as the design launcher has it");
});
