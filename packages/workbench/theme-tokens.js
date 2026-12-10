// The theme tokens: the custom properties that core sets on the root of the page and sends to every document of the window, a view, a
// surface page and a modal page (docs/spec/settings.md#theme-tokens). workbench.json names them in themeTokens, the one list of their
// names; tokensOf computes their values from a theme, a mode and the shape and text settings, and the mygo workbench and the testing host
// of @soksak/plugin-api send the same names.

import declaration from "./workbench.json" with { type: "json" };
import { accentForeground } from "./accent-foreground.js";
import { CHROME } from "./chrome-metrics.js";

/** The names of the theme tokens, in the order of workbench.json. */
export const THEME_TOKENS = Object.freeze([...declaration.themeTokens]);

/** The font of id in the font list of workbench.json. Throws for an unknown id. */
function fontOf(id) {
  const found = declaration.fonts.find((font) => font.id === id);
  if (!found) throw new Error(`unknown font: ${id}`);
  return found;
}

/**
 * The value of each theme token for theme (an entry of the themes of workbench.json) in mode (dark or light), with the settings radius,
 * gap, font and size. The keys are THEME_TOKENS; a token without a value is refused by name.
 */
export function tokensOf({ theme, mode, radius, gap, font, size }) {
  const c = theme[mode];
  if (c === undefined) throw new Error(`theme ${theme.name} has no mode ${mode}`);
  // The seam: half the gap, or half the border width when the cards share one line.
  const halfGap = gap > 0 ? gap / 2 : parseFloat(theme.shape.bw) / 2;
  const values = {
    "--bg": c.bg, "--card": c.card, "--fg": c.fg, "--muted": c.muted,
    "--edge": c.edge, "--rule": c.rule, "--rail": c.rail, "--acc-fg": accentForeground(c.rail), "--focus": c.focus,
    "--no": c.no, "--fail": c.fail, "--ok": c.ok, "--warn": c.warn, "--bg4": c.bg4, "--line2": c.line2,
    "--bg0": c.bg0, "--bg1": c.bg1, "--bg2": c.bg2, "--line": c.line, "--fg2": c.fg2, "--fg3": c.fg3, "--acc-soft": c["acc-soft"], "--fg2-inv": c["fg2-inv"],
    // The member palette: a Card of a member color stands on member-<k> (F1987-6.99).
    "--member-0": c["member-0"], "--member-1": c["member-1"], "--member-2": c["member-2"], "--member-3": c["member-3"], "--member-4": c["member-4"], "--member-5": c["member-5"],
    // The shape values are kept by the settings, not by the theme: a theme sets them once when it is selected.
    "--r": `${radius}px`, "--half-gap": `${halfGap}px`,
    "--bw": theme.shape.bw,
    "--font": fontOf(font).stack, "--font-mono": fontOf("mono-system").stack,
    "--set-preview-font": fontOf(font.startsWith("mono-") ? font : "mono-system").stack,
    "--order-badge-font-stack": fontOf(CHROME["order-badge-font"]).stack, "--sidebar-head-font-stack": fontOf(CHROME["sidebar-head-font"]).stack,
    "--sidebar-section-font-stack": fontOf(CHROME["sidebar-section-font"]).stack, "--bar-tab-font-stack": fontOf(CHROME["bar-tab-font"]).stack,
    "--card-tab-font-stack": fontOf(CHROME["card-tab-font"]).stack, "--size": `${size}px`,
  };
  const tokens = {};
  for (const name of THEME_TOKENS) {
    if (typeof values[name] !== "string" || values[name] === "") throw new Error(`theme ${theme.name} ${mode} has no value of the theme token ${name}`);
    tokens[name] = values[name];
  }
  return tokens;
}

/** The theme tokens of the default settings of workbench.json: the default theme in the default mode with the shape that the theme sets. */
export function defaultTokens() {
  const { theme: name, mode } = declaration.settings.defaults;
  const theme = declaration.themes.find((item) => item.name === name);
  if (theme === undefined) throw new Error(`the default theme ${name} is not declared`);
  const { shape } = theme;
  return tokensOf({ theme, mode, radius: parseFloat(shape.r), gap: parseFloat(shape.gap), font: shape.font, size: parseFloat(shape.size) });
}
