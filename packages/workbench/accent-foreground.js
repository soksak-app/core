// The text color on an accent (docs/spec/settings.md#controls): the chrome value acc-fg-on-light when the WCAG relative luminance of the
// accent is above the chrome number acc-fg-threshold, else acc-fg-on-dark. The shared cases of docs/spec/cases/accent-foreground.json state it, and
// AccentForeground of packages/workbench-mygo meets the same cases. The workbench has no color library, and the luminance is the
// formula of the WCAG definition, with the linear part of a channel up to 0.03928, as the settings design computes it.

import { CHROME } from "./chrome-metrics.js";

/** The luminance above which the accent takes the dark text: the chrome number acc-fg-threshold. */
const threshold = Number(CHROME["acc-fg-threshold"]);
if (!Number.isFinite(threshold)) throw new Error(`the chrome value acc-fg-threshold ${CHROME["acc-fg-threshold"]} is not a number`);

/** The linear value of one sRGB channel from 0 to 255. */
const linear = (channel) => {
  const value = channel / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};

/** The text color on the accent #rrggbb, from the look {dark, light, threshold}. */
export function accentForeground(accent, look) {
  if (!/^#[0-9a-f]{6}$/i.test(accent)) throw new Error(`accent ${accent} is not a #rrggbb color`);
  if (!look || !/^#[0-9a-f]{6}$/i.test(look.dark) || !/^#[0-9a-f]{6}$/i.test(look.light) || !Number.isFinite(look.threshold)) {
    throw new Error("the accent foreground look needs dark and light #rrggbb colors and a numeric threshold");
  }
  const [r, g, b] = [1, 3, 5].map((at) => linear(parseInt(accent.slice(at, at + 2), 16)));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > threshold ? CHROME["acc-fg-on-light"] : CHROME["acc-fg-on-dark"];
}
