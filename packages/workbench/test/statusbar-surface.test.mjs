// The status bar fills with the token bg2, draws its top border in the token line and its text in fg3, as the design status bar does
// (docs/design/settings-projects-plugins.html, .sbar). Every theme declares bg2 and line in both modes with the design formulas.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
// The theme token values are computed by tokensOf (theme-tokens.js), which settings.js sends.
const settingsSource = readFileSync(new URL("../theme-tokens.js", import.meta.url), "utf8");
const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

// The design's hsl(h s% l%) as a 6-digit hex value, with the channel rounded to the nearest byte.
function hsl(h, s, l) {
  const sat = s / 100, light = l / 100;
  const k = (n) => (n + h / 30) % 12;
  const a = sat * Math.min(light, 1 - light);
  const f = (n) => light - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return `#${[f(0), f(8), f(4)].map((x) => Math.round(x * 255).toString(16).padStart(2, "0")).join("")}`;
}

// The hue and saturation of each theme, as the design THEMES table declares them.
const DESIGN = {
  midnight: [232, 20], nord: [216, 16], solar: [192, 58], forest: [145, 18], ember: [18, 30],
  slate: [220, 3], mist: [205, 22], grape: [285, 22], sand: [40, 22], paper: [0, 0],
};

test("the status bar fills with bg2, draws its top border in line and its text in fg3", () => {
  const rule = css.match(/\.statusbar\{([^}]*)\}/)[1];
  assert.ok(rule.includes("background:var(--bg2)"), `the status bar background is not bg2: ${rule}`);
  assert.ok(rule.includes("border-top:var(--bw) solid var(--line)"), `the status bar border is not line: ${rule}`);
  assert.ok(rule.includes("color:var(--fg3)"), `the status bar text is not fg3: ${rule}`);
});

test("the page maps the token line of each theme to its CSS variable", () => {
  assert.ok(settingsSource.includes('"--line": c.line'), "tokensOf does not map the token line to --line");
});

test("every theme declares bg2 and line in both modes with the design formulas", () => {
  for (const theme of chrome.themes) {
    const [h, s] = DESIGN[theme.name];
    assert.equal(theme.dark.bg2, hsl(h, s, 11.5), `${theme.name} dark bg2`);
    assert.equal(theme.light.bg2, hsl(h, s * 0.6, 97), `${theme.name} light bg2`);
    assert.equal(theme.dark.line, hsl(h, s, 17), `${theme.name} dark line`);
    assert.equal(theme.light.line, hsl(h, s * 0.6, 89), `${theme.name} light line`);
  }
});
