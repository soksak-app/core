// Every measure of the design sheet of the form components (docs/spec/cases/form-components-sheet.json) is the value that the web
// stylesheet declares for the same part of the same component, at the base size of the default theme (docs/spec/settings.md#controls).
// The stylesheet is read with the CSS object model of jsdom and each var() is resolved from the chrome metrics and the theme shape of workbench.json, which
// the page sets as custom properties of the document root (chrome-metrics.js). A measure that the table below does not map, a selector
// or a property that the stylesheet does not declare, and a var() that nothing declares are findings.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { scaleProperties } from "../scale.js";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const SHEET = JSON.parse(read("../../../docs/spec/cases/form-components-sheet.json"));
const DECLARATION = JSON.parse(read("../workbench.json"));
// The steps of the scale (scale.js), the chrome metrics and the theme shape, which chrome-metrics.js sets on the root of the page.
const VARS = { ...scaleProperties(), ...DECLARATION.chrome, ...DECLARATION.themes[0].shape };

// The declarations of each selector of settings.css, the later declaration of a property winning as the cascade does for one selector.
function rules(css) {
  const out = new Map();
  const { document } = new JSDOM("").window;
  const style = document.createElement("style");
  style.textContent = css;
  document.head.append(style);
  const walk = (list) => {
    for (const rule of list) {
      if (rule.cssRules && !rule.selectorText) {
        walk(rule.cssRules);
        continue;
      }
      if (!rule.selectorText) continue;
      const selector = rule.selectorText.replace(/\s*,\s*/g, ",").replace(/\s*>\s*/g, ">");
      const block = out.get(selector) ?? {};
      for (let i = 0; i < rule.style.length; i += 1) {
        const property = rule.style[i];
        block[property] = rule.style.getPropertyValue(property).trim();
      }
      out.set(selector, block);
    }
  };
  walk(style.sheet.cssRules);
  return out;
}
const RULES = rules(read("../settings.css"));

// The value with every var() replaced by its declared value, or a finding for a var() that nothing declares.
function resolve(value, depth = 0) {
  if (depth > 8) throw new Error(`var() loop in ${value}`);
  const replaced = value.replace(/var\(--([a-z0-9-]+)\)/g, (_, name) => {
    if (!(name in VARS)) throw new Error(`var(--${name}) is not declared`);
    return VARS[name];
  });
  return replaced.includes("var(") ? resolve(replaced, depth + 1) : replaced;
}

// The number of the part of a resolved value: the first length of a shorthand such as `1px solid ...`, or the first argument of a
// minmax() of a track list.
function number(value, part = 0) {
  const lengths = value.match(/-?\d*\.?\d+(?=px|%|\b)/g);
  if (!lengths || lengths.length <= part) throw new Error(`no number ${part} in ${value}`);
  return Number(lengths[part]);
}

// The rendered radius of a box: CSS clamps a radius to half of the shorter side, so a pill radius is half of the height.
const clamped = (radius, height) => Math.min(radius, height / 2);

// sel: the selector of the part; prop: the property; part: the index of the number in the value; clampBy: the selector whose height
// clamps the radius; derive: a function of the resolved values of other parts.
// The badge, the chip badge, the order row and the status row are generated parts too (controlsBadge, settingsOrderRow, settingsStatusRow):
// a padding shorthand gives its sides by position, and the text size is on the text part.
const MAP = {
  // The button and the switch are the generated parts controlsButton and controlsToggle (docs/spec/components/controls.json): the size
  // sm is data-size, the label holds the text, and the icon-only button is a square of the height of its size.
  Button: {
    height: { sel: "button.set-btn", prop: "height" },
    "height.sm": { sel: 'button.set-btn[data-size="sm"]', prop: "height" },
    "padding-x": { sel: "button.set-btn", prop: "padding", part: 1 },
    "padding-x.sm": { sel: 'button.set-btn[data-size="sm"]', prop: "padding", part: 1 },
    "font-size": { sel: ".set-btn__label", prop: "font-size" },
    "font-size.sm": { sel: 'button.set-btn[data-size="sm"]>.set-btn__label', prop: "font-size" },
    radius: { sel: "button.set-btn", prop: "border-radius" },
    "border-width": { sel: "button.set-btn", prop: "border" },
    "icon-width": { derive: (v) => v("button.set-btn", "height") },
    "icon-width.sm": { derive: (v) => v('button.set-btn[data-size="sm"]', "height") },
    "disabled-opacity": { sel: "button.set-btn:disabled", prop: "opacity" },
  },
  Toggle: {
    width: { sel: "button.set-toggle", prop: "width" },
    height: { sel: "button.set-toggle", prop: "height" },
    radius: { sel: "button.set-toggle", prop: "border-radius", clampBy: "button.set-toggle" },
    "knob-size": { sel: ".set-toggle__knob", prop: "width" },
    "knob-inset": { sel: ".set-toggle__knob", prop: "left" },
    "knob-travel": { derive: (v) => v("button.set-toggle", "width") - 2 * v(".set-toggle__knob", "left") - v(".set-toggle__knob", "width") },
    "disabled-opacity": { sel: "button.set-toggle:disabled", prop: "opacity" },
  },
  Segmented: {
    height: { sel: ".set-segmented", prop: "height" },
    padding: { sel: ".set-segmented", prop: "padding-left" },
    gap: { sel: ".set-segmented", prop: "gap" },
    radius: { sel: ".set-segmented", prop: "border-radius" },
    "border-width": { sel: ".set-segmented", prop: "border" },
    "option-padding-x": { sel: ".set-segmented__b", prop: "padding-left" },
    "option-radius": { sel: ".set-segmented__b", prop: "border-radius" },
    "option-font-size": { sel: ".set-segmented__b", prop: "font-size" },
    "disabled-opacity": { sel: ".set-segmented__b:disabled", prop: "opacity" },
  },
  Select: {
    height: { sel: ".set-select", prop: "height" },
    "padding-left": { sel: ".set-select", prop: "padding-left" },
    "padding-right": { sel: ".set-select", prop: "padding-right" },
    gap: { sel: ".set-select", prop: "gap" },
    radius: { sel: ".set-select", prop: "border-radius" },
    "border-width": { sel: ".set-select", prop: "border" },
    "font-size": { sel: ".set-select", prop: "font-size" },
    "disabled-opacity": { sel: ".set-select:disabled", prop: "opacity" },
  },
  Text: {
    height: { sel: ".set-input", prop: "height" },
    "padding-x": { sel: ".set-input", prop: "padding", part: 1 },
    radius: { sel: ".set-input", prop: "border-radius" },
    "border-width": { sel: ".set-input", prop: "border" },
    "font-size": { sel: ".set-input", prop: "font-size" },
    "font-size.mono": { sel: ".set-input.set-input--mono", prop: "font-size" },
    "disabled-opacity": { sel: ".set-input:disabled", prop: "opacity" },
  },
  Number: {
    height: { sel: ".set-stepper", prop: "height" },
    "border-width": { sel: ".set-stepper", prop: "border" },
    radius: { sel: ".set-stepper", prop: "border-radius" },
    "step-width": { sel: "button.set-step", prop: "width" },
    "step-font-size": { sel: "button.set-step", prop: "font-size" },
    "num-width": { sel: "input.set-num", prop: "width" },
    "num-font-size": { sel: "input.set-num", prop: "font-size" },
    "unit-padding-left": { sel: ".set-unit-in-text", prop: "padding", part: 3 },
    "unit-padding-right": { sel: ".set-unit-in-text", prop: "padding", part: 1 },
    "unit-font-size": { sel: ".set-unit-in-text", prop: "font-size" },
    "step-disabled-opacity": { sel: "button.set-step:disabled", prop: "opacity" },
    "disabled-opacity": { sel: '.set-stepper[aria-disabled="true"]', prop: "opacity" },
  },
  Slider: {
    gap: { sel: ".set-slider", prop: "gap" },
    "track-height": { sel: "input.set-range", prop: "height" },
    "track-radius": { sel: "input.set-range", prop: "border-radius" },
    "track-min-width": { sel: "input.set-range", prop: "min-width" },
    "thumb-size": { sel: "input.set-range::-webkit-slider-thumb", prop: "width" },
    "thumb-border": { sel: "input.set-range::-webkit-slider-thumb", prop: "border" },
    "value-box-width": { sel: ".set-num-w", prop: "width" },
    "value-box-height": { sel: ".set-num-w", prop: "height" },
    "value-box-padding-left": { sel: "input.set-num-box", prop: "padding", part: 3 },
    "value-box-font-size": { sel: "input.set-num-box", prop: "font-size" },
    "unit-inset-right": { sel: ".set-num-w", prop: "padding", part: 1 },
    "unit-font-size": { sel: ".set-unit", prop: "font-size" },
    "disabled-opacity": { sel: "input.set-range:disabled", prop: "opacity" },
  },
  // The box of a search draws the border of the field and lays the icon, the field and the hint in a row (F1987-7.87): the icon stands
  // its border and its start padding from its edge, and the text, which the design pads inside the border of its input, after the
  // start padding, the icon and the gap.
  Search: {
    "icon-left": { derive: (at) => at(".set-search-c", "border") + at(".set-search-c", "padding", 3) },
    "padding-left": { derive: (at) => at(".set-search-c", "padding", 3) + at(".set-search-icon", "width") + at(".set-search-c", "gap") },
    height: { sel: ".set-search-c", prop: "height" },
  },
  Badge: {
    height: { sel: ".set-badge", prop: "height" },
    "padding-x": { sel: ".set-badge", prop: "padding", part: 1 },
    gap: { sel: ".set-badge", prop: "gap" },
    radius: { sel: ".set-badge", prop: "border-radius", clampBy: ".set-badge" },
    "font-size": { sel: ".set-badge__text", prop: "font-size" },
  },
  Chip: {
    height: { sel: ".set-chip", prop: "height" },
    "padding-x": { sel: ".set-chip", prop: "padding", part: 1 },
    "padding-right.removable": { sel: ".set-chip.set-chip--removable", prop: "padding-right" },
    gap: { sel: ".set-chip", prop: "gap" },
    radius: { sel: ".set-chip", prop: "border-radius" },
    "border-width": { sel: ".set-chip", prop: "border" },
    "font-size": { sel: ".set-chip__text", prop: "font-size" },
    "badge-height": { sel: ".set-badge--chip", prop: "height" },
    "badge-font-size": { sel: ".set-badge.set-badge--chip>.set-badge__text", prop: "font-size" },
    "remove-button": { sel: "button.set-chip__x", prop: "width" },
    "miss-opacity": { sel: ".set-chip.set-chip--missing", prop: "opacity" },
  },
  Order: {
    "row-height": { sel: ".set-order-row", prop: "height" },
    "row-padding-left": { sel: ".set-order-row", prop: "padding", part: 3 },
    "row-padding-right": { sel: ".set-order-row", prop: "padding", part: 1 },
    "row-gap": { sel: ".set-order-row", prop: "gap" },
    "row-font-size": { sel: ".set-order-row__label", prop: "font-size" },
    "number-width": { sel: ".set-order-row__n", prop: "width" },
    "list-radius": { sel: ".set-order", prop: "border-radius" },
    "list-border-width": { sel: ".set-order", prop: "border" },
  },
  Theme: {
    "grid-min-column": { sel: ".set-themes", prop: "grid-template-columns" },
    "grid-gap": { sel: ".set-themes", prop: "gap" },
    "card-padding": { sel: "button.set-theme", prop: "padding" },
    "card-radius": { sel: "button.set-theme", prop: "border-radius" },
    "preview-height": { sel: ".set-theme__pv", prop: "height" },
    "preview-radius": { sel: ".set-theme__pv", prop: "border-radius" },
    "name-font-size": { sel: ".set-theme__label", prop: "font-size" },
  },
  Status: {
    "column-1": { sel: ".set-status__row__badge", prop: "width" },
    gap: { sel: ".set-status__row", prop: "gap" },
    "padding-y": { sel: ".set-status__row", prop: "padding", part: 0 },
    "padding-x": { sel: ".set-status__row", prop: "padding", part: 3 },
    "list-radius": { sel: ".set-status", prop: "border-radius" },
    "label-font-size": { sel: ".set-status__row__title", prop: "font-size" },
    "path-font-size": { sel: ".set-status__row__path", prop: "font-size" },
  },
};

// Measures that are no part of a component: the widths that the design sheet gives the wrapper of a demonstration row, which the
// settings tab sets by its control column (docs/spec/settings.md#rows), the thumb of the Gecko range, which no host draws: the
// Wails and Tauri hosts draw the page in WebKit, and the end padding of the value of a Slider, the room that the design keeps for the
// unit laid over the input, as the box draws the unit after its field (controlsSliderValueBox), and the end padding of a search, the room
// that the design keeps for the hint laid over the input, as the box draws the hint after its field (controlsSearchBox).
const NOT_COMPONENT = new Set([
  "Select design-width", "Select design-width.disabled", "Text design-width", "Text design-width.disabled", "Slider design-width",
  "Search design-width", "Order design-width", "Slider thumb-size.moz", "Slider value-box-padding-right", "Search padding-right",
]);

function declared(sel, prop, part = 0) {
  const block = RULES.get(sel);
  if (!block) throw new Error(`the stylesheet declares no rule ${sel}`);
  if (!(prop in block)) throw new Error(`${sel} declares no ${prop}`);
  // A border shorthand holds its width first; its style and its theme color are no measure of the sheet.
  const value = prop === "border" ? block[prop].split(/\s+/)[0] : block[prop];
  const resolved = resolve(value);
  // An opacity of an alpha step of the scale is a percentage (scaleProperties of scale.js); the design writes it as a ratio.
  if (prop === "opacity" && resolved.endsWith("%")) return number(resolved) / 100;
  return number(resolved, part);
}

test("every measure of the design sheet is the value that the web stylesheet declares for its part", () => {
  const findings = [];
  for (const component of SHEET.components) {
    for (const measure of component.measures) {
      const name = `${component.name} ${measure.name}`;
      if (NOT_COMPONENT.has(name)) continue;
      const entry = MAP[component.name]?.[measure.name];
      if (!entry) {
        findings.push(`${name}: no part of the stylesheet is mapped`);
        continue;
      }
      try {
        let got = entry.derive ? entry.derive(declared) : declared(entry.sel, entry.prop, entry.part);
        if (entry.clampBy) got = clamped(got, declared(entry.clampBy, "height"));
        if (Math.abs(got - measure.value) > 0.5) findings.push(`${name}: ${got}, the design ${measure.value} (${measure.source})`);
      } catch (error) {
        findings.push(`${name}: ${error.message}`);
      }
    }
  }
  assert.deepEqual(findings, []);
});

test("every measure that the table does not compare is a measure of the sheet", () => {
  const names = new Set(SHEET.components.flatMap((component) => component.measures.map((measure) => `${component.name} ${measure.name}`)));
  assert.deepEqual([...NOT_COMPONENT].filter((name) => !names.has(name)), []);
});
