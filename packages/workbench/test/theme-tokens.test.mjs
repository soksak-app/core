// The theme tokens that the page workbench sends to every view (docs/spec/settings.md#theme-tokens): themeTokens of workbench.json is the one
// list of their names, tokensOf (theme-tokens.js) computes a value for each of them for every theme in each mode, the theme that settings.js
// sends with setTheme is computed by tokensOf. The testing host of @soksak/plugin-api takes the same names and values from view-theme.js, which
// scripts/generate-view-ui.mjs generates from these sources and check-generated-copies holds to them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { THEME_TOKENS, tokensOf } from "../theme-tokens.js";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("every theme in each mode gives a value to every theme token that workbench.json lists, and to no other name", () => {
  assert.deepEqual([...THEME_TOKENS], declaration.themeTokens);
  for (const theme of declaration.themes) {
    for (const mode of ["dark", "light"]) {
      const tokens = tokensOf({ theme, mode, radius: 10, gap: 0, font: theme.shape.font, size: 13 });
      assert.deepEqual(Object.keys(tokens), declaration.themeTokens, `${theme.name} ${mode}`);
      for (const [key, color] of Object.entries(theme[mode])) assert.equal(tokens[`--${key}`], color, `${theme.name} ${mode} --${key}`);
    }
  }
});

test("the theme that the page sends to the views is computed by tokensOf", () => {
  const source = readFileSync(new URL("../settings.js", import.meta.url), "utf8");
  const body = source.slice(source.indexOf("function themeTokens() {"), source.indexOf("\n}\n", source.indexOf("function themeTokens() {")));
  assert.match(body, /return tokensOf\(\{ theme: themeOf\(settings\.theme\), mode: effectiveMode\(\), radius: settings\.radius, gap: settings\.gap, font: settings\.font, size: settings\.size \}\);/);
  assert.match(source, /const pageTheme = \(\) => \(\{ scheme: effectiveMode\(\), tokens: themeTokens\(\) \}\);/);
});
