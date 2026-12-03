// Checks every key of the midnight theme in both modes against the settings design (docs/design/settings-projects-plugins.html, lines 585 to 593): each key
// takes the design token it plays, computed from the theme hue 232 and the saturation 20 with the design's H(lightness, saturation).
// The mapping is docs/spec/settings.md#theme: bg takes bg3, card takes bg2, edge takes line2, rule takes line, muted takes fg3,
// fg takes fg, rail takes the accent, no takes the design's --err, and the keys bg0, bg2, bg1, bg4, fg2, fg3, line2 and acc-soft take
// their design tokens. focus and fail have no design token and are not checked here.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

// The design's hsl(h s% l%) as a 6-digit hex value, with the channel rounded to the nearest byte.
function hsl(h, s, l) {
  const sat = s / 100, light = l / 100;
  const k = (n) => (n + h / 30) % 12;
  const a = sat * Math.min(light, 1 - light);
  const f = (n) => light - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return `#${[f(0), f(8), f(4)].map((x) => Math.round(x * 255).toString(16).padStart(2, "0")).join("")}`;
}

const midnight = chrome.themes.find((theme) => theme.name === "midnight");
const h = 232, s = 20;

const DARK = {
  bg: hsl(h, s, 7), card: hsl(h, s, 11.5), fg: hsl(h, 8, 93), muted: hsl(h, 6, 56), edge: hsl(h, s, 25), rule: hsl(h, s, 17),
  rail: "#7b82ff", no: "#ff6b6b", ok: "#4cc38a", warn: "#f0a33a",
  bg0: hsl(h, s * 0.8, 5), bg1: hsl(h, s, 9), bg2: hsl(h, s, 11.5), bg4: hsl(h, s, 16), line2: hsl(h, s, 25),
  fg2: hsl(h, 8, 71), fg3: hsl(h, 6, 56), "acc-soft": "#7b82ff2b",
};
const LIGHT = {
  bg: "#ffffff", card: hsl(h, s * 0.6, 97), fg: hsl(h, 15, 12), muted: hsl(h, 8, 42), edge: hsl(h, s * 0.5, 79),
  rule: hsl(h, s * 0.6, 89), rail: "#4a50d0", no: "#c62828", ok: "#17784c", warn: "#9e5000",
  bg0: hsl(h, s * 0.6, 88), bg1: hsl(h, s * 0.5, 99.5), bg2: hsl(h, s * 0.6, 97), bg4: hsl(h, s * 0.7, 93), line2: hsl(h, s * 0.5, 79),
  fg2: hsl(h, 10, 32), fg3: hsl(h, 8, 42), "acc-soft": "#4a50d02b",
};

// The values of the checked keys of a theme in a mode.
function keysOf(theme, expected, mode) {
  return Object.fromEntries(Object.keys(expected).map((key) => [key, theme[mode][key]]));
}

test("every checked key of midnight in dark mode takes its design value", () => {
  assert.deepEqual(keysOf(midnight, DARK, "dark"), DARK);
});

test("every checked key of midnight in light mode takes its design value", () => {
  assert.deepEqual(keysOf(midnight, LIGHT, "light"), LIGHT);
});

// The same mapping for the other nine themes, with the hue and the saturation of each theme in the design THEMES table.
const THEMES = {
  nord: [216, 16, "#88c0d0", "#2d6b86"], solar: [192, 58, "#e8742c", "#ad4d18"], forest: [145, 18, "#d8a640", "#7f5c0e"],
  ember: [18, 30, "#f08c42", "#a94c16"], slate: [220, 3, "#c9ced6", "#3b414b"], mist: [205, 22, "#7cc0ea", "#1f6c99"],
  grape: [285, 22, "#da7bd3", "#8e3d88"], sand: [40, 22, "#e4b24f", "#7d5a0f"], paper: [0, 0, "#ededed", "#1a1a1a"],
};
for (const [name, [th, ts, accentDark, accentLight]] of Object.entries(THEMES)) {
  const theme = chrome.themes.find((item) => item.name === name);
  test(`every checked key of ${name} takes its design value in both modes`, () => {
    const dark = { bg: hsl(th, ts, 7), card: hsl(th, ts, 11.5), fg: hsl(th, 8, 93), muted: hsl(th, 6, 56), edge: hsl(th, ts, 25), rule: hsl(th, ts, 17),
      rail: accentDark, no: "#ff6b6b", ok: "#4cc38a", warn: "#f0a33a", bg0: hsl(th, ts * 0.8, 5), bg1: hsl(th, ts, 9), bg2: hsl(th, ts, 11.5),
      bg4: hsl(th, ts, 16), line2: hsl(th, ts, 25), fg2: hsl(th, 8, 71), fg3: hsl(th, 6, 56), "acc-soft": `${accentDark}2b` };
    const light = { bg: "#ffffff", card: hsl(th, ts * 0.6, 97), fg: hsl(th, 15, 12), muted: hsl(th, 8, 42), edge: hsl(th, ts * 0.5, 79),
      rule: hsl(th, ts * 0.6, 89), rail: accentLight, no: "#c62828", ok: "#17784c", warn: "#9e5000", bg0: hsl(th, ts * 0.6, 88),
      bg1: hsl(th, ts * 0.5, 99.5), bg2: hsl(th, ts * 0.6, 97), bg4: hsl(th, ts * 0.7, 93), line2: hsl(th, ts * 0.5, 79), fg2: hsl(th, 10, 32),
      fg3: hsl(th, 8, 42), "acc-soft": `${accentLight}2b` };
    assert.deepEqual(keysOf(theme, dark, "dark"), dark);
    assert.deepEqual(keysOf(theme, light, "light"), light);
  });
}
