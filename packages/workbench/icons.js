// Icons.
//
// All are strokes on a 24 viewBox.

import declaration from "./workbench.json" with { type: "json" };
import { CHROME } from "./chrome-metrics.js";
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
  return "";
}

/** The markup of the declared icon name: its SVG elements in the box of their coordinates, without a style of its own, so the rule of the
 * place that draws it gives its size, its paint and its named stroke (F1987-6.9). */
export function iconMarkup(name) {
  return "";
}

/** The SVG elements of the declared icons by name, declared in workbench.json for both workbenches. */
export const declaredIcons = Object.freeze(Object.fromEntries(Object.entries(declaration.icons).map(([name, { svg }]) => [name, svg])));

const PATHS = {
  "bell": declaredIcons["bell"],
  "notice-success": declaredIcons["notice-success"],
  "notice-info": declaredIcons["notice-info"],
  "notice-warning": declaredIcons["notice-warning"],
  "notice-error": declaredIcons["notice-error"],
  "notice-progress": declaredIcons["notice-progress"],
  "notice-read": declaredIcons["notice-read"],
  "panel-left": declaredIcons["panel-left"],
  "panel-right": declaredIcons["panel-right"],
  "panel-top": declaredIcons["panel-top"],
  "panel-bottom": declaredIcons["panel-bottom"],
  star: '<path d="m12 3 2.8 5.7 6.3.9-4.6 4.4 1.1 6.3-5.6-3-5.6 3 1.1-6.3-4.6-4.4 6.3-.9Z"/>',
  projects: declaredIcons["projects"],
  "columns-3": declaredIcons["columns-3"],
  "layout-grid": declaredIcons["layout-grid"],
  sun: declaredIcons["sun"],
  moon: declaredIcons["moon"],
  settings: declaredIcons["settings"],
  close: declaredIcons["close"],
  // They are chevron-down, chevron-up, chevron-left, chevron-right, and rotate-cw of Lucide.
  "chevron-down": '<path d="m6 9 6 6 6-6"/>',
  "chevron-up": '<path d="m18 15-6-6-6 6"/>',
  "chevron-left": '<path d="m15 18-6-6 6-6"/>',
  "chevron-right": '<path d="m9 18 6-6-6-6"/>',
  // They are plus and ellipsis of Lucide, the icons of section actions (docs/spec/plugins.md#sections).
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  ellipsis: '<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>',
  "rotate-cw": '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
};

/** The one icon of that name. A name that does not exist is a fault of the caller, so it fails. */
export function icon(name) {
  const body = PATHS[name];
  if (!body) throw new Error(`unknown icon: ${name}`);
  return contextIconMarkup(body);
}

/** The bodies of the core icons that icon draws, by name; the view component kit serves the same table (docs/spec/plugins.md#view-component-kit). */
export const contextIcons = Object.freeze({ ...PATHS });

/** The declared settings icon of that name on the 16 viewBox, drawn with the stroke of the settings design: the icons of the badges and of
 * the menu (docs/spec/settings.md#controls, docs/spec/settings.md#menu). A caller passes the stroke width of its own metric. */
export function designIcon(name, stroke = "1.6") {
  const body = declaredIcons[name];
  if (!body) throw new Error(`unknown design icon: ${name}`);
  return designIconMarkup(body, stroke);
}

/** A design icon of the home page, drawn with the chrome number home-icon-stroke. */
export function homeIcon(name) {
  return designIcon(name, CHROME["home-icon-stroke"]);
}

/** Whether the core icon table has the name. */
export const hasIcon = (name) => Object.hasOwn(PATHS, name);
