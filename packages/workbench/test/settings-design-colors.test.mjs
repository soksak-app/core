// Every rule of settings.css takes the colors of the settings design (docs/design/settings-projects-plugins.html) through one mapping,
// which the comment at the head of settings.css states: a design color that a key of the theme takes is that key (bg3 bg, bg2 card,
// line rule, line2 edge, fg3 muted, acc rail, err no, docs/spec/settings.md#theme), and the design colors that no key takes (bg0, bg1,
// bg4, fg2, acc-soft) are the theme tokens of their own names. The table RULES pairs every rule of settings.css that sets a color with the
// object of the design that it draws, and each pair compares the colors of the rule with the colors of that object through the mapping.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const source = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
const designFile = readFileSync(new URL("../../../docs/design/settings-projects-plugins.html", import.meta.url), "utf8");
const design = designFile.slice(designFile.indexOf("<style>"), designFile.indexOf("</style>")).replace(/\/\*[\s\S]*?\*\//g, "");
const workbench = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const app = readFileSync(new URL("../app.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The design color names and the theme token that each one is (docs/spec/settings.md#theme); --t is the tone of .c-badge. */
const MAPPING = Object.freeze({
  bg3: "bg", bg2: "card", line: "rule", line2: "edge", fg3: "muted", acc: "rail", err: "no",
  bg0: "bg0", bg1: "bg1", bg4: "bg4", fg: "fg", fg2: "fg2", "acc-soft": "acc-soft", "acc-fg": "acc-fg", ok: "ok", warn: "warn",
  t: "tone", dot: "dot",
});

// The color custom properties of the workbench: the color tokens of the theme (themeTokens of workbench.json without the shape, font and
// size tokens), the color values of app.css, the badge tone, the swatch dot, and the letter color of a Mark.
const OURS = new Set([
  ...workbench.themeTokens.map((name) => name.slice(2)).filter((name) => !/^(r|half-gap|bw|size)$|font/.test(name)),
  ...[...app.matchAll(/--([a-z0-9-]+):[^;{}]*(?:color-mix|#[0-9a-f]{3}|rgb\(|hsl\()/gi)].map((match) => match[1]),
  "tone", "dot", "mark-fg",
]);

/** The color properties, each with the channel that it sets. */
function channelOf(property) {
  if (property === "--t" || property === "--tone") return "--tone";
  if (/^background(-color|-image)?$/.test(property)) return "background";
  const side = property.match(/^border(-top|-right|-bottom|-left)?(-color)?$/);
  if (side) return `border${side[1] ?? ""}`;
  if (/^outline(-color)?$/.test(property)) return "outline";
  if (["color", "box-shadow", "fill", "stroke", "text-decoration-color"].includes(property)) return property;
  return null;
}

/** The colors that a value names, in order: the color tokens, currentColor, black and hex values; none, transparent, inherit and 0 name none. */
function colorsOf(value, side) {
  const found = [];
  for (const match of value.matchAll(/var\(--([a-z0-9-]+)|currentColor|rgba?\(\s*0[\s,]+0[\s,]+0\b|#[0-9a-f]{3,8}\b/gi)) {
    if (match[1] !== undefined) {
      if (side === "design" && match[1] in MAPPING) found.push(MAPPING[match[1]]);
      if (side === "ours" && OURS.has(match[1])) found.push(match[1]);
    } else if (match[0].startsWith("#")) found.push(match[0].toLowerCase());
    else found.push(match[0].startsWith("rgb") ? "black" : "currentColor");
  }
  return found;
}

/** The declarations of every rule of a stylesheet, by its whole selector list, with the space around a combinator removed. */
function rulesOf(text) {
  const rules = new Map();
  for (const rule of text.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selector = rule[1].trim().replace(/\s*([>+~])\s*/g, "$1").replace(/\s+/g, " ");
    const declarations = rule[2].split(";").map((line) => line.trim()).filter(Boolean).map((line) => {
      const at = line.indexOf(":");
      return [line.slice(0, at).trim(), line.slice(at + 1).trim()];
    });
    rules.set(selector, [...(rules.get(selector) ?? []), ...declarations]);
  }
  return rules;
}

/** The colors of each channel that the declarations set; a later declaration of a channel replaces it, and a background image adds to it. */
function channelsOf(declarations, side) {
  const channels = new Map();
  for (const [property, value] of declarations) {
    const channel = channelOf(property);
    if (channel === null) continue;
    const colors = colorsOf(value, side);
    channels.set(channel, property === "background-image" ? [...(channels.get(channel) ?? []), ...colors] : colors);
  }
  return channels;
}

const OUR_RULES = rulesOf(css);
const DESIGN_RULES = new Map();
for (const [list, declarations] of rulesOf(design)) {
  for (const one of list.split(",").map((part) => part.trim())) DESIGN_RULES.set(one, [...(DESIGN_RULES.get(one) ?? []), ...declarations]);
}

/** The design draws a glyph with ico() (docs/design/settings-projects-plugins.html line 561): an svg with fill none and stroke currentColor. */
const ICO = [["fill", "none"], ["stroke", "currentColor"]];

/**
 * Every rule of settings.css that sets a color: its selector list, the design object that it draws (design, one selector or the selectors
 * whose rules the object takes in order; each, the objects of the parts of its selector list in order), the channels compared when the
 * object sets more than the rule draws (only), and inherit when the object takes its text color from body{color:var(--fg)}. A rule with no
 * object in the design has none, and why states the reason.
 */
const RULES = [
  { css: ".settings-tab", design: ["body", ".win"], only: ["background", "color"] },
  { css: ".set-menu", design: ".c-nav" },
  { css: ".set-menu__label", design: ".c-nav-h" },
  // The menu item is the generated part settingsMenuItem, whose focus is the one focus of a part, compared by its line as the link; the
  // shown item draws no hover, as the design draws .c-nav-i.on after .c-nav-i:hover.
  { css: "button.set-menu-item", design: ".c-nav-i" },
  { css: 'button.set-menu-item[data-on="true"]', design: ".c-nav-i.on" },
  { css: 'button.set-menu-item:hover:not([data-on="true"])', design: ".c-nav-i:hover" },
  { css: "button.set-menu-item:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  { css: ".set-head", design: ".c-head" },
  { css: ".set-link", design: ".vs-link" },
  // The link is a generated part, whose focus is the one focus of a part (docs/spec/cases/part-focus.json): the line of the link of the
  // design and the ring of a field of the design (.c-input:focus), so the line is compared with the link.
  { css: ".set-link:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  // The toggle of a tab overlay is the generated part controlsOverlayToggle (docs/spec/components/controls.json), which the design draws nowhere.
  { css: "button.set-overlay-toggle", why: "the design draws no toggle of a tab overlay; it is filled bg and framed edge, as the button of the workbench (docs/spec/plugins.md#tab-overlays)" },
  { css: "button.set-overlay-toggle:hover", why: "the design draws no toggle of a tab overlay; its hover draws the border rail (docs/spec/plugins.md#tab-overlays)" },
  { css: 'button.set-overlay-toggle[aria-pressed="true"]', why: "the design draws no toggle of a tab overlay; the shown state fills rail mixed into bg at mix-3 with the border rail (docs/spec/plugins.md#tab-overlays)" },
  { css: "button.set-overlay-toggle:focus-visible", why: "the focus of the toggle is the one focus of a part (docs/spec/cases/part-focus.json)" },
  // The back link is the generated part settingsBackLink, whose focus is the one focus of a part, compared by its line as the link.
  { css: "button.set-back", design: ".vs-link" },
  { css: "button.set-back:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  { css: ".set-head__desc", design: ".c-head p" },
  { css: ".set-caption", design: ".c-desc" },
  { css: ".set-head__title", why: "the design .c-head h2 sets no color and takes fg, the text color of the window; settingsPageTitle of the spec states fg" },
  { css: ".set-row__desc", design: ".c-desc" },
  { css: ".set-group__name", design: ".c-grp-t" },
  { css: ".set-group__desc", design: ".c-grp-d" },
  { css: ".set-group__note", design: ".c-grp-d" },
  // The fold head is the generated part settingsFold, whose focus is the one focus of a part, compared by its line as the link.
  { css: "button.set-fold", why: "the design draws no fold of a section; the head keeps the title color of .c-grp-t (docs/spec/settings.md#controls)" },
  { css: "button.set-fold:hover", why: "the design draws no fold of a section; its hover fill is the hover fill of the design's borderless buttons" },
  { css: "button.set-fold>svg", why: "the design draws no fold of a section; its chevron is the muted chevron of .c-select .ico" },
  { css: "button.set-fold:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  { css: ".set-fold__summary", why: "the design draws no fold of a section; its summary is the muted text of .c-desc" },
  { css: ".set-box", design: ".c-card" },
  // The box draws the line between two of its rows, the border-top of the design's .c-row (controlsBox between).
  { css: ".set-box>*+*", design: ".c-row", only: ["border-top"] },
  { css: ".set-row-branch::before", design: ".c-row.sub::before" },
  { css: ".set-choice", design: ".c-row" },
  { css: ".set-choice__text", design: ".c-lab", inherit: true },
  { css: ".set-row__name", design: ".c-lab", inherit: true },
  { css: ".set-set", design: ".set-row" },
  // A run of other rows of the Sets page stands in one card of the rail line, the design's .set-edit, with a rule between two rows
  // (settingsSetRowsCard).
  { css: ".set-set-rows", design: ".set-edit", only: ["border", "background"] },
  { css: ".set-set-rows>*+*", design: ".c-row", only: ["border-top"] },
  { css: ".set-set.set-set--on", design: ".set-row.on" },
  { css: ".set-set__title", why: "the name of a set in fg, the text color of the design body that .set-n inherits" },
  { css: ".set-edit", design: ".set-edit" },
  { css: ".set-account__name", why: "the identifier of an account in fg, the text color of the .acct-row of the design" },
  { css: ".set-account__kind", why: "the kind value of an account in muted (the design fg3), the .c-desc color that the design gives the CLI of an account" },
  { css: ".lab", why: "the name of a line of the set editor in fg, the text color of the design body that .lab inherits" },
  { css: "button.set-button--name", design: ".bl-n", inherit: true },
  { css: "button.set-button--name:focus-visible", why: "the focus ring of every generated button of the settings tab, which the design leaves to the browser" },
  { css: ".set-browse-card__box", design: ".pl-browse" },
  { css: ".set-browse-card__title", design: ".pl-browse b", inherit: true },
  { css: ".set-plugin-list>*+*", design: ".c-row", only: ["border-top"] },
  { css: ".set-plugin-meta", design: ".pl-meta" },
  { css: ".set-plugin-about", design: ".c-desc" },
  { css: ".set-browse-hide__text", design: ".bl-tg", only: ["color"] },
  { css: ".set-plugin-row__operation", design: ".c-desc" },
  { css: ".set-need__name", design: ".pl-v" },
  { css: ".set-preview", design: ".c-pv" },
  { css: ".set-preview__card", design: ".card" },
  { css: ".set-preview__head", design: ".card-h" },
  { css: ".set-preview__name", design: ".card-h", only: ["color"] },
  { css: ".set-preview__span", design: ".card-b" },
  { css: '.set-preview__span[data-tone="bold"]', design: ".card-b b" },
  { css: '.set-preview__span[data-tone="accent"]', design: ".card-b em" },
  { css: ".set-preview__body", design: ".card-b" },
  { css: ".set-foot", design: ".c-foot" },
  { css: ".set-foot__ok", design: ".c-foot .ico" },
  { css: ".set-foot__saved", design: ".c-foot", only: ["color"] },
  // toastUndo of the spec draws the box of the toast, and toastUndoText its text in the text color of .c-toast (F1987-9.22).
  { css: ".set-toast", design: ".c-toast", only: ["background", "border"] },
  { css: ".set-toast__text", design: ".c-toast", only: ["color"] },
  { css: ".set-dot", design: ".c-dot" },
  { css: ".set-count", design: ".c-desc" },
  { css: ".set-value", why: "the design draws no read-only value of a setting row; the Value is the text color of docs/spec/settings.md#controls" },
  { css: ".set-path", design: ".ln-path" },
  { css: ".set-head__folder", design: ".ln-path" },
  { css: ".set-search__crumb", design: ".c-crumb" },
  { css: ".set-surface", design: "body", only: ["color"] },
  { css: ".set-icon:not([stroke-width])", attrs: ICO },
  // The focus of a segment is the item state focus of controlsSegmented (F1987-55.02), the same ring of the design.
  { css: ".set-segmented__b:focus-visible", design: ":focus-visible" },
  // The button is the generated part controlsButton (docs/spec/components/controls.json), whose focus is the one focus of a part,
  // compared by its line as the link.
  { css: "button.set-btn", design: ".c-btn" },
  { css: "button.set-btn:hover:not(:disabled)", design: ".c-btn:hover:not(:disabled)" },
  { css: 'button.set-btn[data-variant="primary"]', design: ".c-btn.primary" },
  { css: 'button.set-btn[data-variant="primary"]:hover:not(:disabled)', design: ".c-btn.primary:hover:not(:disabled)" },
  { css: 'button.set-btn[data-variant="ghost"]', design: ".c-btn.ghost" },
  { css: 'button.set-btn[data-variant="ghost"]:hover:not(:disabled)', design: ".c-btn.ghost:hover:not(:disabled)" },
  { css: 'button.set-btn[data-variant="danger"]', design: ".c-btn.danger" },
  { css: 'button.set-btn[data-variant="danger"]:hover:not(:disabled)', design: ".c-btn.danger:hover:not(:disabled)" },
  { css: "button.set-btn.set-btn--selected", why: "the design draws no selected button; the selected state lays fg at alpha-2 over the box (docs/spec/components/controls.json controlsButton)" },
  { css: "button.set-btn:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  // The switch is the generated part controlsToggle, whose knob is the ::after of the design.
  { css: "button.set-toggle", design: ".c-toggle" },
  { css: ".set-toggle__knob", design: ".c-toggle::after" },
  { css: 'button.set-toggle[aria-checked="true"]', design: ".c-toggle[aria-checked=true]" },
  { css: 'button.set-toggle[aria-checked="true"] .set-toggle__knob', design: ".c-toggle[aria-checked=true]::after" },
  { css: "button.set-toggle:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  { css: ".set-segmented", design: ".c-seg" },
  { css: ".set-segmented__b", design: ".c-seg-b" },
  { css: ".set-segmented__b:hover:not(:disabled)", design: ".c-seg-b:hover:not(:disabled)" },
  { css: '.set-segmented__b[aria-checked="true"]', design: ".c-seg-b.on" },
  // The applied mark is the generated part controlsAppliedMark, the warn badge of the project value (docs/spec/settings.md#scope-of-a-control).
  { css: "button.set-applied", why: "the design draws the applied mark as .c-badge.t-warn; the generated controlsAppliedMark writes the warn tone at set-badge-mix over transparent and warn as its color" },
  { css: "button.set-applied:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  // The badge is the generated part controlsBadge, whose rule of each tone resolves the --tone of the design.
  { css: ".set-badge", why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  { css: '.set-badge[data-tone="ok"]', why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  { css: '.set-badge[data-tone="acc"]', why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  { css: '.set-badge[data-tone="warn"]', why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  { css: '.set-badge[data-tone="err"]', why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  { css: '.set-badge[data-tone="neutral"]', why: "the generated controlsBadge (docs/spec/components/controls.json) writes the tone of .c-badge and .t-{tone} of the design for each value: the tone at set-badge-mix over transparent and the tone as its color" },
  // The chip and its remove button are the generated parts controlsChip and controlsChipRemove (docs/spec/components/controls.json),
  // whose focus is the one focus of a part, compared by its line as the link.
  { css: ".set-chip", design: ".c-chip", inherit: true },
  { css: "button.set-chip__x", design: ".c-chip-x" },
  { css: "button.set-chip__x:hover", design: ".c-chip-x:hover" },
  { css: "button.set-chip__x:focus-visible", design: ".vs-link:focus-visible", only: ["outline"] },
  { css: ".set-chip.set-chip--missing", design: ".c-chip.miss" },
  { css: ".set-chip__text", why: "the text of a chip in fg, the text color that .c-chip of the design takes from the window; controlsChipText of the spec states fg" },
  { css: ".set-input", design: ".c-input" },
  { css: ".set-input::placeholder", design: ".c-input::placeholder" },
  // The field is the generated part controlsTextInput (docs/spec/components/controls.json): its hover holds while no focus and no invalid
  // mark draws its own border, as the design draws the focus and the invalid border over the hover.
  { css: ".set-input:hover:not(:focus):not(.set-input--invalid):not(:disabled)", design: ".c-input:hover:not(:disabled)" },
  { css: ".set-input:focus", design: ".c-input:focus" },
  { css: ".set-input.set-input--invalid", design: ".c-input.invalid" },
  { css: ".set-input.set-input--invalid:focus", design: ".c-input.invalid:focus" },
  // The help line is the generated controlsHelpIcon and controlsHelpText, each in the color of the help of the design.
  { css: ".set-help__icon", design: ".c-help.err" },
  { css: '.set-help__icon[data-tone="warn"]', design: ".c-help.warn" },
  { css: ".set-help__text", design: ".c-help.err" },
  { css: ".set-help__text--warn", design: ".c-help.warn" },
  { css: ".set-plugin-warn__mark", design: ".c-help.warn" },
  { css: ".set-plugin-warn__text", design: ".c-help.warn" },
  { css: ".set-select", design: ".c-select", inherit: true },
  { css: ".set-select>svg", design: ".c-select .ico" },
  { css: ".set-select:hover:not(:disabled)", design: ".c-select:hover:not(:disabled)" },
  { css: '.set-select[aria-expanded="true"]', design: ".c-select[aria-expanded=true]" },
  { css: ".set-select:focus-visible", why: "the focus of the select is the one focus of a part (docs/spec/cases/part-focus.json)" },
  { css: ".set-pop", design: ".c-pop" },
  { css: ".set-opt", design: ".c-opt" },
  { css: ".set-opt--hi", design: ".c-opt.hi" },
  { css: ".set-opt__check", design: ".c-opt-check" },
  { css: ".set-opt__hint", design: ".c-opt-hint" },
  { css: "input.set-range", design: ".c-range" },
  { css: "input.set-range::-webkit-slider-thumb", design: ".c-range::-webkit-slider-thumb" },
  { css: "input.set-range:focus-visible", why: "the focus of the slider is the one focus of a part (docs/spec/cases/part-focus.json)" },
  // The value box of a Slider is the frame of the .c-input of the design (controlsSliderValueBox) around a bare value (controlsSliderValue).
  { css: ".set-num-w", design: ".c-input", only: ["background", "border"] },
  { css: '.set-num-w:hover:not([aria-disabled="true"])', design: ".c-input:hover:not(:disabled)" },
  { css: ".set-num-w:focus-within", design: ".c-input:focus" },
  { css: "input.set-num-box", design: ".c-input", only: ["color"] },
  { css: "input.set-num-box:focus", design: ".c-input:focus", only: ["outline"] },
  { css: ".set-unit", design: ".c-unit" },
  // The Stepper is the generated parts controlsNumber, controlsStepButton, controlsStepRule, controlsStepValue, controlsStepUnit and
  // controlsStepUnitText (docs/spec/components/controls.json): the rule line before the number is its own row, and the unit text is
  // apart from the row of its rule line.
  { css: ".set-stepper", design: ".c-stepper" },
  { css: ".set-stepper:focus-within", design: ".c-stepper:focus-within" },
  { css: "button.set-step", design: ".c-step" },
  { css: "button.set-step:hover:not(:disabled)", design: ".c-step:hover:not(:disabled)" },
  { css: "button.set-step:focus-visible", why: "the focus of a step is the one focus of a part (docs/spec/cases/part-focus.json)" },
  { css: ".set-step-rule", design: ".c-stepper .c-num", only: ["border-left"] },
  { css: "input.set-num", design: [".c-input", ".c-stepper .c-num"], only: ["color", "background", "border"] },
  { css: "input.set-num:focus", design: ".c-input:focus", only: ["outline"] },
  { css: ".set-unit-in", design: ".c-stepper .c-unit-in", only: ["border-right"] },
  { css: ".set-unit-in-text", design: ".c-stepper .c-unit-in", only: ["color"] },
  { css: ".set-search-c", design: ".c-input", only: ["background", "border"] },
  { css: ".set-search-c:hover", design: ".c-input:hover:not(:disabled)" },
  { css: ".set-search-c:focus-within", design: ".c-input:focus" },
  { css: ".set-search-icon", design: ".c-search>.ico" },
  { css: "input.set-search-input", design: ".c-input", only: ["color"] },
  { css: "input.set-search-input::placeholder", design: ".c-input::placeholder" },
  { css: "input.set-search-input:focus", design: ".c-input:focus", only: ["outline"] },
  { css: ".set-kbd", design: ".c-kbd", only: ["border"] },
  { css: ".set-kbd__text", design: ".c-kbd", only: ["color"] },
  { css: ".set-order", design: ".c-order" },
  { css: ".set-keys__label", design: ".lay-cap" },
  { css: ".set-keys__key", design: ".lay-cap kbd" },
  // settingsOrderRow draws its own top line, which its first row takes off as .c-order-row:first-child does (F1987-63.01).
  { css: ".set-order-row", design: ".c-order-row", only: ["border-top"] },
  { css: ".set-order-row__number", design: ".c-order-n" },
  { css: ".set-order-row__label", design: ".c-order-l", inherit: true },
  { css: ".set-side-list>*+*", design: ".sl-r", only: ["border-top"] },
  { css: ".set-side-row__number", design: ".sl-n" },
  { css: ".set-side-row__label", why: "the design .sl-name sets no color and takes fg, the text color of the window; settingsSideRow of the spec states fg" },
  { css: ".set-side__note", design: ".c-desc" },
  // The swatch is the generated settingsThemeSwatch: the chosen swatch also holds the color of its name, and its preview, cards and dot
  // take the colors of their theme from their color parameters (F1987-40.03).
  { css: "button.set-theme", design: [".c-theme", ".c-theme-n"] },
  { css: "button.set-theme:hover:not(:disabled)", design: ".c-theme:hover" },
  { css: 'button.set-theme[aria-checked="true"]', design: [".c-theme.on", ".c-theme.on .c-theme-n"] },
  { css: "button.set-theme:focus-visible", why: "the focus ring of every generated button of the settings tab, which the design leaves to the browser" },
  { css: ".set-theme__pv", why: "the colors of the theme of the swatch, which its color parameters give" },
  { css: ".set-theme__rail", why: "the colors of the theme of the swatch, which its color parameters give" },
  { css: ".set-theme__card", why: "the colors of the theme of the swatch, which its color parameters give" },
  { css: ".set-theme__dot", why: "the colors of the theme of the swatch, which its color parameters give" },
  { css: ".set-status", design: ".integ-list" },
  // The box settingsStatusList draws the line of .integ-row between two rows, which .integ-row:first-child takes off the first row.
  { css: ".set-status>*+*", design: ".integ-row", only: ["border-top"] },
  { css: ".set-status__row", design: ".integ-row", only: ["background"] },
  { css: ".set-status__row__path", design: ".integ-p" },
  { css: ".set-status__row__title", design: ".integ-l", inherit: true },
  { css: ".set-cats__b", design: ".bl-cat" },
  { css: ".set-cats__b:hover:not(:disabled)", design: ".bl-cat:hover:not(:disabled)" },
  { css: '.set-cats__b[aria-checked="true"]', design: ".bl-cat.on" },
  { css: ".set-cats__n", design: ".bl-cat span" },
  { css: '.set-cats__b[aria-checked="true"] .set-cats__n', design: ".bl-cat.on span" },
  // The activity dot of a layer tab chip is a part of the kit in settings.css, of no settings design object (F1995-3).
  { css: ".set-activity-dot", why: "the settings design draws no activity; the dot of a layer chip (controlsActivityDot, F1995-3) takes the color of its activity, as the activity of a card and of the status bar do" },
  { css: '.set-activity-dot[data-activity="attention"]', why: "the settings design draws no activity; the dot of a layer chip (controlsActivityDot, F1995-3) takes the color of its activity, as the activity of a card and of the status bar do" },
  { css: '.set-activity-dot[data-activity="running"]', why: "the settings design draws no activity; the dot of a layer chip (controlsActivityDot, F1995-3) takes the color of its activity, as the activity of a card and of the status bar do" },
  { css: '.set-activity-dot[data-activity="failed"]', why: "the settings design draws no activity; the dot of a layer chip (controlsActivityDot, F1995-3) takes the color of its activity, as the activity of a card and of the status bar do" },
  { css: '.set-activity-dot[data-activity="idle"]', why: "the settings design draws no activity; the dot of a layer chip (controlsActivityDot, F1995-3) takes the color of its activity, as the activity of a card and of the status bar do" },
];

/** The colors of a design object by channel: its rules in order, with the text color of body when it inherits one. */
function designChannels(selectors, entry) {
  const declarations = [];
  for (const selector of selectors) {
    const found = DESIGN_RULES.get(selector);
    assert.ok(found, `the design has no rule ${selector}`);
    declarations.push(...found);
  }
  const channels = channelsOf(declarations, "design");
  if (entry.inherit && !channels.has("color")) channels.set("color", channelsOf(DESIGN_RULES.get("body"), "design").get("color"));
  return channels;
}

/** The differences between the colors of a rule of settings.css and the colors of its design object, one line for each channel. */
function differences(ours, theirs, only) {
  const names = only ?? [...new Set([...ours.keys(), ...theirs.keys()])];
  const lines = [];
  for (const name of names) {
    const have = [...(ours.get(name) ?? [])].sort();
    const want = [...(theirs.get(name) ?? [])].sort();
    if (have.join(" ") !== want.join(" ")) lines.push(`${name}: settings.css [${have.join(" ")}], design [${want.join(" ")}]`);
  }
  return lines;
}

test("the head comment of settings.css states the mapping of the design colors", () => {
  const head = source.slice(0, source.indexOf("{"));
  assert.match(head.replace(/\s+/g, " "), /bg3 bg, bg2 card, line rule, line2 edge, fg3 muted, acc rail, err no/);
  assert.match(head.replace(/\s+/g, " "), /bg0, bg1, bg4, fg2 and acc-soft/);
});

test("every color that settings.css names is a design color through the mapping", () => {
  const allowed = new Set([...Object.values(MAPPING), "mark-fg"]);
  // The activity colors of the theme, attention focus and failed fail, which only the activity dot of a layer chip names (F1995-3).
  const activity = new Set(["focus", "fail"]);
  const named = [];
  for (const [selector, declarations] of OUR_RULES) {
    if (selector.startsWith(".set-activity-dot")) {
      for (const [property, value] of declarations) {
        if (channelOf(property) === null) continue;
        for (const color of colorsOf(value, "ours")) if (OURS.has(color) && !allowed.has(color) && !activity.has(color)) named.push(`${selector} ${property}: var(--${color})`);
      }
      continue;
    }
    for (const [property, value] of declarations) {
      if (channelOf(property) === null) continue;
      for (const color of colorsOf(value, "ours")) if (OURS.has(color) && !allowed.has(color)) named.push(`${selector} ${property}: var(--${color})`);
    }
  }
  assert.deepEqual(named, []);
});

test("the table pairs every rule of settings.css that sets a color, once", () => {
  const colored = [...OUR_RULES].filter(([, declarations]) => declarations.some(([property]) => channelOf(property) !== null)).map(([selector]) => selector);
  assert.deepEqual(RULES.map((entry) => entry.css).sort(), colored.sort());
  for (const entry of RULES) {
    const kinds = ["design", "each", "attrs", "why"].filter((key) => key in entry);
    assert.equal(kinds.length, 1, `${entry.css} names one design object or the reason that it has none`);
  }
});

for (const entry of RULES) {
  if ("why" in entry) continue;
  test(`${entry.css} takes the colors of its design object`, () => {
    const ours = channelsOf(OUR_RULES.get(entry.css), "ours");
    let lines;
    if ("each" in entry) {
      const parts = entry.css.split(",").map((part) => part.trim());
      assert.equal(parts.length, entry.each.length, `${entry.css} names a design object for each part`);
      lines = entry.each.flatMap((selector) => differences(ours, designChannels([selector], entry), entry.only).map((line) => `${selector}: ${line}`));
    } else if ("attrs" in entry) {
      lines = differences(ours, channelsOf(entry.attrs, "design"), entry.only);
    } else {
      lines = differences(ours, designChannels([entry.design].flat(), entry), entry.only);
    }
    assert.deepEqual(lines, []);
  });
}
