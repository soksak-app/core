// Checks that every theme of workbench.json declares the tokens bg1, fg2, fg3 and acc-soft in both modes, with the values
// the settings design derives from the theme hue (h), saturation (s) and accent (a for dark, al for light).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
// The theme token values are computed by tokensOf (theme-tokens.js), which settings.js sends.
const settingsSource = readFileSync(new URL("../theme-tokens.js", import.meta.url), "utf8");

// The design's hsl(h s% l%) as a 6-digit hex value, with the channel rounded to the nearest byte.
function hsl(h, s, l) {
  const sat = s / 100, light = l / 100;
  const k = (n) => (n + h / 30) % 12;
  const a = sat * Math.min(light, 1 - light);
  const f = (n) => light - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return `#${[f(0), f(8), f(4)].map((x) => Math.round(x * 255).toString(16).padStart(2, "0")).join("")}`;
}

// The hue, saturation, dark accent and light accent of each theme, as the design declares them (THEMES).
const DESIGN = {
  midnight: [232, 20, "#7b82ff", "#4a50d0"], nord: [216, 16, "#88c0d0", "#2d6b86"],
  solar: [192, 58, "#e8742c", "#ad4d18"], forest: [145, 18, "#d8a640", "#7f5c0e"],
  ember: [18, 30, "#f08c42", "#a94c16"], slate: [220, 3, "#c9ced6", "#3b414b"],
  mist: [205, 22, "#7cc0ea", "#1f6c99"], grape: [285, 22, "#da7bd3", "#8e3d88"],
  sand: [40, 22, "#e4b24f", "#7d5a0f"], paper: [0, 0, "#ededed", "#1a1a1a"],
};

// The design's color-mix(acc 17%, transparent) as an 8-digit hex value: the alpha byte is round(0.17 * 255).
const alphaHex = (accent) => `${accent}${Math.round(0.17 * 255).toString(16).padStart(2, "0")}`;

for (const theme of chrome.themes) {
  const [h, s, dark, light] = DESIGN[theme.name];
  test(`theme ${theme.name} declares the design tokens in dark mode`, () => {
    assert.deepEqual(
      { bg1: theme.dark.bg1, fg2: theme.dark.fg2, fg3: theme.dark.fg3, "acc-soft": theme.dark["acc-soft"] },
      { bg1: hsl(h, s, 9), fg2: hsl(h, 8, 71), fg3: hsl(h, 6, 56), "acc-soft": alphaHex(dark) },
    );
  });
  test(`theme ${theme.name} declares the design tokens in light mode`, () => {
    assert.deepEqual(
      { bg1: theme.light.bg1, fg2: theme.light.fg2, fg3: theme.light.fg3, "acc-soft": theme.light["acc-soft"] },
      { bg1: hsl(h, s * 0.5, 99.5), fg2: hsl(h, 10, 32), fg3: hsl(h, 8, 42), "acc-soft": alphaHex(light) },
    );
  });
}

test("the settings theme variables carry the four tokens", () => {
  for (const name of ["--bg1", "--fg2", "--fg3", "--acc-soft"]) {
    assert.ok(settingsSource.includes(`"${name}":`), `tokensOf of theme-tokens.js does not map ${name}`);
  }
});
