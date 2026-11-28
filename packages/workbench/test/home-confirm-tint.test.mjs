// The removal confirmation of a row of the project home has the error tint at 8 percent, as the design launcher does (settings-36 11,
// .ln-row.conf). The web error color is the token --no, which the error display path uses.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

test("the removal confirmation of a row has the error tint", () => {
  const rules = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].filter(([, selector]) => selector.includes(".home-row[data-confirm]")).map(([, , body]) => body);
  assert.ok(rules.some((body) => body.includes("background:color-mix(in srgb,var(--no) 8%,transparent)")), "the confirmation row takes the error tint at 8 percent");
});
