// Checks that every theme of workbench.json takes the accent (rail) and the error (no) of the settings design: the accent is the
// design's a for dark and al for light, and the error is the design's fixed #ff6b6b for dark and #c62828 for light.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

// The dark accent a and light accent al of each theme, as the design declares them (THEMES in docs/design/settings-projects-plugins.html).
const DESIGN_ACCENT = {
  midnight: ["#7b82ff", "#4a50d0"], nord: ["#88c0d0", "#2d6b86"], solar: ["#e8742c", "#ad4d18"],
  forest: ["#d8a640", "#7f5c0e"], ember: ["#f08c42", "#a94c16"], slate: ["#c9ced6", "#3b414b"],
  mist: ["#7cc0ea", "#1f6c99"], grape: ["#da7bd3", "#8e3d88"], sand: ["#e4b24f", "#7d5a0f"],
  paper: ["#ededed", "#1a1a1a"],
};
const DESIGN_ERROR = { dark: "#ff6b6b", light: "#c62828" };

for (const theme of chrome.themes) {
  const [dark, light] = DESIGN_ACCENT[theme.name];
  test(`theme ${theme.name} takes the design accent and error in dark mode`, () => {
    assert.deepEqual({ rail: theme.dark.rail, no: theme.dark.no }, { rail: dark, no: DESIGN_ERROR.dark });
  });
  test(`theme ${theme.name} takes the design accent and error in light mode`, () => {
    assert.deepEqual({ rail: theme.light.rail, no: theme.light.no }, { rail: light, no: DESIGN_ERROR.light });
  });
}
