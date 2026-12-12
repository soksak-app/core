// The chrome metrics: every length, ratio and duration that the stylesheets of the workbench read. workbench.json declares them, and the
// page sets them as custom properties of the document root, so a stylesheet holds no literal of its own (docs/spec/settings.md#values).

import declaration from "./workbench.json" with { type: "json" };
import { scaleProperties } from "./scale.js";

/** The chrome metrics of workbench.json: a custom property name without the leading dashes and its CSS value. */
export const CHROME = declaration.chrome;

/** The card border widths of every declared theme, in points, so a minimum that holds for every theme takes the widest of them. */
export const THEME_BORDER_WIDTHS = declaration.themes.map((theme) => parseFloat(theme.shape.bw));

/** The rule of background.js, which runs in every web document and reads no module, so a test holds that script to this value. */
export const backgroundBlurRule = `:root { filter: blur(${CHROME["scrim-blur"]}) !important }`;

/** The script background.js as it is staged: the chrome metric scrim-blur as the constant SCRIM_BLUR, which the script reads. */
export const backgroundScript = (source) => `const SCRIM_BLUR = ${JSON.stringify(CHROME["scrim-blur"])};\n${source}`;

/** The sizes of the grip of a divider, for the stylesheet of the plane. */
export const gripMetrics = () => ({ gripThickness: parseFloat(CHROME["sp-grip-thickness"]), gripLength: parseFloat(CHROME["sp-grip-length"]) });

/** Sets every chrome metric and every step of the scale on root as the custom property --<name>, and every named stroke of iconStrokes as
 * --icon-stroke-<name>, which the rule of a place that draws an icon reads (F1987-6.9). */
export function installChromeMetrics(root) {
  for (const [name, value] of Object.entries(CHROME)) root.style.setProperty(`--${name}`, value);
  for (const [name, value] of Object.entries(declaration.iconStrokes)) root.style.setProperty(`--icon-stroke-${name}`, value);
  // The steps of the scale, which the generated rules of the components read (docs/spec/host-parity.md#the-scale).
  for (const [name, value] of Object.entries(scaleProperties())) root.style.setProperty(`--${name}`, value);
}

/**
 * The box of the focus mark around slot in the coordinates of host, outside the slot on every side by the chrome metric focus-mark-t:
 * the CSS lengths left, top, width and height. hostRect and slotRect are the rectangles of the host and of the slot.
 */
export function focusMarkBox(hostRect, slotRect) {
  const out = parseFloat(CHROME["focus-mark-t"]);
  return {
    left: `${slotRect.left - hostRect.left - out}px`,
    top: `${slotRect.top - hostRect.top - out}px`,
    width: `${slotRect.width + out * 2}px`,
    height: `${slotRect.height + out * 2}px`,
  };
}

/**
 * Places mark around slot in the coordinates of host, outside the slot on every side by the chrome metric focus-mark-t. The stroke of the
 * mark is that metric thick (app.css), so the stroke lies outside the slot and does not cover the surface drawn in it.
 */
export function placeFocusMark(mark, host, slot) {
  Object.assign(mark.style, focusMarkBox(host.getBoundingClientRect(), slot.getBoundingClientRect()));
}
