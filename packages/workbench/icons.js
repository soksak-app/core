// Icons: the declared icons of workbench.json, each with the box of its coordinates and its shape, and the named strokes that a place that
// draws an icon chooses (F1987-6.9).

import declaration from "./workbench.json" with { type: "json" };
import { contextIconMarkup, designIconMarkup } from "./components-form.js";

/** The shapes of a declared icon: lines stroked in the current color, a figure filled in the current color, or an image of its own
 * colors (F1987-6.9). */
export const ICON_SHAPES = Object.freeze(["stroke", "fill", "image"]);

/**
 * The declared icon of that name: its SVG elements, the box of their coordinates and its shape, which belong to the coordinates of the
 * icon and not to a place that draws it (F1987-6.9). A name that is not declared is a fault of the caller, so it fails.
 */
export function declaredIcon(name) {
  const entry = declaration.icons[name];
  if (entry === undefined) throw new Error(`unknown declared icon: ${name}`);
  return entry;
}

// Each declared icon holds its elements, a box of four numbers and one of the shapes; another declaration is refused when it is read.
for (const [name, { svg, box, shape }] of Object.entries(declaration.icons)) {
  if (typeof svg !== "string" || !/^-?[\d.]+ -?[\d.]+ [\d.]+ [\d.]+$/.test(String(box)) || !ICON_SHAPES.includes(shape)) {
    throw new Error(`workbench.json: the icon ${name} is no svg, box of four numbers and shape of ${ICON_SHAPES.join(", ")}`);
  }
}

/** The declared stroke width name of iconStrokes, which a place that draws an icon names, since the width of its lines depends on the size
 * at which the place draws the icon (F1987-6.9). A name that is not declared is a fault of the caller, so it fails. */
export function iconStroke(name) {
  const stroke = declaration.iconStrokes[name];
  if (stroke === undefined) throw new Error(`unknown icon stroke: ${name}`);
  return stroke;
}

// Each named stroke is a positive number; another declaration is refused when it is read.
for (const [name, stroke] of Object.entries(declaration.iconStrokes)) {
  if (!(Number(stroke) > 0)) throw new Error(`workbench.json: the icon stroke ${name} is ${stroke}, not a positive number`);
}

/** The markup of the declared icon name: its SVG elements in the box of their coordinates, without a style of its own, so the rule of the
 * place that draws it gives its size, its paint and its named stroke (F1987-6.9). */
export function iconMarkup(name) {
  const { svg, box } = declaredIcon(name);
  return contextIconMarkup(svg, box);
}

/** The SVG elements of the declared icons by name, declared in workbench.json for both workbenches. */
export const declaredIcons = Object.freeze(Object.fromEntries(Object.entries(declaration.icons).map(([name, { svg }]) => [name, svg])));

// The context icons by name and the declared icon of each: chevron-down, chevron-up, chevron-left, chevron-right, rotate-cw, star and
// ellipsis of Lucide and the plus of Lucide, declared as section-plus beside the plus of the design, are the icons of section actions and
// of plugin pages (docs/spec/plugins.md#sections).
const CONTEXT = {
  "bell": "bell",
  "notice-success": "notice-success",
  "notice-info": "notice-info",
  "notice-warning": "notice-warning",
  "notice-error": "notice-error",
  "notice-progress": "notice-progress",
  "notice-read": "notice-read",
  "panel-left": "panel-left",
  "panel-right": "panel-right",
  "panel-top": "panel-top",
  "panel-bottom": "panel-bottom",
  star: "star",
  projects: "projects",
  "columns-3": "columns-3",
  "layout-grid": "layout-grid",
  sun: "sun",
  moon: "moon",
  settings: "settings",
  close: "close",
  "chevron-down": "chevron-down",
  "chevron-up": "chevron-up",
  "chevron-left": "chevron-left",
  "chevron-right": "chevron-right",
  plus: "section-plus",
  ellipsis: "ellipsis",
  "rotate-cw": "rotate-cw",
};

/** The declared icons that icon draws, by context name; the view component kit serves the same table (docs/spec/plugins.md#view-component-kit). */
export const contextIcons = Object.freeze(Object.fromEntries(Object.entries(CONTEXT).map(([name, declared]) => [name, declaredIcon(declared)])));

/** The one context icon of that name. A name that does not exist is a fault of the caller, so it fails. */
export function icon(name) {
  if (!Object.hasOwn(contextIcons, name)) throw new Error(`unknown icon: ${name}`);
  const { svg, box } = contextIcons[name];
  return contextIconMarkup(svg, box);
}

/** The declared icon of that name in its box and shape, drawn as large as its box at the named stroke stroke of iconStrokes: the design
 * icons of the badges and of the menu draw at design (docs/spec/settings.md#controls, docs/spec/settings.md#menu). */
export function designIcon(name, stroke = "design") {
  if (!Object.hasOwn(declaration.icons, name)) throw new Error(`unknown design icon: ${name}`);
  const { svg, box, shape } = declaration.icons[name];
  return designIconMarkup(svg, box, shape, iconStroke(stroke));
}

/** A design icon of the home page, drawn at the named stroke home. */
export function homeIcon(name) {
  return designIcon(name, "home");
}

/** Whether the context icon table has the name. */
export const hasIcon = (name) => Object.hasOwn(contextIcons, name);
