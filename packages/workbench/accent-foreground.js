// The text color on an accent (docs/spec/settings.md#controls): #111111 when the WCAG relative luminance of the accent is above 0.4,
// else #ffffff. The shared cases of docs/spec/cases/accent-foreground.json state it, and AccentForeground of packages/workbench-mygo
// meets the same cases. The workbench has no color library, and the luminance is the formula of the WCAG definition, with the
// linear part of a channel up to 0.03928, as the settings design computes it.

/** The linear value of one sRGB channel from 0 to 255. */
const linear = (channel) => {
  const value = channel / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};

/** The text color on the accent #rrggbb. */
export function accentForeground(accent) {
  if (!/^#[0-9a-f]{6}$/i.test(accent)) throw new Error(`accent ${accent} is not a #rrggbb color`);
  const [r, g, b] = [1, 3, 5].map((at) => linear(parseInt(accent.slice(at, at + 2), 16)));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4 ? "#111111" : "#ffffff";
}
