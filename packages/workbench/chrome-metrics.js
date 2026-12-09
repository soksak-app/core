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

/**
 * The rules of a row in a narrow box (docs/spec/settings.md#rows): a box below set-row-narrow-w keeps the label at its own width up to
 * set-row-label-max of the row and lets the value follow it and fill the rest, and a box below set-row-stack-w sets the label above its
 * value and the Button of a Choice under its text. A container query reads no custom property, so the widths of the conditions come from the chrome metrics here; the page installs
 * the rules beside settings.css (installRowWidthRules), and the view component kit carries them in its stylesheet.
 */
export const ROW_WIDTH_RULES = `@container (width < ${CHROME["set-row-narrow-w"]}) {
  .set-row {
    display: flex;
    align-items: center;
    column-gap: var(--u-6);
    min-height: 0;
  }

  .set-box > .set-row {
    padding-top: var(--u-2);
    padding-right: var(--u-6);
    padding-bottom: var(--u-2);
    padding-left: var(--u-6);
    column-gap: var(--u-6);
  }

  .set-box > .set-row-branch {
    padding: var(--u-2) var(--u-6) var(--u-2) var(--set-row-sub-pad);
  }

  .set-row__label {
    flex: none;
    max-width: ${CHROME["set-row-label-max"]};
  }

  .set-row__control {
    flex: 1 1 0;
    justify-content: flex-start;
    max-width: none;
    min-height: var(--field-h);
  }

  .set-row__control > .set-path--elide,
  .set-row__control > .set-caption {
    flex: 0 1 auto;
    min-width: 0;
  }

  .set-row--wide {
    flex-direction: column;
    align-items: stretch;
    row-gap: var(--u-2);
  }

  .set-row--wide > .set-row__label {
    max-width: none;
  }

  .set-box > .set-choice {
    padding-top: var(--u-2);
    padding-right: var(--u-6);
    padding-bottom: var(--u-2);
    padding-left: var(--u-6);
    column-gap: var(--u-6);
    min-height: 0;
  }
}

@container (width < ${CHROME["set-row-stack-w"]}) {
  .set-row {
    flex-direction: column;
    align-items: stretch;
    row-gap: var(--u-2);
  }

  .set-box > .set-row {
    padding-top: var(--u-4);
    padding-bottom: var(--u-4);
  }

  .set-row__label {
    max-width: none;
  }

  .set-row__control {
    flex: none;
    min-height: 0;
  }

  .set-choice {
    flex-direction: column;
    align-items: flex-start;
    row-gap: var(--u-4);
  }

  .set-box > .set-choice {
    padding-top: var(--u-4);
    padding-bottom: var(--u-4);
  }

  .set-choice__body {
    flex: none;
    align-self: stretch;
  }
}
`;

/**
 * Adopts ROW_WIDTH_RULES in doc as a constructed stylesheet. The adopted stylesheets of a document follow its style sheets in the cascade,
 * so the rules of a narrow row follow the rules of settings.css.
 */
export function installRowWidthRules(doc) {
  const sheet = new doc.defaultView.CSSStyleSheet();
  sheet.replaceSync(ROW_WIDTH_RULES);
  doc.adoptedStyleSheets = [...doc.adoptedStyleSheets, sheet];
}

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
