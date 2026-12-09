// Writes the components of docs/spec/components/<family>.json into each workbench, so a component is declared once and every workbench draws
// it from that declaration (docs/spec/host-parity.md#components-from-one-spec).
//
// A component of the spec names its parts, its element name, its role, its look in chrome metrics and theme tokens of
// packages/workbench/workbench.json, the look of each state and the behaviors that each target maps once. Each writer turns a component
// into the source of its target, and the source stands in a generated block of the component file of its family:
//
//   page    the factory <name>Element in the page file of the family and the rules of its class in the CSS file of the family
//   mygo    the draw method <name> of the Shell in the mygo file of the family
//   gpuikit the component <Name>, a struct that renders once, in the gpuikit file of the family
//   plugin  the plugin kit of @soksak/plugin-api, copied from the page files of the family controls by scripts/generate-view-ui.mjs
//
// FAMILIES names the files of each family.
//
// A block starts with a line `generated:begin <name>` and ends with a line `generated:end <name>` in the comment syntax of its file. The
// text outside the blocks stays hand-written. scripts/check-generated-copies.mjs compares each block with what the writer gives now and
// fails on a difference, a missing block and a block that no component of the spec names.
//
//   node scripts/generate-components.mjs     writes every block
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { scaleOf } from "../packages/workbench/scale.js";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The names of the steps of a scale (docs/spec/host-parity.md#the-scale); the names do not depend on the text size or the radius. */
// The container widths bp- of the scale of the declaration, which follow neither the text size nor the radius, as the page writes them.
const BREAKPOINT_WIDTHS = scaleOf({ size: 13, radius: 10 });
const stepNames = (scale) => new Set(scale === undefined ? [] : Object.keys(scaleOf({ size: 13, radius: 10 }, scale)));
/** The steps of the scale of the workbench, which the writers tell from the chrome metrics. */
const STEPS = stepNames(JSON.parse(readFileSync(join(ROOT, "packages/workbench/workbench.json"), "utf8")).scale);
// The chrome metrics of the declaration, which tell a writer the unit of a metric that a look names.
const CHROME_METRICS = JSON.parse(readFileSync(join(ROOT, "packages/workbench/workbench.json"), "utf8")).chrome;
// The one focus of a part (docs/spec/cases/part-focus.json): the theme tokens of its edge and its ring, the width of the edge and the
// chrome length of the ring, which a focused press part and a row of the look focusWithin draw.
const FOCUS = JSON.parse(readFileSync(join(ROOT, "docs/spec/cases/part-focus.json"), "utf8"));
/** Whether value names a step of the scale. */
const isStep = (value) => typeof value === "string" && STEPS.has(value);
/** The kind of step that each field of a look takes: its name starts with the kind and a dash. */
const STEP_KINDS = Object.freeze({ size: "size", line: "line", weight: "weight", padX: "u", gap: "u", radius: "r" });

/**
 * The folder of the spec of the components, one file <family>.json for each family, and the declaration whose chrome metrics and theme
 * tokens it reads, from the repository root. A family file is {family, components}, and each of its components names that family, so the
 * workers of two families write two files.
 */
export const SPEC_DIR = "docs/spec/components";
const SPEC = SPEC_DIR;
/** The spec file of a family. */
export const specFile = (family) => `${SPEC_DIR}/${family}.json`;

/**
 * The families of the components, the families of docs/spec/component-inventory.json, and the file of each family that each writer
 * fills: the page factories (page) and rules (css), the draw methods of mygo and the components of gpuikit. A new family adds its row
 * here and its spec file. The plugin kit of @soksak/plugin-api copies the page files: scripts/generate-view-ui.mjs copies the page files
 * of the family controls into ui-shapes.js (components-form.js, byte for byte) and ui-style.js (the kit rules of settings.css), and this
 * script writes them after the blocks, so a view draws the controls that core draws. The plugin target writes the custom element of each
 * component of controls and room into ui-elements.js and ui-elements.d.ts, which draw those copied factories.
 */
const workbench = (page, css, go, rust) => Object.freeze({
  page: `packages/workbench/${page}`,
  css: `packages/workbench/${css}`,
  mygo: go === null ? null : `packages/workbench-mygo/src/${go}`,
  gpuikit: rust === null ? null : `packages/workbench-gpuikit/src/${rust}`,
});
export const FAMILIES = Object.freeze({
  status: workbench("components-bars.js", "app.css", "components_bars.go", "components_bars.rs"),
  notice: workbench("components-notice.js", "app.css", "components_notice.go", "components_notice.rs"),
  toast: workbench("components-notice.js", "app.css", "components_errors.go", "components_errors.rs"),
  card: workbench("components-card.js", "app.css", "components_cards.go", "components_cards.rs"),
  sidebar: workbench("components-sidebar.js", "app.css", "components_sidebar.go", "components_sidebar.rs"),
  menu: workbench("components-shell.js", "app.css", "components_chrome.go", "components_chrome.rs"),
  controls: workbench("components-form.js", "settings.css", "components_controls.go", "components_controls.rs"),
  settings: workbench("settings-components.js", "settings.css", "components_settings.go", "components_settings.rs"),
  home: workbench("components-home.js", "home.css", "components_home.go", "components_home.rs"),
  debug: workbench("components-debug.js", "app.css", "components_debug.go", "components_debug.rs"),
  // The generic marks of the room that core draws; the room parts themselves are compositions of the clubhouse spec, and the kit copies
  // the page files of the room (docs/spec/host-parity.md#targets-of-the-generator).
  room: workbench("components-room.js", "room.css", "components_room.go", "components_room.rs"),
  // The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): each component names the kind it draws.
  generic: workbench("components-generic.js", "app.css", "components_generic.go", "components_generic.rs"),
});
/**
 * The file that the writer of host fills for component (F1987-22): the file of its family, or the file that its files map names in the
 * directory of that file. A name of the map is a base name, so a component writes its block into a file of its family directory only.
 */
export function componentFile(component, host) {
  const base = FAMILIES[component.family]?.[host] ?? null;
  const name = component.files?.[host];
  if (name === undefined) return base;
  if (base === null) throw new Error(`${component.name}: the family ${component.family} draws no ${host} file`);
  if (!/^[\w.-]+$/.test(name)) throw new Error(`${component.name}: the file ${name} is no file name of the directory`);
  return base.replace(/[^/]+$/, name);
}
export const DECLARATION = "packages/workbench/workbench.json";

// The widths of a look: each names a width step w-<role> of the scale, and the CSS property of each is its kebab name.
const WIDTH_KEYS = Object.freeze(["width", "minWidth", "maxWidth"]);

// The structure fields of a look of a row and of a text (docs/spec/host-parity.md#components-from-one-spec): the padding of one to four
// sides, each a space step or u-0 for no space, as the CSS shorthand reads them. shrink lets the part shrink below its content in width,
// height or both: its least size in that axis is zero, as min-width:0 and min-height:0 give on the page (F1987-13.03).
const STRUCTURE_KEYS = Object.freeze(["padding", "shrink", ...WIDTH_KEYS]);
const SHRINKS = Object.freeze(["width", "height", "both"]);

// The structure fields of a row only: direction column stacks its items from the top, and columns lays its items in one track each, fr
// (the rest of the room, down to no width), auto (the width of its content) or w-<role> (a width of the scale).
// A track may also be a chrome metric, a fixed length, and {fill: <metric>}, the one track of a grid that repeats a track of that least
// width as often as the room holds it and shares the rest (repeat(auto-fill, minmax(m, 1fr))); rows are the row tracks of a grid of one
// column (F1987-14.05). {shrink: <metric>}, a track of columns or rows, is the metric where there is room and less, down to nothing, where
// there is not (minmax(0, metric)): the page writes minmax and mygo ui.Fixed(m).Shrink() (F1987-14.14). gpuikit lays every grid with the
// track lists of the gpui-pre fork (grid_template_cols and grid_template_rows), each track sized as the page sizes it (F1987-14.18).
const ROW_STRUCTURE_KEYS = Object.freeze(["direction", "columns", "rows", "border", "radius"]);

// The sides a border names, in the order of the CSS shorthand; its line has the width bw of the theme, and its style is solid or dashed.
const BORDER_SIDES = Object.freeze(["top", "right", "bottom", "left"]);
// A placed part stands over the box of its parent, out of the flow of the parent, at one of the nine points of a box in the order of
// mygo ui.Anchor, or covers the parent (fill) (F1987-14.01). x is its offset from the left or right side its anchor names and y from the
// top or bottom side; a middle anchor centers the part on its middle axis and takes no offset there, and fill insets the part by x on
// the left and the right and by y on the top and the bottom. over window places it over the window: the page fixes it, mygo and gpuikit
// place it over the root of the window that the caller draws it in. A row of stage anchors its placed items on its box: the page makes it
// positioned, and mygo and gpuikit place an absolute part over its direct parent in any case. The placement means the same box on each
// host because each places against the direct parent (mygo Absolute: the padding box of the parent; GPUI: the parent of taffy).
export const PLACE_ANCHORS = Object.freeze(["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right", "fill"]);
const PLACE_KEYS = Object.freeze(["anchor", "x", "y", "over"]);
const PLACEMENT_KEYS = Object.freeze(["place", "stage", "level"]);
const PLACE_OVERS = Object.freeze(["parent", "window"]);
/** The side of the x axis (left, right or null for the middle) and of the y axis (top, bottom or null) that anchor names. */
const anchorSides = (anchor) => {
  if (anchor === "fill") return { x: "both", y: "both" };
  const at = PLACE_ANCHORS.indexOf(anchor);
  return { x: ["left", null, "right"][at % 3], y: ["top", null, "bottom"][Math.floor(at / 3)] };
};

// The order of a placed or staged part over its siblings and the window is a named level, from the base of the flow to a modal over the
// window, and each host draws the number of its level (F1987-14.03): the page its z-index, mygo its ZIndex, and gpuikit, which has no
// z-index, a level above base as a deferred element of that priority, which paints after the tree in the order of the priorities. The
// numbers are those of app.css, so a part the converter reads from the page keeps its order there.
export const LAYERS = Object.freeze({ base: 0, raised: 1, grip: 2, rail: 3, divider: 4, drop: 40, popup: 41, focus: 80, toast: 190, notice: 191, modal: 200 });

/** Whether track is a track {shrink: <metric>} of a chrome metric that shrinks to nothing. */
const isShrinkTrack = (track) => track !== null && typeof track === "object" && Object.hasOwn(track, "shrink");
// A fill track {fill: <chrome metric>} repeats as many columns of that least width as fit and shares the rest (repeat(auto-fill) of the
// page), as the theme swatches take as many columns as the pane holds (F1987-8.10); it is the one track of its grid.
const isFillTrack = (track) => track !== null && typeof track === "object" && Object.hasOwn(track, "fill");
/** The least width of the fill track of a look, the one track that repeats, or undefined for a list of explicit tracks. */
const fillTrackOf = (look) => look.columns?.find(isFillTrack)?.fill;
/** Whether track is a track of a grid of the scale steps steps. */
const isTrack = (steps, track, chrome = {}) => track === "fr" || track === "auto" || (steps.has(track) && track.startsWith("w-"))
  || (typeof track === "string" && !steps.has(track) && Object.hasOwn(chrome, track));

/** The four sides of a padding of one to four steps, top, right, bottom and left, as the CSS shorthand reads them. */
export const paddingSides = (padding) => {
  const [top, right = top, bottom = top, left = right] = padding;
  return [top, right, bottom, left];
};

/**
 * The steps whose sum is the height of a row of the height of its padding (F1987-6.46): the line of its text step, the top side and the
 * bottom side of its padding, u-0 left out; undefined for any other row. Each writer gives this height under the name of the component
 * plus Height (page --<name>-height, mygo <name>Height, gpuikit <name>_height), and a layout reads it in place of a number of its own.
 */
export const paddedHeight = (look) => {
  if (look.height?.space !== "padding") return undefined;
  const [top, , bottom] = paddingSides(look.padding);
  // The line is the line of the text step, or a line step that the height names, as the loose line of a caption (F1987-6.48), or a
  // chrome metric of the height of a child, and a border line adds its width, as .tabs--space of app.css (F1987-25.08).
  // A height of a scale is the line of its text, the size of the scale times a chrome line, as the caption of a section (F1290-14-4n).
  if (look.height.scale !== undefined) return [{ scale: look.height.scale, line: look.height.line }, ...[top, bottom].filter((side) => side !== "u-0")];
  return [look.height.metric ?? look.height.line ?? `line-${look.height.text}`, ...[top, bottom].filter((side) => side !== "u-0"),
    ...(look.height.border === undefined ? [] : [look.height.border])];
};

// A flag is a boolean parameter that a state reads: the flag checked of a radio (F1987-6.4). A tone is a value of a few names, each of
// which names a theme token, and the default token for any other value: the kind of a notice, the state of a member (F1987-6.8).
// A choice is a value of a few names that a modifier reads (F1987 S4). A depth is a whole number of levels, 0 when the caller gives none,
// that the look indent reads: the start side of the padding grows by the indent for each level, as an item of a picker in a group. An icon
// is the name of a declared icon of workbench.json, which a button part draws in place of its text (F1987-6.9). The options are the
// choices {value, text, icon?} of a radio group, and a value is the chosen one of them (docs/spec/host-parity.md). A number is a value of
// a range, its bounds or its step (F1987-6.10). A fraction is a share of 0 to 1, or null while the amount is not known, which a progress
// bar fills (F1987-6.22).
// A scroll is the position of a column of scroll that mygo and gpuikit keep across frames, as the pane of the settings tab keeps it
// (F1987-8.81); the page keeps the position of its element.
const PARAM_KINDS = Object.freeze(["element", "text", "color", "size", "length", "children", "flag", "tone", "choice", "depth", "icon", "options", "value",
  "number", "fraction", "item", "svg", "scroll", "blocks", "image"]);
// blocks is a list of the blocks of a text of runs, each {block?, runs}: a block paragraph (the default), item (an item of a list, after a
// bullet) or code (a block of code that keeps its spaces), whose runs are each {text, bold?, italic?, code?, mention?, href?}
// (F1987-6.95, F1987-6.96).
const RICH_BLOCKS = Object.freeze(["paragraph", "item", "code"]);
// An svg is the SVG elements of a plugin in a box of 16 units, which no declared icon holds, as the icon of an item of the picker; a child of
// the kind svg draws it, and an empty text draws an empty slot (F1987-6.35).
// A dot is a round mark of state of one diameter, filled with a token, a color parameter or a tone (F1987-6.8). A field is one line of
// text that the person types, of the type text or number, whose value the caller keeps (F1987 kinds). A range is a number between two
// bounds that the person drags on a track, whose value the caller keeps (F1987-6.10).
// The radios of a radio group are one radio part per choice of an options parameter in the box of the group. A progress is a bar of the
// role progressbar whose fill covers the share of a fraction parameter (F1987-6.22).
// A select shows the chosen choice of an options parameter in a box and lists the choices under it (F1987-6.19).
// An icon draws one declared icon of its look, as the search icon at the start of a search box (F1987-7.87).
const PART_KINDS = Object.freeze(["text", "button", "row", "space", "dot", "toggle", "rule", "radios", "progress", "field", "range", "select", "mark", "countdown", "stack", "rich",
  "divider", "suggest", "icon", "corners", "plate", "seam", "border", "handle", "image"]);
// The look of an icon part: the declared icon, its named stroke, its size and its color.
const ICON_PART_LOOK_KEYS = Object.freeze(["icon", "stroke", "size", "color"]);
// A handle is the name of a holder, a button that fills the room of the holder outside its controls and carries its gestures: a press, a
// double press and a drag, as the name of a group card in its header (F1987-8.36).
// A border draws the edge of the box that holds it, which its caller places and sizes, as the line around the stage (F1987-8.35).
// A seam is the grab area of a boundary of the plane of the role separator over the edges of the cards beside it, with its grip at its
// center; a press and a double press center the boundary and a drag moves it, so a seam has the three gestures (F1987-8.32). It is no
// divider: a divider is the generic line of no element name of a surface (docs/spec/spec-renderer.md#generic-kinds), and a handle is a
// button of a text, while a seam names no text and is a separator of its own element.
// A plate fills a rectangle that the caller places, as a stretch of a boundary line of the plane; a flag modifier changes its fill
// (F1987-8.26).
// Corners are the two arms at each of the four corners of a rectangle that the caller places, as the focus mark of a card (F1987-8.25).
// The look of a range: the height, the radius and the least width of its track, the cursor over it, the color of the track and of its
// fill up to the value, and the thumb.
const RANGE_LOOK_KEYS = Object.freeze(["height", "radius", "minWidth", "cursor", "track", "fill", "thumb"]);
// The thumb of a range: its diameter, the width of the ring inside its edge, its color, the color of the ring and the color of a line of
// the theme width around it.
const RANGE_THUMB_KEYS = Object.freeze(["diameter", "ring", "color", "ringColor", "edge"]);
/** The types of a field: the type of the input of the page. */
const FIELD_TYPES = Object.freeze(["text", "number"]);
// The look of a field over the look of a text: its height (the line of a text step and twice a space step), its border, its background
// and its radius, the color of its placeholder, and the end of the line that its text keeps to, as the value box of a slider (F1987-6.12).
const FIELD_LOOK_KEYS = Object.freeze(["height", "border", "background", "radius", "placeholder", "align"]);
// The text look of a field: its font, its size, its weight, its color and its structure; a field is one line, so it takes no wrap, no line
// and no box.
const FIELD_TEXT_KEYS = Object.freeze(["font", "size", "weight", "color", "mono", ...STRUCTURE_KEYS]);
// A text of tracking spaces its characters by a chrome metric in em of its size, as the question of a picker is spaced by
// section-tracking (F1987-8.48).
// A text of the look selectable lets the pointer select its text, as the text of a shown file (F1987-7.18).
// The selection of a selectable text is the focus color mixed into bg at rename-selection-mix, the selection of the rename field, so
// every selection of the workbench shows one color (F1987-8.61).
const SELECTION = Object.freeze({ of: "focus", mix: "rename-selection-mix", with: "bg" });
const LOOK_KEYS = Object.freeze(["font", "size", "line", "wrap", "breaks", "color", "underline", "weight", "scale", "mono", "tracking", "selectable", ...STRUCTURE_KEYS]);
// The look of a button part that draws an icon (F1987-6.9): the icon, its radius and whether it follows the frame text factor of the title
// bar, as a row of the frame does.
// The cursor of a disabled part: the default arrow of a button (mygo ui.CursorDefault, the arrow of gpuikit), else not-allowed (F1987-7.97).
const goCursor = (value) => (value === "default" ? "ui.CursorDefault" : "ui.CursorNotAllowed");
const rustCursor = (value) => (value === "default" ? ".cursor(gpui_kit::CursorStyle::Arrow)" : ".cursor_not_allowed()");
// The icon parameter of an icon child is optional, so the child draws its icon only while the icon has a value (F1987-7.102).
const optionalIcon = (component, child) => component.params.find((param) => param.name === child.icon)?.optional === true;
// The flag of the modifier that draws no text child: a modifier with textAs label hides the text of a button of children (F1987-7.104).
const textAsFlag = (component) => (component.modifiers ?? []).find((modifier) => modifier.textAs !== undefined)?.modifier;
const hiddenText = (component, lines, indent) => {
  const flag = textAsFlag(component);
  if (flag === undefined) return lines;
  return lines.flatMap((line) => (line.startsWith(`${indent}ui.Text(`) ? [`${indent}if !${flag} {`, `${indent}\t${line.slice(indent.length)}`, `${indent}}`] : [line]));
};
// A let of a color that is longer than a line breaks the arguments of its mix one a line, as rustfmt does (F1987-7.105).
export const rustLet = (name, expr) => {
  const line = `        let ${name} = ${expr};`;
  const mix = /^crate::components::mix\((.*)\)$/.exec(expr);
  if (line.length <= 100 || mix === null) return [line];
  // The arguments split at the commas outside every parenthesis and quote, as rustArgs does (F1987-7.109).
  const args = rustArgs(mix[1]);
  return [`        let ${name} = crate::components::mix(`, ...args.map((arg) => `            ${arg},`), "        );"];
};
const ICON_BUTTON_KEYS = Object.freeze(["icon", "radius", "frame"]);
// The icon of a button part: the size at which it draws the declared icon, a text step or a chrome metric, the named stroke of
// iconStrokes of that place, and the box of the button, a width and a height of chrome metrics (F1987-6.9).
const ICON_LOOK_KEYS = Object.freeze(["size", "stroke", "width", "height", "square", "scale"]);
// The named value of the theme that is no theme token and no step of the scale, which the head buttons of every host draw: the color
// inset, fg at inset-mix over the background (F1987-6.9). The small radius is the step r-2 of the scale (docs/spec/host-parity.md).
// none is the transparent color, as the ghost button of the component set has no frame and no fill at rest (F1987-7.91).
const THEME_COLORS = Object.freeze(["inset", "none"]);
/**
 * The wraps of a text look: one line that does not shrink, lines that wrap, lines that wrap and break a word anywhere where no break
 * fits, so the text shrinks to any width, one line cut at its end or at its start, and pre: the lines of the text as it holds them, each
 * wrapped and broken anywhere as anywhere, as the text of a file shows (F1987-7.18).
 */
// The self alignments of a text or a row on the cross axis of its holder (F1987-6.83), and their names on the page, in mygo and in gpuikit.
const SELF_ALIGNS = Object.freeze({
  start: { page: "flex-start", mygo: "Start", gpuikit: "self_start" },
  center: { page: "center", mygo: "Center", gpuikit: "self_center" },
  end: { page: "flex-end", mygo: "End", gpuikit: "self_end" },
  stretch: { page: "stretch", mygo: "Stretch", gpuikit: "self_stretch" },
});
const WRAPS = Object.freeze(["none", "wrap", "anywhere", "ellipsis", "elide-start", "pre"]);
/** The wraps that cut a text to one line that shrinks. */
const ELIDES = Object.freeze(["ellipsis", "elide-start"]);
// A text or a button may also draw a box around its text: its fill (a theme token), its padding (a chrome metric of the CSS padding
// shorthand) and its radius (a chrome metric), the three together. A box of a text may draw its edge in place of its fill or with it:
// border, a theme token, a line of the theme width bw on every side, as the key cap of the home (F1987-6.66).
const BOX_KEYS = Object.freeze(["fill", "radius"]);
/**
 * Whether a look draws a box around its text: a fill or a border. The border of a button of children is its own edge (edge: true), which
 * draws no box of a text.
 */
const isBox = (look) => look.fill !== undefined || (look.border !== undefined && look.edge !== true);
// A box of a text may also take its height (a space step or a chrome metric, which is the line of its text too), the center alignment
// of its text and the frame text factor of the title bar, as the count badge of the bell (F1987-6.23).
const TEXT_BOX_KEYS = Object.freeze(["height", "align", "frame"]);
// The text sizes of a step of the size setting: the custom property --text-<scale> of the page. text-control-at-base is the text of a
// workbench button, the --text-control of the page.
const SCALES = Object.freeze(["text-caption-at-base", "text-small-at-base", "text-control-at-base", "sidebar-section-at-base"]);
/** The step of the size setting that a scale metric names: caption of text-caption-at-base, the --text-caption of the page. */
const scaleStep = (scale) => scale.replace(/^text-/, "").replace(/-at-base$/, "");
/** The CSS size of a scale: a text step of the page, or a chrome metric at the base size, which the size setting scales (F1290-14-4n). */
const pageScale = (scale) => (scale.startsWith("text-") ? `var(--text-${scaleStep(scale)})` : `calc(var(--size) * var(--${scale}) / var(--text-base))`);
/** The mygo size of a scale: a text step of the shell, or the chrome metric at the base size of the shell. */
const goScale = (scale) => (scale.startsWith("text-") ? `s.text${goName(scaleStep(scale), true)}()` : `s.textAt(s.metrics.${goName(scale)})`);
/** The CSS value of a weight of a look: a step or a chrome metric as its custom property, or a number. */
const pageWeight = (value) => (typeof value === "string" ? `var(--${value})` : String(value));
/** The Rust value of a weight of a look: a step of the frame look, a declared chrome metric, or a number. */
const rustWeight = (value) => (isStep(value) ? `self.look.weight(${JSON.stringify(value)})`
  : typeof value === "string" ? `FontWeight(declarations().number(${JSON.stringify(value)}))` : `FontWeight(${value}.)`);
// The tags of the page element of a text; a text without a tag is a span.
// An anchor a is the tag of a link, whose address is a text parameter into href, and pre holds the text of a file (F1987-7.18).
// A kbd is a key of the keyboard, as the key caps of the home (F1987-6.66).
const PAGE_TAGS = Object.freeze(["span", "strong", "div", "time", "a", "kbd", "pre", "nav", "header", "footer", "ol", "ul", "section", "style"]);
// The places of a text parameter besides the label of its part (into): href, the web address that the press of a link opens with
// core.url.open {url}, title, the tooltip of the element, and label, the accessible name of a pressed element in place of the text of its
// part. Each host puts the value in its own counterpart (docs/spec/host-parity.md).
const INTOS = Object.freeze(["href", "title", "label"]);
// The places that an optional text of a press part may go into: the element shows no tooltip while its title is absent, and its text is its
// accessible name while its label is absent.
const OPTIONAL_INTOS = Object.freeze(["title", "label"]);
// The look of a row: its height on the page, its side padding and gap (chrome metrics), the center or end alignment of its items, a clip of
// what its items draw outside it, a fixed size
// that neither grows nor shrinks, its background and top line (theme tokens and a length parameter), and the text look that the page
// gives its items by inheritance; the look of a space is its growth.
// A row of the frame (frame: true) follows the frame text factor of the title bar (docs/spec/text-size.md), as the page zooms it.
// A row of focusWithin draws the focus of a part while an item holds the keyboard focus.
// A row may also grow to the room that its siblings leave, down to no width, cast a declared shadow under it, and clip what it holds as
// the holder of an absolute part, as the box of a toast holds its bar at its bottom edge (F1987-7.50).
// A row of reveal keeps its place at no opacity and shows while a flag of its own is set or the pointer is over the row of its group
// (F1987-6.67).
// A row of wrap starts a new line of its items when they do not fit (F1987-6.70); a wrap of a basis also starts each item at that
// width and grows it into the rest of its line (F1987-7.15).
// A row of margin keeps one to four sides of space outside its box, steps u- of the scale or chrome metrics, as the actions of the debug
// list keep set-actions-margin below them.
// A row of sticky stays at the top of the scrolling pane that holds it, over the rows that scroll under it (F1987-7.16).
// A row of justify between puts its first item at its start, its last at its end and the room left between its items, as the foot of the
// settings tab holds the line of saving and the undo toast (F1987-8.11).
// A row of container (container: true) is the box whose width the rows inside it lay out by: a query container of its inline size on the
// page; mygo and gpuikit give the width of a box to the rows that read it.
// A row of fillHeight is as high as its container, and a column of scroll scrolls its items in that height, as the settings menu does.
// A row of grow takes the room that its container leaves, from no least size, as the main column and the pane of the settings tab do.
// A row of minHeight (a chrome metric) is at least that high, as the name line of a plugin row is (F1987-8.82) and a file row of the
// debug list is dbg-row-h high (F1987-8.46).
// A column of between draws a line of bw in that color between two items, in the room between them, as the box of the rows of a Status
// does (F1987-8.83).
// A row of color gives the texts inside it that theme token, which each host passes to its items by inheritance, as the empty line of the
// notices is muted (F1987-13.01).
// A row of clip clips its items to its radius, as the Stepper of the design (.c-stepper overflow:hidden, F1987-7.81).
// The layer and the dialog card are two forms of a row that any dialog takes (F1987-8.64): a row of layer, a chrome z-index, covers the
// window over every other layer, keeps the modal focus and is placed by its caller, and dim fills it in black at a chrome alpha; a row
// of the role dialog is the card, at most maxHeight, a chrome share vh of the window, high, whose texts inherit line, a chrome line
// height, and whose radius may be the theme radius at a chrome ratio, {ratio}, as the r-sm of the design is the radius of a modal card.
// A layer of cover covers the window by itself and takes every pointer under it, as the cover behind a dialog surface does, where no
// Dialog of gpui_base holds it; it is no focus scope and may have no element name. The page and mygo draw it as any layer (F1987-8.69).
// A cover of blur blurs what lies under the dialog by a chrome length; each host blurs the window root and not the cover (F1987-8.70).
const DIALOG_ROW_KEYS = Object.freeze(["layer", "cover", "blur", "dim", "maxHeight", "line"]);
/** The bounds that a flag modifier of a row draws (F1987-8.67). */
const ROW_BOUND_KEYS = Object.freeze(["maxWidth", "maxHeight"]);
/** Whether a maxHeight of a look is a chrome share vh of the window, and not a chrome length (F1987-8.66). */
const windowShare = (name) => /vh$/.test(CHROME_METRICS[name] ?? "");
// cursor pointer shows the hand over a row that its caller presses; group names the row as the holder of a group, whose hover shows a
// row of reveal of that group inside it: its page class, the group of gpuikit, and the hover that mygo gives its children (F1987-34.21).
const ROW_LOOK_KEYS = Object.freeze(["cursor", "group", "span", "branch", "margin", "height", "padX", "gap", "gapY", "align", "alignSelf", "justify", "fixed", "frame", "background", "color", "borderTop", "text", "focusWithin", "indent", "reveal", "wrap", "reverse",
  "sticky", ...STRUCTURE_KEYS, ...ROW_STRUCTURE_KEYS, "grow", "basis", "push", "shadow", "clip", "container", "fillHeight", "scroll", "minHeight", "between", "breakpoints", "overlay", "place", "stage", "level", ...DIALOG_ROW_KEYS]);
// The item keys of a row that is an item of another row (F1987-8.16): basis, a chrome metric, is the width from which a row of grow
// grows and shrinks, as the search of Browse grows from set-browse-search-min; push end takes the free room of the line before the row,
// as the count line of Browse stands at the end of its line.
// The fields of an overlay row: the anchor on its holder (a top or bottom edge, at its start, center or end), whether it lies inside
// the holder at that edge or outside it beyond the edge, and the inset, a space step from the edge and from both sides (F1987-6.90).
const OVERLAY_KEYS = Object.freeze(["anchor", "over", "inset"]);
const OVERLAY_ANCHORS = Object.freeze(["top-start", "top", "top-end", "bottom-start", "bottom", "bottom-end"]);
// The fields of the look of a breakpoint of a row: below its container width, the row stacks its items or changes its gap (F1987-6.88).
const BREAKPOINT_LOOK_KEYS = Object.freeze(["direction", "gap"]);
const SPACE_LOOK_KEYS = Object.freeze(["grow"]);
// The fields of a look that a modifier of a row draws (docs/spec/spec-renderer.md#generic-kinds): the alignment of its items, its growth
// to the room that its siblings leave, and the scroll of its items on the y axis, as a Column of a spec surface takes them from its props;
// and its background, the color of the border of its look and the dashed style of that border, as a Card takes them from its tone
// (F1987-6.98);
// flow wrap lays a column out as lines of its items that wrap, as the layout grid of a List takes them.
// A flag modifier may also bound the size of the row, ROW_BOUND_KEYS (F1987-8.67).
// sides names the sides of the border of the look that the row draws under the modifier in place of the sides of the look, as the
// column of the project tabs at the right draws its line on its left edge (F1987-34.16).
const ROW_MODIFIER_KEYS = Object.freeze(["align", "grow", "scroll", "background", "border", "dashed", "sides", "opacity", "strike", "padEnd", "flow", ...ROW_BOUND_KEYS]);
// The look of a divider: the text scale and the color of its label, the fill of its two lines and the gap between a line and the label
// (F1987-6.98).
const DIVIDER_LOOK_KEYS = Object.freeze(["scale", "color", "fill", "gap"]);
// The look of a dot: its diameter, a space step, and its fill.
const DOT_LOOK_KEYS = Object.freeze(["diameter", "fill"]);
// The look of a rule: its length and the space on both sides across it, space steps, its fill, and whether it follows the frame.
const RULE_LOOK_KEYS = Object.freeze(["length", "inset", "fill", "frame"]);
// The look of a mark: the size and the named stroke of its icon and its color, a theme token, a color parameter or a tone (F1987-6.33).
const MARK_LOOK_KEYS = Object.freeze(["size", "stroke", "color", "image"]);
// The look of a paragraph of runs: its text scale and color, and the looks of a mention, a code and a link run (F1987-6.95).
const RICH_LOOK_KEYS = Object.freeze(["scale", "color", "mention", "code", "link", "gap"]);
// The look of a countdown: the height of its bar (a chrome metric), its color (a theme token or a color parameter) and its opacity (a
// chrome number) (F1987-6.34).
const COUNTDOWN_LOOK_KEYS = Object.freeze(["height", "color", "opacity"]);
// The look of a stack: its width, its distance from the side and from the status bar, the distance of its centered form, the gap of its
// items, the lift of an item behind the front one, its scale, the share of the height of the window that it takes at most and the bleed of
// the shadow of an item, each a chrome metric; the scale and the share are chrome numbers (F1987-7.53).
// The look of corners: the theme token of the arms, the chrome metric of the length of an arm and that of its thickness.
const CORNERS_LOOK_KEYS = Object.freeze(["color", "length", "thick"]);
// The look of a plate: its fill, a theme token or a color of an alpha step or a chrome share; a border of a chrome metric in the theme
// color edge and the radius r of a card; and the look at the seam, square: the border width bw and no radius (F1987-8.29).
const PLATE_LOOK_KEYS = Object.freeze(["fill", "border", "edge", "radius", "seam"]);
// The look of a border: the theme token of its line of the theme border width, its radius and the look at the seam, square (F1987-8.35).
const BORDER_LOOK_KEYS = Object.freeze(["edge", "radius", "seam"]);
// The radius of a border by its name, in each workbench: r of a card, and r-rail of the rail around the cards, r and half the gap, which
// --r-rail of the page is (docs/spec/settings.md#values).
const BORDER_RADII = Object.freeze({
  r: { page: "var(--r)", mygo: "s.palette.Radius", gpuikit: "self.look.palette.r" },
  "r-rail": { page: "var(--r-rail)", mygo: "s.palette.Radius+s.palette.HalfGap()", gpuikit: "self.look.palette.r + self.gap / 2." },
});
// The look of a seam: the chrome lengths of its grip across and along the line, the fill of the grip at rest and its color while the
// pointer is over it, the keys focus it or a drag holds it, and the chrome time of the change between the two.
const SEAM_LOOK_KEYS = Object.freeze(["thick", "length", "fill", "active", "transition"]);
// The look of a handle: the text scale of its name, the theme token of its text and the chrome length of the padding at its ends, which
// its start drops beside a lead (F1987-8.36).
const HANDLE_LOOK_KEYS = Object.freeze(["scale", "color", "pad"]);
const STACK_LOOK_KEYS = Object.freeze(["width", "side", "bottom", "centerBottom", "gap", "lift", "scale", "share", "bleed"]);
// The look fields that a tone of objects sets on the box of a button: its fill and the color of its text (F1987-6.26).
const TONE_FIELDS = Object.freeze(["fill", "color", "border"]);
// The look of an image: the token of its edge line and the radius step of its corner (F1987-8.62).
const IMAGE_LOOK_KEYS = Object.freeze(["border", "radius"]);
// The look of a progress bar: its height, a space step, the token of its track and the token of its fill.
const PROGRESS_LOOK_KEYS = Object.freeze(["height", "track", "fill"]);
// checked is the state of a radio while its flag checked is set (F1987-6.4).
const STATES = Object.freeze(["hover", "checked", "expanded", "disabled", "active", "highlighted", "pressed", "selected", "missing"]);

// The states of a flag: each draws its look while the flag parameter of its name is set. page is how the page marks the element by the
// flag and the selector of that mark, mygo the mark of the pressed element, and button whether the state needs a button part. checked
// and expanded are heard as aria-checked and aria-expanded, pressed as aria-pressed, disabled is a button that takes no press, and active and highlighted are an
// item that the person sees chosen or under the keys.
const FLAG_STATES = Object.freeze({
  checked: { mark: (flag) => `el.setAttribute("aria-checked", String(${flag}));`, selector: '[aria-checked="true"]', mygo: (flag) => `.Checked(${flag})`, button: true },
  expanded: { mark: (flag) => `el.setAttribute("aria-expanded", String(${flag}));`, selector: '[aria-expanded="true"]', mygo: (flag) => `.Expanded(${flag})`, button: true },
  // mygo draws a disabled element at half its opacity unless DimDisabled(false) (ui/paint.go:314 of the mygo fork), so only the opacity of
  // a state dims a part, as on the page.
  disabled: { mark: (flag) => `el.disabled = ${flag};`, selector: ":disabled", mygo: (flag) => `.Disabled(${flag}).DimDisabled(false)`, button: true, field: true, range: true },
  active: { mark: (flag) => `el.toggleAttribute("data-active", ${flag});`, selector: "[data-active]", mygo: () => "", button: false },
  highlighted: { mark: (flag) => `el.toggleAttribute("data-highlighted", ${flag});`, selector: "[data-highlighted]", mygo: () => "", button: false },
  // A toggle button is pressed while it is on, as a side switch of the title bar (.tb-tg[aria-pressed] of the design, F1987-6.9); mygo
  // tells a toggle button of its own by Checked, as it tells a check box.
  pressed: { mark: (flag) => `el.setAttribute("aria-pressed", String(${flag}));`, selector: '[aria-pressed="true"]', mygo: (flag) => `.Checked(${flag})`, button: true },
  // The item of a menu that the tab shows is selected, which the page marks by data-on, the mark that the element tree reads as on
  // (docs/spec/settings.md#menu). A selected item draws no hover, as the design draws .c-nav-i.on after .c-nav-i:hover (F1987-7.38).
  selected: { mark: (flag) => `el.dataset.on = String(${flag});`, selector: '[data-on="true"]', mygo: () => "", button: true, quiet: true },
  // A missing part names a thing that is gone, as a tab of a set that no longer exists, which the page marks by data-missing (F1987-25.05).
  missing: { mark: (flag) => `el.toggleAttribute("data-missing", ${flag});`, selector: "[data-missing]", mygo: () => "", button: false },
});

// A tab is selected by aria-selected, as the tab pattern of WAI-ARIA names it and as the option of a select hears it (docs/spec/
// host-parity.md); mygo tells it by AccessSelected, which paints nothing, and gpuikit by aria_selected (F1987-25.05).
const TAB_SELECTED = Object.freeze({ ...FLAG_STATES.selected, mark: (flag) => `el.setAttribute("aria-selected", String(${flag}));`,
  selector: '[aria-selected="true"]', mygo: (flag) => `.AccessSelected(${flag})` });

/** The marks of a state of component: those of FLAG_STATES, but selected of a tab is aria-selected. */
const flagState = (component, state) => (state === "selected" && component?.role === "tab" ? TAB_SELECTED : FLAG_STATES[state]);

/** The states of a flag of a component during which the part draws no hover: disabled, and a state of a quiet flag (F1987-7.38). */
const quietStates = (component) => flagStates(component).filter((state) => state.state === "disabled" || FLAG_STATES[state.state].quiet === true);

/** The flag parameter of a component that sets a state: the flag whose field state names it, else the flag of the name of the state. */
const flagOf = (component, state) => component.params.find((param) => param.kind === "flag" && (param.state ?? param.name) === state);

/** The states of a component that a flag sets, in the order of the spec. */
// The state expanded of a select is the open list, which the select keeps itself, so it is no state of a flag (F1987-6.19).
const flagStates = (component) => component.states.filter((state) => Object.hasOwn(FLAG_STATES, state.state)
  && !(component.parts?.kind === "select" && state.state === "expanded"));

/**
 * The looks that a condition draws over the look of a part: each modifier, then each state of a flag, in the order of the spec, so a
 * state draws over a modifier. page is the mark of the condition after the selector of the part, go and rust its condition.
 */
function overLooks(component) {
  const page = component.targets.page.class;
  const modifiers = (component.modifiers ?? []).map((modifier) => ({ look: modifier.look, hover: modifier.hover, held: modifier.held,
    // The Rust name of a modifier, the prefix of the values of its hover.
    id: rustSnake(modifier.modifier) + (modifier.value === undefined ? "" : `_${rustField(modifier.value)}`),
    ...(modifier.value === undefined
      ? { page: `.${page}--${modifier.modifier}`, go: modifier.modifier, rust: `self.${rustSnake(modifier.modifier)}` }
      : { page: `[data-${modifier.modifier}=${JSON.stringify(modifier.value)}]`, go: `${modifier.modifier} == ${JSON.stringify(modifier.value)}`,
        rust: `&*self.${rustSnake(modifier.modifier)} == ${JSON.stringify(modifier.value)}` }) }));
  const states = flagStates(component).map((state) => ({ look: state.look, page: flagState(component, state.state).selector, go: flagOf(component, state.state).name,
    rust: `self.${rustSnake(flagOf(component, state.state).name)}`, state }));
  return [...modifiers, ...states];
}

/** Whether a state or a modifier of a part draws the field key of a look, or a modifier draws it over the hover. */
const drawsOver = (component, key) => [...component.states, ...(component.modifiers ?? [])].some((each) => each.look[key] !== undefined)
  || (component.modifiers ?? []).some((modifier) => modifier.hover?.[key] !== undefined);

/** Whether a modifier of a part draws the field key of the size of the part. */
const modifies = (component, key) => (component.modifiers ?? []).some((modifier) => modifier.look[key] !== undefined);

/** Whether a modifier gives the part a height, a width or a square box, which centers its label in the box. */
const boxed = (component) => modifies(component, "height") || modifies(component, "width") || modifies(component, "square");

/**
 * The modifiers and the states of a flag of a field under which its hover does not draw: each state of a flag, and each modifier that draws
 * a key of the hover, which keeps it; a modifier of the font alone keeps the hover (F1987-7.73).
 */
const hoverHolds = (component, hover) => overLooks(component)
  .filter((each) => each.state !== undefined || Object.keys(hover.look).some((key) => each.look[key] !== undefined));

/** The place of a badge on the page: at the top end corner of its button, or past it by the chrome metric of its offset (F1987-7.14). */
const badgeAt = (badge, pageLength) => (badge === undefined ? "top:0;right:0" : `top:${pageLength(badge.offset)};right:${pageLength(badge.offset)}`);

/** The modifiers of a part that draw over its hover, with the condition of each. */
const modifierHovers = (component) => overLooks(component).filter((each) => each.hover !== undefined);
// focus is a button whose keyboard focus its caller moves among the instances, as the keys move it through the items of the picker
// (F1987-6.35).
// doublePress and drag are gestures of a pressed part beside its press (F1987-8.30): a part runs a declared command for each gesture
// that it declares, which gpuikit holds as one list of named gestures, crate::settings_controls::Gestures.
// The behavior roving makes a tab list one stop of Tab whose arrows, Home and End move the focus among its tabs without choosing one
// (manual activation of the ARIA tabs pattern), the same in every host.
const BEHAVIORS = Object.freeze(["press", "focus", "doublePress", "drag", "roving"]);
// The gestures of a part: its behavior, the builder of gpuikit that sets its command and its variant of crate::settings_controls::Gesture.
const GESTURES = Object.freeze([["press", "command", "Press"], ["doublePress", "double_command", "DoublePress"], ["drag", "drag_command", "Drag"]]);
// A radio is a button that one of its row checks (F1987-6.4). A link is a text whose press opens the web address of its parameter into
// href. image is the role of a dot that is an element, as the dot of an enabled plugin of the settings menu (F1987-6.8). progressbar is
// the role of a progress bar (F1987-6.22). A textbox is a field (F1987 kinds). A slider is a range (F1987-6.10).
// A combobox is the box of a select (F1987-6.19). A listbox is a row of an element whose items are options that one selection marks, as the
// project list of the home, and a text parameter is its accessible name (F1987-6.61).
// A listitem and a status are named rows, as the caption of a section and the status line of a card sidebar (F1987-6.45).
// A list is a row of a label whose items are the rows of one list, as the box of the rows of a Status is (F1987-8.83).
// A spinbutton is a field of the type number that the keys Up and Down step, as the number of a Stepper (F1987-7.83).
// A row is a named row of a list of cells, as a file of the debug list, and a tablist is the strip of the tabs of a set (F1987-8.46).
// A dialog is the card of a dialog, a named row of a label (F1987-8.64).
const ROLES = Object.freeze([null, "button", "group", "radio", "radiogroup", "heading", "paragraph", "link", "image", "progressbar", "textbox", "slider",
  "combobox", "listbox", "listitem", "status", "list", "spinbutton", "separator", "row", "tablist", "dialog", "tab", "switch"]);
/** The roles of a row of an element name. */
const ROW_ROLES = Object.freeze(["group", "listbox", "listitem", "status", "row", "tablist", "dialog"]);
const TARGET_NAMES = Object.freeze(["page", "mygo", "gpuikit"]);
const COMPONENT_KEYS = Object.freeze(["name", "family", "summary", "element", "role", "level", "params", "parts", "look", "states", "modifiers", "behaviors",
  "targets", "title", "bars", "kind", "provides", "holders", "files", "follow", "place"]);
/** The fields of a look that a state of a flag and a modifier draw over the look. */
const OVER_KEYS = Object.freeze(["color", "weight", "background", "border"]);
/** The fields of a state of the item of radios: over the text look, its background and an inset ring of the width bw. */
/** The fields of the list of a select, each needed: its box, its shadow, its distance from the box and from the edge of the window. */
const SELECT_LIST_KEYS = Object.freeze(["padding", "border", "radius", "background", "maxHeight", "shadow", "gap", "edge"]);
/** The chrome metrics of a declared shadow <name>: its offset below, its blur and its opacity of black (F1987-6.20). */
const SHADOW_METRICS = Object.freeze(["y", "blur", "opacity"]);
/** The fields of a shadow of steps: its offset below and its blur, steps u- of the scale, and its opacity of black, a chrome alpha (F1987-8.65). */
const STEP_SHADOW_KEYS = Object.freeze(["y", "blur", "opacity"]);
const ITEM_STATE_KEYS = Object.freeze(["color", "weight", "background", "ring", "opacity", "border"]);
// A modifier also draws the size of a button part: its text size, its height, its padding, its width and a square box, each a step of the
// scale, so two modifiers add up as their fields do, and a square box takes the height of every modifier as its width.
const SIZE_KEYS = Object.freeze(["size", "height", "padding", "width", "square"]);
/** The fields of the font of a look that a modifier draws in their meaning of the look. */
const FONT_KEYS = Object.freeze(["font", "mono"]);
/** The fields of the box of a modifier, which only a button part draws. */
const BOX_SIZE_KEYS = Object.freeze(["height", "padding", "width", "square"]);
/** The fields that a modifier draws over the hover of the part while the caller chooses it. */
const HOVER_KEYS = Object.freeze(["color", "background", "border"]);

/** The conditions of a gesture over a holder: the flag names that every holder passes, and their pseudo-classes on the page. */
const HOLDER_GESTURES = Object.freeze({ hover: ":hover", focus: ":focus-within" });

/**
 * The mark of a holder in a condition after its class on the page: none without a flag, the selector of the state that the flag sets, the
 * class <class>--<flag> of a flag modifier, or the data attribute of a choice value (F1987-12).
 */
export function holderMark(holder, flag, value) {
  if (flag === undefined) return "";
  // The hover and the focus within are conditions of every holder, which the page draws by their pseudo-classes (F1987-12.06).
  if (Object.hasOwn(HOLDER_GESTURES, flag)) return HOLDER_GESTURES[flag];
  // A holder drawn by hand marks a flag by data-<flag> and a value by data-<flag>="<value>", as the page marks a choice.
  if (holder.params === undefined) return value === undefined ? `[data-${flag}]` : `[data-${flag}=${JSON.stringify(value)}]`;
  const param = holder.params.find((each) => each.name === flag);
  if (param?.kind === "choice") return `[data-${flag}=${JSON.stringify(value)}]`;
  const state = holder.states.find((each) => (param?.state ?? flag) === each.state && Object.hasOwn(FLAG_STATES, each.state));
  return state !== undefined ? flagState(holder, state.state).selector : `.${holder.targets.page.class}--${flag}`;
}

/**
 * The components with each holder rule as a flag and a modifier of it (F1987-12): a holder entry {holder, flag?, value?, direct?, look}
 * of a held part becomes the flag in<holder><flag><value> in lower case, held: the selector of the holder in its condition before the
 * part on the page. The page reads the condition from its context and takes no such option; mygo and gpuikit take the flag, which the
 * holder sets while it holds the part in the condition.
 */
function holdersOf(components) {
  const byName = new Map(components.map((component) => [component.name, component]));
  return components.map((component) => {
    if (component.holders === undefined) return component;
    const { name } = component;
    if (!Array.isArray(component.holders) || component.holders.length === 0) refuse(name, "the holders are no list of holder rules");
    if (!["text", "button"].includes(component.parts?.kind)) refuse(name, "a holder rule draws over a text or a button part");
    if (["controls", "room"].includes(component.family)) refuse(name, "a holder rule draws no part of a kit family");
    const params = [...component.params];
    const modifiers = [...(component.modifiers ?? [])];
    for (const entry of component.holders) {
      onlyKeys(name, "a holder rule", entry, ["holder", "page", "flag", "value", "direct", "look"]);
      const where = `the holder ${entry.holder}`;
      if (typeof entry.holder !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(entry.holder)) refuse(name, `${where} is no name of a part`);
      // A holder of the spec gives its page class by its targets; a holder drawn by hand names it, until it moves into the spec.
      const spec = byName.get(entry.holder);
      if (spec !== undefined && entry.page !== undefined) refuse(name, `${where} is a component of the spec; its page class is that of its targets`);
      if (spec === undefined && (typeof entry.page !== "string" || !/^[a-z][\w-]*$/.test(entry.page))) refuse(name, `${where} is no component of the spec and names no page class`);
      const holder = spec ?? { targets: { page: { class: entry.page } } };
      if (typeof holder.targets?.page?.class !== "string") refuse(name, `${where} has no page class`);
      if (entry.direct !== undefined && entry.direct !== true) refuse(name, `${where} direct is not true`);
      if (entry.look === null || typeof entry.look !== "object" || Object.keys(entry.look).length === 0) refuse(name, `${where} draws no look`);
      if (Object.keys(entry.look).some((key) => !OVER_KEYS.includes(key))) refuse(name, `${where} draws only color, weight, background and border`);
      if (entry.flag !== undefined && Object.hasOwn(HOLDER_GESTURES, entry.flag)) {
        if (entry.value !== undefined) refuse(name, `${where} ${entry.flag} takes no value`);
      } else if (entry.flag !== undefined && spec === undefined) {
        if (!/^[a-z][a-z0-9-]*$/.test(entry.flag)) refuse(name, `${where} flag ${entry.flag} is no data attribute`);
        if (entry.value !== undefined && (typeof entry.value !== "string" || !/^[\w-]+$/.test(entry.value))) refuse(name, `${where} value ${entry.value} is no word`);
      } else if (entry.flag !== undefined) {
        const param = holder.params.find((each) => each.name === entry.flag && (each.kind === "flag" || each.kind === "choice"));
        if (param === undefined) refuse(name, `${where} has no flag or choice ${entry.flag}`);
        if (param.kind === "choice" && !param.values.includes(entry.value)) refuse(name, `${where} has no value ${entry.value} of the choice ${entry.flag}`);
        if (param.kind === "flag" && entry.value !== undefined) refuse(name, `${where} flag ${entry.flag} takes no value`);
      } else if (entry.value !== undefined) refuse(name, `${where} value needs a flag`);
      const mark = holderMark(holder, entry.flag, entry.value);
      const flag = `in${entry.holder}${entry.flag ?? ""}${entry.value ?? ""}`.toLowerCase().replace(/[^a-z0-9]/g, "");
      if (params.some((param) => param.name === flag)) refuse(name, `${where} gives the flag ${flag}, which the part already has`);
      params.push({ name: flag, kind: "flag", held: true });
      modifiers.push({ modifier: flag, look: entry.look, held: `.${holder.targets.page.class}${mark}${entry.direct ? " >" : ""}` });
    }
    return { ...component, params, modifiers };
  });
}

/** Fails with the component and what is wrong. */
const refuse = (component, text) => {
  throw new Error(`${SPEC}: component ${component}: ${text}`);
};

/** Refuses a field of object that keys does not name, so the spec holds no field that no writer reads. */
function onlyKeys(component, where, object, keys) {
  for (const key of Object.keys(object)) if (!keys.includes(key)) refuse(component, `${where} has the unknown field ${key}`);
}

/**
 * Reads the spec against the declaration: every field is known, every metric is a chrome metric, every color a parameter of the
 * component or a theme token, and each name is a component once. Returns the components in the order of the spec.
 */
/** A tone with a mix gives each value of it the share of its fill at the mix, as the color {alpha, of} of the fill (F1987-28.10). */
const mixedTone = (param) => {
  const { mix, ...rest } = param;
  const share = (token) => (token !== null && typeof token === "object" ? { ...token, fill: { alpha: mix, of: token.fill } } : { fill: { alpha: mix, of: token } });
  return { ...rest, tones: Object.fromEntries(Object.entries(param.tones).map(([value, token]) => [value, share(token)])), default: share(param.default) };
};
/** The component with each tone that has a mix normalized, after its checks, so the writers read the fill of each value as its share. */
const withMixTones = (component) => (component.params.some((param) => param.kind === "tone" && param.mix !== undefined)
  ? { ...component, params: component.params.map((param) => (param.kind === "tone" && param.mix !== undefined ? mixedTone(param) : param)) } : component);

export function readSpec(spec, declaration) {
  const chrome = declaration.chrome ?? {};
  const tokens = new Set((declaration.themeTokens ?? []).map((token) => token.replace(/^--/, "")));
  const steps = stepNames(declaration.scale);
  // The values of the steps of the scale at a text size of 13 and a radius of 10, as the widths of the breakpoints that a row compares.
  const stepValues = declaration.scale === undefined ? {} : scaleOf({ size: 13, radius: 10 }, declaration.scale);
  // A field takes a step of the scale of its kind, or a chrome metric; a step of another kind, or a name of its kind that the scale does
  // not have, is refused.
  const metric = (name, key, value, where = "the look") => {
    // A named ratio of a step: a declared ratio of the scale times a step or a metric of the kind of the field.
    if (value !== null && typeof value === "object") {
      onlyKeys(name, `${where} ${key}`, value, ["ratio", "of"]);
      if (!(steps.has(value.ratio) && value.ratio.startsWith("ratio-"))) refuse(name, `${where} ${key} ratio ${value.ratio} is no ratio of the scale`);
      metric(name, key, value.of, where);
      return;
    }
    const kind = STEP_KINDS[key];
    if (kind !== undefined && (steps.has(value) || value.startsWith(`${kind}-`)) && !Object.hasOwn(chrome, value)) {
      if (!steps.has(value) || !value.startsWith(`${kind}-`)) refuse(name, `${where} ${key} ${value} is no step ${kind}- of the scale`);
      return;
    }
    if (kind !== undefined && steps.has(value)) refuse(name, `${where} ${key} ${value} is no step ${kind}- of the scale`);
    if (!Object.hasOwn(chrome, value)) refuse(name, `look ${key} names ${value}, which is no chrome metric of ${DECLARATION}`);
  };
  const seen = new Set();
  const kits = new Set();
  const kinds = new Set();
  // The row boxes that a List names, parts of it and no kinds of their own.
  const rowBoxes = new Set(spec.components.flatMap((component) => [component.parts?.rows, component.parts?.scroll].filter((part) => typeof part === "string")));
  const held = holdersOf(spec.components);
  return readBars(held.map((component) => {
    const { name } = component;
    if (typeof name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(name)) throw new Error(`${SPEC}: a component has the name ${name}`);
    if (seen.has(name)) refuse(name, "is declared twice");
    seen.add(name);
    onlyKeys(name, "the component", component, COMPONENT_KEYS);
    // A generic component draws the spec kind of its kind, a name that starts with a capital, once (docs/spec/spec-renderer.md#generic-kinds);
    // the suggestion list is a part of the TextArea and the row box and the scroll box parts of the List, which draw them, and no kinds of
    // their own.
    // A part that its caller places is a part of the kind that holds it, as the space of a List and the caret mirror of a TextArea.
    if ((component.kind !== undefined) !== (component.family === "generic" && component.parts?.kind !== "suggest" && !rowBoxes.has(name) && component.place === undefined)) {
      refuse(name, "names a kind exactly when its family is generic");
    }
    if (component.kind !== undefined) {
      if (typeof component.kind !== "string" || !/^[A-Z][A-Za-z]*$/.test(component.kind)) refuse(name, `has the kind ${component.kind}`);
      if (kinds.has(component.kind)) refuse(name, `draws the kind ${component.kind}, which another component draws`);
      kinds.add(component.kind);
    }
    // A held row reports the pointer on it and keeps the focus handle of its holder, as a toast that the pointer or the focus holds
    // (F1987-25.28), in the top layer or in the base layer as a notice line (F1987-37.02): gpuikit gives its Hold the div of the row,
    // and the page and mygo read the element of the part.
    // The reader keeps it as the field hold of the component, out of the look.
    if (component.look?.hold !== undefined) {
      if (component.look.hold !== true) refuse(name, "the look hold is not true");
      if (component.parts?.kind !== "row") refuse(name, "the look hold needs a row");
      const { hold, ...look } = component.look;
      component = { ...component, look, hold };
    }
    // A component whose look marks it topItem is a drawn object of the top layer of a window (docs/spec/native-surfaces.md#top-layer):
    // its box with the radius of its look is an item of the layer. Only a row and a button of a text take the mark; the reader keeps it
    // as the field topItem of the component, out of the look that each part reads.
    if (component.look?.topItem !== undefined) {
      if (component.look.topItem !== true) refuse(name, "the look topItem is not true");
      const text = component.parts?.kind === "button" && component.parts.icon === undefined && component.parts.children === undefined;
      if (!(component.parts?.kind === "row" || text)) refuse(name, "the look topItem marks only a row or a button of a text");
      const { topItem, ...look } = component.look;
      component = { ...component, look, topItem };
    }
    if (!Object.hasOwn(FAMILIES, component.family ?? "")) refuse(name, `has the family ${component.family}, which is no family of FAMILIES in scripts/generate-components.mjs`);
    if (!ROLES.includes(component.role)) refuse(name, `has the role ${component.role}`);
    const params = new Map();
    for (const param of component.params) {
      // A flag may name the state that it sets in state, when its name is not the name of the state, as the flag now of a toggle sets
      // its state checked.
      const paramKeys = param.kind === "tone" ? ["name", "kind", "tones", "default", "mix"] : param.kind === "choice" ? ["name", "kind", "values", "default"]
        : param.kind === "depth" || param.kind === "item" || param.kind === "svg" || param.kind === "scroll" ? ["name", "kind"]
        // A number of a field, its rows or its maximum length, may be absent, which the page reads as null (F1987-6.39).
        : param.kind === "number" ? ["name", "kind", "default", "optional"] : param.kind === "options" ? ["name", "kind", "default"]
        : ["name", "kind", "optional", "default", ...(param.kind === "flag" ? ["state", "context"] : []), ...(param.kind === "text" ? ["into", "clock"] : []), ...(param.kind === "icon" ? ["markup"] : [])];
      // A markup icon takes the markup of its icon from the caller; its default name stays the name the other hosts draw (F1987-8.100).
      if (param.markup !== undefined && (param.kind !== "icon" || typeof param.markup !== "boolean")) refuse(name, `the parameter ${param.name} takes markup only as an icon without a default`);
      // A param of a generic kind may read the prop of another name, as the prop size of a Text, whose param would take the name of a
      // variable that a writer declares (docs/spec/spec-renderer.md#generic-kinds).
      const keys = component.family === "generic" ? [...paramKeys, "prop"] : paramKeys;
      onlyKeys(name, `the parameter ${param.name}`, param, param.held === true ? [...keys, "held"] : keys);
      if (param.prop !== undefined && !/^[a-z][A-Za-z]*$/.test(param.prop)) refuse(name, `the parameter ${param.name} reads the prop ${param.prop}`);
      // A context flag is a flag of the holder of the part, as the owner of the bubble of a mention: a caller passes the flag of its holder
      // in the same parameter in every host (F1987-6.87). A context of a name is set too where a holder in a spec surface provides that
      // context to the nodes under it, as a card of the tone end provides accent (F1987-6.97).
      if (param.context !== undefined && param.context !== true && !(typeof param.context === "string" && /^[a-z][A-Za-z]*$/.test(param.context))) {
        refuse(name, `the flag parameter ${param.name} has the context ${param.context}, which is neither true nor a context name`);
      }
      if (param.state !== undefined && !(Object.hasOwn(FLAG_STATES, param.state) && (component.states ?? []).some((state) => state.state === param.state))) {
        refuse(name, `the flag parameter ${param.name} names the state ${param.state}, which no flag sets`);
      }
      if (param.into !== undefined) {
        // A text goes into each place of into once; a value that may be absent goes into no place.
        if (!Array.isArray(param.into) || param.into.length === 0) refuse(name, `the parameter ${param.name} goes into no place`);
        for (const [at, place] of param.into.entries()) {
          if (!INTOS.includes(place)) refuse(name, `the parameter ${param.name} goes into ${place}, which is not ${INTOS.join(" or ")}`);
          if (param.into.indexOf(place) !== at) refuse(name, `the parameter ${param.name} goes into ${place} twice`);
        }
        if (param.optional && !param.into.every((place) => OPTIONAL_INTOS.includes(place))) refuse(name, `the optional parameter ${param.name} goes into no place but ${OPTIONAL_INTOS.join(" and ")}`);
      }
      if (param.kind === "choice") {
        // A choice holds one of its values, each a name or a number, as a member color 0 to 5 (F1987-6.99), and starts at its default.
        if (!Array.isArray(param.values) || param.values.length === 0) refuse(name, `the choice parameter ${param.name} has no values`);
        for (const value of param.values) if (!/^[a-z0-9][a-z0-9-]*$/.test(value)) refuse(name, `the choice parameter ${param.name} has the value ${value}`);
        if (!param.values.includes(param.default)) refuse(name, `the choice parameter ${param.name} defaults to ${param.default}, which is none of its values`);
      }
      if (!PARAM_KINDS.includes(param.kind)) refuse(name, `the parameter ${param.name} has the kind ${param.kind}`);
      if (param.kind === "scroll" && component.parts?.kind !== "row") refuse(name, `the scroll parameter ${param.name} is the position of a row`);
      // A number is a finite number, and so is its default.
      if (param.kind === "number" && param.default !== undefined && !Number.isFinite(param.default)) {
        refuse(name, `the number parameter ${param.name} defaults to ${param.default}, which is no number`);
      }
      // A list of choices that the spec gives is not empty and names each value once, as the hosts report at run time.
      if (param.kind === "options" && param.default !== undefined) {
        if (!Array.isArray(param.default) || param.default.length === 0) refuse(name, "the options are empty");
        const values = param.default.map((choice) => choice?.value);
        for (const [at, value] of values.entries()) {
          if (!(typeof value === "string" || Number.isFinite(value))) refuse(name, `the options hold the value ${value}`);
          if (values.indexOf(value) !== at) refuse(name, `the options hold the value ${value} twice`);
          // A choice of a select may hold a hint, a text that its option shows at its end (F1987-6.19).
          const hint = param.default[at].hint;
          if (hint !== undefined && typeof hint !== "string") refuse(name, `the options hold the hint ${hint} of ${value}, which is no text`);
        }
      }
      if (param.kind === "value" && param.optional !== true) refuse(name, `the value parameter ${param.name} is not optional`);
      // A fraction holds null while the amount is not known, so it is never optional and has no default.
      if (param.kind === "fraction" && (param.optional !== undefined || param.default !== undefined)) {
        refuse(name, `the fraction parameter ${param.name} is never optional and has no default`);
      }
      if (param.kind === "tone") {
        // Each value of a tone names a theme token, and so does its default, which draws every other value; or each value and the
        // default are objects of theme tokens by the look fields fill and color that read the tone, the box of a button (F1987-6.26).
        if (param.tones === null || typeof param.tones !== "object" || Array.isArray(param.tones) || Object.keys(param.tones).length === 0) {
          refuse(name, `the tone parameter ${param.name} names no tones`);
        }
        if (param.default === undefined) refuse(name, `the tone parameter ${param.name} has no default`);
        // A mix is the share of the fill of each value at a chrome percent, as set-badge-mix gives the tone of a badge its 15% (F1987-28.10).
        if (param.mix !== undefined && (typeof param.mix !== "string" || !/%$/.test(chrome[param.mix] ?? ""))) {
          refuse(name, `the tone parameter ${param.name} mix ${param.mix} is no chrome share`);
        }
        const objects = typeof param.default === "object" && param.default !== null;
        const toneValue = (where, value) => {
          if (!objects) {
            if (!tokens.has(value)) refuse(name, `${where} is ${typeof value === "object" ? "an object" : value}, which is no theme token`);
            return;
          }
          if (value === null || typeof value !== "object" || Array.isArray(value)) refuse(name, `${where} is no object of the tokens of a fill and a color`);
          // A value of the tone of a dot may draw a ring {ring} in place of its fill {fill} (F1987-6.81).
          onlyKeys(name, where, value, [...TONE_FIELDS, "ring"]);
          for (const [field, token] of Object.entries(value)) if (!tokens.has(token)) refuse(name, `${where} ${field} ${token} is no theme token`);
        };
        for (const [value, token] of Object.entries(param.tones)) {
          if (!/^[a-z][a-z0-9-]*$/.test(value)) refuse(name, `the tone parameter ${param.name} has the value ${value}`);
          toneValue(`the tone ${value} of ${param.name}`, token);
        }
        if (!objects && !tokens.has(param.default)) refuse(name, `the parameter ${param.name} defaults to ${param.default}, which is no theme token`);
        if (objects) toneValue(`the default of the tone parameter ${param.name}`, param.default);
      }
      if (["color", "length"].includes(param.kind) && param.default !== undefined && !tokens.has(param.default)) {
        refuse(name, `the parameter ${param.name} defaults to ${param.default}, which is no theme token`);
      }
      params.set(param.name, param);
    }
    // An item tells apart the elements of one name in a window, as <tab id>/<overlay> tells apart the toggles of the tab overlays and
    // <side>/<section> the captions of the sections: mygo binds the element with it and gpuikit keys the element by it; the page and a
    // plugin tell them apart by their order and their params. A pressed button, a named text and a named row take it (F1987-6.45).
    const items = paramsOf(component, "item");
    if (items.length > 1) refuse(name, "only one parameter is an item");
    // A button of an icon may take an item too, as the close control of each toast is core.notices.close keyed by its notice (F1987-6.33).
    // A named row takes an item too, as the box of each Stepper of a settings page is the stepper of its setting key (F1987-7.82).
    const pressedButton = component.behaviors.includes("press") && component.parts.kind === "button" && component.look.icon?.scale === undefined;
    const namedRow = component.parts.kind === "row" && component.element !== null && !params.get(component.element)?.optional;
    const itemPart = pressedButton || namedRow || (!component.behaviors.includes("press") && ["text", "row"].includes(component.parts.kind))
      // A seam is keyed by its stretch, as two stretches of one line are two seams (F1987-8.32).
      || component.parts.kind === "seam" || component.parts.kind === "handle";
    // A text of an optional element name keys its element by the item while the name is given (F1987-30.06).
    const optionalText = component.parts.kind === "text" && params.get(component.element)?.optional === true;
    if (items.length === 1 && (component.element === null || (params.get(component.element)?.optional && !optionalText) || !itemPart)) {
      refuse(name, "an item needs an element name and a press, a text or a row");
    }
    const kind = component.parts.kind;
    if (!PART_KINDS.includes(kind)) refuse(name, `has the part ${kind}`);
    // A text of the clock is drawn by the host from its frame clock: the prefix and the time since the start of the node, as an ElapsedText;
    // it is the text of a text part (F1987-6.98).
    for (const param of component.params.filter((each) => each.clock !== undefined)) {
      if (param.clock !== true) refuse(name, `the parameter ${param.name} has the clock ${param.clock}, which is not true`);
      if (!(kind === "text" && component.parts.text === param.name)) refuse(name, `the clock text ${param.name} is not the text of its part`);
    }
    for (const place of INTOS) {
      const into = component.params.filter((param) => param.into?.includes(place));
      if (into.length > 1) refuse(name, `the parameters ${into.map((param) => param.name).join(" and ")} go into ${place}`);
    }
    // A space is no element; a row, a text and a dot may be no element, as a group of the title bar, the head of a menu that has no name
    // or the dot of a card head; a button is the element of a parameter of the kind element, as every other named part.
    // A progress bar is no element.
    if (kind === "progress" && component.element !== null) refuse(name, "a progress bar has no element name");
    // A mark is no element: the element that holds it names it, as a toast names its kind by its role (F1987-6.33).
    if (kind === "mark" && component.element !== null) refuse(name, "a mark has no element name");
    // A paragraph of runs is no element: the element that holds it names it, as a bubble holds its body (F1987-6.95).
    if (kind === "rich" && component.element !== null) refuse(name, "a paragraph of runs has no element name");
    // A divider is no element: it marks a seam between the parts of its holder, with its label as the name of the separator (F1987-6.98).
    if (kind === "divider" && component.element !== null) refuse(name, "a divider has no element name");
    // A countdown is no element: it is the bar of the time left of the element that holds it (F1987-6.34).
    if (kind === "countdown" && component.element !== null) refuse(name, "a countdown has no element name");
    // A stack is no element: it places the toasts of the window above its status bar (F1987-7.53).
    if (kind === "stack" && component.element !== null) refuse(name, "a stack has no element name");
    // An icon draws a mark of the design, which names nothing: it has no element name and no role (F1987-7.87).
    if (kind === "icon" && (component.element !== null || component.role !== null)) refuse(name, "an icon has no element name and no role");
    // Corners are no element: they mark the rectangle of another element and take no pointer (F1987-8.25).
    if (kind === "corners" && component.element !== null) refuse(name, "corners have no element name");
    // A border is no element: it is the edge of the box that holds it (F1987-8.35).
    if (kind === "border" && component.element !== null) refuse(name, "a border has no element name");
    // A plate takes no pointer and its caller places it (F1987-8.26); a named plate is an element of the role group (F1987-8.29).
    const bare = component.element === null && (kind === "row" || kind === "text" || kind === "dot" || kind === "progress" || kind === "mark"
      || kind === "countdown" || kind === "stack" || kind === "rich" || kind === "divider"
      || kind === "suggest" || kind === "icon" || kind === "corners" || kind === "plate" || kind === "border");
    // A rule is no element either: it marks a seam between parts and names nothing (F1987-7.01).
    const plain = kind === "space" || kind === "rule";
    if (plain ? component.element !== null : !bare && params.get(component.element)?.kind !== "element") {
      refuse(name, plain ? `a ${kind} is no element` : `its element ${component.element} is no parameter of the kind element`);
    }
    if (kind === "rule" && component.role !== null) refuse(name, "a rule has no role");
    if (kind === "rule" && component.params.length > 0) refuse(name, "a rule has no parameter");
    // follow: the flag of a selectable text that, while it is set, shows the end of the text in its scroller in this frame, as the tail
    // view of a shown file follows its end; the component scrolls, so no host code calls a scroll of its own (F1987-36.02).
    if (component.follow !== undefined) {
      const flag = params.get(component.follow);
      if (kind !== "text" || component.look?.selectable !== true) refuse(name, "only a selectable text follows its end");
      if (flag?.kind !== "flag") refuse(name, `the follow ${component.follow} is no flag of the component`);
    }
    if (component.place !== undefined) {
      // A suggestion list is placed at the caret by the page; mygo and gpuikit place their list at the caret of their own field.
      if (kind !== "row" && kind !== "suggest") refuse(name, "only a row or a suggestion list is placed by its caller");
      onlyKeys(name, "the place", component.place, ["position", ...Object.keys(PLACE_LENGTHS), "anchor", "measure", "over"]);
      // over window: the row stands in the top layer of the window, an overlay of mygo, and returns its element for its caller to anchor to.
      if (component.place.over !== undefined && (component.place.over !== "window" || component.parts.placed !== true)) refuse(name, "the place over is window, of a row that returns its element");
      if (component.place.measure !== undefined && component.place.measure !== true) refuse(name, "the place measure is not true");
      if (component.place.position !== undefined && !["absolute", "fixed"].includes(component.place.position)) refuse(name, `the place position ${component.place.position} is not absolute or fixed`);
      if (component.place.anchor !== undefined && component.place.anchor !== true) refuse(name, "the place anchor is not true");
      for (const key of placeLengths(component)) if (params.get(component.place[key])?.kind !== "length") refuse(name, `the place ${key} ${component.place[key]} is no length parameter`);
    }
    if (kind === "text" || kind === "button") {
      // A button may hold text children in place of one label, or an icon; the text of the button names it, and a child shows it.
      onlyKeys(name, "the part", component.parts, kind === "button" ? ["kind", "text", "children", "icon", "badge", "command"] : ["kind", "text", "children"]);
      // command: the command that the button runs, which gpuikit records on its bound element while its caller passes the press, as
      // the Press of mygo records the command (F1987-25.14).
      if (component.parts.command !== undefined && (typeof component.parts.command !== "string" || !/^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)+$/.test(component.parts.command))) {
        refuse(name, `the command ${component.parts.command} is no command name`);
      }
      // A button of an icon may hold a children parameter as its badge, drawn over the top end corner of the button, as the count of the
      // bell (F1987-7.12).
      const { badge } = component.parts;
      if (badge !== undefined && params.get(badge)?.kind !== "children") refuse(name, `its badge ${badge} is no children parameter`);
      if (badge !== undefined && component.parts.icon === undefined) refuse(name, "a badge needs a button of an icon");
      for (const param of paramsOf(component, "children")) {
        // A slot child of a button of children draws its children parameter at the end of the button (F1987-7.38).
        const slotted = Array.isArray(component.parts.children) && component.parts.children.some((child) => child.kind === "slot" && child.children === param.name);
        if (badge !== param.name && component.parts.children !== param.name && !slotted) refuse(name, `the children parameter ${param.name} is drawn by no part`);
      }
      if (params.get(component.parts.text)?.kind !== "text") refuse(name, `its part shows ${component.parts.text}, which is no text parameter`);
      // A button of an icon draws the declared icon of its icon parameter, and its text is its name and its tooltip (F1987-6.9).
      if (component.parts.icon !== undefined && params.get(component.parts.icon)?.kind !== "icon") {
        refuse(name, `its part draws the icon ${component.parts.icon}, which is no icon parameter`);
      }
    } else if (kind === "field") {
      onlyKeys(name, "the part", component.parts, ["kind", "value", "type", "placeholder", "secret", "lines", "maxLength", "label", "suggest", "check"]);
      const { value, type, placeholder, secret, lines, maxLength, label, suggest, check } = component.parts;
      // A field of several lines may show the suggestions of its surface in the suggestion list that suggest names, a component of its
      // family (docs/spec/spec-renderer.md#generic-kinds).
      if (suggest !== undefined) {
        const list = spec.components.find((each) => each.name === suggest);
        if (list?.parts?.kind !== "suggest" || list.family !== component.family) refuse(name, `its field suggest ${suggest} is no suggestion list of its family`);
        if (lines === undefined) refuse(name, "a field of one line shows no suggestion list");
      }
      // A flag that checks the value (check) is read by mygo from the value after the edit of the frame (F1987-7.79).
      if (check !== undefined && params.get(check)?.kind !== "flag") refuse(name, `its field check ${check} is no flag parameter`);
      // A field may mask its one line (secret, a flag), show several lines (lines: the rows, an optional number, and the space step of its
      // padding above and below), hold at most maxLength characters (an optional number) and take an accessible name (label, an optional
      // text) (F1987-6.39).
      if (secret !== undefined && params.get(secret)?.kind !== "flag") refuse(name, `its field secret ${secret} is no flag parameter`);
      if (lines !== undefined) {
        // A field of several lines is at least one row high and grows with its content up to maxRows, an optional number.
        onlyKeys(name, "the field lines", lines, ["rows", "maxRows", "padding"]);
        for (const key of ["rows", ...(lines.maxRows === undefined ? [] : ["maxRows"])]) {
          if (params.get(lines[key])?.kind !== "number" || params.get(lines[key]).optional !== true) refuse(name, `its field ${key} ${lines[key]} is no optional number parameter`);
        }
        if (!(steps.has(lines.padding) && /^u-\d+$/.test(lines.padding))) refuse(name, `its field lines padding ${lines.padding} is no step u- of the scale`);
        if (type !== "text") refuse(name, "a field of several lines is of the type text");
      }
      if (maxLength !== undefined && (params.get(maxLength)?.kind !== "number" || params.get(maxLength).optional !== true)) refuse(name, `its field maxLength ${maxLength} is no optional number parameter`);
      if (label !== undefined && params.get(label)?.kind !== "text") refuse(name, `its field label ${label} is no text parameter`);
      if (params.get(value)?.kind !== "text") refuse(name, `its field shows ${value}, which is no text parameter`);
      if (!FIELD_TYPES.includes(type)) refuse(name, `the field type ${type} is not ${FIELD_TYPES.join(" or ")}`);
      if (placeholder !== undefined && params.get(placeholder)?.kind !== "text") refuse(name, `its field placeholder ${placeholder} is no text parameter`);
    } else if (kind === "range") {
      // A range shows a number value between the number bounds min and max, at the number step when it names one, and has a text label.
      onlyKeys(name, "the part", component.parts, ["kind", "value", "min", "max", "step", "label", "change"]);
      // The change of a range names the callback of the host that runs with the value at each move and once more, done, at the release
      // or a change of the keys (F1987-30.12).
      if (component.parts.change !== undefined && (typeof component.parts.change !== "string" || !/^[a-z][A-Za-z]*$/.test(component.parts.change) || params.has(component.parts.change))) {
        refuse(name, `its range change ${component.parts.change} is no free name of a callback`);
      }
      for (const key of ["value", "min", "max", "step"]) {
        const param = component.parts[key];
        if ((key !== "step" || param !== undefined) && params.get(param)?.kind !== "number") refuse(name, `its range ${key} ${param} is no number parameter`);
      }
      if (params.get(component.parts.label)?.kind !== "text") refuse(name, `its range label ${component.parts.label} is no text parameter`);
      if (params.get(component.element).optional === true) refuse(name, "the element of a range is not optional");
    } else if (kind === "radios") {
      // The radios show the choices of an options parameter, check the one of a value parameter and are each the item, a button part
      // of an element name of its own; a value that the spec gives is one of the choices that the spec gives.
      onlyKeys(name, "the part", component.parts, ["kind", "options", "now", "item"]);
      const { options, now, item } = component.parts;
      if (params.get(options)?.kind !== "options") refuse(name, `its radios show ${options}, which is no options parameter`);
      if (params.get(now)?.kind !== "value") refuse(name, `its radios check ${now}, which is no value parameter`);
      const choices = params.get(options).default;
      const chosen = params.get(now).default;
      if (choices !== undefined && chosen !== undefined && !choices.some((choice) => choice.value === chosen)) {
        refuse(name, `now ${chosen} is no value of the options`);
      }
      if (item === null || typeof item !== "object") refuse(name, "its radios have no item");
      onlyKeys(name, "the item", item, ["element", "look", "states", "count", "design"]);
      if (params.get(item.element)?.kind !== "element" || item.element === component.element) refuse(name, `the element ${item.element} of its item is no other parameter of the kind element`);
      // The count of an item is the number count of its choice after its text, a text of its own look that the state checked recolors,
      // as the count of a category chip of Browse (.bl-cat span of the design, F1987-17.01).
      if (item.count !== undefined) {
        if (item.count === null || typeof item.count !== "object") refuse(name, "the item count is no object");
        onlyKeys(name, "the item count", item.count, ["look", "states", "design"]);
        onlyKeys(name, "the item count look", item.count.look ?? {}, ["font", "size", "color"]);
        for (const state of item.count.states ?? []) {
          onlyKeys(name, `the item count state ${state.state}`, state, ["state", "look", "design"]);
          if (state.state !== "checked") refuse(name, `the item count has the state ${state.state}`);
          onlyKeys(name, "the item count state checked look", state.look, ["color"]);
        }
      }
      if (component.role !== "radiogroup") refuse(name, "radios need the role radiogroup");
    } else if (kind === "select") {
      // A select shows the choices of an options parameter and the one of a value parameter in its box, its chevron after it, and lists
      // the choices in its list, each the item, an option of an element name of its own (F1987-6.19).
      onlyKeys(name, "the part", component.parts, ["kind", "options", "now", "chevron", "list", "item", "value"]);
      const { options, now, chevron, list, item } = component.parts;
      if (params.get(options)?.kind !== "options") refuse(name, `its select shows ${options}, which is no options parameter`);
      if (params.get(now)?.kind !== "value") refuse(name, `its select chooses ${now}, which is no value parameter`);
      const choices = params.get(options).default;
      const chosen = params.get(now).default;
      if (choices !== undefined && chosen !== undefined && !choices.some((choice) => choice.value === chosen)) {
        refuse(name, `now ${chosen} is no value of the options`);
      }
      if (chevron === null || typeof chevron !== "object") refuse(name, "its select has no chevron");
      if (list === null || typeof list !== "object") refuse(name, "its select has no list");
      if (item === null || typeof item !== "object") refuse(name, "its select has no item");
      onlyKeys(name, "the item", item, ["element", "look", "check", "hint", "states", "design"]);
      if (params.get(item.element)?.kind !== "element" || item.element === component.element) refuse(name, `the element ${item.element} of its item is no other parameter of the kind element`);
      // The text of the chosen choice in the box may be an element of its own, as the settings expose it (F1987-6.30).
      const { value } = component.parts;
      if (value !== undefined) {
        if (value === null || typeof value !== "object") refuse(name, "its select value is no object");
        onlyKeys(name, "the value", value, ["element"]);
        if (params.get(value.element)?.kind !== "element" || [component.element, item.element].includes(value.element)) {
          refuse(name, `the element ${value.element} of its value is no other parameter of the kind element`);
        }
      }
      if (component.role !== "combobox") refuse(name, "a select needs the role combobox");
    } else if (kind === "row") {
      // A row that its caller places (placed: true) is a box that the caller sizes, reads the hover of and moves, as the stack places the
      // box of a toast, so mygo returns its element (F1987-7.50).
      // A row of the role listbox names its accessible name, a text parameter that is always given, in label (F1987-6.61).
      // A named row may be labelled by a text parameter, its accessible name in place of its element name (F1987-6.45), as the box of a
      // Stepper by the label of its setting (F1987-7.83).
      // A row of rows is the box of the rows of a List: the host draws each row of its window in the row box rows, a row of children of
      // the same family, and scrolls them (docs/spec/spec-renderer.md#windowed-lists).
      onlyKeys(name, "the part", component.parts, ["kind", "children", "placed", "label", "rows", "scroll", "markup", "classes"]);
      // markup and classes: a copy of a part of the page, whose markup and classes are texts of its caller, as the top layer of the page
      // hosts draws a part of the main page at its box; mygo and gpuikit draw their top layer from their own tree (F1987-36.10).
      for (const key of ["markup", "classes"]) {
        if (component.parts[key] !== undefined && params.get(component.parts[key])?.kind !== "text") refuse(name, `the ${key} ${component.parts[key]} is no text parameter`);
      }
      // A row holds a children parameter, or a list of nested parts whose slots draw each children parameter (F1987-18.00).
      const list = rowChildren(component);
      if (list === undefined && params.get(component.parts.children)?.kind !== "children") refuse(name, `its row holds ${component.parts.children}, which is no children parameter`);
      for (const param of list === undefined ? [] : paramsOf(component, "children")) {
        if (eachChild(list).filter((child) => child.kind === "slot" && child.children === param.name).length !== 1) refuse(name, `the children parameter ${param.name} is drawn by no part`);
      }
      if (component.parts.rows !== undefined && (typeof component.parts.rows !== "string" || component.kind !== "List")) refuse(name, "only the row of a List has a row box of its rows");
      // The scroll box of a List is the column of a scroll parameter that its host draws its rows in (F2117).
      if (component.parts.scroll !== undefined && (typeof component.parts.scroll !== "string" || component.kind !== "List")) refuse(name, "only the row of a List has a scroll box");
      if (component.parts.placed !== undefined && component.parts.placed !== true) refuse(name, "the part placed is not true");
      const { label } = component.parts;
      if (component.role === "listbox" && label === undefined) refuse(name, "a row of the role listbox needs a label");
      // A row of no element name of the role group names its group by a text parameter, as the frame of the group split buttons is named
      // by its two buttons (F1987-8.21).
      if (bare && component.role === "group" && label === undefined) refuse(name, "a group row of no element name needs a label");
      if (component.role === "dialog" && label === undefined) refuse(name, "a row of the role dialog needs a label");
      if (label !== undefined && params.get(label)?.kind !== "text") refuse(name, `its row is labelled by ${label}, which is no text parameter`);
      if (component.role === "listbox" && label !== undefined && (params.get(label).optional || params.get(label).into !== undefined)) {
        refuse(name, `its label ${label} is no text parameter that is always given`);
      }
      // A row of no element name may be a group named by a text parameter, as the box of the rows of a section is named after it; it is no
      // element of the binder, so no command reaches it, and the accessibility tree reads its role and its name.
      if (label !== undefined && bare && component.role !== "group" && component.role !== "list") refuse(name, "a row of a label needs the role group or list");
      // A list is named by its label, as the accessibility tree reads a list by its name.
      if (component.role === "list" && label === undefined) refuse(name, "a list needs a label");
    } else if (kind === "toggle") {
      // A toggle has its knob and no other part key; its label is its parameter.
      onlyKeys(name, "the part", component.parts, ["kind", "knob", "checked", "disabled"]);
    } else if (kind === "dot") {
      // A dot of an element has the role image, a text parameter as its label and may have another as its item, which tells it from the
      // dots of the same name; a dot of no element has none of them (F1987-6.8).
      onlyKeys(name, "the part", component.parts, ["kind", "label", "item"]);
      const { label, item } = component.parts;
      if (bare) {
        if (component.role !== null) refuse(name, "a dot of no element has no role");
        if (label !== undefined) refuse(name, "a dot of no element has no label");
        if (item !== undefined) refuse(name, "a dot of no element has no item");
      } else {
        if (params.get(component.element).optional === true) refuse(name, "the element of a dot is not optional");
        if (component.role !== "image") refuse(name, "a dot of an element needs the role image");
        if (label === undefined) refuse(name, "a dot of an element needs a label");
        if (params.get(label)?.kind !== "text") refuse(name, `its label ${label} is no text parameter`);
        if (item !== undefined && params.get(item)?.kind !== "text") refuse(name, `its item ${item} is no text parameter`);
      }
    } else if (kind === "progress") {
      // A progress bar has the role progressbar and fills the share of its fraction parameter (F1987-6.22).
      onlyKeys(name, "the part", component.parts, ["kind", "fraction"]);
      if (params.get(component.parts.fraction)?.kind !== "fraction") refuse(name, `its bar fills ${component.parts.fraction}, which is no fraction parameter`);
      if (component.role !== "progressbar") refuse(name, "a progress bar needs the role progressbar");
    } else if (kind === "mark") {
      // A mark draws the declared icon of an icon parameter, and may turn while a flag parameter is set, as the mark of a progress notice
      // turns while the work runs (F1987-6.33).
      onlyKeys(name, "the part", component.parts, ["kind", "icon", "turn", "label"]);
      if (params.get(component.parts.icon)?.kind !== "icon") refuse(name, `its mark draws ${component.parts.icon}, which is no icon parameter`);
      const turn = component.parts.turn;
      if (turn !== undefined && (params.get(turn)?.kind !== "flag" || params.get(turn).state !== undefined)) refuse(name, `its mark turns by ${turn}, which is no flag parameter`);
      // A mark of an image may be an image of the role image named by its label, as the logo of the home is soksak (F1987-34.07).
      const { label } = component.parts;
      if (label !== undefined || component.role !== null) {
        if (component.role !== "image" || component.look.image !== true) refuse(name, "only a mark of an image has a role, image");
        if (params.get(label)?.kind !== "text" || params.get(label).optional === true) refuse(name, `its image is named by ${label}, which is no text parameter that is always given`);
      }
    } else if (kind === "divider") {
      // A divider draws the text of its label between two lines; a divider of an empty label draws one line (F1987-6.98).
      onlyKeys(name, "the part", component.parts, ["kind", "label"]);
      if (params.get(component.parts.label)?.kind !== "text") refuse(name, `its divider shows ${component.parts.label}, which is no text parameter`);
      if (component.role !== null) refuse(name, "a divider has no role");
    } else if (kind === "rich") {
      // A text of runs draws the blocks of a blocks parameter, the runs of each inline (F1987-6.95, F1987-6.96).
      onlyKeys(name, "the part", component.parts, ["kind", "blocks"]);
      if (params.get(component.parts.blocks)?.kind !== "blocks") refuse(name, `its text draws ${component.parts.blocks}, which is no blocks parameter`);
      if (component.role !== null) refuse(name, "a paragraph of runs has no role");
    } else if (kind === "countdown") {
      // A countdown shrinks from the share left of a fraction parameter to none over the milliseconds of a number parameter, and stands
      // while a flag parameter holds it (F1987-6.34).
      onlyKeys(name, "the part", component.parts, ["kind", "left", "time", "hold"]);
      const { left, time, hold } = component.parts;
      if (params.get(left)?.kind !== "fraction") refuse(name, `its countdown shrinks from ${left}, which is no fraction parameter`);
      if (params.get(time)?.kind !== "number") refuse(name, `its countdown runs for ${time}, which is no number parameter`);
      if (params.get(hold)?.kind !== "flag" || params.get(hold).state !== undefined) refuse(name, `its countdown stands by ${hold}, which is no flag parameter`);
      if (component.role !== null) refuse(name, "a countdown has no role");
    } else if (kind === "stack") {
      // A stack places its children in the form of a choice parameter: the form center centers it and its children, the form deck lifts
      // each child behind the front one until a flag parameter spreads them (F1987-7.53).
      onlyKeys(name, "the part", component.parts, ["kind", "form", "center", "deck", "spread", "children"]);
      const { form, center, deck, spread, children } = component.parts;
      if (params.get(form)?.kind !== "choice") refuse(name, `its stack takes its form from ${form}, which is no choice parameter`);
      if (!params.get(form).values.includes(center)) refuse(name, `its stack centers the form ${center}, which is no value of ${form}`);
      if (!params.get(form).values.includes(deck) || deck === center) refuse(name, `its stack stacks the form ${deck}, which is no other value of ${form}`);
      if (params.get(spread)?.kind !== "flag" || params.get(spread).state !== undefined) refuse(name, `its stack spreads by ${spread}, which is no flag parameter`);
      if (params.get(children)?.kind !== "children") refuse(name, `its stack holds ${children}, which is no children parameter`);
      if (component.role !== null) refuse(name, "a stack has no role");
    } else if (kind === "suggest") {
      // A suggestion list is the list of the suggestions of a text area: its box, as the list of a select, and its row, which the item of
      // the suggest of the spec fills; the marked row is highlighted (docs/spec/spec-renderer.md#generic-kinds). It is no element and takes
      // no parameter: each host draws it from the suggestions of its surface.
      onlyKeys(name, "the part", component.parts, ["kind", "list", "item"]);
      const { list, item } = component.parts;
      if (list === null || typeof list !== "object") refuse(name, "its suggestion list has no list");
      if (item === null || typeof item !== "object") refuse(name, "its suggestion list has no item");
      onlyKeys(name, "the item", item, ["look", "states", "design"]);
      if (component.element !== null) refuse(name, "a suggestion list has no element name");
      // The lengths of its place are the only parameters of a suggestion list, which the page reads in Place (F1987-36.09).
      if (component.params.some((param) => !placeLengths(component).some((key) => component.place[key] === param.name))) refuse(name, "a suggestion list takes no parameter but the lengths of its place");
      if (component.role !== null) refuse(name, "a suggestion list has no role");
    } else if (kind === "icon") {
      // The icon of an icon part is fixed by its look, so it takes no parameter; or a table of the spec chooses it by the value of its one
      // choice parameter, the same table on every host, as the mark of a notice draws notice-<kind> (F1987-12.18).
      onlyKeys(name, "the part", component.parts, ["kind", "icon", "icons", "turn"]);
      const { icon: choice, icons, turn } = component.parts;
      // A turn turns the icon of one value of the choice once in each period, a chrome metric of seconds, as the ring of a progress notice;
      // reduced motion stands it still on every host (F1987-12.19).
      if (turn !== undefined) {
        if (choice === undefined) refuse(name, "a turn needs the choice of an icon table");
        onlyKeys(name, "the turn", turn, ["value", "period"]);
        if (!(params.get(choice)?.values ?? []).includes(turn.value)) refuse(name, `the turn value ${turn.value} is no value of ${choice}`);
        if (!/^\d*\.?\d+s$/.test(declaration.chrome?.[turn.period] ?? "")) refuse(name, `the turn period ${turn.period} is no chrome metric of seconds`);
      }
      if (choice === undefined) {
        if (icons !== undefined) refuse(name, "an icon table needs the choice parameter icon that reads it");
        if (component.params.length > 0) refuse(name, "an icon has no parameter");
      } else {
        const param = params.get(choice);
        if (param?.kind !== "choice") refuse(name, `its icon table reads ${choice}, which is no choice parameter`);
        if (component.params.length > 1) refuse(name, "an icon of a table has no parameter but its choice");
        if (icons === null || typeof icons !== "object" || Array.isArray(icons)) refuse(name, "an icon of a choice needs the table icons");
        for (const value of param.values) if (!Object.hasOwn(icons, value)) refuse(name, `the icon table has no icon for the value ${value} of ${choice}`);
        for (const [value, icon] of Object.entries(icons)) {
          if (!param.values.includes(value)) refuse(name, `the icon table has the value ${value}, which is no value of ${choice}`);
          if (!Object.hasOwn(declaration.icons ?? {}, icon)) refuse(name, `the icon table names ${icon} for ${value}, which is no declared icon`);
        }
      }
    } else if (kind === "corners") {
      onlyKeys(name, "the part", component.parts, ["kind"]);
      if (component.role !== null) refuse(name, "corners have no role");
      if (component.params.length > 0) refuse(name, "corners take no parameter: the caller gives the rectangle");
    } else if (kind === "border") {
      onlyKeys(name, "the part", component.parts, ["kind"]);
      if (component.role !== null) refuse(name, "a border has no role");
      if (component.params.length > 0) refuse(name, "a border takes no parameter: the caller places its box");
    } else if (kind === "plate") {
      onlyKeys(name, "the part", component.parts, ["kind", "label", "shape"]);
      const named = component.element !== null;
      if (!named && component.role !== null) refuse(name, "a plate has no role");
      if (named && component.role !== "group") refuse(name, "a named plate has the role group");
      if (named && params.get(component.parts.label)?.kind !== "text") refuse(name, "a named plate needs the text parameter of its label");
      if (!named && (component.parts.label !== undefined || component.parts.shape !== undefined)) refuse(name, "a plate of no name has no label and no shape");
      if (component.parts.shape !== undefined && !/^[a-z]+$/.test(component.parts.shape)) refuse(name, `the shape ${component.parts.shape} is no lower-case word`);
      for (const param of component.params.filter((each) => each.name !== component.element && each.name !== component.parts.label)) {
        if (param.kind !== "flag" || param.state !== undefined) refuse(name, `a plate takes flag parameters only, and ${param.name} is no flag`);
      }
    } else if (kind === "seam") {
      // A seam is an element of the role separator: its axis is a choice of x and y, its grip and held flags (F1987-8.32).
      onlyKeys(name, "the part", component.parts, ["kind", "axis", "grip", "held"]);
      if (component.role !== "separator") refuse(name, "a seam has the role separator");
      const axis = params.get(component.parts.axis);
      if (axis?.kind !== "choice" || axis.values.join(",") !== "x,y") refuse(name, "the axis of a seam is a choice parameter of the values x and y");
      for (const key of ["grip", "held"]) {
        if (params.get(component.parts[key])?.kind !== "flag") refuse(name, `the ${key} of a seam is a flag parameter`);
      }
      const known = [component.element, component.parts.axis, component.parts.grip, component.parts.held, ...paramsOf(component, "item").map((param) => param.name)];
      if (paramsOf(component, "item").length !== 1) refuse(name, "a seam is keyed by an item parameter");
      for (const param of component.params) if (!known.includes(param.name)) refuse(name, `a seam takes no parameter ${param.name}`);
      if (component.behaviors.join(",") !== "press,doublePress,drag") refuse(name, "a seam has the gestures press, doublePress and drag");
    } else if (kind === "handle") {
      // A handle is a button of its text, which drops its start padding while its lead flag is set (F1987-8.36).
      // Its fold flag, when it has one, drops the padding at both ends, as the name of a group card in the ham stage (docs/spec/groups.md#headers).
      onlyKeys(name, "the part", component.parts, ["kind", "text", "lead", "fold"]);
      if (component.role !== "button") refuse(name, "a handle has the role button");
      if (params.get(component.parts.text)?.kind !== "text") refuse(name, "the text of a handle is a text parameter");
      if (params.get(component.parts.lead)?.kind !== "flag") refuse(name, "the lead of a handle is a flag parameter");
      if (component.parts.fold !== undefined && params.get(component.parts.fold)?.kind !== "flag") refuse(name, "the fold of a handle is a flag parameter");
      if (paramsOf(component, "item").length !== 1) refuse(name, "a handle is keyed by an item parameter");
      const known = [component.element, component.parts.text, component.parts.lead, ...(component.parts.fold === undefined ? [] : [component.parts.fold]), ...paramsOf(component, "item").map((param) => param.name)];
      for (const param of component.params) if (!known.includes(param.name)) refuse(name, `a handle takes no parameter ${param.name}`);
      if (component.behaviors.join(",") !== "press,doublePress,drag") refuse(name, "a handle has the gestures press, doublePress and drag");
    } else if (kind === "image") {
      // An image shows its image parameter, named by its text label, with the role image; its edge is a line of bw in a theme token
      // and its corner a radius step, and it has no state (F1987-8.62).
      onlyKeys(name, "the part", component.parts, ["kind", "source", "label"]);
      if (params.get(component.parts.source)?.kind !== "image") refuse(name, `its source ${component.parts.source} is no image parameter`);
      if (params.get(component.parts.label)?.kind !== "text") refuse(name, `its label ${component.parts.label} is no text parameter`);
      if (component.role !== "image") refuse(name, "an image needs the role image");
    } else onlyKeys(name, "the part", component.parts, ["kind"]);
    if (component.role === "separator" && kind !== "divider" && kind !== "seam") refuse(name, "the role separator needs a divider or a seam part");
    if (kind !== "image" && component.params.some((param) => param.kind === "image")) refuse(name, "an image parameter needs an image part");
    if (component.role === "image" && kind !== "dot" && kind !== "image" && !(kind === "mark" && component.look.image === true)) refuse(name, "the role image needs a dot, an image part or a mark of an image");
    if (component.role === "progressbar" && kind !== "progress") refuse(name, "the role progressbar needs a progress part");
    if (component.role === "tab" && kind !== "button") refuse(name, "a tab part needs the part button");
    if (component.role === "radio" && kind !== "button") refuse(name, "a radio part needs the part button");
    if (component.role === "radiogroup" && kind !== "radios") refuse(name, "the role radiogroup needs the part radios");
    if (component.role === "combobox" && kind !== "select") refuse(name, "the role combobox needs the part select");
    // A link is a named text whose parameter into href holds its address, the anchor a of the page; a title is the tooltip of an element,
    // which gpuikit gives the id of its element name.
    const href = intoOf(component, "href");
    const title = intoOf(component, "title");
    if (component.role === "link" && kind !== "text") refuse(name, "a link needs a text part");
    if ((component.role === "link") !== (href !== undefined)) refuse(name, "a link needs a parameter into href, and a parameter into href the role link");
    if ((component.targets?.page?.tag === "a") !== (href !== undefined)) refuse(name, "the page tag a needs a parameter into href, and a parameter into href the page tag a");
    // A title of a text of an optional element name is the tooltip of its box, named or not (F1987-30.06).
    const titledText = href === undefined && kind === "text" && childrenOf(component) !== undefined && component.element !== null;
    if ((href !== undefined || title !== undefined) && (component.element === null || (params.get(component.element)?.optional && !titledText))) {
      refuse(name, `a parameter into ${href !== undefined ? "href" : "title"} needs an element name`);
    }
    // An accessible name of its own, and a title that may be absent, stand on a pressed element of an element name.
    const spoken = intoOf(component, "label");
    const pressPart = component.behaviors.includes("press") && component.element !== null && !params.get(component.element)?.optional && kind === "button";
    if (spoken !== undefined && !pressPart) refuse(name, "a parameter into label needs a button part of an element name and a press");
    // A named row takes a title that may be absent too, as a chip of a missing plugin names the plugin in its tooltip (F1987-25.32).
    const namedRowPart = kind === "row" && component.element !== null && !params.get(component.element)?.optional;
    if (title?.optional && !pressPart && !namedRowPart && !titledText) refuse(name, "an optional parameter into title needs a button part of an element name and a press, or a named row");
    if (title !== undefined && component.look.wrap === "elide-start") refuse(name, "a text cut at its start has its text as its title");
    // A title of the component is the tooltip of a pressed element, a template whose {<param>} names a text parameter that is always
    // given; one state of a flag may hold its own title, which the element shows while its flag is set, as the toggle of a tab overlay
    // shows the pressed-state title template of the control (docs/spec/components/controls.json) while it is pressed.
    if (component.title !== undefined) {
      if (typeof component.title !== "string" || component.title === "") refuse(name, "the title is no text");
      if (title !== undefined) refuse(name, "a title stands with no parameter into title");
      if (component.element === null || params.get(component.element)?.optional || !component.behaviors.includes("press")) {
        refuse(name, "a title needs an element name and a press");
      }
    }
    const titled = component.states.filter((state) => state.title !== undefined);
    for (const state of titled) {
      if (!Object.hasOwn(FLAG_STATES, state.state)) refuse(name, `the state ${state.state} holds a title, which only a state of a flag holds`);
      if (component.title === undefined) refuse(name, `the title of the state ${state.state} needs the title of the component`);
      if (typeof state.title !== "string" || state.title === "") refuse(name, `the title of the state ${state.state} is no text`);
    }
    if (titled.length > 1) refuse(name, "only one state holds a title");
    for (const template of [component.title, ...titled.map((state) => state.title)].filter((value) => value !== undefined)) {
      for (const [, named] of template.matchAll(/\{([^}]*)\}/g)) {
        const param = params.get(named);
        if (param?.kind !== "text" || param.optional || param.into !== undefined) refuse(name, `the title names ${named}, which is no text parameter`);
      }
    }
    if (kind === "button" && component.role !== "button" && component.role !== "radio" && component.role !== "tab") refuse(name, "a button part needs the role button");
    if (kind === "field" && component.role !== "textbox" && component.role !== "spinbutton") refuse(name, "a field part needs the role textbox or spinbutton");
    if (component.role === "spinbutton" && (kind !== "field" || component.parts.type !== "number")) refuse(name, "the role spinbutton needs a field part of the type number");
    if (component.role === "textbox" && kind !== "field") refuse(name, "the role textbox needs a field part");
    if (kind === "range" && component.role !== "slider") refuse(name, "a range part needs the role slider");
    if (component.role === "slider" && kind !== "range") refuse(name, "the role slider needs a range part");
    // A number is read by a range.
    for (const param of paramsOf(component, "number")) {
      // A countdown reads its time left by a number (F1987-6.34).
      const counted = kind === "countdown" && component.parts.time === param.name;
      const field = kind === "field" && (component.parts.lines?.rows === param.name || component.parts.lines?.maxRows === param.name || component.parts.maxLength === param.name);
      if (!counted && !field && (kind !== "range" || !["value", "min", "max", "step"].some((key) => component.parts[key] === param.name))) {
        refuse(name, `the number parameter ${param.name} is read by no range and no field`);
      }
      if (param.optional && !field) refuse(name, `the number parameter ${param.name} is optional only on a field`);
    }
    // A heading and a paragraph are texts; the level of a heading is its rank, one to six.
    if (["heading", "paragraph"].includes(component.role) && kind !== "text") refuse(name, `the role ${component.role} needs a text part`);
    // A row of no element name has no role, and a text of no element name has no role but paragraph, which no target records as a role
    // of an element; gpuikit records a heading only through Bound on a named element, so a heading needs an element name.
    if (bare && component.role === "heading") refuse(name, "a heading needs an element name");
    if (bare && component.role !== null && !(kind === "text" && component.role === "paragraph") && kind !== "progress"
      && !(kind === "row" && ["group", "list"].includes(component.role) && component.parts.label !== undefined) && !(kind === "mark" && component.role === "image")) {
      refuse(name, `a ${kind} without an element has no role`);
    }
    if (kind === "row" && !bare && !ROW_ROLES.includes(component.role)) refuse(name, `a row of an element needs the role ${ROW_ROLES.slice(0, -1).join(", ")} or ${ROW_ROLES.at(-1)}`);
    if (component.role === "listbox" && kind !== "row") refuse(name, "the role listbox needs a row part");
    if (component.role === "listbox" && params.get(component.element)?.optional) refuse(name, "the element of a listbox is not optional");
    if (["listitem", "status", "row", "tablist"].includes(component.role) && (kind !== "row" || bare)) refuse(name, `the role ${component.role} needs a row of an element name`);
    if (component.role === "heading" && !(Number.isInteger(component.level) && component.level >= 1 && component.level <= 6)) {
      refuse(name, "a heading needs a level of one to six");
    }
    if (component.role !== "heading" && component.level !== undefined) refuse(name, "a level needs the role heading");
    const tagged = component.targets?.page?.tag;
    if (["heading", "paragraph"].includes(component.role) && tagged !== undefined) refuse(name, `has both the role ${component.role} and the page tag ${tagged}`);
    const color = (where, value) => {
      // A color of a mix step mixes two theme colors, and a color of an alpha step is a theme color at that opacity.
      if (value !== null && typeof value === "object") {
        // A mode color is the color of an icon of a scale only, which the button of the icon reads before its look (F1987-6.24).
        if (value.mode !== undefined) refuse(name, `${where} color mode ${value.mode} needs an icon of a scale`);
        // A chrome color is a declared color of the chrome, the same in every theme, as the letter of a mark is mark-fg (F1987-34.05).
        if (value.chrome !== undefined) {
          onlyKeys(name, `${where} color`, value, ["chrome"]);
          if (!/^#[0-9a-f]{6}$/i.test(String(chrome[value.chrome]))) refuse(name, `${where} color chrome ${value.chrome} is no chrome color`);
          return;
        }
        // A hue color is the hue of the hash of a text parameter at a chrome share of saturation and of lightness, as the mark of a
        // project draws the hue of its id (F1987-34.05).
        if (value.hue !== undefined) {
          onlyKeys(name, `${where} color`, value, ["hue", "saturation", "lightness"]);
          if (params.get(value.hue)?.kind !== "text" || params.get(value.hue).optional === true) refuse(name, `${where} color hue ${value.hue} is no text parameter that is always given`);
          for (const key of ["saturation", "lightness"]) if (!/%$/.test(chrome[value[key]] ?? "")) refuse(name, `${where} color ${key} ${value[key]} is no chrome share`);
          return;
        }
        const kind = value.mix !== undefined ? "mix" : value.alpha !== undefined ? "alpha" : null;
        if (kind === null) refuse(name, `${where} color names no mix and no alpha`);
        onlyKeys(name, `${where} color`, value, kind === "mix" ? ["mix", "of", "with"] : ["alpha", "of"]);
        // A mix or an alpha may also be a chrome metric of a share, as set-seg-on-mix gives the ring of a chosen segment and
        // set-hover-edge-mix the border of a hovered select (F1987-6.20).
        const share = !steps.has(value[kind]) && /%$/.test(chrome[value[kind]] ?? "");
        if (!(steps.has(value[kind]) && value[kind].startsWith(`${kind}-`)) && !share) {
          refuse(name, `${where} color ${kind} ${value[kind]} is no step ${kind}- of the scale and no chrome share`);
        }
        for (const key of kind === "mix" ? ["of", "with"] : ["of"]) if (!tokens.has(value[key])) refuse(name, `${where} color ${key} ${value[key]} is no theme token`);
        return;
      }
      if (params.get(value)?.kind === "color") return;
      // A color of a tone is the color field of the objects of the tone (F1987-6.26).
      if (params.get(value)?.kind === "tone") {
        if (typeof params.get(value).default !== "object") refuse(name, `${where} color ${value} is a tone of tokens, which only a fill reads`);
        return;
      }
      if (THEME_COLORS.includes(value)) return;
      if (!tokens.has(value)) refuse(name, `${where} color ${value} is no color parameter and no theme token`);
    };
    // The structure fields of a look: each is checked once, for a row and for a text alike.
    const structure = (where, value) => {
      if (value.padding !== undefined) {
        if (!Array.isArray(value.padding) || value.padding.length < 1 || value.padding.length > 4) refuse(name, `${where} padding holds one to four sides`);
        for (const side of value.padding) {
          if (side !== "u-0" && !(steps.has(side) && side.startsWith("u-")) && !Object.hasOwn(chrome, side)) {
            refuse(name, `${where} padding ${side} is no step u- of the scale and no chrome metric`);
          }
        }
        if (value.padX !== undefined) refuse(name, `${where} has both padding and padX`);
      }
      if (value.margin !== undefined) {
        if (!Array.isArray(value.margin) || value.margin.length < 1 || value.margin.length > 4) refuse(name, `${where} margin holds one to four sides`);
        for (const side of value.margin) {
          if (side !== "u-0" && !(steps.has(side) && side.startsWith("u-")) && !Object.hasOwn(chrome, side)) {
            refuse(name, `${where} margin ${side} is no step u- of the scale and no chrome metric`);
          }
        }
      }
      for (const key of WIDTH_KEYS) {
        // A ratio width is a declared ratio of the scale times the width of the holder (F1987-6.85).
        if (value[key] !== null && typeof value[key] === "object") {
          onlyKeys(name, `${where} ${key}`, value[key], ["ratio"]);
          if (!(steps.has(value[key].ratio) && value[key].ratio.startsWith("ratio-"))) refuse(name, `${where} ${key} ratio ${value[key].ratio} is no ratio of the scale`);
          continue;
        }
        // The minWidth of a box of a text may be a chrome metric, as the count badge of the bell is at least as wide as high (F1987-6.23).
        // A row may be as wide as a chrome metric, as the settings menu is set-menu-w wide (F1987-7.37).
        // A text may be as wide as a chrome metric too, as the mark of a notice is notice-glyph wide (F1987-12.10).
        const boxMetric = ((key === "minWidth" && isBox(value)) || ((kind === "row" || kind === "text") && where === "the look" && key === "width"))
          && typeof value[key] === "string" && Object.hasOwn(chrome, value[key]);
        // The width fill is as wide as the holder, which each host draws itself (F1987-6.68, F1987-7.38).
        const fill = key === "width" && value[key] === "fill";
        // The width of a row may be a chrome metric, as the action column of a plugin row is set-control-w wide (F1987-8.04).
        // The maxWidth of a row may be a chrome metric too, as the launcher column of the home is at most home-w wide (F1987-34.09).
        const rowMetric = (key === "width" || key === "maxWidth") && component.parts.kind === "row" && typeof value[key] === "string" && Object.hasOwn(chrome, value[key]);
        if (value[key] !== undefined && !boxMetric && !fill && !rowMetric && !(typeof value[key] === "string" && steps.has(value[key]) && value[key].startsWith("w-"))) {
          refuse(name, `${where} ${key} ${value[key]} is no width step w- of the scale${isBox(value) ? " and no chrome metric" : ""}${key === "width" ? " and not fill" : ""}`);
        }
      }
      if (value.width !== undefined && paramsOf(component, "size").length > 0) refuse(name, `${where} has both width and a size parameter`);
      if (value.shrink !== undefined) {
        if (where !== "the look") refuse(name, `${where} has the field shrink, which only the look of the part takes`);
        if (!SHRINKS.includes(value.shrink)) refuse(name, `${where} shrink ${value.shrink} is not width, height or both`);
        // A least size of its own and a least size of zero are two answers to one question.
        if (value.shrink !== "height" && value.minWidth !== undefined) refuse(name, `${where} has both shrink ${value.shrink} and minWidth`);
        if (value.shrink !== "width" && value.minHeight !== undefined) refuse(name, `${where} has both shrink ${value.shrink} and minHeight`);
        if (value.grow === true) refuse(name, "a row of grow shrinks already");
      }
    };
    // A height of the line of a text step and twice a space step, u-0 for none.
    const textHeight = (height) => {
      onlyKeys(name, "the look height", height, ["text", "space"]);
      if (!steps.has(`line-${height.text}`)) refuse(name, `the look height text ${height.text} is no text step of the scale`);
      if (height.space !== "u-0" && !(steps.has(height.space) && height.space.startsWith("u-"))) {
        refuse(name, `the look height ${height.space} is no step u- of the scale`);
      }
    };
    // The self alignment of a text, a button or a row: one of SELF_ALIGNS, on the outer element of the part, which is the box of a text of a
    // box and the pressed element of a button (F1987-6.83, 6.84). A button of an icon draws it by no writer yet and refuses it by name.
    const selfAlign = (where, value) => {
      if (value.alignSelf === undefined) return;
      if (!Object.hasOwn(SELF_ALIGNS, value.alignSelf)) refuse(name, `${where} alignSelf ${value.alignSelf} is not start, center, end or stretch`);
      if (!["text", "row", "button"].includes(kind)) refuse(name, `${where} alignSelf needs a text, a button or a row part; the writers of a ${kind} do not draw it yet`);
      if (kind === "button" && component.look.icon !== undefined) refuse(name, `${where} alignSelf of a button of an icon is not written yet`);
    };
    // The look of the part itself may also hold an indent, the frame and a self alignment; a state, a modifier and the text look of a row
    // hold none of them.
    const look = (where, value, box = false, part = false) => {
      // The sides of every part are padding; pad, an old second name of the sides of a box, is refused by name.
      if (value.pad !== undefined) refuse(name, `${where} pad is no field: a box names its sides in padding`);
      onlyKeys(name, where, value, [...LOOK_KEYS, ...(box ? [...BOX_KEYS, "border", ...TEXT_BOX_KEYS] : []), ...(part ? ["indent", "frame", "grow", "alignSelf"] : []),
        ...(part && kind === "button" ? ["align", "height"] : [])]);
      // A text that grows takes the rest of its row from no width, as CSS flex 1, and gives it back first (F1987-7.08).
      if (value.grow !== undefined && value.grow !== 1) refuse(name, `${where} grow ${value.grow} is not 1`);
      if (value.grow === 1 && value.wrap === "none") refuse(name, `${where}: a text that grows is no line that does not shrink`);
      structure(where, value);
      selfAlign(where, value);
      // The row gap gapY is the second gap of a row of a gap: the column gap is gap (F1987-25.35).
      if (value.gapY !== undefined && (kind !== "row" || value.gap === undefined)) refuse(name, `${where} gapY needs a row with a gap`);
      if (value.gapY !== undefined) metric(name, "gapY", value.gapY, where);
      for (const key of ["font", "size", "line"]) if (value[key] !== undefined) metric(name, key, value[key], where);
      // A size of the scale has its line of the scale, and a line of the scale its size of the scale.
      if (steps.has(value.size) && value.line !== undefined && !steps.has(value.line)) {
        refuse(name, `${where} line ${value.line} of a size of the scale is no step line- of the scale`);
      }
      if (steps.has(value.line) && !steps.has(value.size) && value.scale === undefined) refuse(name, `${where} line ${value.line} of the scale needs a size of the scale`);
      // ellipsis is one line that takes no width of its own and ends in … where its row cuts it (F1987-6.5); elide-start is that line
      // cut at its start, so the end of the text stays after … (F1987-6.7).
      if (value.wrap !== undefined && !WRAPS.includes(value.wrap)) refuse(name, `${where} wrap ${value.wrap} is not ${WRAPS.join(" or ")}`);
      if (ELIDES.includes(value.wrap) && isBox(value)) refuse(name, `${where}: a text that elides draws no box`);
      // breaks keep shows each newline of the text as a break of its lines (F1987-7.26); breaks path breaks a path after each space, hyphen,
      // slash and backslash (F1987-8.18); a text of one line has no breaks to keep.
      if (value.breaks !== undefined && value.breaks !== "keep" && value.breaks !== "path") refuse(name, `${where} breaks ${value.breaks} is not keep or path`);
      if (value.breaks !== undefined && (value.wrap === "none" || ELIDES.includes(value.wrap))) refuse(name, `${where}: a text of one line keeps no breaks`);
      if (value.color !== undefined) color(where, value.color);
      if (value.underline !== undefined && typeof value.underline !== "boolean") refuse(name, `${where} underline is not a boolean`);
      if (value.weight !== undefined && !(Number.isInteger(value.weight) && value.weight >= 1 && value.weight <= 1000)
        && !(steps.has(value.weight) && value.weight.startsWith("weight-")) && !Object.hasOwn(chrome, value.weight)) {
        refuse(name, `${where} weight ${value.weight} is no font weight`);
      }
      if (value.scale !== undefined && !SCALES.includes(value.scale)) refuse(name, `${where} scale ${value.scale} is not ${SCALES.join(" or ")}`);
      if (value.scale !== undefined && value.size !== undefined) refuse(name, `${where} has both size and scale`);
      if (value.tracking !== undefined && !/^-?(\d*\.)?\d+em$/.test(String(chrome[value.tracking]))) refuse(name, `${where} tracking ${value.tracking} is no chrome metric in em`);
      if (value.tracking !== undefined && value.size === undefined && value.scale === undefined) refuse(name, `${where} tracking needs a size or a scale`);
      // line multiplies size, so a look with a line names its size or its scale, the size of the step of the size setting.
      if (value.line !== undefined && value.size === undefined && value.scale === undefined) refuse(name, `${where} line needs a size or a scale`);
      if (value.line !== undefined && value.scale?.startsWith("text-") && steps.has(value.line)) refuse(name, `${where} line ${value.line} of a scale is a chrome number`);
      if (value.mono !== undefined && value.mono !== true) refuse(name, `${where} mono is not true`);
      if (value.selectable !== undefined && value.selectable !== true) refuse(name, `${where} selectable is not true`);
      if (value.mono !== undefined && value.font !== undefined) refuse(name, `${where} has both font and mono`);
      // A box is a fill or a border, with its padding and its radius.
      const boxed = isBox(value) || value.radius !== undefined;
      if (boxed && (!isBox(value) || value.radius === undefined || value.padding === undefined)) refuse(name, "a box needs a fill or a border, padding and radius");
      if (value.border !== undefined && (typeof value.border !== "string" || !tokens.has(value.border))) refuse(name, `${where} border ${value.border} is no theme token`);
      if (typeof value.fill === "object") color(`${where} fill`, value.fill);
      else if (value.fill !== undefined && !tokens.has(value.fill) && params.get(value.fill)?.kind !== "tone") {
        refuse(name, `${where} fill ${value.fill} is no theme token and no tone parameter`);
      }
      // The height, the alignment and the frame of a box (F1987-6.23).
      // A button part of no box centers its label in its width and its height, as a step of the Stepper (.c-step, F1987-7.81).
      // A button part of no box may also take a height, a chrome metric or a step, with its label centered across (F1987-27.54).
      const centered = (key) => ["align", "height"].includes(key) && kind === "button" && where === "the look";
      for (const key of ["height", "align"]) if (value[key] !== undefined && !isBox(value) && !centered(key)) refuse(name, `${where} ${key} needs a box`);
      if (value.height !== undefined && !(steps.has(value.height) && value.height.startsWith("u-")) && !Object.hasOwn(chrome, value.height)) {
        refuse(name, `${where} height ${value.height} is no step u- of the scale and no chrome metric`);
      }
      if (value.height !== undefined && value.line !== undefined) refuse(name, `${where} has both height and line`);
      if (value.align !== undefined && value.align !== "center") refuse(name, `${where} align ${value.align} is not center`);
      if (value.frame !== undefined && value.frame !== true) refuse(name, `${where} frame is not true`);
      if (value.radius !== undefined) metric(name, "radius", value.radius, where);
    };
    // The looks of a select: its box, its chevron, its list, its option with its check and its hint, the states of its box and of its option
    // (F1987-6.19). Each length is a step of its kind or a declared chrome metric, as the Select of the settings keeps its metrics.
    // A suggestion list: the text look of its rows, the box of its list as the list of a select, and the padding, the gap, the radius and
    // the color of a row, highlighted while marked.
    const readSuggestLooks = () => {
      const { list, item } = component.parts;
      const length = (where, step, kind) => {
        const ofKind = typeof step === "string" && steps.has(step) && (kind === "u" ? /^u-\d+$/.test(step) : step.startsWith(`${kind}-`));
        if (!ofKind && !(typeof step === "string" && !steps.has(step) && Object.hasOwn(chrome, step))) {
          refuse(name, `${where} ${step} is no step ${kind}- of the scale and no chrome metric`);
        }
      };
      onlyKeys(name, "the look", component.look, ["font", "size"]);
      look("the look", component.look);
      onlyKeys(name, "the list", list, ["look"]);
      const listLook = list.look ?? {};
      onlyKeys(name, "the list look", listLook, SELECT_LIST_KEYS);
      if (SELECT_LIST_KEYS.some((key) => listLook[key] === undefined)) refuse(name, `the list look needs ${SELECT_LIST_KEYS.join(", ").replace(/, (\w+)$/, " and $1")}`);
      structure("the list look", { padding: listLook.padding });
      color("the list look border", listLook.border);
      color("the list look background", listLook.background);
      length("the list look radius", listLook.radius, "r");
      // The edge u-0 keeps the list off no window edge: the list of a text area takes the whole window (docs/spec/spec-renderer.md#generic-kinds).
      for (const key of ["maxHeight", "gap", "edge"]) if (!(key === "edge" && listLook[key] === "u-0")) length(`the list look ${key}`, listLook[key], "u");
      const shadow = listLook.shadow;
      const declared = SHADOW_METRICS.map((suffix) => chrome[`${shadow}-${suffix}`]);
      if (typeof shadow !== "string" || !/^-?\d*\.?\d+px$/.test(declared[0] ?? "") || !/^\d*\.?\d+px$/.test(declared[1] ?? "") || !/^\d*\.?\d+$/.test(declared[2] ?? "")) {
        refuse(name, `the list look shadow ${shadow} names no declared shadow`);
      }
      const itemLook = item.look ?? {};
      onlyKeys(name, "the item look", itemLook, ["padding", "gap", "radius", "color"]);
      if (itemLook.padding === undefined) refuse(name, "the item look needs a padding");
      structure("the item look", { padding: itemLook.padding });
      if (itemLook.gap !== undefined) length("the item look gap", itemLook.gap, "u");
      if (itemLook.radius !== undefined) length("the item look radius", itemLook.radius, "r");
      if (itemLook.color !== undefined) color("the item look", itemLook.color);
      const states = item.states ?? [];
      for (const state of states) {
        onlyKeys(name, `the item state ${state.state}`, state, ["state", "look", "design"]);
        if (state.state !== "highlighted") refuse(name, `the item of a suggestion list has the state ${state.state}`);
        onlyKeys(name, "the item state highlighted", state.look, ["background"]);
        color("the item state highlighted background", state.look.background);
      }
      if (!states.some((state) => state.state === "highlighted")) refuse(name, "the item of a suggestion list needs the state highlighted");
      if (component.states.length > 0) refuse(name, "a suggestion list has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a suggestion list has no modifier");
    };
    const readSelectLooks = () => {
      const { chevron, list, item } = component.parts;
      const length = (where, step, kind) => {
        const ofKind = typeof step === "string" && steps.has(step) && (kind === "u" ? /^u-\d+$/.test(step) : step.startsWith(`${kind}-`));
        if (!ofKind && !(typeof step === "string" && !steps.has(step) && Object.hasOwn(chrome, step))) {
          refuse(name, `${where} ${step} is no step ${kind}- of the scale and no chrome metric`);
        }
      };
      const height = (where, value) => (typeof value === "string" ? length(where, value, "u") : textHeight(value));
      const icon = (where, value) => {
        onlyKeys(name, where, value, ["icon", "stroke", "size", "color"]);
        if (!Object.hasOwn(declaration.icons ?? {}, value.icon ?? "")) refuse(name, `${where} icon ${value.icon} is no declared icon`);
        if (!Object.hasOwn(declaration.iconStrokes ?? {}, value.stroke ?? "")) refuse(name, `${where} stroke ${value.stroke} is no named stroke of iconStrokes`);
        metric(name, "size", value.size, where);
        color(where, value.color);
      };
      // The box: the look of a field box and the text look.
      const { height: boxHeight, gap, radius, border, background, reset, ...text } = component.look;
      onlyKeys(name, "the look", component.look, [...FIELD_TEXT_KEYS, "height", "gap", "radius", "border", "background", "reset"]);
      // The reset of a select is the font of its place, which the box takes before its own font (F1987-24).
      if (reset !== undefined && reset !== "font") refuse(name, `the look reset ${reset} is not font`);
      look("the look", text);
      height("the look height", boxHeight);
      length("the look gap", gap, "u");
      length("the look radius", radius, "r");
      color("the look border", border);
      color("the look background", background);
      icon("the chevron", chevron);
      // The list: its box, its shadow, its distance from the box and from the edge of the window.
      onlyKeys(name, "the list", list, ["look"]);
      const listLook = list.look ?? {};
      onlyKeys(name, "the list look", listLook, SELECT_LIST_KEYS);
      if (SELECT_LIST_KEYS.some((key) => listLook[key] === undefined)) refuse(name, `the list look needs ${SELECT_LIST_KEYS.join(", ").replace(/, (\w+)$/, " and $1")}`);
      structure("the list look", { padding: listLook.padding });
      color("the list look border", listLook.border);
      color("the list look background", listLook.background);
      length("the list look radius", listLook.radius, "r");
      for (const key of ["maxHeight", "gap", "edge"]) length(`the list look ${key}`, listLook[key], "u");
      // The shadow names a declared shadow: its chrome lengths <shadow>-y and <shadow>-blur and its chrome ratio <shadow>-opacity, drawn
      // black at that opacity, as a black shadow is no theme color (F1987-6.20).
      const shadow = listLook.shadow;
      if (typeof shadow !== "string") refuse(name, "the list look shadow is no name of a declared shadow");
      const declared = SHADOW_METRICS.map((suffix) => chrome[`${shadow}-${suffix}`]);
      if (!/^-?\d*\.?\d+px$/.test(declared[0] ?? "") || !/^\d*\.?\d+px$/.test(declared[1] ?? "") || !/^\d*\.?\d+$/.test(declared[2] ?? "")) {
        refuse(name, `the list look shadow ${shadow} names no declared shadow of the chrome metrics ${SHADOW_METRICS.map((suffix) => `${shadow}-${suffix}`).join(", ").replace(/, ([^,]+)$/, " and $1")}`);
      }
      // The option: a row of a height, a padding, a gap, a radius and a color, its check, its hint and its states.
      const itemLook = item.look ?? {};
      onlyKeys(name, "the item look", itemLook, ["height", "padding", "gap", "radius", "color"]);
      structure("the item look", itemLook);
      height("the item look height", itemLook.height);
      length("the item look gap", itemLook.gap, "u");
      length("the item look radius", itemLook.radius, "r");
      color("the item look", itemLook.color);
      if (item.check === null || typeof item.check !== "object") refuse(name, "its select item has no check");
      icon("the item check", item.check);
      if (item.hint !== undefined) {
        onlyKeys(name, "the item hint", item.hint, ["font", "mono", "size", "color", "gap"]);
        const { gap: hintGap, ...hintText } = item.hint;
        look("the item hint", hintText);
        if (hintGap !== undefined) length("the item hint gap", hintGap, "u");
      }
      for (const state of item.states ?? []) {
        onlyKeys(name, `the item state ${state.state}`, state, ["state", "look", "design"]);
        if (!["highlighted", "checked"].includes(state.state)) refuse(name, `the item of a select has the state ${state.state}`);
        onlyKeys(name, `the item state ${state.state}`, state.look, state.state === "highlighted" ? ["background"] : []);
        if (state.look.background !== undefined) color(`the item state ${state.state} background`, state.look.background);
      }
      // The states of the box: the hover on its border, the open list on its border and its ring, and the disabled opacity and cursor.
      if ((component.modifiers ?? []).length > 0) refuse(name, "a select has no modifier");
      for (const state of component.states) {
        const keys = Object.keys(state.look);
        if (state.state === "hover") {
          if (keys.some((key) => key !== "border")) refuse(name, "the state hover of a select draws only border");
          if (state.look.border !== undefined) color("the state hover border", state.look.border);
        } else if (state.state === "expanded") {
          if (keys.length !== 2 || state.look.border === undefined || state.look.ring === undefined) refuse(name, "the state expanded of a select draws a border and a ring");
          color("the state expanded border", state.look.border);
          onlyKeys(name, "the state expanded ring", state.look.ring, ["color", "width"]);
          color("the state expanded ring", state.look.ring.color);
          length("the state expanded ring width", state.look.ring.width, "u");
        } else if (state.state === "disabled") {
          onlyKeys(name, "the state disabled", state.look, ["opacity", "cursor"]);
          const { opacity, cursor } = state.look;
          if (opacity !== undefined && !(steps.has(opacity) && opacity.startsWith("alpha-")) && !/^\d*\.?\d+$/.test(chrome[opacity] ?? "")) {
            refuse(name, `the state disabled opacity ${opacity} is no step alpha- of the scale and no chrome ratio`);
          }
          if (cursor !== undefined && cursor !== "not-allowed") refuse(name, `the state disabled cursor ${cursor} is not not-allowed`);
        } else refuse(name, `a select has the state ${state.state}`);
      }
    };
    // The placement of a part, place, stage and level, which a row, a text and a button take (F1987-14.12).
    const placement = (value) => {
    if (value.stage !== undefined && value.stage !== true) refuse(name, "the look stage is not true");
    if (value.place !== undefined) {
      const place = value.place;
      onlyKeys(name, "the look place", place, PLACE_KEYS);
      if (!PLACE_ANCHORS.includes(place.anchor)) refuse(name, `the look place anchor ${place.anchor} is not one of ${PLACE_ANCHORS.join(", ")}`);
      if (place.over !== undefined && !PLACE_OVERS.includes(place.over)) refuse(name, `the look place over ${place.over} is not parent or window`);
      const sides = anchorSides(place.anchor);
      for (const axis of ["x", "y"]) {
        if (place[axis] === undefined) continue;
        if (sides[axis] === null) refuse(name, `the look place anchor ${place.anchor} takes no ${axis}`);
        const offset = place[axis];
        if (typeof offset !== "string" || !((steps.has(offset) && offset.startsWith("u-")) || Object.hasOwn(chrome, offset))) {
          refuse(name, `the look place ${axis} ${offset} is no step u- of the scale and no chrome metric`);
        }
      }
      if (value.stage !== undefined) refuse(name, "the look has both place and stage: a placed part anchors its placed items already");
    }
    if (value.level !== undefined) {
      if (!Object.hasOwn(LAYERS, value.level)) refuse(name, `the look level ${value.level} is not one of ${Object.keys(LAYERS).join(", ")}`);
      if (value.place === undefined && value.stage === undefined) refuse(name, "the look level needs place or stage, as only a placed or staged part has an order");
    }
    };
    let placed;
    if (!["row", "radios"].includes(kind) && PLACEMENT_KEYS.some((key) => component.look?.[key] !== undefined)) {
      if (kind !== "text" && kind !== "button") refuse(name, `a part of the kind ${kind} takes no place, stage or level`);
      placement(component.look);
      placed = component.look;
      const { place, stage, level, ...rest } = component.look;
      component = { ...component, look: rest };
    }
    // A child may carry an element name of its own, which the layer of the part reads, bound apart by the item of the button (F1987-6.35).
    const childName = (where, child) => {
      if (child.name !== undefined && !/^[a-z]+(\.[a-z][a-z0-9-]*)+$/.test(child.name)) refuse(name, `${where} name ${child.name} is no element name`);
    };
    const checkChildren = (list, holder) => {
      if (!Array.isArray(list) || list.length === 0) refuse(name, `the children of a ${holder} hold no part`);
      for (const child of list) {
        // A row holds text, icon, nested row and slot children; an svg child draws in the color of its button, which a row has not
        // (F1987-18.00).
        if (holder === "row" && !["text", "icon", "svg", "row", "slot"].includes(child.kind)) refuse(name, "a child of a row is a text, icon, svg, row or slot part");
        // A nested row lays its own children by its look, a direction, a gap, an alignment, a wrap, a grow and a fixed size, which every
        // host draws alike; it may carry an element name of the declaration and a role, and its key names its class on the page.
        if (child.kind === "row") {
          const where = `the nested row ${child.key}`;
          onlyKeys(name, where, child, ["kind", "key", "look", "name", "role", "label", "children"]);
          if (typeof child.key !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(child.key)) refuse(name, `${where} key is no camel name`);
          for (const key of Object.keys(child.look ?? {})) {
            if (!NESTED_ROW_LOOK_KEYS.includes(key)) refuse(name, `${where} look has the field ${key}`);
          }
          const nested = child.look ?? {};
          if (nested.direction !== undefined && nested.direction !== "column") refuse(name, `${where} look direction ${nested.direction} is not column`);
          if (nested.gap !== undefined && !(steps.has(nested.gap) && nested.gap.startsWith("u-")) && !Object.hasOwn(chrome, nested.gap)) refuse(name, `${where} look gap ${nested.gap} is no step u- of the scale and no chrome metric`);
          if (nested.align !== undefined && !["start", "center", "end"].includes(nested.align)) refuse(name, `${where} look align ${nested.align} is not start, center or end`);
          for (const key of ["wrap", "grow", "fixed"]) if (nested[key] !== undefined && nested[key] !== true) refuse(name, `${where} look ${key} is not true`);
          // A nested row shrinks below its content in width, height or both, as a row of a component does (F1987-27).
          if (nested.shrink !== undefined && !["width", "height", "both"].includes(nested.shrink)) refuse(name, `${where} look shrink ${nested.shrink} is not width, height or both`);
          // Its padding, margin and widths are the structure of a row, which each host draws by its structure writer (F1987-27).
          structure(`${where} look`, { ...nested, shrink: undefined });
          childName(where, child);
          // gpuikit binds a named part through the binder of its row, which a row of no element name does not keep.
          if (child.name !== undefined && component.element === null) refuse(name, `${where} name needs a row of an element name`);
          if (child.label !== undefined && params.get(child.label)?.kind !== "text") refuse(name, `${where} label ${child.label} is no text parameter`);
          if (child.role !== undefined) {
            if (!NESTED_ROW_ROLES.includes(child.role)) refuse(name, `${where} role ${child.role} is not ${NESTED_ROW_ROLES.join(", ")}`);
            if (["group", "list"].includes(child.role) && child.label === undefined) refuse(name, `${where} of the role ${child.role} needs a label`);
            if (["listitem", "status"].includes(child.role) && child.name === undefined) refuse(name, `${where} of the role ${child.role} needs a name`);
          }
          if (child.label !== undefined && child.role === undefined) refuse(name, `${where} label needs a role`);
          checkChildren(child.children, "row");
          continue;
        }
        // An svg child draws the SVG elements of an svg parameter in the view box of a text parameter, 0 0 16 16 when it names none, at a
        // size and a named stroke, in the color of the button.
        if (child.kind === "svg") {
          const where = `the svg child ${child.svg}`;
          onlyKeys(name, where, child, ["kind", "svg", "box", "name", "look"]);
          if (params.get(child.svg)?.kind !== "svg") refuse(name, `its svg child draws ${child.svg}, which is no svg parameter`);
          if (child.box !== undefined && params.get(child.box)?.kind !== "text") refuse(name, `${where} box ${child.box} is no text parameter`);
          childName(where, child);
          onlyKeys(name, where, child.look ?? {}, ["size", "stroke"]);
          if (child.look?.size === undefined) refuse(name, `${where} needs a size`);
          metric(name, "size", child.look.size, where);
          if (!Object.hasOwn(declaration.iconStrokes ?? {}, child.look.stroke ?? "")) refuse(name, `${where} stroke ${child.look.stroke} is no named stroke of iconStrokes`);
          continue;
        }
        // An icon child draws the declared icon of an icon parameter at a size and a named stroke, in the color of the button.
        if (child.kind === "icon") {
          const where = `the icon child ${child.icon}`;
          onlyKeys(name, where, child, ["kind", "icon", "look"]);
          if (params.get(child.icon)?.kind !== "icon") refuse(name, `its icon child draws ${child.icon}, which is no icon parameter`);
          onlyKeys(name, where, child.look ?? {}, holder === "row" ? ["size", "stroke", "color"] : ["size", "stroke", "color", "turn"]);
          if (child.look?.size === undefined) refuse(name, `${where} needs a size`);
          metric(name, "size", child.look.size, where);
          if (!Object.hasOwn(declaration.iconStrokes ?? {}, child.look.stroke ?? "")) refuse(name, `${where} stroke ${child.look.stroke} is no named stroke of iconStrokes`);
          // An icon child may have a color of its own, and turn by an angle while a flag state is set, over a duration (F1987-8.84).
          if (child.look.color !== undefined) color(where, child.look.color);
          const { turn } = child.look;
          if (turn !== undefined) {
            onlyKeys(name, `${where} turn`, turn, ["state", "angle", "duration"]);
            if (!flagStates(component).some((state) => state.state === turn.state) || flagOf(component, turn.state) === undefined) {
              refuse(name, `${where} turn state ${turn.state} is no state of a flag`);
            }
            if (!Number.isInteger(turn.angle) || turn.angle === 0 || Math.abs(turn.angle) > 360) refuse(name, `${where} turn angle ${turn.angle} is no whole number of degrees`);
            if (turn.duration !== undefined && !/^\d*\.?\d+s$/.test(chrome[turn.duration] ?? "")) refuse(name, `${where} turn duration ${turn.duration} is no chrome metric of seconds`);
          }
          continue;
        }
        // A slot child holds the parts of a children parameter after the text, the end of a menu item, which takes the free space before it
        // (.c-nav-i .end of the design, F1987-7.38).
        if (child.kind === "slot") {
          // The slot of a row is no box: the parts of the caller are items of the row itself, so it has no look and no lead.
          onlyKeys(name, `the slot child ${child.children}`, child, holder === "row" ? ["kind", "children"] : ["kind", "children", "look", "lead"]);
          if (params.get(child.children)?.kind !== "children") refuse(name, `its slot child holds ${child.children}, which is no children parameter`);
          // A button that stacks its children in a column may hold its slot before its text, as a swatch holds its preview over its name.
          if (child !== list.at(-1) && !(holder === "button" && component.look.direction === "column")) refuse(name, "the slot child is the last child");
          // A slot may lay its parts a gap apart and not shrink, and lead with a text that it hides while a flag state is set or while
          // the text is empty, as the summary of a folded section (F1987-8.84).
          onlyKeys(name, `the slot child ${child.children} look`, child.look ?? {}, ["gap", "fixed"]);
          if (child.look?.gap !== undefined && !(steps.has(child.look.gap) && child.look.gap.startsWith("u-"))) refuse(name, `the slot child gap ${child.look.gap} is no step u- of the scale`);
          if (child.look?.fixed !== undefined && child.look.fixed !== true) refuse(name, "the slot child fixed is not true");
          if (child.lead !== undefined) {
            const where = `the lead ${child.lead.text}`;
            onlyKeys(name, where, child.lead, ["text", "unless", "look"]);
            if (params.get(child.lead.text)?.kind !== "text") refuse(name, `${where} is no text parameter`);
            if (!flagStates(component).some((state) => state.state === child.lead.unless) || flagOf(component, child.lead.unless) === undefined) {
              refuse(name, `${where} unless ${child.lead.unless} is no state of a flag`);
            }
            look(where, child.lead.look ?? {});
          }
          continue;
        }
        if (child.kind !== "text") refuse(name, "a child of a button is a text part");
        const where = `the child ${child.text}`;
        onlyKeys(name, where, child, ["kind", "text", "look", "place", "name"]);
        if (params.get(child.text)?.kind !== "text") refuse(name, `its child shows ${child.text}, which is no text parameter`);
        childName(where, child);
        if (child.look.wrap === "elide-start") refuse(name, `${where} wrap elide-start is no wrap of a child`);
        look(where, child.look);
        if (child.place !== undefined && child.place !== "end") refuse(name, `${where} place ${child.place} is not end`);
      }
    };
    if (kind === "row" || kind === "radios") {
      const value = component.look;
      onlyKeys(name, "the look", value, ROW_LOOK_KEYS);
      if (rowChildren(component) !== undefined) {
        checkChildren(rowChildren(component), "row");
        // Every host gives a row the parts of its caller (the page factory and the plugin slot, the func of mygo, ParentElement and the
        // spec node of gpuikit), which gpuikit keeps in children; so a row of nested parts ends in the slot of that parameter, which draws
        // them, and no path drops them (F1987-18.04).
        const last = rowChildren(component).at(-1);
        if (last?.kind !== "slot" || last.children !== "children") refuse(name, "a row of nested parts ends in the slot of its children parameter children");
      }
      // A row of the width fill fills the width of its container, as the caption of a section fills the width of its set (F1987-6.46).
      structure("the look", value.width === "fill" && kind === "row" ? { ...value, width: undefined } : value);
      if (kind === "radios" && value.alignSelf !== undefined) refuse(name, "the look alignSelf needs a text, a button or a row part; the writers of a radios do not draw it yet");
      selfAlign("the look", value);
      if (value.direction !== undefined && value.direction !== "column") refuse(name, `the look direction ${value.direction} is not column`);
      // A row of the look wrap breaks its items into lines: each starts at the width step basis and grows, so several share a line, as the
      // controls of the timeline filter do (F1987-7.15).
      // A wrap of true only breaks the line of its items.
      if (value.wrap !== undefined && value.wrap !== true) {
        if (typeof value.wrap !== "object" || value.wrap === null || Array.isArray(value.wrap)) refuse(name, "the look wrap is not true and no basis");
        if (kind !== "row" || component.parts.children === undefined) refuse(name, "the look wrap needs a row of children");
        onlyKeys(name, "the look wrap", value.wrap, ["basis"]);
        if (!(steps.has(value.wrap.basis) && String(value.wrap.basis).startsWith("w-"))) refuse(name, `the look wrap basis ${value.wrap.basis} is no width step w- of the scale`);
        if (value.columns !== undefined || value.direction !== undefined) refuse(name, "the look wrap is a row of no columns and no direction");
        if (paramsOf(component, "flag").length > 0 || paramsOf(component, "depth").length > 0) refuse(name, "a row of the look wrap has no flag and no depth");
      }
      // A shrinking track holds one chrome metric and nothing else.
      const shrinkTrack = (key, track) => {
        if (Object.keys(track).length !== 1) refuse(name, `the look ${key} track ${JSON.stringify(track)} holds more than shrink`);
        if (typeof track.shrink !== "string" || steps.has(track.shrink) || !Object.hasOwn(chrome, track.shrink)) {
          refuse(name, `the look ${key} track shrink ${track.shrink} is no chrome metric`);
        }
      };
      if (value.columns !== undefined) {
        if (!Array.isArray(value.columns) || value.columns.length === 0) refuse(name, "the look columns holds no track");
        const fill = value.columns.find((track) => track !== null && typeof track === "object" && !isShrinkTrack(track));
        if (fill !== undefined) {
          if (value.columns.length > 1) refuse(name, "the look columns fill is the one track of its grid");
          onlyKeys(name, "the look columns fill", fill, ["fill"]);
          if (typeof fill.fill !== "string" || !Object.hasOwn(chrome, fill.fill)) refuse(name, `the look columns fill ${fill.fill} is no chrome metric`);
        } else {
          for (const track of value.columns) {
            if (isShrinkTrack(track)) shrinkTrack("columns", track);
            else if (!isTrack(steps, track, chrome)) refuse(name, `the look columns track ${track} is not fr, auto, a width w- of the scale or a chrome metric`);
          }
        }
        if (value.direction !== undefined) refuse(name, "the look has both columns and direction column");
      }
      if (value.rows !== undefined) {
        if (value.columns?.length !== 1 || typeof value.columns[0] !== "string") refuse(name, "the look rows needs columns of one track");
        if (!Array.isArray(value.rows) || value.rows.length === 0) refuse(name, "the look rows holds no track");
        for (const track of value.rows) {
          if (isShrinkTrack(track)) shrinkTrack("rows", track);
          else if (!(track === "fr" || track === "auto" || (typeof track === "string" && !steps.has(track) && Object.hasOwn(chrome, track)))) {
            refuse(name, `the look rows track ${track} is not fr, auto or a chrome metric`);
          }
        }
      }
      if (value.border !== undefined) {
        onlyKeys(name, "the look border", value.border, ["sides", "color", "style", "width"]);
        // A border may be a chrome metric wide in place of the theme width bw, as the edge of a theme preview is theme-box-border.
        if (value.border.width !== undefined && !(typeof value.border.width === "string" && /px$/.test(chrome[value.border.width] ?? ""))) refuse(name, `the look border width ${value.border.width} is no chrome metric`);
        if (!Array.isArray(value.border.sides) || value.border.sides.length === 0) refuse(name, "the look border names no side");
        for (const [at, side] of value.border.sides.entries()) {
          if (!BORDER_SIDES.includes(side)) refuse(name, `the look border side ${side} is not top, right, bottom or left`);
          if (value.border.sides.indexOf(side) !== at) refuse(name, `the look border names the side ${side} twice`);
        }
        color("the look border", value.border.color);
        if (value.border.style !== undefined && value.border.style !== "dashed") refuse(name, `the look border style ${value.border.style} is not dashed`);
      }
      // A chrome number of no unit, as a ratio, an alpha or a z-index.
      const chromeRatio = (token) => typeof token === "string" && /^\d*\.?\d+$/.test(chrome[token] ?? "");
      if (typeof value.radius === "object" && value.radius !== null && kind === "row") {
        onlyKeys(name, "the look radius", value.radius, ["ratio"]);
        if (!chromeRatio(value.radius.ratio)) refuse(name, `the look radius ratio ${value.radius.ratio} is no chrome ratio`);
      } else if (value.radius !== undefined && !(steps.has(value.radius) && value.radius.startsWith("r-")) && !Object.hasOwn(chrome, value.radius)) {
        refuse(name, `the look radius ${value.radius} is no step r- of the scale and no chrome metric`);
      } else if (typeof value.radius === "string" && /%$/.test(chrome[value.radius] ?? "")) {
        // A radius of a chrome share rounds a row by that share of its side, which a row of one chrome width and height states.
        if (!(typeof value.width === "string" && value.width === value.height && /px$/.test(chrome[value.width] ?? ""))) refuse(name, `the look radius ${value.radius} is a share, which needs one chrome width and height`);
      }
      if (value.layer !== undefined) {
        if (!(chromeRatio(value.layer) && /^\d+$/.test(chrome[value.layer]))) refuse(name, `the look layer ${value.layer} is no chrome z-index`);
        if (component.parts.placed !== true) refuse(name, "a layer is placed by its caller");
        if (bare && value.cover !== true) refuse(name, "a layer needs an element name");
      }
      if (value.cover !== undefined) {
        if (value.cover !== true) refuse(name, "the look cover is not true");
        if (value.layer === undefined) refuse(name, "the look cover needs a layer");
      }
      if (value.blur !== undefined) {
        if (!(typeof value.blur === "string" && /^\d*\.?\d+px$/.test(chrome[value.blur] ?? ""))) refuse(name, `the look blur ${value.blur} is no chrome length`);
        if (value.cover !== true) refuse(name, "the look blur needs a cover");
      }
      if (value.dim !== undefined) {
        if (!(chromeRatio(value.dim) && Number(chrome[value.dim]) <= 1)) refuse(name, `the look dim ${value.dim} is no chrome alpha`);
        if (value.layer === undefined) refuse(name, "the look dim needs a layer");
        if (value.background !== undefined) refuse(name, "the look has both dim and background");
      }
      // A maxHeight is a chrome share vh of the window, as a dialog card, or a chrome length, which a row of the frame draws at the frame
      // factor, as the picker layer (F1987-8.66).
      if (value.maxHeight !== undefined && !(typeof value.maxHeight === "string" && /^\d*\.?\d+(vh|px)$/.test(chrome[value.maxHeight] ?? ""))) {
        refuse(name, `the look maxHeight ${value.maxHeight} is no chrome length and no chrome share vh of the window`);
      }
      if (value.line !== undefined && !chromeRatio(value.line)) refuse(name, `the look line ${value.line} is no chrome ratio`);
      for (const key of ["padX", "gap", "minHeight"]) if (value[key] !== undefined) metric(name, key, value[key]);
      if (value.sticky !== undefined && value.sticky !== true) refuse(name, "the look sticky is not true");
      // A height is a chrome metric, or the line of a text step and twice a space step, u-0 for none (heightOf of scale.js), or the line of
      // a text step or a named line step between the top and the bottom side of the padding of the row (space padding), which the height
      // of the component gives a layout of each host (F1987-6.46, F1987-6.48).
      // A height of a length parameter is measured by its caller, as the tab strip of a sidebar, in mygo and gpuikit (F1987-25.17).
      if (typeof value.height === "string" && params.get(value.height)?.kind === "length") {
        if (kind !== "row") refuse(name, "the look height of a length parameter needs a row");
      } else if (typeof value.height === "string") metric(name, "height", value.height);
      else if (value.height?.space === "padding") {
        if (value.height.scale !== undefined) {
          onlyKeys(name, "the look height", value.height, ["scale", "line", "space"]);
          if (!SCALES.includes(value.height.scale) || !Object.hasOwn(chrome, value.height.line)) refuse(name, "the look height of a scale needs a scale of the text sizes and a chrome metric line");
        } else {
          // The line is the line of a text step, or a line step of its own, as the loose line line-loose-<text> (F1987-6.48).
          onlyKeys(name, "the look height", value.height, ["text", "line", "metric", "border", "space"]);
          if (["text", "line", "metric"].filter((key) => value.height[key] !== undefined).length !== 1) refuse(name, "the look height of the padding names either a text, a line or a metric");
          // A metric is the chrome height of a child, and border bw the line width of the theme of the row (F1987-25.08).
          for (const key of ["metric", "border"]) {
            const named = value.height[key];
            if (key === "border" && named !== undefined && named !== "bw") refuse(name, `the look height border ${named} is not bw, the line width of the theme`);
            if (key === "metric" && named !== undefined && (typeof named !== "string" || steps.has(named) || !Object.hasOwn(chrome, named))) refuse(name, `the look height metric ${named} is no chrome metric`);
          }
          if (value.height.metric !== undefined) {
            if (paddingSides(value.padding ?? []).some((side) => side !== "u-0" && !(steps.has(side) && side.startsWith("u-")) && !Object.hasOwn(chrome, side))) {
              refuse(name, "the look height of the padding needs a padding of steps u- of the scale or chrome metrics");
            }
          } else if (value.height.line !== undefined) {
            if (!(steps.has(value.height.line) && value.height.line.startsWith("line-"))) refuse(name, `the look height line ${value.height.line} is no step line- of the scale`);
          } else if (!steps.has(`line-${value.height.text}`)) refuse(name, `the look height text ${value.height.text} is no text step of the scale`);
        }
        if (kind !== "row") refuse(name, "the look height of the padding needs a row");
        if (value.padding === undefined) refuse(name, "the look height of the padding needs a padding");
        if (value.height.metric === undefined && paddingSides(value.padding).some((side) => side !== "u-0" && !(steps.has(side) && side.startsWith("u-")) && !(value.height.scale !== undefined && Object.hasOwn(chrome, side)))) {
          refuse(name, "the look height of the padding needs a padding of steps u- of the scale, or chrome metrics for a scale height");
        }
      } else if (value.height !== undefined) textHeight(value.height);
      // A row aligns its items at the center, or at the start, as the head of a toast holds its mark at the first line of its title
      // (F1987-6.34).
      // A row lays its items at the center or at the end of its cross axis: a column of align end keeps each line at its end, as the
      // meta of a project row (F1987-6.61).
      // A row of align stretch stretches its items to its height, as the Stepper of the design (.c-stepper align-items:stretch, F1987-7.82).
      if (value.align !== undefined && !["center", "start", "end", "stretch"].includes(value.align)) refuse(name, `the look align ${value.align} is not center, start, end or stretch`);
      if (value.fixed !== undefined && value.fixed !== true) refuse(name, "the look fixed is not true");
      // span all: the row takes every column of the grid that holds it, grid-column 1/-1 (F1987-25.10).
      if (value.span !== undefined && value.span !== "all") refuse(name, `the look span ${value.span} is not all`);
      if (value.grow !== undefined && value.grow !== true) refuse(name, "the look grow is not true");
      if (value.grow === true && value.fixed === true) refuse(name, "the look has both grow and fixed");
      if (value.basis !== undefined) {
        if (value.grow !== true) refuse(name, "the look basis needs grow");
        if (kind !== "row") refuse(name, "the look basis needs a row");
        if (typeof value.basis !== "string" || !Object.hasOwn(chrome, value.basis)) refuse(name, `the look basis ${value.basis} is no chrome metric`);
      }
      if (value.push !== undefined && value.push !== "end") refuse(name, `the look push ${value.push} is not end`);
      if (value.push !== undefined && kind !== "row") refuse(name, "the look push needs a row");
      // A row of push end takes the free room of its parent before it, as the overlay toggles sit at the end of a card head
      // (F1987-8.24).
      if (value.clip !== undefined && value.clip !== true) refuse(name, "the look clip is not true");
      placement(value);
      // The shadow names a declared shadow: its chrome lengths <shadow>-y and <shadow>-blur and its chrome ratio <shadow>-opacity, drawn
      // black at that opacity, as the list of a select casts it (F1987-6.20).
      // A shadow of steps names its y and its blur by steps u- of the scale, which a row of the frame draws at the frame factor, and its
      // opacity by a chrome alpha, as the picker layer casts it (F1987-8.65).
      if (typeof value.shadow === "object" && value.shadow !== null && kind === "row") {
        onlyKeys(name, "the look shadow", value.shadow, STEP_SHADOW_KEYS);
        for (const key of ["y", "blur"]) {
          if (!(steps.has(value.shadow[key]) && String(value.shadow[key]).startsWith("u-"))) refuse(name, `the look shadow ${key} ${value.shadow[key]} is no step u- of the scale`);
        }
        if (!(chromeRatio(value.shadow.opacity) && Number(chrome[value.shadow.opacity]) <= 1)) refuse(name, `the look shadow opacity ${value.shadow.opacity} is no chrome alpha`);
      } else if (value.shadow !== undefined && (typeof value.shadow !== "string" || SHADOW_METRICS.some((suffix) => !Object.hasOwn(chrome, `${value.shadow}-${suffix}`)))) {
        refuse(name, `the look shadow ${value.shadow} names no declared shadow of the chrome metrics ${SHADOW_METRICS.map((suffix) => `${value.shadow}-${suffix}`).join(", ").replace(/, ([^,]+)$/, " and $1")}`);
      }
      if (value.justify !== undefined && value.justify !== "between" && value.justify !== "center") refuse(name, `the look justify ${value.justify} is not between or center`);
      if (value.wrap === true && (value.direction === "column" && value.reverse !== true || value.columns !== undefined)) refuse(name, "the look wrap is true on a row only: a column does not wrap");
      if (value.reverse !== undefined && (value.reverse !== true || value.direction !== "column")) refuse(name, "the look reverse is true on a column only");
      if (value.frame !== undefined && value.frame !== true) refuse(name, "the look frame is not true");
      if (value.background !== undefined) color("the look background", value.background);
      // The color of a row is a theme token only: its items inherit it in each host, which a mix or a parameter of the row would not give.
      if (value.color !== undefined) {
        if (typeof value.color !== "string") refuse(name, "the look color of a row is no theme token");
        if (!tokens.has(value.color) && !THEME_COLORS.includes(value.color)) refuse(name, `the look color ${value.color} of a row is no theme token`);
        if (value.text?.color !== undefined) refuse(name, "the look has both color and text color");
      }
      if (value.borderTop !== undefined) {
        onlyKeys(name, "the look borderTop", value.borderTop, ["width", "color", "skipFirst"]);
        if (value.borderTop.skipFirst !== undefined && value.borderTop.skipFirst !== true) refuse(name, "the look borderTop skipFirst is not true");
        if (params.get(value.borderTop.width)?.kind !== "length") refuse(name, `the top line width ${value.borderTop.width} is no length parameter`);
        color("the look borderTop", value.borderTop.color);
      }
      // branch: a line from the line above the row down to its middle that turns toward the row at x, width wide, in a corner of radius,
      // as the sub row of a box draws it (F1987-25.21).
      if (value.branch !== undefined) {
        onlyKeys(name, "the look branch", value.branch, ["x", "width", "radius", "color"]);
        for (const key of ["x", "width", "radius"]) {
          const metricName = value.branch[key];
          if (typeof metricName !== "string" || steps.has(metricName) || !Object.hasOwn(chrome, metricName)) refuse(name, `the look branch ${key} ${metricName} is no chrome metric`);
        }
        color("the look branch", value.branch.color);
        if (value.place !== undefined || value.stage !== undefined) refuse(name, "a row of a branch places its line itself, so it has no place or stage");
      }
      if (value.text !== undefined) look("the look text", value.text);
      // Each breakpoint of a row names a container width bp- of the scale, narrower than the one before it, so a narrower one draws over
      // a wider one in every host. The row fills its holder, and mygo and gpuikit keep its measured width under its element name; the
      // tracks of columns take no breakpoint.
      if (value.breakpoints !== undefined) {
        if (kind !== "row") refuse(name, "the look breakpoints needs a row part");
        if (component.element === null) refuse(name, "a row of breakpoints needs an element name, which keys its measured width");
        if (value.columns !== undefined) refuse(name, "a row of columns has no breakpoints");
        // A row that shrinks to fit has the width of its items, which a breakpoint changes, so it would ask its own width; the holder
        // that shrinks to fit has no width for the query of the page either (F1987-6.89).
        if (value.fixed === true) refuse(name, "a row of breakpoints fills its holder and is not fixed");
        if (value.alignSelf !== undefined && value.alignSelf !== "stretch") refuse(name, `a row of breakpoints fills its holder and takes no alignSelf ${value.alignSelf}`);
        if (!Array.isArray(value.breakpoints) || value.breakpoints.length === 0) refuse(name, "the look breakpoints holds no breakpoint");
        let wider = Infinity;
        for (const breakpoint of value.breakpoints) {
          onlyKeys(name, "the look breakpoint", breakpoint, ["below", "look"]);
          const where = `the look breakpoint ${breakpoint.below}`;
          if (typeof breakpoint.below !== "string" || !breakpoint.below.startsWith("bp-") || !steps.has(breakpoint.below)) refuse(name, `${where} is no step bp- of the scale`);
          const width = stepValues[breakpoint.below];
          if (!(width < wider)) refuse(name, `${where} is not narrower than the one before it`);
          wider = width;
          onlyKeys(name, where, breakpoint.look ?? {}, BREAKPOINT_LOOK_KEYS);
          if (Object.keys(breakpoint.look ?? {}).length === 0) refuse(name, `${where} draws nothing`);
          if (breakpoint.look.direction !== undefined && breakpoint.look.direction !== "column") refuse(name, `${where} direction ${breakpoint.look.direction} is not column`);
          if (breakpoint.look.gap !== undefined) metric(name, "gap", breakpoint.look.gap, where);
        }
      }
      // An overlay row lies over its holder at an anchor, out of the flow of its holder, and lays its items at the start, the center or
      // the end of the anchor; it names no coordinate, only the anchor, the side of the edge and an inset step (F1987-6.90).
      if (value.overlay !== undefined) {
        if (kind !== "row") refuse(name, "the look overlay needs a row part");
        onlyKeys(name, "the look overlay", value.overlay, OVERLAY_KEYS);
        if (!OVERLAY_ANCHORS.includes(value.overlay.anchor)) refuse(name, `the look overlay anchor ${value.overlay.anchor} is none of ${OVERLAY_ANCHORS.join(", ")}`);
        if (value.overlay.over !== "inside" && value.overlay.over !== "outside") refuse(name, `the look overlay over ${value.overlay.over} is neither inside nor outside`);
        if (typeof value.overlay.inset !== "string" || !value.overlay.inset.startsWith("u-")) refuse(name, "the look overlay inset is no space step u-");
        metric(name, "gap", value.overlay.inset, "the look overlay inset");
        for (const key of ["columns", "breakpoints", "padX", "alignSelf", "fixed"]) if (value[key] !== undefined) refuse(name, `an overlay row takes no ${key}`);
        if (value.direction === "column") refuse(name, "an overlay row lays its items in a row");
      }
      // The focus of a row is that of its element, so a row of no element name takes none.
      // A framed row may draw the focus of a field on its own border, as the Stepper of the design does (F1987-7.80).
      if (value.focusWithin !== undefined && value.focusWithin !== true && value.focusWithin !== "field") refuse(name, "the look focusWithin is not true or field");
      if (value.focusWithin === "field" && value.border === undefined) refuse(name, "a row of the focusWithin field has no border");
      if (value.focusWithin !== undefined && bare) refuse(name, "a row of no element name takes no focus");
      if (value.cursor !== undefined && value.cursor !== "pointer") refuse(name, `the look cursor ${value.cursor} is not pointer`);
      if (value.group !== undefined) {
        if (typeof value.group !== "string" || !/^[a-z][a-z0-9-]*$/.test(value.group)) refuse(name, `the look group ${value.group} is no group name`);
        if (component.targets?.page?.class !== value.group) refuse(name, "the look group is the page class of the row, which the hover of its reveal rows reads");
        if (component.parts.children === undefined || rowChildren(component) !== undefined) refuse(name, "a row of a group gives its children parameter the hover");
      }
      // reveal names the flags that show the row and the group whose hover shows it: the class of the holder on the page and the group of
      // gpuikit, whose hover mygo takes as the parameter hovered (F1987-6.67).
      if (value.reveal !== undefined) {
        onlyKeys(name, "the look reveal", value.reveal, ["flags", "hover", "leave"]);
        // leave: the row takes no place until it shows, as the fold of a sidebar head outside a hovered card (F1987-25.12).
        if (value.reveal.leave !== undefined && value.reveal.leave !== true) refuse(name, "the look reveal leave is not true");
        if (value.reveal.leave === true && value.columns !== undefined) refuse(name, "a row of reveal that leaves is a flex row, not a grid");
        // A reveal without a hover shows the row by its flags alone (F1987-30.14).
        if (!Array.isArray(value.reveal.flags) || value.reveal.flags.length === 0) refuse(name, "the look reveal needs flags");
        for (const [at, flag] of value.reveal.flags.entries()) {
          if (params.get(flag)?.kind !== "flag") refuse(name, `the look reveal flag ${flag} is no flag parameter`);
          if (value.reveal.flags.indexOf(flag) !== at) refuse(name, `the look reveal names the flag ${flag} twice`);
        }
        if (value.reveal.hover !== undefined && (typeof value.reveal.hover !== "string" || !/^[a-z][a-z0-9-]*$/.test(value.reveal.hover))) refuse(name, `the look reveal hover ${value.reveal.hover} is no group name`);
        if (params.has("hovered")) refuse(name, "a row of reveal has no parameter hovered, which mygo takes for the hover of its group");
      }
      if (value.container !== undefined && value.container !== true) refuse(name, "the look container is not true");
      if (value.fillHeight !== undefined && value.fillHeight !== true) refuse(name, "the look fillHeight is not true");
      if (value.scroll !== undefined && (value.scroll !== true || value.direction !== "column")) refuse(name, "the look scroll is true on a column only");
      if (value.minHeight !== undefined) metric(name, "minHeight", value.minHeight);
      if (value.between !== undefined) {
        if (value.direction !== "column" || value.scroll === true) refuse(name, "the look between is a line of a column that does not scroll");
        if (value.gap !== undefined) refuse(name, "the look between draws its line in the room between two items and takes no gap");
        color("the look between", value.between);
      }
      // The position of a column of scroll is one scroll parameter, which a column that does not scroll does not take.
      const scrolls = paramsOf(component, "scroll");
      if (scrolls.length > 1) refuse(name, "a row takes one scroll parameter");
      if (scrolls.length === 1 && value.scroll !== true) refuse(name, "a scroll parameter needs the look scroll");
      if (scrolls.length === 1 && (!bare || component.parts.label !== undefined)) refuse(name, "a row of a scroll parameter has no element name and no label");
    } else if (kind === "space") {
      onlyKeys(name, "the look", component.look, SPACE_LOOK_KEYS);
      if (component.look.grow !== 1) refuse(name, `the look grow ${component.look.grow} is not 1`);
    } else if (kind === "toggle") {
      // A toggle has a track of a width, a height, a radius and a background token, a knob of a size, an inset, a color and a checked color, and the states checked and disabled.
      onlyKeys(name, "the look", component.look, ["width", "height", "radius", "background"]);
      onlyKeys(name, "the knob", component.parts.knob, ["size", "inset", "color"]);
      if (component.parts.checked?.track === undefined || component.parts.checked.knob === undefined) refuse(name, "a toggle names its checked track and knob");
    } else if (kind === "dot") {
      // A dot has one diameter, a space step, and one fill: a token, a color parameter or a tone parameter; it has no state.
      onlyKeys(name, "the look", component.look, DOT_LOOK_KEYS);
      const { diameter, fill } = component.look;
      if (!(steps.has(diameter) && /^u-\d+$/.test(diameter))) refuse(name, `the look diameter ${diameter} is no step u- of the scale`);
      if (params.get(fill)?.kind !== "tone") color("the look", fill);
      if (component.states.length > 0) refuse(name, "a dot has no state");
    } else if (kind === "image") {
      // An image has an edge token and a radius step r-, and no state (F1987-8.62).
      onlyKeys(name, "the look", component.look, IMAGE_LOOK_KEYS);
      if (typeof component.look.border !== "string") refuse(name, `the look border ${component.look.border} is no theme token`);
      color("the look", component.look.border);
      if (!(steps.has(component.look.radius) && /^r-\d+$/.test(component.look.radius))) refuse(name, `the look radius ${component.look.radius} is no step r- of the scale`);
      if (component.states.length > 0) refuse(name, "an image has no state");
    } else if (kind === "rule") {
      // A rule is one point thick, as long as its space step length, with its space step inset on both sides across it, in the token of
      // its fill; it may follow the frame, and it has no state (F1987-7.01).
      onlyKeys(name, "the look", component.look, RULE_LOOK_KEYS);
      const { length, inset, fill, frame } = component.look;
      for (const [key, value] of [["length", length], ["inset", inset]]) {
        if (!(steps.has(value) && /^u-\d+$/.test(value))) refuse(name, `the look ${key} ${value} is no step u- of the scale`);
      }
      if (typeof fill !== "string") refuse(name, `the look fill ${fill} is no theme token`);
      color("the look", fill);
      if (frame !== undefined && frame !== true) refuse(name, "the look frame is not true");
      if (component.states.length > 0) refuse(name, "a rule has no state");
    } else if (kind === "mark") {
      // A mark has the size of its icon, a text step or a chrome metric, a named stroke and one color: a token, a color parameter or a
      // tone of tokens; it has no state (F1987-6.33).
      onlyKeys(name, "the look", component.look, MARK_LOOK_KEYS);
      const { size, stroke, color: ink } = component.look;
      if (size === undefined) refuse(name, "the look of a mark needs a size");
      metric(name, "size", size);
      // A mark of an image draws a declared icon of its own colors at the height size, its current color the chrome color of the mode,
      // as the logo of the home draws brand-text (F1987-34.07).
      if (component.look.image !== undefined) {
        if (component.look.image !== true) refuse(name, "the look image is not true");
        if (stroke !== undefined) refuse(name, "a mark of an image has no stroke");
        const mode = ink?.mode;
        if (typeof chrome[`${mode}-dark`] !== "string" || typeof chrome[`${mode}-light`] !== "string") refuse(name, "a mark of an image needs a color mode of a chrome color on dark and on light");
        onlyKeys(name, "the look color", ink, ["mode"]);
        if (component.states.length > 0) refuse(name, "a mark has no state");
        if ((component.modifiers ?? []).length > 0) refuse(name, "a mark has no modifier");
        if (component.parts.turn !== undefined) refuse(name, "a mark of an image does not turn");
      } else {
        if (!Object.hasOwn(declaration.iconStrokes ?? {}, stroke ?? "")) refuse(name, `the look stroke ${stroke} is no named stroke of iconStrokes`);
        const tone = params.get(ink);
        if (tone?.kind === "tone") {
          if (typeof tone.default === "object") refuse(name, `the look color ${ink} is a tone of objects, which only the box of a button reads`);
        } else color("the look", ink);
      }
      if (component.states.length > 0) refuse(name, "a mark has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a mark has no modifier");
    } else if (kind === "divider") {
      // A divider has the text scale and the color of its label, the fill of its lines, each a theme token, and a gap, a space step; it has
      // no state and no modifier (F1987-6.98).
      onlyKeys(name, "the look", component.look, DIVIDER_LOOK_KEYS);
      const { scale, color: ink, fill, gap } = component.look;
      if (!(String(scale).endsWith("-at-base") && Number(chrome[scale]) > 0)) refuse(name, `the look scale ${scale} is no chrome metric -at-base`);
      for (const [key, token] of [["color", ink], ["fill", fill]]) if (!tokens.has(token)) refuse(name, `the look ${key} ${token} is no theme token`);
      if (typeof gap !== "string" || !gap.startsWith("u-")) refuse(name, "the look gap is no space step u-");
      metric(name, "gap", gap, "the look");
      if (component.states.length > 0) refuse(name, "a divider has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a divider has no modifier");
    } else if (kind === "rich") {
      // A paragraph of runs has a text scale and a color, and a mention its color and weight, a code its background and radius and a link
      // its color, each a theme token or a step; it has no state and no modifier (F1987-6.95).
      onlyKeys(name, "the look", component.look, RICH_LOOK_KEYS);
      const { scale, color: ink, mention, code, link } = component.look;
      if (!(String(scale).endsWith("-at-base") && Number(chrome[scale]) > 0)) refuse(name, `the look scale ${scale} is no chrome metric -at-base`);
      color("the look", ink);
      onlyKeys(name, "the look mention", mention ?? {}, ["color", "weight"]);
      onlyKeys(name, "the look code", code ?? {}, ["background", "radius", "padding"]);
      // The gap is the space between the blocks and after the bullet of an item, and the padding the space inside a block of code.
      if (typeof component.look.gap !== "string" || !component.look.gap.startsWith("u-")) refuse(name, "the look gap is no space step u-");
      metric(name, "gap", component.look.gap, "the look");
      if (code?.padding !== undefined) metric(name, "gap", code.padding, "the look code padding");
      onlyKeys(name, "the look link", link ?? {}, ["color"]);
      if (mention?.color === undefined || code?.background === undefined || link?.color === undefined) refuse(name, "the look needs the mention color, the code background and the link color");
      color("the look mention", mention.color);
      color("the look link", link.color);
      if (!tokens.has(code.background)) refuse(name, `the look code background ${code.background} is no theme token`);
      if (mention.weight !== undefined) metric(name, "weight", mention.weight, "the look mention");
      if (code.radius !== undefined) metric(name, "radius", code.radius, "the look code");
      if (component.states.length > 0) refuse(name, "a paragraph of runs has no state");
      // A modifier of a flag colors the text, the mention, the link and the code of the runs over the look, as the runs on the accent fill
      // of a bubble of the owner take the text on the accent (F1987-6.97).
      for (const modifier of component.modifiers ?? []) {
        const where = `the modifier ${modifier.modifier}`;
        onlyKeys(name, where, modifier, ["modifier", "look"]);
        if (params.get(modifier.modifier)?.kind !== "flag") refuse(name, `${where} of a text of runs names no flag parameter`);
        onlyKeys(name, `${where} look`, modifier.look, ["color", "mention", "code", "link"]);
        const over = modifier.look;
        onlyKeys(name, `${where} mention`, over.mention ?? {}, ["color"]);
        onlyKeys(name, `${where} code`, over.code ?? {}, ["background"]);
        onlyKeys(name, `${where} link`, over.link ?? {}, ["color"]);
        for (const ink of [over.color, over.mention?.color, over.link?.color]) if (ink !== undefined) color(where, ink);
        // The code background on a flag may be a theme token at an alpha step, as the code on the accent fill is acc-fg at alpha-2 (F1987-6.99).
        const back = over.code?.background;
        if (back !== null && typeof back === "object") color(`${where} code background`, back);
        else if (back !== undefined && !tokens.has(back)) refuse(name, `${where} code background ${back} is no theme token`);
      }
    } else if (kind === "countdown") {
      // A countdown has the height of its bar, a chrome metric, one color, a token or a color parameter, and an opacity, a chrome number;
      // it has no state (F1987-6.34).
      onlyKeys(name, "the look", component.look, COUNTDOWN_LOOK_KEYS);
      const { height, color: ink, opacity } = component.look;
      if (height === undefined || ink === undefined || opacity === undefined) refuse(name, "the look of a countdown needs a height, a color and an opacity");
      if (!Object.hasOwn(chrome, height)) refuse(name, `the look height ${height} is no chrome metric`);
      if (params.get(ink)?.kind !== "color") color("the look", ink);
      if (!Number.isFinite(Number(chrome[opacity]))) refuse(name, `the look opacity ${opacity} is no chrome number`);
      if (component.states.length > 0) refuse(name, "a countdown has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a countdown has no modifier");
    } else if (kind === "corners") {
      // The arms of corners are of a theme token, a chrome length long and a chrome length thick; corners have no state.
      onlyKeys(name, "the look", component.look, CORNERS_LOOK_KEYS);
      if (CORNERS_LOOK_KEYS.some((key) => component.look[key] === undefined)) refuse(name, `the look of corners needs ${CORNERS_LOOK_KEYS.join(", ")}`);
      if (!tokens.has(component.look.color)) refuse(name, `the look color ${component.look.color} is no theme token`);
      for (const key of ["length", "thick"]) if (!Object.hasOwn(chrome, component.look[key])) refuse(name, `the look ${key} ${component.look[key]} is no chrome metric`);
      if (component.states.length > 0) refuse(name, "corners have no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "corners have no modifier");
    } else if (kind === "border") {
      // The line of a border is of a theme token, the theme border width wide, with the radius of a card or of the rail, square at the seam.
      onlyKeys(name, "the look", component.look, BORDER_LOOK_KEYS);
      if (BORDER_LOOK_KEYS.some((key) => component.look[key] === undefined)) refuse(name, `the look of a border needs ${BORDER_LOOK_KEYS.join(", ")}`);
      if (!tokens.has(component.look.edge)) refuse(name, `the look edge ${component.look.edge} is no theme token`);
      if (!Object.hasOwn(BORDER_RADII, component.look.radius)) refuse(name, `the look radius of a border is ${Object.keys(BORDER_RADII).join(" or ")}`);
      if (component.look.seam !== "square") refuse(name, "the seam look of a border is square: no radius");
      if (component.states.length > 0) refuse(name, "a border has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a border has no modifier");
    } else if (kind === "handle") {
      // The name of a handle is of a text scale and a theme token, inside the chrome length of its padding at each end (F1987-8.36).
      onlyKeys(name, "the look", component.look, HANDLE_LOOK_KEYS);
      if (HANDLE_LOOK_KEYS.some((key) => component.look[key] === undefined)) refuse(name, `the look of a handle needs ${HANDLE_LOOK_KEYS.join(", ")}`);
      if (!SCALES.includes(component.look.scale)) refuse(name, `the look scale ${component.look.scale} is not ${SCALES.join(" or ")}`);
      if (!tokens.has(component.look.color)) refuse(name, `the look color ${component.look.color} is no theme token`);
      if (!Object.hasOwn(chrome, component.look.pad)) refuse(name, `the look pad ${component.look.pad} is no chrome metric`);
      if (component.states.length > 0) refuse(name, "a handle has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a handle has no modifier");
    } else if (kind === "seam") {
      // The grip of a seam is two chrome lengths, a fill at rest and an active color, which a chrome time changes (F1987-8.32).
      onlyKeys(name, "the look", component.look, SEAM_LOOK_KEYS);
      if (SEAM_LOOK_KEYS.some((key) => component.look[key] === undefined)) refuse(name, `the look of a seam needs ${SEAM_LOOK_KEYS.join(", ")}`);
      for (const key of ["thick", "length", "transition"]) if (!Object.hasOwn(chrome, component.look[key])) refuse(name, `the look ${key} ${component.look[key]} is no chrome metric`);
      color("the look", component.look.fill);
      color("the look active", component.look.active);
      if (component.states.length > 0) refuse(name, "a divider has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a divider has no modifier");
    } else if (kind === "plate") {
      // A plate has a fill, a theme token or a color of a step or a share, which a flag modifier may change; it has no state.
      onlyKeys(name, "the look", component.look, PLATE_LOOK_KEYS);
      if (component.look.fill === undefined) refuse(name, "the look of a plate needs a fill");
      color("the look", component.look.fill);
      const { border, edge, radius, seam } = component.look;
      if (border !== undefined && !Object.hasOwn(chrome, border)) refuse(name, `the look border ${border} is no chrome metric`);
      if ((border === undefined) !== (edge === undefined)) refuse(name, "a plate of a border needs its edge color, and an edge a border");
      if (edge !== undefined) color("the look edge", edge);
      if (radius !== undefined && radius !== "r") refuse(name, "the look radius of a plate is r, the radius of a card");
      if (seam !== undefined && !(seam === "square" && border !== undefined)) {
        refuse(name, "the seam look of a plate is square: the border width bw and no radius, of a plate of a border");
      }
      if (component.states.length > 0) refuse(name, "a plate has no state");
      for (const modifier of component.modifiers ?? []) {
        onlyKeys(name, `the modifier ${modifier.modifier} look`, modifier.look, PLATE_LOOK_KEYS);
        if (modifier.look.fill !== undefined) color(`the modifier ${modifier.modifier}`, modifier.look.fill);
      }
    } else if (kind === "stack") {
      // Every length of a stack is a chrome metric, and its scale and its share are chrome numbers, the share above none and below one.
      onlyKeys(name, "the look", component.look, STACK_LOOK_KEYS);
      if (STACK_LOOK_KEYS.some((key) => component.look[key] === undefined)) refuse(name, `the look of a stack needs ${STACK_LOOK_KEYS.join(", ")}`);
      for (const key of STACK_LOOK_KEYS.filter((each) => each !== "scale" && each !== "share")) {
        if (!Object.hasOwn(chrome, component.look[key])) refuse(name, `the look ${key} ${component.look[key]} is no chrome metric`);
      }
      const { scale, share } = component.look;
      if (!(Number(chrome[scale]) > 0)) refuse(name, `the look scale ${scale} is no chrome number`);
      if (!(Number(chrome[share]) > 0 && Number(chrome[share]) < 1)) refuse(name, `the look share ${share} is no chrome number below one`);
      if (component.states.length > 0) refuse(name, "a stack has no state");
      if ((component.modifiers ?? []).length > 0) refuse(name, "a stack has no modifier");
    } else if (kind === "progress") {
      // A progress bar has one height, a space step, and the tokens of its track and its fill; it has no state.
      onlyKeys(name, "the look", component.look, PROGRESS_LOOK_KEYS);
      const { height, track, fill } = component.look;
      if (!(steps.has(height) && /^u-\d+$/.test(height))) refuse(name, `the look height ${height} is no step u- of the scale`);
      // The ends are round at half the height, the space step of half of it.
      if (!steps.has(halfStep(height))) refuse(name, `the look height ${height} has no step u- of half of it`);
      for (const [key, token] of [["track", track], ["fill", fill]]) if (!tokens.has(token)) refuse(name, `the look ${key} ${token} is no theme token`);
      if (component.states.length > 0) refuse(name, "a progress bar has no state");
    } else if (kind === "icon") {
      // An icon draws a declared icon at a named stroke, a size and a color; it has no state and no modifier (F1987-7.87).
      onlyKeys(name, "the look", component.look, ICON_PART_LOOK_KEYS);
      const { icon, stroke, size } = component.look;
      const table = component.parts.icon !== undefined;
      if (table && icon !== undefined) refuse(name, "an icon of a table has no look icon");
      if (!table && !Object.hasOwn(declaration.icons ?? {}, icon ?? "")) refuse(name, `the look icon ${icon} is no declared icon`);
      if (!Object.hasOwn(declaration.iconStrokes ?? {}, stroke ?? "")) refuse(name, `the look stroke ${stroke} is no named stroke of iconStrokes`);
      if (typeof size !== "string") refuse(name, "the look of an icon needs a size");
      metric(name, "size", size, "the look");
      color("the look", component.look.color);
      if (component.states.length > 0) refuse(name, "an icon has no state");
      // A modifier of the choice of a table colors the icon of a value, as the token of the kind of a notice (F1987-12.18).
      for (const modifier of component.modifiers ?? []) {
        if (!table || modifier.modifier !== component.parts.icon) refuse(name, "an icon has no modifier but one of the choice of its table");
        if (Object.keys(modifier.look ?? {}).some((key) => key !== "color") || modifier.hover !== undefined) refuse(name, "a modifier of an icon draws only its color");
      }
    } else if (kind === "field") {
      // A field draws its text look, its height, its border, its background, its radius and the color of its placeholder.
      const { height, border, background, radius, placeholder, align, ...rest } = component.look;
      onlyKeys(name, "the look", component.look, [...FIELD_TEXT_KEYS, ...FIELD_LOOK_KEYS]);
      look("the look", rest);
      // A height and a radius may also be chrome metrics, as the field of a text of the settings is field-h high with the radius set-r,
      // as the box of a select (F1987-7.70).
      const chromeMetric = (value) => typeof value === "string" && Object.hasOwn(chrome, value) && !steps.has(value);
      if (height !== undefined && !chromeMetric(height)) textHeight(height);
      for (const [key, value] of [["border", border], ["background", background], ["placeholder", placeholder]]) if (value !== undefined) color(`the look ${key}`, value);
      if (radius !== undefined && !chromeMetric(radius) && !(steps.has(radius) && radius.startsWith("r-"))) {
        refuse(name, `the look radius ${radius} is no step r- of the scale and no chrome metric`);
      }
      if (align !== undefined && align !== "end") refuse(name, `the look align ${align} is not end`);
    } else if (kind === "range") {
      // A range draws a track of a height u-, a radius r- and a least width w-, in a color, filled in a color up to the value, and a thumb
      // of a diameter u- with a ring u- inside its edge; the cursor over it is the pointer. Each length is a step of its kind or a declared
      // chrome metric, as every other part takes it, so the Slider of the settings keeps its set-range metrics (F1987-6.13).
      const value = component.look;
      onlyKeys(name, "the look", value, RANGE_LOOK_KEYS);
      const length = (where, step, kind) => {
        const ofKind = typeof step === "string" && steps.has(step) && (kind === "u" ? /^u-\d+$/.test(step) : step.startsWith(`${kind}-`));
        const metric = typeof step === "string" && !steps.has(step) && Object.hasOwn(chrome, step);
        if (!ofKind && !metric) refuse(name, `${where} ${step} is no step ${kind}- of the scale and no chrome metric`);
      };
      length("the look height", value.height, "u");
      length("the look radius", value.radius, "r");
      if (value.minWidth !== undefined) length("the look minWidth", value.minWidth, "w");
      if (value.cursor !== undefined && value.cursor !== "pointer") refuse(name, `the look cursor ${value.cursor} is not pointer`);
      color("the look track", value.track);
      color("the look fill", value.fill);
      if (value.thumb === null || typeof value.thumb !== "object") refuse(name, "the look has no thumb");
      onlyKeys(name, "the look thumb", value.thumb, RANGE_THUMB_KEYS);
      length("the look thumb diameter", value.thumb.diameter, "u");
      length("the look thumb ring", value.thumb.ring, "u");
      for (const key of ["color", "ringColor"]) color(`the look thumb ${key}`, value.thumb[key]);
      if (value.thumb.edge !== undefined) color("the look thumb edge", value.thumb.edge);
      // A range has no modifier; its one state is disabled, which draws an opacity and a cursor.
      if ((component.modifiers ?? []).length > 0) refuse(name, "a range has no modifier");
      for (const state of component.states) {
        if (state.state !== "disabled") refuse(name, `a range has no state ${state.state}`);
        for (const key of Object.keys(state.look)) if (key !== "opacity" && key !== "cursor") refuse(name, "the state disabled of a range draws only opacity and cursor");
      }
    } else if (kind === "select") {
      readSelectLooks();
    } else if (kind === "suggest") {
      readSuggestLooks();
    } else if (component.parts.icon !== undefined) {
      // A button of an icon draws the icon in its box and the text of no look, so its look is the icon, the color of the icon, its radius
      // and the frame (F1987-6.9).
      const { icon, radius, frame, start, badge: badgeLook, ...rest } = component.look;
      // The look start is a space step before the button, and the look badge offset a chrome metric that places the badge from the top
      // end corner of the button, as the margin and the count offset of the bell of the design (F1987-7.14).
      if (start !== undefined && !(steps.has(start) && start.startsWith("u-"))) refuse(name, `the look start ${start} is no step u- of the scale`);
      if (badgeLook !== undefined) {
        if (component.parts.badge === undefined) refuse(name, "the look badge needs a badge part");
        onlyKeys(name, "the look badge", badgeLook, ["offset"]);
        if (!Object.hasOwn(chrome, badgeLook.offset ?? "")) refuse(name, `the look badge offset ${badgeLook.offset} is no chrome metric`);
      }
      onlyKeys(name, "the look", rest, ["color"]);
      // An icon of a scale is an image of its own colors, whose current color is a mode color: the chrome value <mode>-dark or
      // <mode>-light of the palette mode (F1987-6.24).
      const moded = rest.color !== null && typeof rest.color === "object" && rest.color.mode !== undefined;
      if (moded) {
        onlyKeys(name, "the look color", rest.color, ["mode"]);
        const mode = rest.color.mode;
        if (icon?.scale === undefined) refuse(name, `the look color mode ${mode} needs an icon of a scale`);
        if (typeof chrome[`${mode}-dark`] !== "string" || typeof chrome[`${mode}-light`] !== "string") {
          refuse(name, `the look color mode ${mode} has no chrome values ${mode}-dark and ${mode}-light`);
        }
      }
      look("the look", moded ? {} : rest);
      if (icon === undefined) refuse(name, "a button of an icon needs the look icon");
      onlyKeys(name, "the look icon", icon, ICON_LOOK_KEYS);
      if (icon.scale !== undefined) {
        if (icon.size !== undefined) refuse(name, "the look icon has both size and scale");
        if (icon.stroke !== undefined) refuse(name, "the look icon of a scale has no stroke");
        if (!(String(icon.scale).endsWith("-at-base") && Object.hasOwn(chrome, icon.scale))) refuse(name, `the look icon scale ${icon.scale} is no chrome metric -at-base`);
        if (!moded) refuse(name, "the look color of an icon of a scale is no mode color");
        for (const state of component.states) {
          if (Object.keys(state.look).length > 0) refuse(name, `the state ${state.state} of an icon of a scale draws no ${state.look.color !== undefined ? "color" : "look"}`);
        }
        if (paramsOf(component, "flag").length > 0) refuse(name, "a button of an icon of a scale has no flag");
      } else {
        if (icon.size === undefined) refuse(name, "the look icon needs a size");
        metric(name, "size", icon.size, "the look icon");
        if (!Object.hasOwn(declaration.iconStrokes ?? {}, icon.stroke ?? "")) refuse(name, `the look icon stroke ${icon.stroke} is no named stroke of iconStrokes`);
      }
      if ((icon.width === undefined) !== (icon.height === undefined)) refuse(name, "the look icon needs both a width and a height or neither");
      for (const key of ["width", "height"]) if (icon[key] !== undefined) metric(name, key, icon[key], "the look icon");
      // A square icon box is the size of a text step and twice a space step (iconBoxOf of scale.js), in place of a width and a height.
      if (icon.square !== undefined) {
        if (icon.width !== undefined) refuse(name, "the look icon has both a square and a width and a height");
        onlyKeys(name, "the look icon square", icon.square ?? {}, ["text", "space"]);
        if (!steps.has(`size-${icon.square.text}`)) refuse(name, `the look icon square text ${icon.square.text} is no text step of the scale`);
        if (icon.square.space !== "u-0" && !(steps.has(icon.square.space) && icon.square.space.startsWith("u-"))) {
          refuse(name, `the look icon square ${icon.square.space} is no step u- of the scale`);
        }
      }
      // The radius is an r- step or a chrome metric, as set-r-in of the close control of the settings chip.
      if (radius !== undefined) metric(name, "radius", radius);
      if (frame !== undefined && frame !== true) refuse(name, "the look frame is not true");
      // The hover and a state of a flag draw the color of the icon and the background, the hover over the state (F1987-6.73).
      for (const state of component.states) onlyKeys(name, `the state ${state.state}`, state.look, ["color", "background"]);
      if ((component.modifiers ?? []).length > 0) refuse(name, "a button of an icon has no modifier");
    } else if (childrenOf(component) !== undefined) {
      // The look of a button of children holds the row of its children only: its padding, its gap, its indent, its frame, its widths, its
      // radius and the color that a child without one takes.
      const value = component.look;
      for (const key of Object.keys(value)) if (!CHILDREN_LOOK_KEYS.includes(key)) refuse(name, `the look of a button of children has the field ${key}`);
      // The reset of a button is the font of its place, which the button of the page takes before its own font (F1987-30.10).
      if (value.reset !== undefined && value.reset !== "font") refuse(name, `the look reset ${value.reset} is not font`);
      if (value.opacity !== undefined && !/^\d*\.?\d+$/.test(chrome[value.opacity] ?? "")) refuse(name, `the look opacity ${value.opacity} is no chrome ratio`);
      structure("the look", value);
      if (value.gap !== undefined && !(steps.has(value.gap) && value.gap.startsWith("u-")) && !(!steps.has(value.gap) && /px$/.test(chrome[value.gap] ?? ""))) refuse(name, `the look gap ${value.gap} is no step u- of the scale and no chrome metric`);
      // A button of children may stack them in a column, as a swatch stacks its preview over its name.
      if (value.direction !== undefined && value.direction !== "column") refuse(name, `the look direction ${value.direction} is not column`);
      if (value.frame !== undefined && value.frame !== true) refuse(name, "the look frame is not true");
      if (value.fixed !== undefined && value.fixed !== true) refuse(name, "the look fixed is not true");
      if (value.color !== undefined) color("the look", value.color);
      if (value.radius !== undefined) metric(name, "radius", value.radius);
      if (value.after !== undefined) metric(name, "after", value.after);
      // A height of the row is the line of a text step and twice a space step, or a chrome metric, as the height of a modifier.
      if (typeof value.height === "string") {
        if (!Object.hasOwn(chrome, value.height) || steps.has(value.height)) refuse(name, `the look height ${value.height} is no chrome metric`);
      } else if (value.height !== undefined) {
        onlyKeys(name, "the look height", value.height ?? {}, ["text", "space"]);
        if (!steps.has(`line-${value.height.text}`)) refuse(name, `the look height text ${value.height.text} is no text step of the scale`);
        if (value.height.space !== "u-0" && !(steps.has(value.height.space) && value.height.space.startsWith("u-"))) {
          refuse(name, `the look height ${value.height.space} is no step u- of the scale`);
        }
      }
      if (value.edge !== undefined && value.edge !== true) refuse(name, "the look edge is not true");
      // The box at rest may be filled and framed, as the toggle of a tab overlay is filled bg and framed edge; its border is drawn on the
      // edge of the width bw.
      if (value.background !== undefined) color("the look background", value.background);
      if (value.border !== undefined) color("the look border", value.border);
      if (value.border !== undefined && value.edge !== true) refuse(name, "the look border needs the edge");
      checkChildren(childrenOf(component), "button");
      if (!childrenOf(component).some((child) => child.text === component.parts.text)) refuse(name, `its text ${component.parts.text} is shown by no child`);
      // mygo lays the press of a button of named children over its row, which takes no modifier of the pressed element, so a modifier of
      // such a button draws only the slot of its svg child, which mygo draws in the row (F1987-6.35).
      if (namedChildren(component) && (component.modifiers ?? []).some((modifier) => Object.keys(modifier.look).some((key) => key !== "slot") || modifier.hover !== undefined)) {
        refuse(name, "a modifier of a button of named children draws only slot");
      }
      // gpuikit gives an svg child its color when it renders the part, before the hover of the style, so a hover color would miss it; a
      // pressed part reads the hover of its icon as a hovered flag of its own (F1987-7.92), a part that is not pressed takes no such flag.
      if (!component.behaviors.includes("press") && childrenOf(component).some((child) => child.kind === "svg")
        && [component.states.find((state) => state.state === "hover")?.look, ...(component.modifiers ?? []).map((modifier) => modifier.hover)].some((over) => over?.color !== undefined)) {
        refuse(name, "an svg child takes no hover color");
      }
      // gpuikit gives an icon its color when it renders the part, so the hover of the part colors the icon by the hover of its group; a
      // modifier has no group of its own, so its hover colors no icon (F1987-7.38), unless the part is pressed and reads the hover of its
      // icon as a hovered flag of its own (F1987-7.92). An svg child takes its color before the hover.
      if (!component.behaviors.includes("press") && childrenOf(component).some((child) => child.kind === "icon" || child.kind === "svg") && (component.modifiers ?? []).some((modifier) => modifier.hover?.color !== undefined)) {
        refuse(name, "an icon child takes no hover color of a modifier");
      }
    } else if (kind === "button") {
      // A button part takes the corner that the design gives it, a radius step or a chrome metric, without the box of a text.
      // The icon of a look needs a button of an icon; a radius and a frame belong to every button.
      if (component.look.icon !== undefined) refuse(name, "the look icon needs a button of an icon");
      // The box of a button is its fill, a theme token or a tone, with its padding and its radius (F1987-6.26).
      const { radius, fill, border, ...rest } = component.look;
      // A border of a button is a theme token or the tone that names it (F1987-23).
      if (border !== undefined && params.get(border)?.kind !== "tone") color("the look border", border);
      look("the look", rest, false, true);
      if (radius !== undefined) metric(name, "radius", radius);
      if (fill !== undefined) {
        if (rest.padding === undefined || radius === undefined) refuse(name, "the fill of a button needs padding and radius");
        if (typeof fill === "object") color("the look fill", fill);
        else if (!tokens.has(fill) && params.get(fill)?.kind !== "tone") refuse(name, `the look fill ${fill} is no theme token and no tone parameter`);
      }
      // The fill of a button is its one background: no state and no modifier draws another over it.
      if (fill !== undefined && (component.states.some((state) => state.look?.background !== undefined)
        || (component.modifiers ?? []).some((modifier) => modifier.look?.background !== undefined || modifier.hover?.background !== undefined))) {
        refuse(name, "a state or a modifier draws a background over the fill of a button");
      }
    } else look("the look", component.look, kind === "text", kind === "text");
    // An svg parameter is drawn by an svg child.
    for (const param of paramsOf(component, "svg")) {
      if (!partChildren(component).some((child) => child.kind === "svg" && child.svg === param.name)) refuse(name, `the svg parameter ${param.name} is drawn by no part`);
    }
    // An icon parameter names a declared icon and is drawn by the icon of a button part.
    for (const param of paramsOf(component, "icon")) {
      if (component.parts.icon !== param.name && !partChildren(component).some((child) => child.kind === "icon" && child.icon === param.name)) {
        refuse(name, `the icon parameter ${param.name} is drawn by no part`);
      }
      if (param.default !== undefined && !Object.hasOwn(declaration.icons ?? {}, param.default)) refuse(name, `the icon parameter ${param.name} defaults to ${param.default}, which is no declared icon`);
    }
    // The item of radios is a button part: a text look with its padding, its gap before the label and its radius, and the states hover
    // and checked, which draw a color, a weight, a background and an inset ring of the width bw.
    // An item may also be a pill of its own: its height, an edge of the width bw in the color border and its background, which the
    // states hover and checked recolor by border (F1987-17.01).
    if (kind === "radios") {
      // The reset of an item is the font of its place, which the button of the page takes before its own font (F1987-30.10).
      const { gap, radius, height, border, background, reset, ...text } = component.parts.item.look ?? {};
      if (reset !== undefined && reset !== "font") refuse(name, `the item look reset ${reset} is not font`);
      look("the item look", text);
      if (gap !== undefined) metric(name, "gap", gap, "the item look");
      if (radius !== undefined) metric(name, "radius", radius, "the item look");
      if (height !== undefined) metric(name, "height", height, "the item look");
      if (border !== undefined) color("the item look border", border);
      if (background !== undefined) color("the item look background", background);
      const count = component.parts.item.count;
      if (count !== undefined) {
        look("the item count", count.look ?? {});
        for (const state of count.states ?? []) color("the item count state checked", state.look.color);
      }
      for (const state of component.parts.item.states ?? []) {
        onlyKeys(name, `the item state ${state.state}`, state, ["state", "look", "design"]);
        if (!["hover", "checked", "disabled"].includes(state.state)) refuse(name, `the item has the state ${state.state}`);
        // A choice is disabled by the flag disabled of the group or by its own field disabled, so the state needs no flag (F1987-17.01).
        if (state.look.opacity !== undefined && !/^\.?\d/.test(chrome[state.look.opacity] ?? "")) refuse(name, `the item state ${state.state} opacity ${state.look.opacity} is no chrome ratio`);
        onlyKeys(name, `the item state ${state.state} look`, state.look, ITEM_STATE_KEYS);
        const { background, ring, opacity, border, ...rest } = state.look;
        look(`the item state ${state.state}`, rest);
        if (background !== undefined) color(`the item state ${state.state} background`, background);
        if (border !== undefined) color(`the item state ${state.state} border`, border);
        if (ring !== undefined) color(`the item state ${state.state} ring`, ring);
      }
    }
    // A blocks parameter is read by the text of runs (F1987-6.95).
    for (const param of paramsOf(component, "blocks")) {
      if (!(kind === "rich" && component.parts.blocks === param.name)) refuse(name, `the blocks parameter ${param.name} is read by no text of runs`);
    }
    // A fraction is read by a progress bar.
    for (const param of paramsOf(component, "fraction")) {
      // A countdown reads its share left by a fraction too (F1987-6.34).
      if (!(kind === "progress" && component.parts.fraction === param.name) && !(kind === "countdown" && component.parts.left === param.name)) {
        refuse(name, `the fraction parameter ${param.name} is read by no progress bar`);
      }
    }
    // A tone is read by the fill of a dot or of the box of a text (F1987-6.23).
    for (const param of paramsOf(component, "tone")) {
      // A mark reads its tone by its color (F1987-6.33).
      const read = kind === "mark" ? component.look.color === param.name : ["dot", "text", "button"].includes(kind) && component.look.fill === param.name;
      if (!read) refuse(name, `the tone parameter ${param.name} is read by no fill`);
      // A tone of objects sets exactly the fields of the look that name it, and a color of a tone takes no color of a state or a
      // modifier over it (F1987-6.26).
      // A tone of a dot of objects gives each value its fill {fill} or a ring {ring}, an inset line of the width bw and no fill (F1987-6.81).
      if (typeof param.default === "object" && kind === "dot") {
        for (const [value, token] of [...Object.entries(param.tones), ["default", param.default]]) {
          if (Object.keys(token).length !== 1 || (token.fill === undefined && token.ring === undefined)) refuse(name, `the tone ${value} of ${param.name} of a dot sets not one of a fill and a ring`);
        }
      } else if (typeof param.default === "object") {
        if ([...Object.values(param.tones), param.default].some(isRing)) refuse(name, `the tone parameter ${param.name} draws a ring, which only a dot draws`);
        if (kind !== "button" && kind !== "text") refuse(name, `the tone parameter ${param.name} of objects needs the box of a button or a text`);
        const named = TONE_FIELDS.filter((field) => component.look[field] === param.name);
        for (const [value, token] of [...Object.entries(param.tones), ["default", param.default]]) {
          const fields = TONE_FIELDS.filter((field) => token[field] !== undefined);
          if (fields.join() !== named.join()) refuse(name, `the tone ${value} of ${param.name} sets ${fields.join(" and ")}, and the look names the tone in ${named.join(" and ")}`);
        }
        if (named.includes("color") && (component.states.some((state) => state.look?.color !== undefined)
          || (component.modifiers ?? []).some((modifier) => modifier.look?.color !== undefined || modifier.hover?.color !== undefined))) {
          refuse(name, `the color of the tone ${param.name} takes no color of a state or a modifier`);
        }
      }
    }
    for (const state of component.states) {
      onlyKeys(name, `the state ${state.state}`, state, ["state", "look", "title", "design"]);
      // The children draw their own text, so a state of a button of children draws its box: the colors, and the opacity and the cursor of
      // a disabled button. The hover may also underline its text children, as the hover of a link does, and a state of a flag may draw the
      // weight of the text children, as the shown page of the menu is bold (F1987-7.38).
      const childrenKeys = ["color", "background", "border", state.state === "hover" ? "underline" : "weight", "opacity", "cursor"];
      if (childrenOf(component) !== undefined && Object.keys(state.look).some((key) => !childrenKeys.includes(key))) {
        refuse(name, `the state ${state.state} of a button of children draws only ${childrenKeys.slice(0, -1).join(", ")} and ${childrenKeys.at(-1)}`);
      }
      if (!STATES.includes(state.state)) refuse(name, `has the state ${state.state}`);
      // The states of a select are read with its looks.
      if (kind === "select") continue;
      // A state of a flag of a row frames the row: it draws a background and a border, as .tgroup.on of the settings chip.
      // The state disabled of a row dims it and its items at an alpha step, as .c-stepper.is-disabled (F1987-7.81).
      const rowFlag = kind === "row" && Object.hasOwn(FLAG_STATES, state.state);
      const rowDim = rowFlag && state.state === "disabled";
      // The hover of a framed row draws the border of the frame, as the box of the value of a Slider draws the hover of a field
      // (.c-input:hover of the design around .c-num-w, F1987-7.84); a row of no element name keeps no hover.
      const rowHover = kind === "row" && state.state === "hover";
      // The hover of a row may also draw its background, which a modifier of a background draws over while its flag is set, as the row of
      // the launcher is on bg4 under the pointer unless it is selected (.ln-row:hover:not(.hi), F1987-34.21).
      const hoverFill = rowHover && Object.keys(state.look).length === 1 && state.look.background !== undefined;
      if (hoverFill) color("the state hover background", state.look.background);
      if (rowHover && !hoverFill && (component.element === null || component.look.border === undefined || Object.keys(state.look).some((key) => key !== "border"))) {
        refuse(name, "the state hover of a row draws only the border of a framed row of an element name, or its background");
      }
      if (rowDim && Object.keys(state.look).some((key) => key !== "opacity")) refuse(name, "the state disabled of a row draws only opacity");
      if (rowFlag && !rowDim && Object.keys(state.look).some((key) => !["background", "border"].includes(key))) refuse(name, `the state ${state.state} of a row draws only background and border`);
      // A state draws a background and a border color over the look of a button part, which the look itself does not take.
      const { background, border, opacity, cursor, ...rest } = state.look;
      look(`the state ${state.state}`, rest);
      // A state of a field, a range or a button part may draw it at an alpha step, as a disabled field is drawn at half its opacity.
      if (opacity !== undefined) {
        // A toggle takes the disabled opacity of the chrome metrics, the ratio that the hand switch took (docs/spec/settings.md#controls).
        const ratio = (kind === "toggle" || childrenOf(component) !== undefined || kind === "button") && /^\d*\.?\d+$/.test(chrome[opacity] ?? "");
        if (!(steps.has(opacity) && opacity.startsWith("alpha-")) && !ratio) refuse(name, `the state ${state.state} opacity ${opacity} is no step alpha- of the scale nor a chrome ratio of a button or a toggle`);
        if (!["field", "range", "button", "toggle"].includes(kind) && !rowDim) refuse(name, `the state ${state.state} draws an opacity only on a field, a range, a button part, a toggle or a disabled row`);
      }
      // A state of a field, a range or a button part may show the cursor not-allowed, as a disabled field of the design does.
      if (cursor !== undefined) {
        if (cursor !== "not-allowed" && !(cursor === "default" && kind === "button")) refuse(name, `the state ${state.state} cursor ${cursor} is not not-allowed nor default of a button`);
        if (!["field", "range", "button", "toggle"].includes(kind)) refuse(name, `the state ${state.state} draws a cursor only on a field, a range, a button or a toggle part`);
      }
      // A disabled field dims once: a field that draws a border or a background dims its frame and its text at the opacity of its disabled
      // state, and the input of gpuikit draws no dim of its own (F1987-7.86). A bare field, which draws no border and no background in the
      // row that holds it, may draw no opacity of its own: it shows at the opacity of its row, which dims once at the alpha of the design
      // (F1987-7.85).
      const bareField = kind === "field" && component.look.border === undefined && component.look.background === undefined;
      if (kind === "field" && state.state === "disabled" && opacity === undefined && !bareField) {
        refuse(name, "the state disabled of a field that draws a border or a background draws an opacity, which dims its frame and its text once");
      }
      if (background !== undefined) color(`the state ${state.state} background`, background);
      if (border !== undefined) color(`the state ${state.state} border`, border);
      // The input of gpuikit draws its text with no underline (gpui-base 0.12.0 src/input/base/element.rs:3972), so a field draws none.
      if (kind === "field" && rest.underline !== undefined) refuse(name, "the hover of a field draws no underline");
      if ((background !== undefined || border !== undefined) && kind !== "button" && kind !== "field" && kind !== "toggle" && !rowFlag && !rowHover) {
        refuse(name, `the state ${state.state} draws a background or a border only on a button part`);
      }
    }
    for (const behavior of component.behaviors) if (!BEHAVIORS.includes(behavior)) refuse(name, `has the behavior ${behavior}`);
    if (component.behaviors.includes("roving") && (kind !== "row" || component.role !== "tablist")) refuse(name, "the behavior roving needs a row of the role tablist");
    // The behavior focus moves the focus of the keys among the instances of an item, which the state highlighted draws (F1987-6.35).
    const focus = component.behaviors.includes("focus");
    if (focus && !component.behaviors.includes("press")) refuse(name, "the behavior focus needs press");
    for (const gesture of ["doublePress", "drag"]) {
      if (component.behaviors.includes(gesture) && !component.behaviors.includes("press")) refuse(name, `the gesture ${gesture} needs press`);
    }
    if (focus && paramsOf(component, "item").length === 0) refuse(name, "the behavior focus needs an item parameter");
    if (focus && !component.states.some((state) => state.state === "highlighted")) refuse(name, "the behavior focus needs the flag highlighted");
    if (!focus && kind === "button" && component.states.some((state) => state.state === "highlighted")) refuse(name, "the state highlighted of a button needs the behavior focus");
    const pressed = ["button", "radio", "tab", "radiogroup", "link", "combobox", "separator"].includes(component.role);
    if (component.behaviors.includes("press") !== pressed) refuse(name, "a press needs the role button or link, and a button or a link needs press");
    // A radio draws the state checked while its flag checked is set, and a flag is read by its state.
    const checked = component.states.some((state) => state.state === "checked");
    if (component.role === "radio" && !checked) refuse(name, "a radio needs the state checked");
    if (checked && component.role !== "radio") refuse(name, "the state checked needs the role radio");
    for (const state of flagStates(component)) {
      if (flagOf(component, state.state) === undefined) refuse(name, `the state ${state.state} needs the flag parameter ${state.state}`);
      const setters = paramsOf(component, "flag").filter((param) => (param.state ?? param.name) === state.state);
      if (setters.length > 1) refuse(name, `the state ${state.state} has the two flag parameters ${setters.map((param) => param.name).join(" and ")}`);
      if (FLAG_STATES[state.state].button && kind !== "button" && !(kind === "select" && state.state === "disabled") && !(kind === "field" && FLAG_STATES[state.state].field)
        && !(kind === "range" && FLAG_STATES[state.state].range) && !(kind === "row" && state.state === "disabled")) refuse(name, `the state ${state.state} needs a button part`);
      for (const key of Object.keys(state.look)) {
        if (!OVER_KEYS.includes(key) && key !== "opacity" && key !== "cursor") refuse(name, `the state ${state.state} draws only color, weight, background and border`);
      }
    }
    // A kind of a spec surface may provide a context to the nodes under it while a prop has a value, as a card of the tone end provides
    // accent, which a context flag of that name under it reads (F1987-6.97).
    for (const provide of component.provides ?? []) {
      if (component.family !== "generic") refuse(name, "only a generic kind provides a context");
      onlyKeys(name, "a context it provides", provide, ["param", "value", "context"]);
      if (!["choice", "tone", "text"].includes(params.get(provide.param)?.kind)) refuse(name, `its context ${provide.context} reads ${provide.param}, which is no choice, tone or text parameter`);
      if (typeof provide.value !== "string" || provide.value === "") refuse(name, `its context ${provide.context} needs a text value`);
      if (typeof provide.context !== "string" || !/^[a-z][A-Za-z]*$/.test(provide.context)) refuse(name, `the context ${provide.context} is no context name`);
    }
    // A modifier draws its look while the caller sets its flag or gives its choice the value of the modifier.
    for (const modifier of component.modifiers ?? []) {
      const where = `the modifier ${modifier.modifier}`;
      onlyKeys(name, where, modifier, ["modifier", "value", "look", "hover", "design", "textAs", ...(modifier.held === undefined ? [] : ["held"])]);
      if (modifier.textAs !== undefined && (modifier.textAs !== "label" || !(childrenOf(component) ?? []).some((child) => child.kind === "text"))) {
        refuse(name, `${where} textAs ${modifier.textAs} is no label of a button with a text child`);
      }
      // A modifier of a row draws only the fields of ROW_MODIFIER_KEYS, each one value of the look of a row.
      if (kind === "row") {
        const param = params.get(modifier.modifier);
        if (param?.kind !== "flag" && param?.kind !== "choice") refuse(name, `${where} names no flag and no choice parameter`);
        if ((param.kind === "choice") !== (modifier.value !== undefined)) refuse(name, `${where} takes a value exactly for a choice`);
        if (param.kind === "choice" && !param.values.includes(modifier.value)) refuse(name, `${where} has the value ${modifier.value}, which is none of its values`);
        if (modifier.hover !== undefined) refuse(name, `${where} of a row draws no hover`);
        onlyKeys(name, where, modifier.look, ROW_MODIFIER_KEYS);
        if (modifier.look.align !== undefined && !["start", "center", "end"].includes(modifier.look.align)) refuse(name, `${where} align ${modifier.look.align} is not start, center or end`);
        if (modifier.look.grow !== undefined && modifier.look.grow !== true) refuse(name, `${where} grow is not true`);
        if (modifier.look.scroll !== undefined && modifier.look.scroll !== "y") refuse(name, `${where} scroll is not y`);
        // The colors of a modifier of a row are theme tokens; the color and the style of the border recolor the border of the look.
        if (modifier.look.background !== undefined) color(`${where} background`, modifier.look.background);
        if (modifier.look.border !== undefined && !tokens.has(modifier.look.border)) refuse(name, `${where} border ${modifier.look.border} is no theme token`);
        for (const key of ["border", "dashed"]) {
          if (modifier.look[key] !== undefined && component.look.border === undefined && modifier.look.sides === undefined) refuse(name, `${where} ${key} needs a border of the look`);
        }
        // sides draws the line of the look on its sides, or on a row of no border the line of its own border color (F1987-34.21).
        if (modifier.look.sides !== undefined && component.look.border === undefined && modifier.look.border === undefined) refuse(name, `${where} sides needs a border of the look or of the modifier`);
        if (modifier.look.sides !== undefined) {
          const { sides } = modifier.look;
          if (!Array.isArray(sides) || sides.length === 0) refuse(name, `${where} sides names no side`);
          for (const [at, side] of sides.entries()) {
            if (!BORDER_SIDES.includes(side)) refuse(name, `${where} side ${side} is not top, right, bottom or left`);
            if (sides.indexOf(side) !== at) refuse(name, `${where} names the side ${side} twice`);
          }
        }
        if (modifier.look.dashed !== undefined && modifier.look.dashed !== true) refuse(name, `${where} dashed is not true`);
        // opacity, a chrome ratio, fades the row; strike strikes its text through in a color; padEnd, a chrome metric, is its end padding,
        // as a chip of a missing plugin and a removable chip draw (F1987-25.24).
        for (const key of ["opacity", "padEnd"]) {
          const metricName = modifier.look[key];
          if (metricName !== undefined && (typeof metricName !== "string" || steps.has(metricName) || !Object.hasOwn(chrome, metricName))) refuse(name, `${where} ${key} ${metricName} is no chrome metric`);
        }
        if (modifier.look.strike !== undefined) color(`${where} strike`, modifier.look.strike);
        if (modifier.look.flow !== undefined && modifier.look.flow !== "wrap") refuse(name, `${where} flow is not wrap`);
        if (modifier.look.flow !== undefined && component.look.direction !== "column") refuse(name, `${where} flow wraps only a column`);
        // A flag modifier of a row bounds its size: its maxWidth, a width step w-, and its maxHeight, a chrome length or the smaller of a
        // chrome length and the window less a step u-, as the grouped picker layer (F1987-8.67). A bound draws alone in its modifier.
        const { maxWidth, maxHeight } = modifier.look;
        if (ROW_BOUND_KEYS.some((key) => modifier.look[key] !== undefined)) {
          if (param.kind !== "flag") refuse(name, `${where} of a bound names no flag parameter`);
          if (Object.keys(modifier.look).some((key) => !ROW_BOUND_KEYS.includes(key))) refuse(name, `${where} of a bound draws only maxWidth and maxHeight`);
        }
        if (maxWidth !== undefined && !(steps.has(maxWidth) && maxWidth.startsWith("w-"))) refuse(name, `${where} maxWidth ${maxWidth} is no width step w- of the scale`);
        if (maxHeight !== undefined) {
          const bound = typeof maxHeight === "object" && maxHeight !== null ? maxHeight : { length: maxHeight };
          onlyKeys(name, `${where} maxHeight`, bound, ["length", "margin"]);
          if (!/^\d*\.?\d+px$/.test(chrome[bound.length] ?? "")) refuse(name, `${where} maxHeight ${bound.length} is no chrome length`);
          if (bound.margin !== undefined && !(steps.has(bound.margin) && bound.margin.startsWith("u-"))) {
            refuse(name, `${where} maxHeight margin ${bound.margin} is no step u- of the scale`);
          }
        }
        continue;
      }
      // A modifier of a text of runs colors its runs, which the reader of its look reads (F1987-6.97).
      if (kind === "rich") continue;
      // The children of a button draw their own weight, so a modifier of such a button draws no weight; its size reaches the text children (F1987-7.100).
      for (const key of ["weight"]) {
        if (childrenOf(component) !== undefined && modifier.look[key] !== undefined) refuse(name, `${where} of a button of children draws no ${key}`);
      }
      const param = params.get(modifier.modifier);
      if (param?.kind !== "flag" && param?.kind !== "choice") refuse(name, `${where} names no flag and no choice parameter`);
      if (param.kind === "flag" && modifier.value !== undefined) refuse(name, `${where} of a flag takes no value`);
      if (param.kind === "choice" && modifier.value === undefined) refuse(name, `${where} of a choice needs a value`);
      if (param.kind === "choice" && !param.values.includes(modifier.value)) refuse(name, `${where} has the value ${modifier.value}, which is none of its values`);
      // The look of a modifier of a plate is its fill, which the reader of the plate checks (F1987-8.26).
      if (kind === "plate") continue;
      // A flag modifier of a button with an svg child may widen the slot of the child by a space step (F1987-6.35).
      if (modifier.look.slot !== undefined) {
        if (!(steps.has(modifier.look.slot) && modifier.look.slot.startsWith("u-"))) refuse(name, `${where} slot ${modifier.look.slot} is no step u- of the scale`);
        if (!(childrenOf(component) ?? []).some((child) => child.kind === "svg")) refuse(name, `${where} slot needs an svg child`);
        if (param.kind !== "flag") refuse(name, `${where} slot needs a flag`);
      }
      // A flag modifier of a text may cut it to one line at its end or at its start, over a look that wraps (F1987-9.25).
      if (modifier.look.wrap !== undefined) {
        if (kind !== "text") refuse(name, `${where} wrap needs a text part`);
        if (!ELIDES.includes(modifier.look.wrap)) refuse(name, `${where} wrap ${modifier.look.wrap} is no wrap that cuts a text to one line`);
        if (param.kind !== "flag") refuse(name, `${where} wrap needs a flag`);
        if (ELIDES.includes(component.look.wrap)) refuse(name, `${where} wrap needs a look that wraps`);
        if (isBox(component.look)) refuse(name, `${where} wrap needs a text of no box`);
      }
      for (const key of Object.keys(modifier.look)) {
        // A modifier of a field may color the ring of its focus, as the invalid field rings in no (F1987-6.38).
        if (key === "slot" || key === "wrap" || (key === "ring" && kind === "field")) continue;
        if (!OVER_KEYS.includes(key) && !SIZE_KEYS.includes(key) && !FONT_KEYS.includes(key) && key !== "alignSelf") {
          refuse(name, `${where} draws only ${[...OVER_KEYS, ...SIZE_KEYS, ...FONT_KEYS, "alignSelf"].join(", ").replace(/, (\w+)$/, " and $1")}`);
        }
      }
      // A modifier aligns the part itself, as the room ends the bubble of its owner (F1987-6.84); a row draws no modifier.
      selfAlign(where, modifier.look);
      // The width fill is the width of the container, which a modifier takes beside the width steps.
      const { background, border, size, height, square, slot, ring, alignSelf, wrap, ...rest } = modifier.look;
      if (ring !== undefined) {
        color(`${where} ring`, ring);
        if (component.look.border === undefined) refuse(name, `${where} ring needs a field of a border, which draws its focus`);
      }
      if (rest.width === "fill") delete rest.width;
      look(where, rest);
      if (background !== undefined) color(`${where} background`, background);
      if (border !== undefined) color(`${where} border`, border);
      if ((background !== undefined || border !== undefined) && kind !== "button" && kind !== "field" && kind !== "toggle") refuse(name, `${where} draws a background or a border only on a button part`);
      // A modifier of a field draws its colors, its weight, its font and its text size; the box of a field is that of its look.
      if (kind === "field" && Object.keys(modifier.look).some((key) => !OVER_KEYS.includes(key) && !FONT_KEYS.includes(key) && key !== "size" && key !== "ring")) {
        refuse(name, `${where} draws only color, weight, background, border, font, mono, size and ring on a field`);
      }
      // A modifier draws the font and the text size of the look with the fields and the meaning of the look; the box of a modifier, a
      // height of a text step and a space step, the space steps of the padding and a width step, stays on a button part.
      if (BOX_SIZE_KEYS.some((key) => modifier.look[key] !== undefined) && kind !== "button" && childrenOf(component) === undefined) refuse(name, `${where} draws a box only on a button part`);
      const fonts = FONT_KEYS.filter((key) => modifier.look[key] !== undefined);
      if ((fonts.length > 0 || size !== undefined) && kind !== "text" && kind !== "button" && kind !== "field") refuse(name, `${where} draws a font only on a text or a button part`);
      for (const key of fonts) {
        if (component.look.font === undefined && component.look.mono === undefined) refuse(name, `${where} draws ${key} over a look that names no font and no mono`);
      }
      if (size !== undefined) {
        // A size is a step of the scale or a chrome metric, as the size of the look.
        if (typeof size !== "string") refuse(name, `${where} size ${size} is no step size- of the scale and no chrome metric`);
        metric(name, "size", size, where);
        // The line of the part follows the size of the modifier, so it is a multiple of the size and no step of its own.
        // A look of a scale size takes the size of a modifier in place of its scale (F1987-9.23); a button of children has the size of its
        // text child, which the modifier replaces (F1987-7.100).
        if (component.look.size === undefined && component.look.scale === undefined && !(childrenOf(component) ?? []).some((child) => child.kind === "text" && child.look.size !== undefined)) refuse(name, `${where} size needs a size in the look`);
        if (isStep(component.look.line)) refuse(name, `${where} size needs a line of the look that is a multiple of the size`);
      }
      if (height !== undefined) {
        // A height is the line of a text step and twice a space step, or a chrome metric, the height that the design gives a placement.
        if (typeof height === "string") {
          if (!Object.hasOwn(chrome, height) || steps.has(height)) refuse(name, `${where} height ${height} is no chrome metric`);
        } else {
          if (height === null || typeof height !== "object") refuse(name, `${where} height is no text step and space step of the scale`);
          onlyKeys(name, `${where} height`, height, ["text", "space"]);
          if (!steps.has(`line-${height.text}`)) refuse(name, `${where} height text ${height.text} is no text step of the scale`);
          if (height.space !== "u-0" && !(steps.has(height.space) && height.space.startsWith("u-"))) refuse(name, `${where} height ${height.space} is no step u- of the scale`);
        }
      }
      if (square !== undefined && square !== true) refuse(name, `${where} square is not true`);
      if (modifier.hover !== undefined) {
        if (kind !== "button") refuse(name, `${where} draws a hover only on a button part`);
        onlyKeys(name, `${where} hover`, modifier.hover, HOVER_KEYS);
        for (const key of HOVER_KEYS) if (modifier.hover[key] !== undefined) color(`${where} hover ${key}`, modifier.hover[key]);
      }
    }
    const modified = (param) => (component.modifiers ?? []).some((modifier) => modifier.modifier === param.name);
    for (const param of paramsOf(component, "flag")) {
      const states = [...component.states, ...(component.parts.item?.states ?? [])];
      const stated = states.some((state) => state.state === (param.state ?? param.name) && Object.hasOwn(FLAG_STATES, state.state));
      if (stated && modified(param)) refuse(name, `the flag parameter ${param.name} is read by both a state and a modifier`);
      // The flag of the turn of a mark is read by the mark (F1987-6.33).
      // The flag of the hold of a countdown is read by the countdown (F1987-6.34).
      const revealed = component.look?.reveal?.flags?.includes(param.name) === true;
      // The secret flag of a field masks its line (F1987-6.39).
      const secret = kind === "field" && component.parts.secret === param.name;
      if (secret && (stated || modified(param))) refuse(name, `the flag parameter ${param.name} masks the field and is read by no state and no modifier`);
      if (!stated && !modified(param) && !revealed && !secret && !(kind === "mark" && component.parts.turn === param.name) && !(kind === "countdown" && component.parts.hold === param.name)
        && !(kind === "stack" && component.parts.spread === param.name) && !(kind === "seam" && [component.parts.grip, component.parts.held].includes(param.name))
        && !(kind === "handle" && [component.parts.lead, component.parts.fold].includes(param.name)) && component.follow !== param.name) {
        refuse(name, `the flag parameter ${param.name} is read by no state, no modifier and no reveal`);
      }
    }
    for (const param of paramsOf(component, "choice")) if (!modified(param) && component.parts.icon !== param.name && !(kind === "stack" && component.parts.form === param.name) && !(kind === "seam" && component.parts.axis === param.name)) refuse(name, `the choice parameter ${param.name} is read by no modifier`);
    // files: the file of each host in the directory of the family file that holds the block, when it is not the family file (F1987-24.00).
    if (component.files !== undefined) {
      onlyKeys(name, "the files", component.files, ["page", "css", "mygo", "gpuikit"]);
      for (const host of Object.keys(component.files)) {
        try { componentFile(component, host); } catch (error) { refuse(name, error.message.replace(/^\w+: /, "")); }
      }
    }
    for (const [target, value] of Object.entries(component.targets ?? {})) {
      if (!TARGET_NAMES.includes(target)) refuse(name, `has the target ${target}`);
      // kit: the name of the factory of the view component kit that the page writes for the component, in the shape of the kit (S1).
      // list and item: the classes of the list and of the option of a select on the page, as .set-pop and .set-opt (F1987-6.21).
      const pageKeys = ["class", "inherits", "reason", "kit", "frame", ...(kind === "text" || kind === "row" ? ["tag"] : []), ...(kind === "select" ? ["list", "item"] : []), ...(kind === "suggest" ? ["item"] : []),
        ...(kind === "stack" ? ["stretch"] : []), ...(kind === "row" ? ["dim", "scroll"] : [])];
      onlyKeys(name, `the target ${target}`, value, target === "page" ? pageKeys : ["class", "inherits", "reason"]);
      if (value.kit !== undefined) {
        if (typeof value.kit !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(value.kit)) refuse(name, `the kit factory ${value.kit} is no name of a function`);
        if (!["controls", "room"].includes(component.family)) refuse(name, `the kit factory ${value.kit} is of a family that a plugin draws, controls or room`);
        if (!["text", "button", "radios", "select", "field"].includes(kind)) refuse(name, "a kit factory draws a text, a button, radios, a select or a field");
        if (kits.has(value.kit)) refuse(name, `the kit factory ${value.kit} is named twice`);
        kits.add(value.kit);
      }
      if (value.tag !== undefined && !PAGE_TAGS.includes(value.tag)) refuse(name, `the target ${target} has the tag ${value.tag}`);
      // The page draws no dim of a layer where the dialog document of the native modal dims the window (docs/spec/native-modals.md).
      if (value.dim !== undefined) {
        if (value.dim !== "document") refuse(name, `the page dim ${value.dim} is not document`);
        if (component.look.dim === undefined) refuse(name, "the page dim needs a look dim");
      }
      // A row of the page target scroll scrolls its items on the page, where they are its children, while mygo and gpuikit scroll an inner
      // list of their own, as the picker layer (F1987-8.68).
      if (value.scroll !== undefined && value.scroll !== true) refuse(name, "the page scroll is not true");
      // The page takes the frame factor of a container that it zooms already, so a part of the frame there writes no zoom of its own.
      for (const key of value.inherits ?? []) if (!(key === "font" || (key === "frame" && target === "page"))) refuse(name, `the target ${target} inherits ${key}`);
      if (value.inherits?.includes("frame") && component.look.frame !== true) refuse(name, `the target ${target} inherits frame of a part that is not of the frame`);
      if (value.inherits !== undefined && typeof value.reason !== "string") refuse(name, `the target ${target} inherits without a reason`);
      // A part of a layer that carries the frame factor on its own element, as the picker, multiplies its lengths by it on the page.
      if (value.frame !== undefined) {
        if (value.frame !== "carried") refuse(name, `the page frame ${value.frame} is not carried`);
        if (component.look.frame !== true) refuse(name, "the page frame carried of a part that is not of the frame");
        if (value.inherits?.includes("frame")) refuse(name, "the page target both inherits frame and carries it");
      }
    }
    if (typeof component.targets?.page?.class !== "string") refuse(name, "names no class of the page");
    // An indent grows the start side of the padding by its space step for each level of the one depth parameter, which reads nothing else.
    const depths = paramsOf(component, "depth");
    if (depths.length > 1) refuse(name, `has the two depth parameters ${depths.map((param) => param.name).join(" and ")}`);
    const { indent } = component.look;
    if (indent !== undefined) {
      if (!(typeof indent === "string" && steps.has(indent) && indent.startsWith("u-"))) refuse(name, `the look indent ${indent} is no step u- of the scale`);
      if (component.look.padding === undefined) refuse(name, "the look indent needs a padding");
      if (depths.length === 0) refuse(name, "the look indent needs a parameter of the kind depth");
      if (isBox(component.look)) refuse(name, "a part of an indent draws no box");
      if (modifies(component, "padding")) refuse(name, "an indent takes no modifier that draws a padding");
    }
    for (const param of depths) if (indent === undefined) refuse(name, `the depth parameter ${param.name} is read by no indent`);
    if (depths.length > 0 && component.targets.page.kit !== undefined) refuse(name, "a kit factory takes no depth parameter");
    if (kind === "suggest" && typeof component.targets.page.item !== "string") refuse(name, "a suggestion list names the class of its row on the page, item");
    if (kind === "select" && ["list", "item"].some((key) => typeof component.targets.page[key] !== "string")) {
      refuse(name, "a select names the classes of its list and its option on the page, list and item");
    }
    return placed === undefined ? component : { ...component, look: placed };
  }).map(withMixTones), tokens);
}

// ---- bars ----------------------------------------------------------------------------------------------------------------------------

/** The kinds of the values of a bar: a text, a whole number and a flag that only a when reads (F1987-7.05). */
const BAR_VALUE_KINDS = Object.freeze(["text", "number", "flag"]);
/** The part kinds that a slot of a bar draws: a text, a button of a label and a space. */
const SLOT_KINDS = Object.freeze(["text", "button", "space"]);
/** The parameter kinds of a part that a slot fills: its element name, its texts and its colors. */
const SLOT_PARAM_KINDS = Object.freeze(["element", "text", "color"]);

/**
 * The pieces of a template of a slot: {value} names a value of the bar, the rest is literal text, in order; a brace that opens no value
 * name is refused.
 */
export function templatePieces(template) {
  const pieces = [];
  let rest = template;
  while (rest.length > 0) {
    const at = rest.indexOf("{");
    if (at < 0) {
      pieces.push({ text: rest });
      break;
    }
    if (at > 0) pieces.push({ text: rest.slice(0, at) });
    const match = /^\{([a-z][A-Za-z0-9]*)\}/.exec(rest.slice(at));
    if (match === null) return null;
    pieces.push({ value: match[1] });
    rest = rest.slice(at + match[0].length);
  }
  return pieces.some((piece) => piece.text?.includes("}")) ? null : pieces;
}

/**
 * Reads the bars of the row components of components (F1987-7.05): a bar is a composition of the row, its slots in order, each a part of
 * the family of the row that shows the values of the bar. Returns the components, a component of bars with each slot holding the
 * component of its part in of.
 */
function readBars(components, tokens) {
  const byName = new Map(components.map((component) => [component.name, component]));
  const names = new Set();
  return components.map((component) => {
    if (component.bars === undefined) return component;
    const { name } = component;
    if (component.parts.kind !== "row" || component.element === null) refuse(name, "only a row of an element name has bars");
    if (paramsOf(component, "flag").length > 0) refuse(name, "a row of flags has no bars");
    if (!Array.isArray(component.bars) || component.bars.length === 0) refuse(name, "the bars are no list of bars");
    const bars = component.bars.map((bar) => {
      onlyKeys(name, "a bar", bar, ["name", "summary", "element", "values", "slots"]);
      const where = `the bar ${bar.name}`;
      if (typeof bar.name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(bar.name)) refuse(name, `a bar has the name ${bar.name}`);
      if (names.has(bar.name) || byName.has(bar.name)) refuse(name, `${where} is declared twice`);
      names.add(bar.name);
      if (typeof bar.summary !== "string" || typeof bar.element !== "string") refuse(name, `${where} needs a summary and an element name`);
      const values = new Map();
      for (const value of bar.values ?? []) {
        onlyKeys(name, `${where} value`, value, ["name", "kind"]);
        if (typeof value.name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(value.name)) refuse(name, `${where} has the value ${value.name}`);
        if (!BAR_VALUE_KINDS.includes(value.kind)) refuse(name, `${where} value ${value.name} has the kind ${value.kind}`);
        if (values.has(value.name)) refuse(name, `${where} value ${value.name} is declared twice`);
        values.set(value.name, value);
      }
      const read = new Set();
      if (!Array.isArray(bar.slots) || bar.slots.length === 0) refuse(name, `${where} has no slots`);
      const slots = bar.slots.map((slot, index) => {
        const at = `${where} slot ${index + 1}`;
        const of = byName.get(slot.part);
        if (of === undefined) refuse(name, `${at} draws ${slot.part}, which is no component`);
        if (of.family !== component.family) refuse(name, `${at} draws ${slot.part} of the family ${of.family}`);
        if (!SLOT_KINDS.includes(of.parts.kind) || of.parts.icon !== undefined || childrenOf(of) !== undefined) {
          refuse(name, `${at} draws ${slot.part}, which is no text, button of a label or space`);
        }
        const bad = of.params.find((param) => !SLOT_PARAM_KINDS.includes(param.kind));
        if (bad !== undefined) refuse(name, `${at} draws ${slot.part}, whose parameter ${bad.name} no slot fills`);
        const element = of.params.find((param) => param.kind === "element");
        const texts = paramsOf(of, "text").map((param) => param.name);
        const colors = paramsOf(of, "color");
        const press = of.behaviors.includes("press");
        onlyKeys(name, at, slot, ["part", "when", ...(element === undefined ? [] : ["name"]), ...texts, ...colors.map((param) => param.name),
          ...(press ? ["command"] : [])]);
        if (element !== undefined && element.optional !== true && typeof slot.name !== "string") refuse(name, `${at} needs the element name name`);
        if (press && typeof slot.command !== "string") refuse(name, `${at} presses ${slot.part} and needs a command`);
        for (const text of texts) {
          if (typeof slot[text] !== "string") refuse(name, `${at} needs the text ${text}`);
          const pieces = templatePieces(slot[text]);
          if (pieces === null) refuse(name, `${at} text ${text} has a brace that names no value`);
          for (const piece of pieces.filter((item) => item.value !== undefined)) {
            const value = values.get(piece.value);
            if (value === undefined) refuse(name, `${at} text ${text} names ${piece.value}, which is no value of the bar`);
            if (value.kind === "flag") refuse(name, `${at} text ${text} shows the flag ${piece.value}`);
            read.add(piece.value);
          }
        }
        for (const param of colors) {
          const color = slot[param.name] ?? param.default;
          if (color === undefined) refuse(name, `${at} needs the color ${param.name}`);
          if (!tokens.has(color)) refuse(name, `${at} color ${param.name} ${color} is no theme token`);
        }
        if (slot.when !== undefined) {
          const value = values.get(slot.when);
          if (value === undefined || value.kind === "number") refuse(name, `${at} shows when ${slot.when}, which is no text or flag of the bar`);
          if (of.parts.kind === "space") refuse(name, `${at} is a space, which shows always`);
          read.add(slot.when);
        }
        return { ...slot, of };
      });
      for (const value of values.keys()) if (!read.has(value)) refuse(name, `${where} value ${value} is read by no slot`);
      return { ...bar, values: [...values.values()], slots };
    });
    return { ...component, bars };
  });
}

/** The color of a slot for each color parameter of its part: the token of the slot or the default of the parameter. */
const slotColors = (slot) => paramsOf(slot.of, "color").map((param) => slot[param.name] ?? param.default);

/** The pages of a slot: the template of each text parameter of its part. */
const slotTexts = (slot) => paramsOf(slot.of, "text").map((param) => slot[param.name]);

/** The kind of a value of a bar by its name. */
const barValue = (bar, name) => bar.values.find((value) => value.name === name);

/** The words of a bar in a comment: its summary, its element and what its slots show. */
const barWords = (bar) => `${bar.summary} as the element ${bar.element}, its slots in the order of the spec`;

/**
 * The factory of each bar of a row on the page: create<Name>(root, {values, bind}) marks root as the row, appends the element of each
 * slot, binds the command of each button with bind, and returns draw(visible), which hides root or writes the texts of the values that
 * values() gives and hides each slot whose when is not set.
 */
function pageBars(component) {
  return (component.bars ?? []).map((bar) => {
    const type = rustType(bar.name);
    const names = bar.values.map((value) => value.name);
    const lines = [
      "",
      ...commentLines(" *", `Creates ${barWords(bar)}, in root. values() gives its values {${names.join(", ")}} when it draws, and bind(element, command, params) binds the command of a button. draw(visible) shows the bar and writes its texts, or hides it when visible is false.`).map((line, index) => (index === 0 ? `/**${line.slice(2)}` : line)),
      " */",
      `export function create${type}(root, { values, bind }) {`,
      "  const doc = root.ownerDocument;",
      `  ${component.name}Element(root);`,
      "  const slots = [",
    ];
    const drawn = [];
    const binds = [];
    bar.slots.forEach((slot, index) => {
      const of = slot.of;
      const options = [];
      if (slot.name !== undefined) options.push(`name: ${JSON.stringify(slot.name)}`);
      for (const [param, template] of paramsOf(of, "text").map((item) => [item.name, slot[item.name]])) {
        const pieces = templatePieces(template);
        if (pieces.every((piece) => piece.value === undefined)) options.push(`${param}: ${JSON.stringify(template)}`);
        else drawn.push(`      slots[${index}].textContent = \`${pieces.map((piece) => (piece.value === undefined ? piece.text.replace(/[`\\$]/g, "\\$&") : `\${${piece.value}}`)).join("")}\`;`);
      }
      if (slot.when !== undefined) drawn.push(`      slots[${index}].hidden = !${slot.when};`);
      if (slot.command !== undefined) binds.push(`  bind(slots[${index}], ${JSON.stringify(slot.command)}, {});`);
      lines.push(`    ${of.name}Element(doc${options.length === 0 ? "" : `, { ${options.join(", ")} }`}),`);
    });
    lines.push("  ];", ...binds, "  root.append(...slots);", "  return {", "    draw(visible) {", "      root.hidden = !visible;", "      if (!visible) return;");
    if (names.length > 0) lines.push(`      const { ${names.join(", ")} } = values();`);
    lines.push(...drawn, "    },", "  };", "}");
    return `\n${lines.join("\n")}`;
  }).join("");
}

/** The Go expression of a template of a slot: its literal texts and its values joined by +, a number through strconv.Itoa. */
function goTemplate(bar, template) {
  return templatePieces(template).map((piece) => {
    if (piece.value === undefined) return JSON.stringify(piece.text);
    return barValue(bar, piece.value).kind === "number" ? `strconv.Itoa(values.${piece.value})` : `values.${piece.value}`;
    // gofmt writes + without spaces in a call of several arguments, which every slot call is.
  }).join("+");
}

/** The Go condition of the when of a slot: a flag is set, a text is not empty. */
const goBarWhen = (bar, when) => (barValue(bar, when).kind === "flag" ? `values.${when}` : `values.${when} != ""`);

/**
 * The struct of the values of each bar of a row in mygo and its draw method, which draws the row as the element of the bar with a call
 * of the method of the part of each slot in order, a slot of a when only while its value is set.
 */
function goBars(component) {
  const goType = { text: "string", number: "int", flag: "bool" };
  const lengths = paramsOf(component, "length").map((param) => param.name);
  return (component.bars ?? []).map((bar) => {
    const values = `${bar.name}Values`;
    const width = Math.max(0, ...bar.values.map((value) => value.name.length));
    const lines = [
      "",
      ...commentLines("//", `${values} are the values that ${bar.summary} shows.`),
      `type ${values} struct {`,
      ...bar.values.map((value) => `\t${value.name.padEnd(width)} ${goType[value.kind]}`),
      "}",
      "",
      ...commentLines("//", `${bar.name} draws ${barWords(bar)}: ${component.summary} of the size width by height whose top line has the width ${lengths.join(" and ")}.`),
      `func (s *Shell) ${bar.name}(c *ui.Context, width, height, ${lengths.join(", ")} float32, values ${values}) {`,
      `\ts.${component.name}(c, ${JSON.stringify(bar.element)}, width, height, ${lengths.join(", ")}, func() {`,
    ];
    for (const slot of bar.slots) {
      const of = slot.of;
      let call;
      if (of.parts.kind === "space") call = `${of.name}(c)`;
      else {
        const element = of.params.find((param) => param.kind === "element");
        const press = of.behaviors.includes("press");
        const args = [...(element === undefined ? [] : [JSON.stringify(slot.name ?? "")]), ...(press ? [JSON.stringify(slot.command)] : []),
          ...slotTexts(slot).map((template) => goTemplate(bar, template)), ...(press ? ["nil"] : []), ...slotColors(slot).map((color) => goColor(of, color))];
        call = `s.${of.name}(c, ${args.join(", ")})`;
      }
      if (slot.when === undefined) lines.push(`\t\t${call}`);
      else lines.push(`\t\tif ${goBarWhen(bar, slot.when)} {`, `\t\t\t${call}`, "\t\t}");
    }
    lines.push("\t})", "}");
    return `\n${lines.join("\n")}`;
  }).join("");
}

/** The width of a line as rustfmt counts it: a wide character of Hangul or CJK takes two columns. */
const rustWidth = (line) => [...line].reduce((width, ch) => width + (/[\u1100-\u115F\u2E80-\uA4CF\uAC00-\uD7A3\uF900-\uFAFF\uFE30-\uFE4F\uFF00-\uFF60\uFFE0-\uFFE6]/.test(ch) ? 2 : 1), 0);

/** The lines of the signature of a free function, as rustfmt writes it: on one line within 100 columns, else one argument a line. */
function rustFunctionLines(head, args, tail) {
  const line = `${head}(${args.join(", ")})${tail}`;
  return rustWidth(line) <= 100 ? [line] : [`${head}(`, ...args.map((arg) => `    ${arg},`), `)${tail}`];
}

/** The Rust expression of a template of a slot: a value alone is its clone, else format! of the literal texts and the values. */
function rustTemplate(template) {
  const pieces = templatePieces(template);
  if (pieces.length === 1 && pieces[0].value !== undefined) return `values.${rustSnake(pieces[0].value)}.clone()`;
  if (pieces.every((piece) => piece.value === undefined)) return JSON.stringify(template);
  const format = pieces.map((piece) => (piece.value === undefined ? piece.text.replace(/[{}]/g, "$&$&") : "{}")).join("");
  return `format!(${[JSON.stringify(format), ...pieces.filter((piece) => piece.value !== undefined).map((piece) => `values.${rustSnake(piece.value)}`)].join(", ")})`;
}

/** The Rust condition of the when of a slot: a flag is set, a text is not empty. */
const rustBarWhen = (bar, when) => (barValue(bar, when).kind === "flag" ? `values.${rustSnake(when)}` : `!values.${rustSnake(when)}.is_empty()`);

/**
 * The struct of the values of each bar of a row in gpuikit and its function, which returns the row as the element of the bar with the
 * part of each slot in order, a slot of a when only while its value is set; press gives the handler of the command of a button.
 */
function rustBars(component) {
  const rustTypes = { text: "SharedString", number: "usize", flag: "bool" };
  const row = rustType(component.name);
  const lengths = paramsOf(component, "length").map((param) => rustSnake(param.name));
  return (component.bars ?? []).map((bar) => {
    const values = `${rustType(bar.name)}Values`;
    const pressed = bar.slots.some((slot) => slot.command !== undefined);
    const lines = [
      "",
      ...rustDoc("", `${values} are the values that ${bar.summary} shows.`),
      "#[derive(Clone, Debug, Default)]",
      `pub struct ${values} {`,
      ...bar.values.map((value) => `    pub ${rustSnake(value.name)}: ${rustTypes[value.kind]},`),
      "}",
      "",
      ...rustDoc("", `${rustSnake(bar.name)} returns ${barWords(bar)}: ${component.summary} of the size size whose top line has the width ${lengths.join(" and ")}${pressed ? "; press gives the handler that runs the command of a button" : ""}.`),
      ...rustFunctionLines(`pub fn ${rustSnake(bar.name)}`, ["binder: &Rc<Binder>", "size: (Pixels, Pixels)", ...lengths.map((name) => `${name}: Pixels`), "look: FrameLook",
        `values: ${values}`, ...(pressed ? ["press: impl Fn(&str) -> Press"] : [])], ` -> ${row} {`),
      "    let p = look.palette;",
      `    let mut bar = ${row}::new(binder, ${JSON.stringify(bar.element)}, size, ${lengths.join(", ")}, look);`,
    ];
    for (const slot of bar.slots) {
      const of = slot.of;
      // Each slot is a few short lines that the formatter keeps: its texts, its part, its element name and its press, then the part.
      const body = [];
      if (of.parts.kind === "space") body.push(`bar = bar.part(${rustType(of.name)});`);
      else {
        const element = of.params.find((param) => param.kind === "element");
        const named = element?.optional === true;
        const texts = paramsOf(of, "text").map((param) => rustSnake(param.name));
        texts.forEach((text, index) => body.push(`let ${text} = ${rustTemplate(slotTexts(slot)[index])};`));
        const args = [...(element === undefined || named ? [] : ["binder", JSON.stringify(slot.name)]), ...texts,
          ...slotColors(slot).map((color) => rustColor(of, color, "p")), "look"];
        body.push(`let part = ${rustType(of.name)}::new(${args.join(", ")});`);
        if (named && slot.name !== undefined) body.push(`let part = part.named(binder, ${JSON.stringify(slot.name)});`);
        if (slot.command !== undefined) body.push(`let part = part.on_press(press(${JSON.stringify(slot.command)}));`);
        body.push("bar = bar.part(part);");
      }
      if (slot.when === undefined) lines.push(...body.map((line) => `    ${line}`));
      else lines.push(`    if ${rustBarWhen(bar, slot.when)} {`, ...body.map((line) => `        ${line}`), "    }");
    }
    lines.push("    bar", "}");
    const wide = lines.find((line) => !line.trimStart().startsWith("///") && rustWidth(line) > 100);
    if (wide !== undefined) refuse(component.name, `the bar ${bar.name} writes a line wider than the 100 columns that rustfmt keeps: ${wide.trim()}`);
    return `\n${lines.join("\n")}`;
  }).join("");
}

/** The class of the page of a child of a button: the class of the button, two underscores and the kebab name of its text. */
const childClass = (component, child) => `${component.targets.page.class}__${(child.key ?? child.text ?? child.children).replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`)}`;

/** The text children of a button part, or undefined for a part of one label. */
const childrenOf = (component) => (component.parts.kind === "button" || (component.parts.kind === "text" && Array.isArray(component.parts.children)) ? component.parts.children : undefined);

/** The nested parts of a row, or undefined for a row of a children parameter (F1987-18.00). */
const rowChildren = (component) => (component.parts.kind === "row" && Array.isArray(component.parts.children) ? component.parts.children : undefined);
// A spec node gives its children as one list, which a row of nested parts lays in its trailing slot, the children parameter children;
// another slot of such a row, as the badge column of a Status row, takes no part of a spec node (F1987-31.01).
const specSlotless = (component, name) => rowChildren(component) !== undefined && name !== "children"
  && component.params.some((param) => param.name === name && param.kind === "children");

/** Every child of a list at every depth: each nested row is followed by its own children. */
const eachChild = (list) => (list ?? []).flatMap((child) => [child, ...(child.kind === "row" ? eachChild(child.children) : [])]);

/** Every nested part of a button or a row at every depth. */
const partChildren = (component) => eachChild(childrenOf(component) ?? rowChildren(component));

// The look of a nested row: the fields that every host draws alike (F1987-18.00); its roles and their names.
export const NESTED_ROW_LOOK_KEYS = Object.freeze(["direction", "gap", "align", "wrap", "grow", "fixed", "margin", ...STRUCTURE_KEYS]);
const NESTED_ROW_ROLES = Object.freeze(["group", "list", "listitem", "status"]);

// The look of a button of children: the row of its children, its radius and the color that a child without one takes.
// after is the space below the button in its column, a chrome metric, as the back link of a plugin page keeps set-back-space under it.
// A button of children of fixed keeps its size in a column that is too short, as an item of the menu does (F1987-7.38).
const CHILDREN_LOOK_KEYS = Object.freeze(["alignSelf", "direction", "reset", "padding", "fill", "gap", "indent", "frame", "color", "background", "border", "radius", "height", "edge", "after", "fixed", "opacity", ...WIDTH_KEYS]);

/** The parameters of a component of one kind. */
const paramsOf = (component, kind) => component.params.filter((param) => param.kind === kind);

/** The text parameter of a component that goes into the place place (INTOS), or undefined. */
const intoOf = (component, place) => component.params.find((param) => param.into?.includes(place));

/** The look of a component that a target draws: the look of the spec without what the target inherits. */
function lookOf(component, target) {
  const look = { ...component.look };
  for (const key of component.targets?.[target]?.inherits ?? []) delete look[key];
  return look;
}

// ---- page ----------------------------------------------------------------------------------------------------------------------------

/** The hosts whose writer of a select is written (F1987-6.21 and after); a select stops the generation of another host by name. */
const SELECT_WRITERS = Object.freeze(["page", "mygo", "gpuikit", "plugin"]);
function unwritten(component, host) {
  if (component.parts.kind === "select" && !SELECT_WRITERS.includes(host)) {
    throw new Error(`${SPEC}: component ${component.name}: the ${host} writer of a select is not written yet (F1987-6.19)`);
  }
}

/** The distinct designIcon calls of a factory text, in their order. */
const iconCalls = (text) => [...new Set([...text.matchAll(/designIcon\([^()]*\)/g)].map((match) => match[0]))];

/**
 * The factory of a component on the page. A factory in a page file of the files map, as components-form.js, imports nothing, so each
 * declared icon is markup that the caller passes, iconMarkup, iconMarkup2 and on, as formSection takes the chevron (F1987-25.03).
 */
function pageFactory(component) {
  const text = pageFactoryOfKind(component);
  if (component.files?.page === undefined) return text;
  const calls = iconCalls(text);
  if (calls.length === 0) return text;
  const names = calls.map((_, at) => (at === 0 ? "iconMarkup" : `iconMarkup${at + 1}`));
  let written = text;
  calls.forEach((call, at) => { written = written.split(call).join(names[at]); });
  const signature = new RegExp(`^(export function ${pageFactoryName(component)}\\()(.*)(\\) \\{)$`, "m");
  written = written.replace(signature, (_, open, args, close) => {
    const added = /\{ (.*) \} = \{\}$/.test(args) ? args.replace(/\{ (.*) \} = \{\}$/, `{ $1, ${names.join(", ")} } = {}`)
      : `${args}, { ${names.join(", ")} } = {}`;
    return `${open}${added}${close}`;
  });
  const words = calls.map((call, at) => `${names[at]} is the markup of ${call.replace(/^designIcon\(|\)$/g, "")}`).join("; ");
  return `// ${words}, which the caller passes, as this file imports nothing.\n${written}`;
}

/** The factory of a component on the page, by its part. */
function pageFactoryOfKind(component) {
  unwritten(component, "page");
  if (component.parts.kind === "select") return pageSelectFactory(component);
  if (component.parts.kind === "radios") return pageRadiosFactory(component);
  if (component.parts.kind === "row") return pageRowFactory(component);
  if (component.parts.kind === "space") return pageSpaceFactory(component);
  if (component.parts.kind === "toggle") return pageToggleFactory(component);
  if (component.parts.kind === "dot") return pageDotFactory(component);
  if (component.parts.kind === "rule") return pageRuleFactory(component);
  if (component.parts.kind === "icon") return pageIconPartFactory(component);
  if (component.parts.kind === "image") return pageImageFactory(component);
  if (component.parts.kind === "progress") return pageProgressFactory(component);
  if (component.parts.kind === "field") return pageFieldFactory(component);
  if (component.parts.kind === "range") return pageRangeFactory(component);
  if (component.parts.kind === "mark") return pageMarkFactory(component);
  if (component.parts.kind === "rich") return pageRichFactory(component);
  if (component.parts.kind === "divider") return pageDividerFactory(component);
  if (component.parts.kind === "countdown") return pageCountdownFactory(component);
  if (component.parts.kind === "stack") return pageStackFactory(component);
  if (component.parts.kind === "suggest") return pageSuggestFactory(component);
  if (component.parts.kind === "corners") return pageCornersFactory(component);
  if (component.parts.kind === "border") return pageBorderFactory(component);
  if (component.parts.kind === "plate") return pagePlateFactory(component);
  if (component.parts.kind === "seam") return pageSeamFactory(component);
  if (component.parts.kind === "handle") return pageHandleFactory(component);
  if (component.parts.icon !== undefined) return pageIconFactory(component);
  if (component.targets.page.kit !== undefined) return pageKitFactory(component);
  return pageTextFactory(component);
}

/** The class of the item of radios on the page: the class of the box and __b, as .set-segmented__b. */
const itemClass = (component) => `${component.targets.page.class}__b`;
/** The class of the count of an item of radios on the page: the class of the box and __n (F1987-17.01). */
const countClass = (component) => `${component.targets.page.class}__n`;

/** The error texts of radios, the same words in the three hosts (docs/spec/host-parity.md). */
const RADIOS_EMPTY = (component) => `${component.name}: the options are empty`;
const RADIOS_NOW = (component) => `${component.name}: now `;
const RADIOS_NOW_END = " is no value of the options";

/**
 * The factory of radios on the page: the box of the role radiogroup and one button of the role radio per choice, checked when its value
 * is now. The group is one stop of the keys: the checked radio, else the first; the arrows, Home and End move the focus and choose
 * the radio by its press. A now that is no value and an empty list are reported once through report, and the group is then disabled
 * with no radio checked (docs/spec/host-parity.md). The kit form takes no element name, which the kit binds with the command of
 * each radio; it returns {box, segments}, a segment {value, el} per choice.
 */
function pageRadiosFactory(component) {
  const { options, now, item } = component.parts;
  const kit = component.targets.page.kit;
  const element = kit === undefined ? component.params.find((param) => param.name === component.element) : undefined;
  const choice = kit === undefined ? component.params.find((param) => param.name === item.element) : undefined;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const args = [...(kit === undefined ? [element.name, choice.name] : []), ...(label === undefined ? [] : [label.name]), options, now,
    ...(disabled === undefined ? [] : [`${disabled.name} = false`]), "report"];
  const lines = [
    `/** Creates ${component.summary} in the document doc: a radio per choice {value, text, icon?, ${item.count === undefined ? "" : "count, "}disabled?} of ${options}, ${now} checked. */`,
    `export function ${kit ?? `${component.name}Element`}(doc, { ${args.join(", ")} }) {`,
    `  const box = doc.createElement("span");`,
    `  box.className = ${JSON.stringify(component.targets.page.class)};`,
    `  box.setAttribute("role", "radiogroup");`,
  ];
  if (element !== undefined) lines.push(`  box.dataset.expose = ${element.name};`);
  if (label !== undefined) lines.push(`  if (typeof ${label.name} === "string") box.setAttribute("aria-label", ${label.name});`);
  lines.push(
    `  // A ${now} that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.`,
    `  const known = ${options}.some((choice) => choice.value === ${now});`,
    `  const error = ${options}.length === 0 ? ${JSON.stringify(RADIOS_EMPTY(component))}`,
    `    : ${now} !== undefined && !known ? \`${RADIOS_NOW(component)}\${${now}}${RADIOS_NOW_END}\` : null;`,
    "  if (error !== null) report(error);",
    `  const off = ${disabled === undefined ? "" : `${disabled.name} || `}error !== null;`,
    "  // A choice of its own field disabled is drawn disabled and takes no stop of the keys (F1987-17.01).",
    `  const stop = known && error === null ? ${now} : ${options}.find((choice) => choice.disabled !== true)?.value;`,
    `  const segments = ${options}.map(({ value, text, icon, ${item.count === undefined ? "" : "count, "}disabled }) => {`,
    `    const el = doc.createElement("button");`,
    `    el.type = "button";`,
    `    el.className = ${JSON.stringify(itemClass(component))};`,
    `    el.setAttribute("role", "radio");`,
    `    el.setAttribute("aria-checked", String(error === null && value === ${now}));`,
    "    el.tabIndex = value === stop ? 0 : -1;",
    "    el.disabled = off || disabled === true;",
  );
  if (choice !== undefined) lines.push(`    el.dataset.expose = ${choice.name};`);
  lines.push(
    `    if (icon !== undefined) el.insertAdjacentHTML("afterbegin", icon);`,
    "    el.append(text);",
    ...(item.count === undefined ? [] : [
      `    const number = doc.createElement("span");`,
      `    number.className = ${JSON.stringify(countClass(component))};`,
      "    number.textContent = String(count);",
      "    el.append(number);",
    ]),
    "    box.append(el);",
    "    return { value, el };",
    "  });",
    "  // The arrows move the focus to the previous or the next radio, round at the ends, and Home and End to the first and the last; the",
    "  // moved focus chooses its radio by its press.",
    `  box.addEventListener("keydown", (event) => {`,
    "    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;",
    "    const live = segments.filter(({ el }) => !el.disabled);",
    "    const at = live.findIndex(({ el }) => el === event.target);",
    "    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];",
    "    if (at < 0 || to === undefined) return;",
    "    event.preventDefault();",
    "    const next = live[(to + live.length) % live.length].el;",
    "    for (const { el } of segments) el.tabIndex = el === next ? 0 : -1;",
    "    next.focus();",
    `    if (next.getAttribute("aria-checked") !== "true") next.click();`,
    "  });",
    "  return { box, segments };",
    "}",
  );
  return lines.join("\n");
}

/** The four padding sides of a padding list as declarations of each side, a side u-0 as 0. */
const longPadding = (padding) => {
  const sides = paddingSides(padding).map((side) => (side === "u-0" ? "0" : pageLength(side)));
  return ["top", "right", "bottom", "left"].map((name, at) => `padding-${name}:${sides[at]}`);
};

/**
 * The rules of radios on the page: the box of the look and the item of its look, its hover while it takes a press, its state checked
 * (its background, its inset ring of the width bw, its color and its weight) and its state disabled (its opacity).
 */
function pageRadiosRules(component) {
  const look = component.look;
  // A box that wraps lays its items in lines of the width of its container, as the chips of Browse (F1987-17.01); the box draws its
  // height, its padding, its border, its radius and its background only when its look names them.
  const box = [...(look.wrap === true ? ["display:flex", "flex-wrap:wrap"] : ["display:inline-flex", "flex:none"]), `gap:${pageLength(look.gap)}`,
    "box-sizing:border-box", ...(look.height === undefined ? [] : [`height:var(--${look.height})`]),
    ...(look.padding === undefined ? [] : longPadding(look.padding)),
    ...(look.border === undefined ? [] : [`border:var(--bw) solid ${cssColor(look.border.color)}`]),
    ...(look.radius === undefined ? [] : [`border-radius:${pageLength(look.radius)}`]),
    ...(look.background === undefined ? [] : [`background:${cssColor(look.background)}`])];
  const { item } = component.parts;
  const button = `.${itemClass(component)}`;
  const text = [...(item.look.reset === "font" ? ["font:inherit", "letter-spacing:inherit"] : []), "display:inline-flex", "align-items:center", ...(item.look.gap === undefined ? [] : [`gap:${pageLength(item.look.gap)}`]),
    ...(item.look.height === undefined ? [] : ["box-sizing:border-box", `height:${pageLength(item.look.height)}`]),
    ...longPadding(item.look.padding ?? ["u-0"]), item.look.border === undefined ? "border:0" : `border:var(--bw) solid ${cssColor(item.look.border)}`,
    ...(item.look.radius === undefined ? [] : [`border-radius:${pageLength(item.look.radius)}`]),
    `background:${item.look.background === undefined ? "transparent" : cssColor(item.look.background)}`, `color:${cssColor(item.look.color)}`, ...(item.look.font === undefined ? [] : [`font-family:var(--${item.look.font})`]),
    `font-size:${pageLength(item.look.size)}`, ...(item.look.wrap === "none" ? ["white-space:nowrap"] : []), "cursor:pointer"];
  const over = (state) => {
    const out = [];
    if (state.look.background !== undefined) out.push(`background:${cssColor(state.look.background)}`);
    if (state.look.border !== undefined) out.push(`border-color:${cssColor(state.look.border)}`);
    if (state.look.ring !== undefined) out.push(`box-shadow:inset 0 0 0 var(--bw) ${cssColor(state.look.ring)}`);
    if (state.look.color !== undefined) out.push(`color:${cssColor(state.look.color)}`);
    if (state.look.weight !== undefined) out.push(`font-weight:${pageWeight(state.look.weight)}`);
    if (state.look.opacity !== undefined) out.push(`opacity:var(--${state.look.opacity})`);
    return out.join(";");
  };
  const marks = { hover: ":hover:not(:disabled)", checked: '[aria-checked="true"]', disabled: ":disabled" };
  const rules = [`.${component.targets.page.class}{${box.join(";")}}`, `${button}{${text.join(";")}}`,
    ...(item.states ?? []).map((state) => `${button}${marks[state.state]}{${over(state)}}`)];
  // The count is a text of its look after the text of the item, in figures of one width, recolored on a checked item (F1987-17.01).
  if (item.count !== undefined) {
    const count = item.count.look ?? {};
    const number = `.${countClass(component)}`;
    rules.push(`${number}{${[...(count.font === undefined ? [] : [`font-family:var(--${count.font})`]), ...(count.size === undefined ? [] : [`font-size:${pageLength(count.size)}`]),
      "font-variant-numeric:tabular-nums", ...(count.color === undefined ? [] : [`color:${cssColor(count.color)}`])].join(";")}}`);
    for (const state of item.count.states ?? []) rules.push(`${button}${marks[state.state]} ${number}{color:${cssColor(state.look.color)}}`);
  }
  return rules.join("\n");
}

/**
 * The factory of a select on the page (F1987-6.21): the box, a button of the role combobox in a wrap that also holds its list, shows the
 * text of the chosen choice and the chevron; a press, Down and Up open the list of an option per choice under the box, or over it while
 * no room of edge is below, with the chosen option checked and highlighted. Down and Up move the highlight round, Enter and Space choose,
 * Escape and Tab close, the pointer highlights and a press chooses, and a press outside closes. A choice closes the list, gives the focus
 * back to the box and calls choose(value, box) when the value differs from now. A now that is no value and an empty list are reported
 * once, and the box is then disabled and shows no text. The kit form takes option(item, value), which completes each drawn option, and
 * the element form exposes the box and each option under their element names. Both return {wrap, box, shown}.
 */
function pageSelectFactory(component) {
  const { options, now, item, chevron } = component.parts;
  const { class: boxClass, list: listClass, item: itemClass, kit } = component.targets.page;
  const element = kit === undefined ? component.params.find((param) => param.name === component.element) : undefined;
  const choice = kit === undefined ? component.params.find((param) => param.name === item.element) : undefined;
  const current = kit === undefined ? component.parts.value?.element : undefined;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const args = [...(kit === undefined ? [element.name, choice.name, ...(current === undefined ? [] : [current])] : []), ...(label === undefined ? [] : [label.name]), options, now,
    ...(disabled === undefined ? [] : [`${disabled.name} = false`]), "report", "chevron", "check", "gap", "edge", "choose", ...(kit === undefined ? [] : ["option = () => {}"])];
  const { gap, edge } = component.parts.list.look;
  const lines = [
    ...commentLines("/**", `Creates ${component.summary} in the document doc: the box of the chosen choice {value, text, hint?} of ${options} and the list of every choice. chevron and check are the markup of the declared icons ${chevron.icon} and ${item.check.icon} at the strokes ${chevron.stroke} and ${item.check.stroke}, gap and edge the numbers of ${gap} and ${edge}; choose(value, box) runs on a choice of a new value, and report takes the words of an error. Returns {wrap, box, shown}.`).map((line, at) => (at === 0 ? line : line.replace(/^\/\*\*/, " *"))),
    " */",
    `export function ${kit ?? `${component.name}Element`}(doc, { ${args.join(", ")} }) {`,
    `  // A ${now} that is no value of the choices and an empty list are reported once, and the box is then disabled and shows no text.`,
    `  const known = ${options}.some((choice) => choice.value === ${now});`,
    `  const error = ${options}.length === 0 ? ${JSON.stringify(RADIOS_EMPTY(component))}`,
    `    : ${now} !== undefined && !known ? \`${RADIOS_NOW(component)}\${${now}}${RADIOS_NOW_END}\` : null;`,
    "  if (error !== null) report(error);",
    `  // An absent ${now} shows the text of the first choice and checks no option.`,
    `  const chosen = error !== null ? undefined : known ? ${options}.find((choice) => choice.value === ${now}) : ${options}[0];`,
    '  const wrap = doc.createElement("div");',
    `  wrap.className = ${JSON.stringify(`${boxClass}-w`)};`,
    '  const box = doc.createElement("button");',
    '  box.type = "button";',
    `  box.className = ${JSON.stringify(boxClass)};`,
    '  box.setAttribute("role", "combobox");',
    '  box.setAttribute("aria-haspopup", "listbox");',
    '  box.setAttribute("aria-expanded", "false");',
    ...(element === undefined ? [] : [`  box.dataset.expose = ${element.name};`]),
    ...(label === undefined ? [] : [`  if (typeof ${label.name} === "string") box.setAttribute("aria-label", ${label.name});`]),
    `  box.value = known ? String(${now}) : "";`,
    `  box.disabled = ${disabled === undefined ? "" : `${disabled.name} || `}error !== null;`,
    '  const shown = doc.createElement("span");',
    `  shown.className = ${JSON.stringify(`${boxClass}__v`)};`,
    '  // default: a select with no chosen option shows no text.',
    '  shown.textContent = chosen?.text ?? "";',
    ...(current === undefined ? [] : [`  shown.dataset.expose = ${current};`]),
    "  box.append(shown);",
    '  box.insertAdjacentHTML("beforeend", chevron);',
    "  wrap.append(box);",
    "  let list = null;",
    "  let at = 0;",
    "  const view = () => wrap.ownerDocument.defaultView;",
    "  // The path of an event names the elements inside a shadow root too, where the target of a window listener is the host.",
    "  const within = (event, el) => event.composedPath().includes(el);",
    "  const close = () => {",
    "    if (list === null) return;",
    "    list.remove();",
    "    list = null;",
    '    box.setAttribute("aria-expanded", "false");',
    '    view().removeEventListener("mousedown", outside, true);',
    '    view().removeEventListener("click", afterChoice);',
    "  };",
    "  const outside = (event) => {",
    "    if (!within(event, wrap)) close();",
    "  };",
    "  // The list closes after the command of the option ran: the window hears the click after the root of the document.",
    "  const afterChoice = (event) => {",
    "    if (list === null || !within(event, list)) return;",
    "    close();",
    "    box.focus();",
    "  };",
    "  const highlight = (index) => {",
    "    at = index;",
    `    [...list.children].forEach((each, i) => each.classList.toggle(${JSON.stringify(`${itemClass}--hi`)}, i === index));`,
    '    // silent: a DOM without scrollIntoView only skips the scroll of the list.',
    '    list.children[index].scrollIntoView?.({ block: "nearest" });',
    "  };",
    "  const open = () => {",
    "    const r = box.getBoundingClientRect();",
    '    list = doc.createElement("div");',
    `    list.className = ${JSON.stringify(listClass)};`,
    '    list.setAttribute("role", "listbox");',
    "    list.style.left = `${r.left}px`;",
    "    list.style.top = `${r.bottom + gap}px`;",
    "    list.style.minWidth = `${r.width}px`;",
    `    for (const { value, text, hint } of ${options}) {`,
    `      const on = known && value === ${now};`,
    '      const item = doc.createElement("div");',
    `      item.className = ${JSON.stringify(itemClass)};`,
    '      item.setAttribute("role", "option");',
    '      item.setAttribute("aria-selected", String(on));',
    ...(choice === undefined ? ["      option(item, value);"] : [`      item.dataset.expose = ${choice.name};`]),
    '      const mark = doc.createElement("span");',
    `      mark.className = ${JSON.stringify(`${itemClass}__check`)};`,
    "      if (on) mark.innerHTML = check;",
    '      const words = doc.createElement("span");',
    "      words.textContent = text;",
    "      item.append(mark, words);",
    "      if (hint !== undefined) {",
    '        const end = doc.createElement("span");',
    `        end.className = ${JSON.stringify(`${itemClass}__hint`)};`,
    "        end.textContent = hint;",
    "        item.append(end);",
    "      }",
    "      // The press keeps the focus on the box, so the keys stay with it; a choice of the value now presses nothing.",
    '      item.addEventListener("mousedown", (event) => event.preventDefault());',
    '      item.addEventListener("mousemove", () => highlight([...list.children].indexOf(item)));',
    '      item.addEventListener("click", () => {',
    "        if (!on) choose(value, box);",
    "      });",
    "      list.append(item);",
    "    }",
    "    wrap.append(list);",
    "    const placed = list.getBoundingClientRect();",
    "    if (placed.bottom > view().innerHeight - edge) list.style.top = `${Math.max(edge, r.top - gap - placed.height)}px`;",
    '    box.setAttribute("aria-expanded", "true");',
    `    highlight(Math.max(0, ${options}.findIndex((choice) => known && choice.value === ${now})));`,
    '    view().addEventListener("mousedown", outside, true);',
    '    view().addEventListener("click", afterChoice);',
    "  };",
    '  box.addEventListener("click", () => (list === null ? open() : close()));',
    '  box.addEventListener("keydown", (event) => {',
    '    if (event.key === "ArrowDown" || event.key === "ArrowUp") {',
    "      event.preventDefault();",
    "      if (list === null) open();",
    `      else highlight((at + (event.key === "ArrowDown" ? 1 : -1) + ${options}.length) % ${options}.length);`,
    '    } else if ((event.key === "Enter" || event.key === " ") && list !== null) {',
    "      event.preventDefault();",
    "      list.children[at].click();",
    '    } else if (event.key === "Escape" && list !== null) {',
    "      event.preventDefault();",
    "      event.stopPropagation();",
    "      close();",
    '    } else if (event.key === "Tab") close();',
    "  });",
    "  return { wrap, box, shown };",
    "}",
  ];
  return lines.join("\n");
}

/**
 * The rules of a select on the page (F1987-6.21): the wrap, the box of the look and its text, the chevron, the states hover, expanded and
 * disabled of the box, the focus of a part, the list with its declared shadow drawn black at its opacity, and the option with its check,
 * its hint and its highlight.
 */
/**
 * The factory of a suggestion list on the page: the list of the role listbox and a row of the role option per row {key, children}, the row
 * of the key mark highlighted. A press of a row keeps the focus in the text area and runs pick(key); the pointer over another row runs
 * hover(key). The caller places it with specSuggestPlace.
 */
function pageSuggestFactory(component) {
  const { class: listClass, item: itemClass } = component.targets.page;
  return [
    ...commentLines("/**", `Creates ${component.summary} in the document doc: a row of the role option per row {key, children} of rows, the row of the key mark highlighted; a press of a row runs pick(key) and keeps the focus where it is, and the pointer over another row runs hover(key).`).map((line, at) => (at === 0 ? line : line.replace(/^\/\*\*/, " *"))),
    " */",
    `export function ${component.name}Element(doc, { name = "", rows = [], mark = null, pick = () => {}, hover = () => {} } = {}) {`,
    '  const list = doc.createElement("div");',
    `  list.className = ${JSON.stringify(listClass)};`,
    '  list.setAttribute("role", "listbox");',
    "  for (const { key, children } of rows) {",
    '    const row = doc.createElement("div");',
    `    row.className = ${JSON.stringify(itemClass)};`,
    '    row.setAttribute("role", "option");',
    '    row.setAttribute("aria-selected", String(key === mark));',
    `    row.classList.toggle(${JSON.stringify(`${itemClass}--hi`)}, key === mark);`,
    "    row.dataset.key = key;",
    // Each row is the element name of the list, the item of its row key, which a press of the element picks (F2117).
    '    if (name !== "") {',
    "      row.dataset.expose = name;",
    "    }",
    "    row.append(...children);",
    '    row.addEventListener("mousedown", (event) => event.preventDefault());',
    '    row.addEventListener("mousemove", () => {',
    "      if (key !== mark) hover(key);",
    "    });",
    '    row.addEventListener("click", () => pick(key));',
    "    list.append(row);",
    "  }",
    "  return list;",
    "}",
  ].join("\n") + (component.place === undefined ? "" : pagePlaceFunction(component));
}

/** The rules of a suggestion list on the page: the list box of the top layer, as the list of a select, and its rows. */
function pageSuggestRules(component) {
  const { class: listClass, item: itemClass } = component.targets.page;
  const { look } = component;
  const listLook = component.parts.list.look;
  const { item } = component.parts;
  const itemLook = item.look;
  const highlighted = item.states.find((each) => each.state === "highlighted").look;
  const shadow = listLook.shadow;
  const text = [`font-family:var(--${look.font})`, `font-size:${pageLength(look.size)}`];
  return [
    `.${listClass}{${["position:fixed", "z-index:1000", "box-sizing:border-box", `max-height:${pageLength(listLook.maxHeight)}`, "overflow:auto",
      ...pageStructure({ padding: listLook.padding }), `border:var(--bw) solid ${cssColor(listLook.border)}`, `border-radius:${pageLength(listLook.radius)}`,
      `background:${cssColor(listLook.background)}`, `box-shadow:0 var(--${shadow}-y) var(--${shadow}-blur) rgb(0 0 0 / var(--${shadow}-opacity))`, ...text].join(";")}}`,
    `.${itemClass}{${["display:flex", "align-items:center", ...(itemLook.gap === undefined ? [] : [`gap:${pageLength(itemLook.gap)}`]), ...longPadding(itemLook.padding),
      ...(itemLook.radius === undefined ? [] : [`border-radius:${pageLength(itemLook.radius)}`]), ...(itemLook.color === undefined ? [] : [`color:${cssColor(itemLook.color)}`]),
      "white-space:nowrap", "cursor:pointer"].join(";")}}`,
    `.${itemClass}--hi{background:${cssColor(highlighted.background)}}`,
  ].join("\n");
}

function pageSelectRules(component) {
  const { class: boxClass, list: listClass, item: itemClass } = component.targets.page;
  const { look } = component;
  const { chevron, item } = component.parts;
  const listLook = component.parts.list.look;
  const box = `.${boxClass}`;
  const text = (each) => [...(each.font === undefined ? [] : [`font-family:var(--${each.font})`]), ...(each.mono === true ? ["font-family:var(--font-mono)"] : []),
    ...(each.size === undefined ? [] : [`font-size:${pageLength(each.size)}`])];
  const height = (value) => (typeof value === "string" ? `height:var(--${value})` : pageHeight(value));
  const state = (name) => component.states.find((each) => each.state === name)?.look;
  const [hover, expanded, disabled] = ["hover", "expanded", "disabled"].map(state);
  const highlighted = (item.states ?? []).find((each) => each.state === "highlighted")?.look;
  const rules = [
    `${box}-w{position:relative;width:var(--fill)}`,
    `${box}{${[...(look.reset === "font" ? ["font:inherit", "letter-spacing:inherit"] : []), "display:flex", "align-items:center", `gap:${pageLength(look.gap)}`, "box-sizing:border-box", "width:var(--fill)", height(look.height),
      ...longPadding(look.padding ?? ["u-0"]), `border:var(--bw) solid ${cssColor(look.border)}`, `border-radius:${pageLength(look.radius)}`,
      `background:${cssColor(look.background)}`, ...(look.color === undefined ? [] : [`color:${cssColor(look.color)}`]), ...text(look),
      ...(look.weight === undefined ? [] : [`font-weight:${pageWeight(look.weight)}`]), "text-align:left", "cursor:pointer"].join(";")}}`,
    `${box}__v{flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}`,
    `${box} > svg{flex:none;width:${pageLength(chevron.size)};height:${pageLength(chevron.size)};color:${cssColor(chevron.color)}}`,
  ];
  if (hover?.border !== undefined) rules.push(`${box}:hover:not(:disabled){border-color:${cssColor(hover.border)}}`);
  if (expanded !== undefined) {
    rules.push(`${box}[aria-expanded="true"]{border-color:${cssColor(expanded.border)};box-shadow:0 0 0 ${pageLength(expanded.ring.width)} ${cssColor(expanded.ring.color)}}`);
  }
  if (disabled !== undefined) {
    rules.push(`${box}:disabled{${[...(disabled.opacity === undefined ? [] : [`opacity:var(--${disabled.opacity})`]), ...(disabled.cursor === undefined ? [] : [`cursor:${disabled.cursor}`])].join(";")}}`);
  }
  rules.push(pageFocus(`${box}:focus-visible`));
  const shadow = listLook.shadow;
  rules.push(`.${listClass}{${["position:fixed", "z-index:1000", "box-sizing:border-box", `max-height:${pageLength(listLook.maxHeight)}`, "overflow:auto",
    ...pageStructure({ padding: listLook.padding }), `border:var(--bw) solid ${cssColor(listLook.border)}`, `border-radius:${pageLength(listLook.radius)}`,
    `background:${cssColor(listLook.background)}`, `box-shadow:0 var(--${shadow}-y) var(--${shadow}-blur) rgb(0 0 0 / var(--${shadow}-opacity))`, ...text(look)].join(";")}}`);
  const itemLook = item.look;
  rules.push(`.${itemClass}{${["display:flex", "align-items:center", ...(itemLook.gap === undefined ? [] : [`gap:${pageLength(itemLook.gap)}`]),
    ...(itemLook.height === undefined ? [] : [height(itemLook.height)]), ...longPadding(itemLook.padding ?? ["u-0"]),
    ...(itemLook.radius === undefined ? [] : [`border-radius:${pageLength(itemLook.radius)}`]), ...(itemLook.color === undefined ? [] : [`color:${cssColor(itemLook.color)}`]),
    "white-space:nowrap", "cursor:pointer"].join(";")}}`);
  if (highlighted?.background !== undefined) rules.push(`.${itemClass}--hi{background:${cssColor(highlighted.background)}}`);
  const check = item.check;
  rules.push(`.${itemClass}__check{display:grid;place-items:center;flex:none;width:${pageLength(check.size)};color:${cssColor(check.color)}}`,
    `.${itemClass}__check svg{width:${pageLength(check.size)};height:${pageLength(check.size)}}`);
  if (item.hint !== undefined) {
    const hint = item.hint;
    rules.push(`.${itemClass}__hint{${["margin-left:auto", ...(hint.gap === undefined ? [] : [`padding-left:${pageLength(hint.gap)}`]),
      ...(hint.color === undefined ? [] : [`color:${cssColor(hint.color)}`]), ...text(hint)].join(";")}}`);
  }
  return rules.join("\n");
}

/**
 * The factory of a component in the shape of the view component kit, named by targets.page.kit: doc and one object of its texts, flags
 * and choices, in the order of the spec, a flag false by default and a choice at its default. It draws what the factory of the page
 * draws without the element name, which the kit binds with the command (S1).
 */
function pageKitFactory(component) {
  return pageTextFactory(component, true);
}

/**
 * The factory of a row on the page: the shell of the page creates the element of the row with its element name, and the factory gives
 * it the class of the row and returns it; the items are appended to it.
 */
/**
 * The modifiers of a row with the condition of each on every host (docs/spec/spec-renderer.md#generic-kinds): the page mark after the
 * selector of the row, the condition of Go and of Rust, and the look that it draws, of the fields of ROW_MODIFIER_KEYS.
 */
// A modifier of a bound is drawn by the bounds of each host, so it is none of these (F1987-8.67).
const rowModifiers = (component) => (component.parts.kind !== "row" ? [] : (component.modifiers ?? [])
  .filter((modifier) => !ROW_BOUND_KEYS.some((key) => modifier.look[key] !== undefined)).map((modifier) => ({
  look: modifier.look,
  ...(modifier.value === undefined
    ? { page: `.${component.targets.page.class}--${kebab(modifier.modifier)}`, go: modifier.modifier, rust: `self.${rustSnake(modifier.modifier)}` }
    : { page: `[data-${kebab(modifier.modifier)}=${JSON.stringify(modifier.value)}]`, go: `${modifier.modifier} == ${JSON.stringify(modifier.value)}`,
      rust: `&*self.${rustSnake(modifier.modifier)} == ${JSON.stringify(modifier.value)}` }),
})));

/** The choice parameters of a row that a modifier reads. */
const rowChoices = (component) => paramsOf(component, "choice").filter((param) => (component.modifiers ?? []).some((each) => each.modifier === param.name));

// place: a row that its caller places at lengths it measures (F1987-36.09): position absolute or fixed, or in the flow when it names none, and the sides and sizes that
// name its length parameters, which mygo and gpuikit read on the row and the page sets by Place on the element; anchor true makes the page
// copy the box and the font of an element of its caller, as a mirror that measures the caret of a field does.
const PLACE_LENGTHS = Object.freeze({ left: ["left", "Left", "left"], top: ["top", "Top", "top"], width: ["width", "Width", "w"],
  height: ["height", "Height", "h"], minWidth: ["minWidth", "MinWidth", "min_w"] });
const PLACE_ANCHOR_STYLES = Object.freeze(["boxSizing", "width", "fontFamily", "fontSize", "fontWeight", "fontStyle", "letterSpacing", "lineHeight",
  "textTransform", "wordSpacing", "tabSize", "paddingTop", "paddingRight", "paddingBottom", "paddingLeft", "borderTopWidth", "borderRightWidth",
  "borderBottomWidth", "borderLeftWidth", "borderStyle"]);
const placeLengths = (component) => Object.keys(PLACE_LENGTHS).filter((key) => component.place?.[key] !== undefined);

/** The page function Place of a placed row: it sets the lengths of its place on el in px, and copies the box of anchor when it has one. */
function pagePlaceFunction(component) {
  const keys = placeLengths(component);
  const names = keys.map((key) => component.place[key]);
  const anchor = component.place.anchor === true;
  return [
    "",
    `/** Places el, an element of ${component.name}, at the lengths ${names.join(", ")} in px${anchor ? ", in the box and the font of anchor" : ""}, and returns el. */`,
    `export function ${component.name}Place(el, { ${[...names, ...(anchor ? ["anchor = null"] : [])].join(", ")} } = {}) {`,
    ...(anchor ? ["  if (anchor !== null) {", "    const style = anchor.ownerDocument.defaultView.getComputedStyle(anchor);",
      `    for (const name of ${JSON.stringify(PLACE_ANCHOR_STYLES)}) el.style[name] = style[name];`, "  }"] : []),
    ...keys.map((key) => `  el.style.${PLACE_LENGTHS[key][0]} = \`\${${component.place[key]}}px\`;`),
    "  return el;",
    "}",
  ].join("\n");
}
const goPlaceCalls = (component) => (component.place === undefined ? "" : (component.place.position === undefined ? "" : ".Absolute()") + placeLengths(component).map((key) => `.${PLACE_LENGTHS[key][1]}(${component.place[key]})`).join(""));
const rustPlaceCalls = (component) => (component.place === undefined ? [] : [...(component.place.position === undefined ? [] : [".absolute()"]), ...placeLengths(component).map((key) => `.${PLACE_LENGTHS[key][2]}(self.${rustSnake(component.place[key])})`)]);

// A row is no form control, so a disabled row is marked aria-disabled, which its rule reads (F1987-7.81).
const ROW_DISABLED = Object.freeze({ mark: (flag) => `el.setAttribute("aria-disabled", String(${flag}));`, selector: '[aria-disabled="true"]' });
const rowMark = (state) => (state === "disabled" ? ROW_DISABLED.mark : FLAG_STATES[state].mark);

function pageRowFactory(component) {
  // A row of a flag state takes its flags and marks root by each, as a part marks its element; a row of a label is a group of that name.
  const flags = paramsOf(component, "flag");
  // A row of an indent takes its depth after its flags and sets it on root, which its start side reads (docs/spec/host-parity.md).
  // A listbox takes its element name and its label, which root exposes with the role listbox and as its accessible name (F1987-6.61);
  // a group of a label does the same with the role group, as the lines of the debug view are named on mygo and gpuikit (F1987-8.46).
  // A row of no element name and a label is a group of that name, as the box of the rows of a section.
  const depths = paramsOf(component, "depth");
  const listbox = component.role === "listbox";
  const { label } = component.parts;
  // A row of a label and no element name is a group or a list of that name.
  const named = component.element === null && label !== undefined;
  // A named row of a label other than a listbox is a group of that accessible name (F1987-7.83).
  const labelled = component.element !== null && !listbox && label !== undefined;
  const choices = rowChoices(component);
  // A row of nested parts takes the texts, the icons and the children of its parts, the parts of the caller none by default (F1987-18.00).
  const list = rowChildren(component);
  const rowTitle = component.element === null ? undefined : intoOf(component, "title");
  // A text that a text child draws and that is also the tooltip of the row is one option, empty by default (F1987-31.01).
  const shown = list === undefined ? [] : component.params.filter((param) => ((param.kind === "text" && param.name !== label) || ["icon", "svg", "children"].includes(param.kind))
    && param.name !== rowTitle?.name).map((param) => (param.kind === "children" ? `${param.name} = []` : param.name));
  const copied = ["markup", "classes"].filter((key) => component.parts[key] !== undefined).map((key) => `${component.parts[key]} = ""`);
  const options = [...shown, ...copied, ...(listbox ? [component.element, label] : []), ...(labelled ? [component.element] : []), ...(named || labelled ? [`${label} = ""`] : []), ...(rowTitle === undefined ? [] : [`${rowTitle.name} = ""`]), ...flags.map((flag) => `${flag.name} = false`),
    ...depths.map((param) => `${param.name} = 0`), ...choices.map((param) => `${param.name} = ${JSON.stringify(param.default)}`),
    ...rowColors(component).map((param) => `${param.name} = ""`)];
  // A modifier of a flag marks root by a class and a modifier of a choice by a data attribute, which the rules of the modifier read.
  const flagModifiers = flags.filter((flag) => (component.modifiers ?? []).some((each) => each.modifier === flag.name));
  // A row creates its element from the document doc, of the tag of its page target or a div, so a caller draws no element of its own; Apply
  // sets the same classes and attributes on an element that the caller already holds, as a template of a card names its rows (F1987-36.08).
  const tag = component.targets.page.tag ?? "div";
  const optionList = options.length === 0 ? "" : `, { ${options.join(", ")} } = {}`;
  const passed = options.length === 0 ? "" : `, { ${options.map((option) => option.split(" = ")[0]).join(", ")} }`;
  return [
    `/** Creates the ${tag} of ${component.summary}${listbox ? ", the list box of the element name and the label" : ""}${named ? `, a ${component.role} named ${label},` : ""}${labelled ? `, a group labelled by ${label}` : ""} in the document doc and returns it. */`,
    `export function ${component.name}Element(doc${optionList}) {`,
    `  return ${component.name}Apply(doc.createElement(${JSON.stringify(tag)})${passed});`,
    "}",
    "",
    `/** Sets the class and the attributes of ${component.name} on root, an element that the caller holds, and returns root. */`,
    `export function ${component.name}Apply(root${optionList}) {`,
    component.parts.classes === undefined ? `  root.className = ${JSON.stringify(component.targets.page.class)};`
      : `  root.className = ${component.parts.classes} === "" ? ${JSON.stringify(component.targets.page.class)} : \`${component.targets.page.class} \${${component.parts.classes}}\`;`,
    ...(component.parts.markup === undefined ? [] : [`  root.innerHTML = ${component.parts.markup};`]),
    // A named row of a label is a group of that accessible name, as the box of a Stepper (F1987-7.83); the element name that its caller
    // gives is its exposure, as a tab of the debug view is the element of its name (F1987-8.46).
    // A row of an empty label names no accessible name, as the named row below does: aria-label="" is no name and is not written.
    ...(labelled ? [`  if (${component.element} !== undefined) root.dataset.expose = ${component.element};`,`  root.setAttribute("role", ${JSON.stringify(component.role ?? "group")});`, `  if (${label} !== "") root.setAttribute("aria-label", ${label});`] : []),
    // The optional title of a named row is its tooltip while it is given (F1987-25.32).
    ...(rowTitle === undefined ? [] : [`  if (${rowTitle.name} !== "") root.title = ${rowTitle.name};`]),
    ...depths.map((param) => `  root.style.setProperty("--depth", String(${param.name}));`),
    // A color of the caller is the custom property of its parameter, which the rules of the row read (F1987-40.01).
    ...rowColors(component).map((param) => `  if (${param.name} !== "") root.style.setProperty(${JSON.stringify(rowColorProperty(component, param))}, ${param.name});`),
    ...(listbox ? [`  root.dataset.expose = ${component.element};`, '  root.setAttribute("role", "listbox");', `  root.setAttribute("aria-label", ${label});`] : []),
    // A dialog card is modal (F1987-8.64).
    ...(component.role === "dialog" ? ['  root.setAttribute("aria-modal", "true");'] : []),
    // A row of the role listitem, status, row or tablist states its role; a group is the element that the shell creates, which names no
    // role, and the row takes its accessible name from the text that it holds (F1987-6.45, F1987-8.46).
    ...(["listitem", "status", "row", "tablist"].includes(component.role) && !labelled ? [`  root.setAttribute("role", ${JSON.stringify(component.role)});`] : []),
    ...(component.behaviors.includes("roving") ? pageRovingLines() : []),
    // A row of an empty label is no group and no list, as a section of no title names no box.
    ...(named ? [`  if (${label} !== "") {`, `    root.setAttribute("role", ${JSON.stringify(component.role)});`, `    root.setAttribute("aria-label", ${label});`, "  }"] : []),
    ...flagStates(component).map((state) => `  ${rowMark(state.state)(flagOf(component, state.state).name).replace(/^el\./, "root.")}`),
    // A row of reveal marks each flag that shows it, which its rules read (F1987-6.67).
    ...(component.look.reveal?.flags ?? []).map((flag) => `  root.dataset.${flag} = String(${flag});`),
    ...flagModifiers.map((flag) => `  root.classList.toggle(${JSON.stringify(`${component.targets.page.class}--${kebab(flag.name)}`)}, ${flag.name});`),
    ...choices.map((param) => `  root.dataset.${param.name} = ${param.name};`),
    ...(list === undefined ? [] : ["  const doc = root.ownerDocument;", ...pageChildNodes(component, list, "root", true)]),
    "  return root;",
    "}",
  ].join("\n") + (component.place === undefined ? "" : pagePlaceFunction(component)) + pageBars(component);
}

/** Whether a value of a tone is a ring {ring: token}, which a dot draws as an inset ring of the width bw and no fill (F1987-6.81). */
const isRing = (value) => value !== null && typeof value === "object" && value.ring !== undefined;

/** The token of the fill of a value of the tone of a dot: the token itself, or the fill of an object {fill} (F1987-6.81). */
const fillOf = (value) => (value !== null && typeof value === "object" ? value.fill : value);

/** Whether a value of the tone of a dot, or its default, draws a ring (F1987-6.81). */
const ringed = (tone) => tone !== undefined && [...Object.values(tone.tones), tone.default].some(isRing);

/** The tone parameter that fills a dot, or undefined when a token or a color parameter fills it. */
const toneOf = (component) => paramsOf(component, "tone").find((param) => param.name === component.look.fill);

/**
 * The token of a field of a value of a tone: a tone of tokens fills by its token, and a tone of objects names a token for each field of
 * the look that reads it, fill or color (F1987-6.26).
 */
const toneToken = (token, field) => (typeof token === "object" ? token[field] : field === "fill" ? token : undefined);

/** Whether the look color of component names its tone, a tone of objects that sets the color of the text with the fill (F1987-6.26). */
const toneColored = (component) => toneOf(component) !== undefined && component.look.color === toneOf(component).name;
const toneBordered = (component) => toneOf(component) !== undefined && component.look.border === toneOf(component).name;

/** The words of the fill of a dot in a comment: the tone that fills it, or nothing for a token. */
const toneWords = (component) => (toneOf(component) === undefined ? "" : `, in the tone of ${toneOf(component).name}`);

/** The words of the element of a dot in a comment: its element parameter, its item and its label, or nothing for a dot of no element. */
const dotElementWords = (component) => {
  if (component.element === null) return "";
  const { item } = component.parts;
  return ` as the element ${component.element}${item === undefined ? "" : ` of the item ${item}`}`;
};

/**
 * The factory of a dot on the page: an empty span of its class, with the value of its tone as a data attribute (F1987-6.8). A dot of an
 * element is an image: the span has the role img, its element name, its item as the key and its label as its accessible name and title.
 */
/** The factory of a toggle on the page: a switch of its class, its role and its accessible name, checked or not, with its knob. */
function pageToggleFactory(component) {
  const cls = component.targets.page.class;
  return [
    `/** Creates ${component.summary} in the document doc. */`,
    `export function ${component.name}Element(doc, { name, label, now = false, disabled = false } = {}) {`,
    `  const el = doc.createElement("button");`,
    `  el.type = "button";`,
    `  el.className = ${JSON.stringify(cls)};`,
    `  el.dataset.expose = name;`,
    `  el.setAttribute("role", "switch");`,
    `  el.setAttribute("aria-checked", String(now));`,
    `  el.setAttribute("aria-label", label);`,
    `  el.disabled = disabled;`,
    `  const knob = doc.createElement("span");`,
    `  knob.className = ${JSON.stringify(`${cls}__knob`)};`,
    `  el.append(knob);`,
    "  return el;",
    "}",
  ].join("\n");
}

/** The rules of a toggle on the page: its track, its knob at the start, the rail track and the knob at the end while checked, and its disabled state. */
function pageToggleRules(component) {
  const cls = component.targets.page.class;
  const sel = `button.${cls}`;
  const token = (name) => `var(--${name})`;
  const { width, height, radius, background } = component.look;
  const { knob } = component.parts;
  const left = (checked) => (checked ? `calc(${token(width)} - ${token(knob.size)} - ${token(knob.inset)})` : token(knob.inset));
  const checkedLook = component.parts.checked;
  const disabledLook = component.parts.disabled;
  const rules = [
    `${sel}{position:relative;flex:none;box-sizing:border-box;width:${token(width)};height:${token(height)};padding:0;border:0;border-radius:${token(radius)};background:${token(background)};cursor:pointer}`,
    `.${cls}__knob{position:absolute;left:${left(false)};top:${token(knob.inset)};width:${token(knob.size)};height:${token(knob.size)};border-radius:var(--circle);background:${token(knob.color)}}`,
  ];
  if (checkedLook !== undefined) {
    rules.push(`${sel}[aria-checked="true"]{background:${token(checkedLook.track)}}`, `${sel}[aria-checked="true"] .${cls}__knob{left:${left(true)};background:${token(component.parts.checked.knob)}}`);
  }
  if (disabledLook !== undefined) rules.push(`${sel}:disabled{opacity:${token(disabledLook.opacity)};cursor:${disabledLook.cursor}}`);
  rules.push(pageFocus(`${sel}:focus-visible`));
  return rules.join("\n");
}

/** The draw method of a toggle in mygo: the bound switch of its name and label, drawn with its track and its knob from the chrome metrics and the palette. */
function goToggle(component) {
  const { width, height, background } = component.look;
  const { knob } = component.parts;
  // The width, the height and the knob are lengths of px (set-toggle-w is "34px"); the opacity of the disabled switch is a plain number.
  const number = (name) => `float32(s.options.Declared.ChromeNumber(${JSON.stringify(name)}, ""))`;
  const length = (name) => `float32(s.options.Declared.ChromeNumber(${JSON.stringify(name)}, "px"))`;
  const field = (name) => name.split("-").map((word) => word[0].toUpperCase() + word.slice(1)).join("");
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}, bound to the element name and labelled by label; the press belongs to the caller.`),
    `func (s *Shell) ${component.name}(c *ui.Context, name, label string, on, disabled bool) ui.Element {`,
    `\twidth := ${length(width)}`,
    `\theight := ${length(height)}`,
    `\tknobSize := ${length(knob.size)}`,
    `\tinset := ${length(knob.inset)}`,
    `\ttrack, ink, left := s.palette.${field(background)}, s.palette.${field(knob.color)}, inset`,
    "\tif on {",
    `\t\ttrack, ink, left = s.palette.${field(component.parts.checked.track)}, s.palette.${field(component.parts.checked.knob)}, width-knobSize-inset`,
    "\t}",
    "\tbody := s.binder.Bound(ui.SwitchBase(c, &on), name).Label(label)",
    "\tbody.Size(width, height).Radius(height / 2).Background(track).Children(func() {",
    "\t\tui.Box(c).Absolute().Left(left).Top(inset).Size(knobSize, knobSize).Radius(knobSize / 2).Background(ink)",
    "\t})",
    "\tif disabled {",
    `\t\tbody.DimDisabled(false).Opacity(${number(component.parts.disabled.opacity)})`,
    "\t}",
    "\treturn body",
    "}",
  ].join("\n");
}

/** The switch of a toggle in gpuikit: a bound switch of its tokens, its track and its knob, which its press changes with the other state. */
function rustToggle(component) {
  const type = rustType(component.name);
  const { width, height, radius, background } = component.look;
  const { knob } = component.parts;
  const snake = (name) => name.replace(/-/g, "_");
  const checked = component.parts.checked.track;
  const disabled = component.parts.disabled.opacity;
  return [
    ...commentLines("///", `${type} is the switch of ${component.name}: its element name, its accessible label and its state checked, in the track of its tokens and the knob at the start while off and at the end while checked. Its press runs its handler with the other state.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    "    name: SharedString,",
    "    key: SharedString,",
    "    label: SharedString,",
    "    look: FrameLook,",
    "    checked: bool,",
    "    disabled: bool,",
    "    change: Option<Change<bool>>,",
    "}",
    "",
    `impl ${type} {`,
    "    /// new returns the switch of the element name name with the accessible name label in the state checked.",
    "    pub fn new(",
    "        binder: &Rc<Binder>,",
    "        name: impl Into<SharedString>,",
    "        label: impl Into<SharedString>,",
    "        checked: bool,",
    "        look: FrameLook,",
    "    ) -> Self {",
    "        Self {",
    "            binder: binder.clone(),",
    "            name: name.into(),",
    "            key: SharedString::default(),",
    "            label: label.into(),",
    `            ${rustLookValue(component.look)},`,
    "            checked,",
    "            disabled: false,",
    "            change: None,",
    "        }",
    "    }",
    "",
    "    pub fn key(mut self, key: impl Into<SharedString>) -> Self {",
    "        self.key = key.into();",
    "        self",
    "    }",
    "",
    "    pub fn disabled(mut self, disabled: bool) -> Self {",
    "        self.disabled = disabled;",
    "        self",
    "    }",
    "",
    "    /// on_change sets the handler that a press runs with the other state.",
    "    pub fn on_change(mut self, change: Change<bool>) -> Self {",
    "        self.change = Some(change);",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        let d = declarations();",
    "        let p = self.look.palette;",
    "        let (width, height, knob, inset) = (",
    ...[width, height, knob.size, knob.inset].map((name) => `            d.number(${JSON.stringify(name)}),`),
    "        );",
    "        let checked = self.checked;",
    "        let change = self.change.filter(|_| !self.disabled);",
    "        let press: Option<Press> = change",
    "            .clone()",
    "            .map(|change| -> Press { Rc::new(move |window, cx| change(!checked, window, cx)) });",
    "        let (track, ink, left) = if checked {",
    `            (p.${snake(checked)}, p.${snake(component.parts.checked.knob)}, width - knob - inset)`,
    "        } else {",
    `            (p.${snake(background)}, p.${snake(knob.color)}, inset)`,
    "        };",
    `        let switch = Switch::new(element_id(&self.name, &self.key))`,
    "            .checked(checked)",
    "            .disabled(self.disabled)",
    "            .accessibility_label(self.label)",
    "            .relative()",
    "            .flex_none()",
    "            .w(px(width))",
    "            .h(px(height))",
    `            .rounded(d.length(${JSON.stringify(radius)}))`,
    "            .bg(track)",
    // rustfmt keeps a closure body on the line of its call only within 60 columns.
    ...((body) => (`self.disabled, |switch| ${body}`.length <= 60 ? [`            .when(self.disabled, |switch| ${body})`] : ["            .when(self.disabled, |switch| {", `                ${body}`, "            })"]))(
      `switch.opacity(d.number(${JSON.stringify(disabled)}))`),
    "            .child(",
    "                div()",
    "                    .absolute()",
    "                    .left(px(left))",
    "                    .top(px(inset))",
    "                    .size(px(knob))",
    "                    .rounded_full()",
    "                    .bg(ink),",
    "            )",
    "            .when_some(change, |switch, change| {",
    "                switch.on_change(move |next, _, window, cx| change(next, window, cx))",
    "            });",
    "        Bound::new(self.binder, self.name, switch)",
    "            .role(\"switch\")",
    "            .text(\"\")",
    "            .map_press(press)",
    "    }",
    "}",
  ].join("\n");
}


function pageDotFactory(component) {
  const tone = toneOf(component);
  const colors = paramsOf(component, "color").map((param) => param.name);
  const { label, item } = component.parts;
  const exposed = component.element === null ? "" : `, exposed${dotElementWords(component)} and labelled by ${label}`;
  return [
    `/** Creates ${component.summary} in the document doc${toneWords(component)}${exposed}. */`,
    // The parameters are one object by their names, as the options of a text; a tone that is absent is null and keeps the default fill.
    component.params.length === 0 ? `export function ${component.name}Element(doc) {`
      : `export function ${component.name}Element(doc, { ${component.params.map((param) => (param.kind === "tone" ? `${param.name} = null` : param.name)).join(", ")} } = {}) {`,
    `  const el = doc.createElement("span");`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    ...(component.element === null ? [] : [`  el.setAttribute("role", "img");`, `  el.dataset.expose = ${component.element};`,
      ...(item === undefined ? [] : [`  el.dataset.key = ${item};`]), `  el.setAttribute("aria-label", ${label});`, `  el.title = ${label};`]),
    ...(tone === undefined ? [] : [`  if (${tone.name} !== null) el.dataset.${tone.name} = ${tone.name};`]),
    ...colors.map((name) => `  el.style.background = ${name};`),
    "  return el;",
    "}",
  ].join("\n");
}

/** The rules of a dot on the page: its diameter, its round corners and its default fill, then a rule for each value of its tone. */
function pageDotRules(component) {
  const selector = `.${component.targets.page.class}`;
  const tone = toneOf(component);
  const { diameter, fill } = component.look;
  // A ring is an inset shadow of the width bw, which takes no room, and no background; a fill after a ring of the default clears the ring.
  const paint = (token) => (isRing(token) ? ["background:none", `box-shadow:inset 0 0 0 var(--bw) ${cssColor(token.ring)}`]
    : [`background:${cssColor(fillOf(token))}`, ...(tone !== undefined && isRing(tone.default) ? ["box-shadow:none"] : [])]);
  const base = tone === undefined ? pageColor(component, fill) : null;
  const rule = ["flex:none", `width:${pageLength(diameter)}`, `height:${pageLength(diameter)}`, "border-radius:var(--circle)",
    ...(tone !== undefined ? (isRing(tone.default) ? paint(tone.default) : [`background:${cssColor(fillOf(tone.default))}`]) : base === null ? [] : [`background:${base}`])];
  const tones = tone === undefined ? [] : Object.entries(tone.tones).map(([value, token]) => `${selector}[data-${tone.name}=${JSON.stringify(value)}]{${paint(token).join(";")}}`);
  return [`${selector}{${rule.join(";")}}`, ...tones].join("\n");
}

/**
 * The factory of an image on the page (F1987-8.62): an img of its class and its element name, whose alternative text is its label; the
 * caller gives it its source, as the debug view does when it shows an image file.
 */
function pageImageFactory(component) {
  const { label } = component.parts;
  return [
    `/** Creates ${component.summary} in the document doc. */`,
    `export function ${component.name}Element(doc, { ${component.element}, ${label} } = {}) {`,
    `  const el = doc.createElement("img");`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    `  el.dataset.expose = ${component.element};`,
    `  el.alt = ${label} ?? ""; // default: an image without a label is decorative, so its alt text is empty.`,
    "  return el;",
    "}",
  ].join("\n");
}

/** The rules of an image on the page: a block at most as wide as its container, at its own proportion, with its edge and its corner. */
function pageImageRules(component) {
  const { border, radius } = component.look;
  return `.${component.targets.page.class}{display:block;max-width:var(--fill);height:auto;border:var(--bw) solid ${pageColor(component, border)};border-radius:${pageLength(radius)}}`;
}

/** The factory of a rule on the page (F1987-7.01): a span of its class that assistive technology does not read. */
function pageRuleFactory(component) {
  return [
    `/** Creates ${component.summary} in the document doc. */`,
    `export function ${component.name}Element(doc) {`,
    `  const el = doc.createElement("span");`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    `  el.setAttribute("aria-hidden", "true");`,
    "  return el;",
    "}",
  ].join("\n");
}

/** The tone parameter that colors a mark, or undefined when a token or a color parameter colors it (F1987-6.33). */
const markToneOf = (component) => paramsOf(component, "tone").find((param) => param.name === component.look.color);

/** The words of a mark in a comment: its icon, its tone and its turn. */
const markWords = (component, none) => {
  const tone = markToneOf(component);
  const { icon, turn } = component.parts;
  if (component.look.image === true) return `, drawing the declared image icon ${icon} in the chrome color ${component.look.color.mode} of the mode`;
  return `, drawing the declared icon ${icon}${tone === undefined ? ` in ${colorWords(component.look.color)}` : ` in the tone of ${tone.name}`}`
    + `${turn === undefined ? "" : `, which turns while ${turn} is set${none}`}`;
};

/**
 * The factory of a mark on the page (F1987-6.33): a span of its class that holds the declared icon at its named stroke, its tone as a data
 * attribute and its turn as data-turning, which the rules turn unless the motion is reduced.
 */
function pageMarkFactory(component) {
  const tone = markToneOf(component);
  const { icon, turn } = component.parts;
  const arg = (param) => (param.kind === "tone" ? `${param.name} = null` : param.kind === "flag" ? `${param.name} = false` : param.name);
  return [
    `/** Creates ${component.summary} in the document doc${markWords(component, "")}. */`,
    `export function ${component.name}Element(doc, { ${component.params.map(arg).join(", ")} } = {}) {`,
    '  const el = doc.createElement("span");',
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    ...(tone === undefined ? [] : [`  if (${tone.name} !== null) el.dataset.${tone.name} = ${tone.name};`]),
    ...(turn === undefined ? [] : [`  if (${turn}) el.dataset.turning = "";`]),
    ...(component.parts.label === undefined ? [] : ['  el.setAttribute("role", "img");', `  el.setAttribute("aria-label", ${component.parts.label});`]),
    component.look.image === true ? `  el.innerHTML = iconMarkup(${icon});` : `  el.innerHTML = designIcon(${icon}, ${JSON.stringify(component.look.stroke)});`,
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a rule on the page: one CSS pixel wide, as long as its length, with its inset on both sides, in its fill; a rule of the
 * frame zooms by the frame text factor while the root holds it, unless its container zooms (inherits frame).
 */
function pageRuleRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { length, inset, fill } = component.look;
  const rule = `${selector}{flex:none;width:var(--pixel);height:${pageLength(length)};margin:0 ${pageLength(inset)};background:${pageColor(component, fill)}}`;
  return [rule, ...(lookOf(component, "page").frame === true ? [`:root[data-frame-text] ${selector}{zoom:var(--frame-text)}`] : [])].join("\n");
}

/**
 * The rules of a mark on the page: the box of the size of its icon, its default color and a rule for each value of its tone, and the turn
 * of its icon in spinner-turn, which no turn draws while the motion is reduced, by the system or by the setting.
 */
function pageMarkRules(component) {
  const selector = `.${component.targets.page.class}`;
  if (component.look.image === true) {
    const { size, color: { mode } } = component.look;
    return [`${selector}{display:inline-grid;place-items:center;flex:none;height:${pageLength(size)};color:var(--${mode}-dark)}`,
      `:root[data-mode=light] ${selector}{color:var(--${mode}-light)}`, `${selector} > svg{display:block;height:${pageLength(size)};width:auto}`].join("\n");
  }
  const tone = markToneOf(component);
  const { size, color } = component.look;
  const base = tone === undefined ? pageColor(component, color) : cssColor(tone.default);
  const rules = [`${selector}{display:inline-grid;place-items:center;flex:none;width:${pageLength(size)};height:${pageLength(size)}${base === null ? "" : `;color:${base}`}}`,
    `${selector} > svg{width:${pageLength(size)};height:${pageLength(size)}}`];
  if (tone !== undefined) for (const [value, token] of Object.entries(tone.tones)) rules.push(`${selector}[data-${tone.name}=${JSON.stringify(value)}]{color:${cssColor(token)}}`);
  if (component.parts.turn !== undefined) {
    rules.push(`${selector}[data-turning] > svg{animation:surface-status-spin var(--spinner-turn) linear infinite}`,
      `@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) ${selector}[data-turning] > svg{animation:none}}`,
      `:root[data-reduce-motion="true"] ${selector}[data-turning] > svg{animation:none}`);
  }
  return rules.join("\n");
}

/**
 * The draw method of a mark on the Shell of mygo: a ui.Icon of the declared icon at the named stroke and the size of the look, in its color
 * or the color of the value of its tone; while its turn is set and the motion is not reduced, it turns once in spinner-turn with the frames
 * of its window, which the Loop of the element keeps coming while the mark is drawn.
 */
function goMark(component) {
  const tone = markToneOf(component);
  const { icon, turn } = component.parts;
  const { size, stroke, color } = component.look;
  const params = goParams([["c", "*ui.Context"], ...component.params.map((param) => [param.name, param.kind === "color" ? "ui.Color" : param.kind === "flag" ? "bool" : "string"])]);
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}${markWords(component, " and the motion is not reduced")}, and returns it.`),
    `func (s *Shell) ${component.name}(${params}) ui.Element {`,
  ];
  if (component.look.image === true) {
    const named = component.parts.label === undefined ? "" : `.Role(ui.RoleImage).Label(${component.parts.label})`;
    lines.push(`\treturn ui.Box(c).Shrink(0)${named}.Children(func() {`, `\t\ts.drawImageIcon(c, ${icon}, s.modeValue(${JSON.stringify(color.mode)}), ${goLength(size)})`, "\t})", "}");
    return lines.join("\n");
  }
  if (tone === undefined) lines.push(`\tcolor := ${goColor(component, color)}`);
  else {
    lines.push(`\tcolor := ${goColor(component, tone.default)}`, `\tswitch ${tone.name} {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\tcolor = ${goColor(component, token)}`);
    lines.push("\t}");
  }
  lines.push(`\tsize := ${goLength(size)}`, `\tmark := ui.Icon(c, s.declaredIcon(${icon}, ${JSON.stringify(stroke)})).Size(size, size).Shrink(0).TextColor(color)`);
  if (turn !== undefined) {
    lines.push(`\tif ${turn} && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {`,
      `\t\tmark.Rotate(mark.Loop(${JSON.stringify(`${component.name}-turn`)}, s.metrics.spinnerTurn, ui.Linear) * 360)`, "\t}");
  }
  lines.push("\treturn mark", "}");
  return lines.join("\n");
}

/**
 * The component of a mark in gpuikit: a struct of its parameters and the frame look whose render draws the Icon of the declared icon at
 * the named stroke and the size of the look in its color, and while its turn is set the svg of the path of that icon, which turns once in
 * spinner-turn.
 */
function rustMark(component) {
  const type = rustType(component.name);
  const tone = markToneOf(component);
  const { icon, turn } = component.parts;
  const { size, stroke, color } = component.look;
  const field = (param) => (param.kind === "color" ? [param.name, "Rgba", "Rgba", param.name] : param.kind === "flag" ? [param.name, "bool", "bool", param.name]
    : [param.name, "SharedString", "impl Into<SharedString>", `${param.name}: ${param.name}.into()`]);
  const fields = [...component.params.map(field), ["look", "FrameLook", "FrameLook", rustLookValue(component.look)]];
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}${markWords(component, "")}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map(([name, kind]) => `    ${name}: ${kind},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(fields.map(([name, , arg]) => `${name}: ${arg}`)),
    "        Self {",
    ...fields.map(([, , , value]) => `            ${value},`),
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    // A mark that turns reads the reduced motion of its window (F1987-6.34).
    `    fn render(self, ${turn === undefined ? "_" : "window"}: &mut Window, ${turn === undefined ? "_" : "cx"}: &mut App) -> impl IntoElement {`,
  ];
  if (component.look.image === true) {
    // An image icon that its declaration cannot draw draws nothing; the declaration is checked when it is read.
    lines.push(`        let size = ${rustLength(size, (name) => `declarations().length(${JSON.stringify(name)})`)};`,
      `        let icon = crate::components::ImageIcon::new(self.${icon}.clone(), format!("${color.mode}-{}", self.look.palette.mode), size).ok();`,
      component.parts.label === undefined ? "        div().flex_none().children(icon)"
        : `        crate::components::accessible(div().id(gpui_kit::ElementId::Name(self.${component.parts.label}.clone())), "img", self.${component.parts.label}.clone()).flex_none().children(icon)`,
      "    }", "}");
    return lines.join("\n");
  }
  if (tone === undefined) lines.push(`        let color = ${rustColor(component, color)};`);
  else {
    lines.push(`        let color = match self.${tone.name}.as_ref() {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`            ${JSON.stringify(value)} => ${rustColor(component, token)},`);
    lines.push(`            _ => ${rustColor(component, tone.default)},`, "        };");
  }
  lines.push(`        let size = ${rustLength(size, (name) => `declarations().length(${JSON.stringify(name)})`)};`,
    `        let icon = crate::components::Icon::new(self.${icon}.clone(), size, color).drawn(${JSON.stringify(stroke)});`);
  if (turn === undefined) lines.push("        div().flex_none().child(icon)");
  else {
    lines.push(`        if !self.${turn} || crate::components::reduce_motion(window, cx) {`, "            return div().flex_none().child(icon).into_any_element();", "        }",
      '        let turn = Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));',
      "        svg()",
      "            .path(icon.path())",
      "            .flex_none()",
      "            .size(size)",
      "            .text_color(color)",
      "            .with_animation(",
      `                ElementId::Name(format!(${JSON.stringify(`${component.name}/{}`)}, self.${icon}).into()),`,
      "                Animation::new(turn).repeat(),",
      "                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),",
      "            )",
      "            .into_any_element()");
  }
  lines.push("    }", "}");
  return lines.join("\n");
}

/** The classes of the runs of a text of runs on the page by the field of a run that sets each (F1987-6.95). */
const RICH_RUN_CLASSES = Object.freeze([["bold", "b"], ["italic", "i"], ["code", "code"], ["mention", "mention"], ["href", "link"]]);

/** The address schemes that a link run of a text of runs opens; a run of another address draws as a plain run on every host. */
const RICH_SCHEMES = Object.freeze(["https://", "http://", "mailto:"]);

/** The flags of the modifiers of a text of runs, in the order of the spec; a later flag draws over an earlier one (F1987-6.97). */
const richFlags = (component) => [...new Set((component.modifiers ?? []).map((modifier) => modifier.modifier))];

/**
 * The colors of a text of runs, each {base, over: [{flag, value}]}: the text, the mention, the link and the background of a code, from the
 * look and from each modifier of a flag that colors it (F1987-6.97).
 */
function richInks(component) {
  const { color, mention, link, code } = component.look;
  const ink = (base, read) => ({ base, over: (component.modifiers ?? []).filter((modifier) => read(modifier.look) !== undefined)
    .map((modifier) => ({ flag: modifier.modifier, value: read(modifier.look) })) });
  return { text: ink(color, (look) => look.color), mention: ink(mention.color, (look) => look.mention?.color),
    link: ink(link.color, (look) => look.link?.color), code: ink(code.background, (look) => look.code?.background) };
}

/** The words of a divider in a comment: a line, the label and a line, or one line for an empty label (F1987-6.98). */
const dividerWords = (component) => `a line of ${component.look.fill}, the ${component.parts.label} in ${component.look.color} and a line, or one line for an empty ${component.parts.label}`;

/**
 * The factory of a divider on the page (F1987-6.98): a div of its class and the role separator that holds the span of its label; the rules
 * draw a line before and after it, and one line while the label is empty.
 */
function pageDividerFactory(component) {
  const { label } = component.parts;
  const cls = component.targets.page.class;
  return [
    `/** Creates ${component.summary} in the document doc: ${dividerWords(component)}. */`,
    `export function ${component.name}Element(doc, { ${label} = "" } = {}) {`,
    '  const el = doc.createElement("div");',
    `  el.className = ${JSON.stringify(cls)};`,
    '  el.setAttribute("role", "separator");',
    '  const text = doc.createElement("span");',
    `  text.className = ${JSON.stringify(`${cls}__label`)};`,
    `  text.textContent = ${label};`,
    "  el.append(text);",
    "  return el;",
    "}",
  ].join("\n");
}

/** The rules of a divider on the page: a row of the gap, a line of bw before and after the label, and one line for an empty label. */
function pageDividerRules(component) {
  const cls = `.${component.targets.page.class}`;
  const { scale, color, fill, gap } = component.look;
  return [
    `${cls}{display:flex;align-items:center;gap:${pageLength(gap)};min-width:0;font-size:var(--text-${scaleStep(scale)});color:${cssColor(color)}}`,
    `${cls}::before,${cls}::after{content:"";flex:1 1 0;height:var(--bw);background:${cssColor(fill)}}`,
    `${cls}__label{flex:none;white-space:nowrap}`,
    `${cls}__label:empty{display:none}`,
    `${cls}:has(> ${cls}__label:empty)::after{display:none}`,
  ].join("\n");
}

/** The draw method of a divider in mygo (F1987-6.98): a row of the gap of a line that grows, the label and a second line. */
function goDivider(component) {
  const { label } = component.parts;
  const { scale, color, fill, gap } = component.look;
  const line = `ui.Box(c).Grow(1).Height(s.palette.BorderWidth).Background(${goColor(component, fill)})`;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}: ${dividerWords(component)}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${label} string) {`,
    `\tui.Row(c).AlignItems(ui.Center).Gap(s.step(${JSON.stringify(gap)})).Children(func() {`,
    `\t\t${line}`,
    `\t\tif ${label} != "" {`,
    `\t\t\tui.Text(c, ${label}).SingleLine().FontSize(s.text${goName(scaleStep(scale), true)}()).TextColor(${goColor(component, color)})`,
    `\t\t\t${line}`,
    "\t\t}",
    "\t})",
    "}",
  ].join("\n");
}

/** The component of a divider in gpuikit (F1987-6.98): a row of the gap of a line that grows, the label and a second line. */
function rustDivider(component) {
  const type = rustType(component.name);
  const label = rustSnake(component.parts.label);
  const { scale, color, fill, gap } = component.look;
  return [
    ...rustDoc("", `${type} is ${component.summary}: ${dividerWords(component)}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    `    ${label}: SharedString,`,
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    `    pub fn new(${label}: impl Into<SharedString>, look: FrameLook) -> Self {`,
    "        Self {",
    `            ${label}: ${label}.into(),`,
    "            look: look.unframed(),",
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        let p = self.look.palette;",
    `        let line = move || div().flex_1().h(p.bw).bg(${rustColor(component, fill, "p")});`,
    `        let ${label} = self.${label};`,
    "        let text = div()",
    "            .flex_none()",
    "            .whitespace_nowrap()",
    `            .text_size(self.look.text(${JSON.stringify(scale)}))`,
    `            .text_color(${rustColor(component, color, "p")});`,
    "        div()",
    "            .flex()",
    "            .items_center()",
    `            .gap(self.look.step(${JSON.stringify(gap)}))`,
    "            .child(line())",
    `            .when(!${label}.is_empty(), |row| {`,
    `                row.child(text.child(${label})).child(line())`,
    "            })",
    "    }",
    "}",
  ].join("\n");
}

/**
 * The factory of a text of runs on the page (F1987-6.95, F1987-6.96): a div of its class whose blocks are a p of runs, an item of a
 * bullet and a p, or a pre of code; a run is a span, a code or, for a run of an address of an allowed scheme, an a, each of the classes of
 * its fields, holding its text as text, never as markup. A flag of a modifier adds its class to the div (F1987-6.97).
 */
function pageRichFactory(component) {
  const cls = component.targets.page.class;
  const blocks = component.parts.blocks;
  const flags = richFlags(component);
  return [
    `/** Creates ${component.summary} in the document doc: the blocks of ${blocks}, each a paragraph, an item of a list or a block of code of its runs. */`,
    `export function ${component.name}Element(doc, { ${[`${blocks} = []`, ...flags.map((flag) => `${flag} = false`)].join(", ")} } = {}) {`,
    '  const el = doc.createElement("div");',
    `  el.className = ${JSON.stringify(cls)};`,
    ...flags.map((flag) => `  if (${flag}) el.classList.add(${JSON.stringify(`${cls}--${kebab(flag)}`)});`),
    "  const runsOf = (block) => (Array.isArray(block?.runs) ? block.runs.filter((run) => run !== null && typeof run === \"object\") : []);",
    `  const linked = (href) => typeof href === "string" && ${JSON.stringify(RICH_SCHEMES)}.some((scheme) => href.startsWith(scheme) && href.length > scheme.length);`,
    `  for (const block of (Array.isArray(${blocks}) ? ${blocks} : []).filter((each) => each !== null && typeof each === "object")) {`,
    '    if (block.block === "code") {',
    '      const pre = doc.createElement("pre");',
    `      pre.className = ${JSON.stringify(`${cls}-pre`)};`,
    '      // default: a run without its text shows the empty text.',
    '      pre.textContent = runsOf(block).map((run) => String(run.text ?? "")).join("");',
    "      el.append(pre);",
    "      continue;",
    "    }",
    '    const p = doc.createElement("p");',
    `    p.className = ${JSON.stringify(`${cls}-p`)};`,
    "    for (const run of runsOf(block)) {",
    "      const href = linked(run.href) ? run.href : null;",
    '      const span = doc.createElement(href !== null ? "a" : run.code ? "code" : "span");',
    ...RICH_RUN_CLASSES.map(([field, suffix]) => `      if (${field === "href" ? "href !== null" : `run.${field}`}) span.classList.add(${JSON.stringify(`${cls}-${suffix}`)});`),
    "      if (href !== null) span.href = href;",
    '      // default: a run without its text shows the empty text.',
    '      span.textContent = String(run.text ?? "");',
    "      p.append(span);",
    "    }",
    '    if (block.block === "item") {',
    '      const item = doc.createElement("div");',
    `      item.className = ${JSON.stringify(`${cls}-item`)};`,
    '      const bullet = doc.createElement("span");',
    `      bullet.className = ${JSON.stringify(`${cls}-bullet`)};`,
    '      bullet.textContent = "•";',
    "      item.append(bullet, p);",
    "      el.append(item);",
    "    } else el.append(p);",
    "  }",
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a text of runs on the page: a column of its blocks at the gap, a paragraph that keeps its line breaks and wraps anywhere,
 * an item of a bullet, a block of code, the look of each kind of run, and the colors of each flag of a modifier over them (F1987-6.97).
 */
function pageRichRules(component) {
  const cls = component.targets.page.class;
  const { scale, color, mention, code, link, gap } = component.look;
  const over = (component.modifiers ?? []).flatMap((modifier) => {
    const at = `.${cls}--${kebab(modifier.modifier)}`;
    const { color: ink, mention: m, link: l, code: c } = modifier.look;
    return [...(ink === undefined ? [] : [`${at}{color:${pageColor(component, ink)}}`]),
      ...(m?.color === undefined ? [] : [`${at} .${cls}-mention{color:${pageColor(component, m.color)}}`]),
      ...(l?.color === undefined ? [] : [`${at} .${cls}-link{color:${pageColor(component, l.color)}}`]),
      ...(c?.background === undefined ? [] : [`${at} .${cls}-code,${at} .${cls}-pre{background:${cssColor(c.background)}}`])];
  });
  return [
    `.${cls}{display:flex;flex-direction:column;min-width:0;gap:${pageLength(gap)};font-size:var(--text-${scaleStep(scale)});color:${pageColor(component, color)}}`,
    `.${cls}-p{margin:0;min-width:0;white-space:pre-line;overflow-wrap:anywhere}`,
    `.${cls}-item{display:flex;min-width:0;gap:${pageLength(gap)}}`,
    `.${cls}-bullet{flex:none}`,
    `.${cls}-pre{margin:0;min-width:0;font-family:var(--font-mono);font-size:inherit;background:${cssColor(code.background)}${code.radius === undefined ? "" : `;border-radius:${pageLength(code.radius)}`}${code.padding === undefined ? "" : `;padding:${pageLength(code.padding)}`};white-space:pre-wrap;overflow-wrap:anywhere}`,
    `.${cls}-b{font-weight:var(--weight-strong)}`,
    `.${cls}-i{font-style:italic}`,
    `.${cls}-code{font-family:var(--font-mono);background:${cssColor(code.background)}${code.radius === undefined ? "" : `;border-radius:${pageLength(code.radius)}`}}`,
    `.${cls}-mention{color:${pageColor(component, mention.color)}${mention.weight === undefined ? "" : `;font-weight:${pageWeight(mention.weight)}`}}`,
    `.${cls}-link{color:${pageColor(component, link.color)};text-decoration:underline}`,
    ...over,
  ].join("\n");
}

/**
 * The draw method of a text of runs on the Shell of mygo (F1987-6.95, F1987-6.96): a column of its blocks, each a ui.RichText of the text
 * scale and color whose children are a ui.RichText of one ui.Span for each run, and a ui.Link for a run of an address of an allowed scheme;
 * an item is a row of a bullet and its paragraph, and a block of code one box of its text in the mono font. Each color is the one of the
 * look, or of the last flag of a modifier that is set (F1987-6.97). The run and block types and the reading of blocks from a spec value are
 * generated with it.
 */
function goRich(component) {
  const { scale, mention, code, gap } = component.look;
  const run = `${component.name}Run`;
  const block = `${component.name}Block`;
  const blocks = component.parts.blocks;
  const flags = richFlags(component);
  const inks = richInks(component);
  const size = `s.text${goName(scaleStep(scale), true)}()`;
  const inkLines = (name, ink) => [`	${name} := ${goColor(component, ink.base)}`,
    ...ink.over.flatMap((each) => [`	if ${each.flag} {`, `		${name} = ${goColor(component, each.value)}`, "	}"])];
  return [
    ...commentLines("//", `${run} is a run of ${component.summary}: its text, and whether it is bold, italic, code or a mention, or the address it links to.`),
    `type ${run} struct {`,
    "	Text    string",
    "	Bold    bool",
    "	Italic  bool",
    "	Code    bool",
    "	Mention bool",
    "	Href    string",
    "}",
    "",
    ...commentLines("//", `${block} is a block of ${component.summary}: a paragraph (the default), an item of a list or a block of code, of its runs.`),
    `type ${block} struct {`,
    "	Block string",
    `	Runs  []${run}`,
    "}",
    "",
    ...commentLines("//", `${component.name}Blocks reads the blocks of ${component.summary} from a value of a spec, a list of {block, runs}; a block or a run that is no object is left out.`),
    `func ${component.name}Blocks(value any) []${block} {`,
    "	list, _ := value.([]any) // default: a value that is no list holds no blocks.",
    `	read := make([]${block}, 0, len(list))`,
    "	for _, each := range list {",
    "		fields, ok := each.(map[string]any)",
    "		if !ok {",
    "			continue",
    "		}",
    "		kind, _ := fields[\"block\"].(string) // default: a block without its kind is a paragraph, the empty kind.",
    "		runs, _ := fields[\"runs\"].([]any)   // default: a block without a list of runs shows no text.",
    `		one := ${block}{Block: kind}`,
    "		for _, piece := range runs {",
    "			field, ok := piece.(map[string]any)",
    "			if !ok {",
    "				continue",
    "			}",
    "			text, _ := field[\"text\"].(string) // default: a run without its text shows the empty text.",
    "			href, _ := field[\"href\"].(string) // default: a run without its address is no link.",
    `			one.Runs = append(one.Runs, ${run}{Text: text, Bold: field["bold"] == true, Italic: field["italic"] == true, Code: field["code"] == true,`,
    '				Mention: field["mention"] == true, Href: href})',
    "		}",
    "		read = append(read, one)",
    "	}",
    "	return read",
    "}",
    "",
    ...commentLines("//", `${component.name}Linked reports whether href is an address of a scheme that a link run opens.`),
    `func ${component.name}Linked(href string) bool {`,
    `	for _, scheme := range []string{${RICH_SCHEMES.map((scheme) => JSON.stringify(scheme)).join(", ")}} {`,
    "		if len(href) > len(scheme) && href[:len(scheme)] == scheme {",
    "			return true",
    "		}",
    "	}",
    "	return false",
    "}",
    "",
    ...commentLines("//", `${component.name} draws ${component.summary}: the blocks of ${blocks}${flags.length === 0 ? "" : `, in the colors of ${flags.join(" and ")} while set`}, and returns it.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${blocks} []${block}${flags.map((flag) => `, ${flag} bool`).join("")}) ui.Element {`,
    ...inkLines("ink", inks.text),
    ...inkLines("mention", inks.mention),
    ...inkLines("link", inks.link),
    ...inkLines("code", inks.code),
    `	size := ${size}`,
    '	mono := s.options.Declared.ChromeValue("ui-mono-font")',
    `	paragraph := func(runs []${run}) {`,
    "		ui.RichText(c).Wrap().MinWidth(0).Shrink(1).FontSize(size).TextColor(ink).Children(func() {",
    "			for _, run := range runs {",
    `				if ${component.name}Linked(run.Href) {`,
    "					ui.Link(c, run.Text, run.Href).TextColor(link)",
    "					continue",
    "				}",
    "				span := ui.Span{Text: run.Text, Italic: run.Italic}",
    "				if run.Bold {",
    '					span.Weight = s.weight("weight-strong")',
    "				}",
    "				if run.Code {",
    "					span.Font = mono",
    "					span.Background = code",
    ...(code.radius === undefined ? [] : [`					span.Radius = ${goLength(code.radius)}`]),
    "				}",
    "				if run.Mention {",
    "					span.Color = mention",
    ...(mention.weight === undefined ? [] : [`					span.Weight = ${goWeight(mention.weight)}`]),
    "				}",
    "				ui.RichText(c, span)",
    "			}",
    "		})",
    "	}",
    `	return ui.Column(c).MinWidth(0).Shrink(1).Gap(${goLength(gap)}).Children(func() {`,
    `		for _, block := range ${blocks} {`,
    "			switch block.Block {",
    '			case "code":',
    '				text := ""',
    "				for _, run := range block.Runs {",
    "					text += run.Text",
    "				}",
    `				ui.Column(c).MinWidth(0).Background(code)${code.radius === undefined ? "" : `.Radius(${goLength(code.radius)})`}${code.padding === undefined ? "" : `.Padding(${goLength(code.padding)})`}.Children(func() {`,
    "					ui.RichText(c).Wrap().MinWidth(0).FontSize(size).TextColor(ink).Children(func() {",
    "						ui.RichText(c, ui.Span{Text: text, Font: mono})",
    "					})",
    "				})",
    '			case "item":',
    `				ui.Row(c).MinWidth(0).Gap(${goLength(gap)}).Children(func() {`,
    "					ui.RichText(c).FontSize(size).TextColor(ink).Children(func() {",
    '						ui.RichText(c, ui.Span{Text: "•"})',
    "					})",
    "					paragraph(block.Runs)",
    "				})",
    "			default:",
    "				paragraph(block.Runs)",
    "			}",
    "		}",
    "	})",
    "}",
  ].join("\n");
}

/**
 * The component of a text of runs in gpuikit (F1987-6.95, F1987-6.96): a column of its blocks, each the text of its runs in a StyledText
 * whose highlights give each run its weight, style, background and color, in an InteractiveText whose press on a link run of an allowed
 * scheme opens its address; an item is a row of a bullet and its paragraph, and a block of code one box of its text in the mono font. Each
 * color is the one of the look, or of the last flag of a modifier that is set (F1987-6.97).
 */
function rustRich(component) {
  const type = rustType(component.name);
  const run = `${type}Run`;
  const block = `${type}Block`;
  const blocks = component.parts.blocks;
  const flags = richFlags(component);
  const inks = richInks(component);
  const { scale, mention, code, gap } = component.look;
  const fields = flags.map(rustSnake);
  // A color of no flag is one line; else an if of each flag, the last first, as the formatter writes it.
  const inkLine = (name, ink) => {
    if (ink.over.length === 0) return [`        let ${name} = ${rustColor(component, ink.base)};`];
    const over = [...ink.over].reverse();
    return [`        let ${name} = if self.${rustSnake(over[0].flag)} {`, `            ${rustColor(component, over[0].value)}`,
      ...over.slice(1).flatMap((each) => [`        } else if self.${rustSnake(each.flag)} {`, `            ${rustColor(component, each.value)}`]),
      "        } else {", `            ${rustColor(component, ink.base)}`, "        };"];
  };
  const boxCalls = [...(code.padding === undefined ? [] : [`.p(self.look.step(${JSON.stringify(code.padding)}))`]),
    ...(code.radius === undefined ? [] : [`.rounded(self.look.step(${JSON.stringify(code.radius)}))`]), ".bg(code)"];
  return [
    ...rustDoc("", `${run} is a run of ${component.summary}: its text, and whether it is bold, italic, code or a mention, or the address it links to.`),
    "#[derive(Clone, Default)]",
    `pub struct ${run} {`,
    "    pub text: SharedString,",
    "    pub bold: bool,",
    "    pub italic: bool,",
    "    pub code: bool,",
    "    pub mention: bool,",
    "    pub href: Option<SharedString>,",
    "}",
    "",
    ...rustDoc("", `${block} is a block of ${component.summary}: a paragraph (the default), an item of a list or a block of code, of its runs.`),
    "#[derive(Clone, Default)]",
    `pub struct ${block} {`,
    "    pub block: SharedString,",
    `    pub runs: Vec<${run}>,`,
    "}",
    "",
    ...rustDoc("", `${rustSnake(component.name)}_blocks reads the blocks of ${component.summary} from a value of a spec, a list of {block, runs}; a block or a run that is no object is left out.`),
    `pub fn ${rustSnake(component.name)}_blocks(value: Option<&serde_json::Value>) -> Vec<${block}> {`,
    "    let text = |value: Option<&serde_json::Value>| {",
    "        value",
    "            .and_then(|value| value.as_str())",
    "            .map(|text| text.to_string())",
    "    };",
    "    let flag =",
    "        |value: Option<&serde_json::Value>| value.and_then(|value| value.as_bool()) == Some(true);",
    "    let list = value",
    "        .and_then(|value| value.as_array())",
    "        .cloned()",
    "        .unwrap_or_default(); // default: a value that is no list holds no blocks.",
    "    list.iter()",
    "        .filter_map(|each| each.as_object())",
    `        .map(|fields| ${block} {`,
    "            // default: a block without its kind is a paragraph, the empty kind.",
    "            block: text(fields.get(\"block\")).unwrap_or_default().into(),",
    "            runs: fields",
    "                .get(\"runs\")",
    "                .and_then(|runs| runs.as_array())",
    "                .map(|runs| {",
    "                    runs.iter()",
    "                        .filter_map(|run| run.as_object())",
    `                        .map(|field| ${run} {`,
    "                            // default: a run without its text shows the empty text.",
    "                            text: text(field.get(\"text\")).unwrap_or_default().into(),",
    "                            bold: flag(field.get(\"bold\")),",
    "                            italic: flag(field.get(\"italic\")),",
    "                            code: flag(field.get(\"code\")),",
    "                            mention: flag(field.get(\"mention\")),",
    "                            href: text(field.get(\"href\")).map(SharedString::from),",
    "                        })",
    "                        .collect()",
    "                })",
    "                // default: a block without a list of runs shows no text.",
    "                .unwrap_or_default(),",
    "        })",
    "        .collect()",
    "}",
    "",
    ...rustDoc("", `${type} is ${component.summary}: the blocks of ${blocks}${flags.length === 0 ? "" : `, in the colors of ${flags.join(" and ")} while set`}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    id: SharedString,",
    `    ${blocks}: Vec<${block}>,`,
    ...fields.map((field) => `    ${field}: bool,`),
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(["id: impl Into<SharedString>", `${blocks}: Vec<${block}>`, ...fields.map((field) => `${field}: bool`), "look: FrameLook"]),
    "        Self {",
    "            id: id.into(),",
    `            ${blocks},`,
    ...fields.map((field) => `            ${field},`),
    "            look,",
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    ...inkLine("ink", inks.text),
    ...inkLine("mention", inks.mention),
    ...inkLine("link", inks.link),
    ...inkLine("code", inks.code),
    `        let size = self.look.text(${JSON.stringify(scale)});`,
    `        let gap = self.look.step(${JSON.stringify(gap)});`,
    '        let strong = self.look.weight("weight-strong");',
    ...(mention.weight === undefined ? [] : [`        let heavy = ${rustWeight(mention.weight)};`]),
    '        let mono = FontStack::declared(declarations().token("ui-mono-font"));',
    "        let id = self.id.clone();",
    "        let boxes = self",
    `            .${blocks}`,
    "            .into_iter()",
    "            .enumerate()",
    "            .map(|(at, block)| {",
    '                if block.block.as_ref() == "code" {',
    "                    let text: String = block.runs.iter().map(|run| run.text.as_ref()).collect();",
    "                    return div()",
    "                        .min_w_0()",
    ...boxCalls.map((call) => `                        ${call}`),
    "                        .stack_font(&mono)",
    "                        .child(text)",
    "                        .into_any_element();",
    "                }",
    "                let mut text = String::new();",
    "                let mut highlights = Vec::new();",
    "                let mut links = Vec::new();",
    "                for run in &block.runs {",
    "                    let range = text.len()..text.len() + run.text.len();",
    "                    text.push_str(&run.text);",
    "                    let mut style = gpui_kit::HighlightStyle::default();",
    "                    if run.bold {",
    "                        style.font_weight = Some(strong);",
    "                    }",
    "                    if run.italic {",
    "                        style.font_style = Some(gpui_kit::FontStyle::Italic);",
    "                    }",
    "                    if run.code {",
    "                        style.background_color = Some(code.into());",
    "                    }",
    "                    if run.mention {",
    "                        style.color = Some(mention.into());",
    ...(mention.weight === undefined ? [] : ["                        style.font_weight = Some(heavy);"]),
    "                    }",
    "                    if let Some(href) = run.href.as_ref().filter(|href| {",
    `                        [${RICH_SCHEMES.map((scheme) => JSON.stringify(scheme)).join(", ")}]`,
    "                            .iter()",
    "                            .any(|scheme| href.len() > scheme.len() && href.starts_with(scheme))",
    "                    }) {",
    "                        style.color = Some(link.into());",
    "                        style.underline = Some(gpui_kit::UnderlineStyle {",
    "                            thickness: gpui_kit::px(1.),",
    "                            ..Default::default()",
    "                        });",
    "                        links.push((range.clone(), href.clone()));",
    "                    }",
    "                    highlights.push((range, style));",
    "                }",
    "                let ranges = links",
    "                    .iter()",
    "                    .map(|(range, _)| range.clone())",
    "                    .collect::<Vec<_>>();",
    "                let styled = gpui_kit::StyledText::new(text).with_highlights(highlights);",
    "                let paragraph = gpui_kit::InteractiveText::new(",
    '                    ElementId::Name(format!("{id}-{at}").into()),',
    "                    styled,",
    "                )",
    "                .on_click(ranges, move |index, _, cx| {",
    "                    cx.open_url(&links[index].1);",
    "                });",
    '                if block.block.as_ref() == "item" {',
    "                    div()",
    "                        .flex()",
    "                        .min_w_0()",
    "                        .gap(gap)",
    '                        .child(div().flex_none().child("•"))',
    "                        .child(div().flex_1().min_w_0().child(paragraph))",
    "                        .into_any_element()",
    "                } else {",
    "                    div().min_w_0().child(paragraph).into_any_element()",
    "                }",
    "            })",
    "            .collect::<Vec<_>>();",
    "        div()",
    "            .flex()",
    "            .flex_col()",
    "            .min_w_0()",
    "            .gap(gap)",
    "            .text_size(size)",
    "            .text_color(ink)",
    "            .children(boxes)",
    "    }",
    "}",
  ].join("\n");
}

/** The space step of half of a space step u-k, the radius of the round ends of a progress bar u-k high. */
const halfStep = (step) => `u-${Number(step.slice(2)) / 2}`;

/** The words of the fill of a progress bar in a comment, with the word of the language for no value. */
const shareWords = (component, none) => {
  const { fraction } = component.parts;
  return `, filled by the share ${fraction} of 0 to 1, or empty while ${fraction} is ${none}`;
};

/**
 * The factory of a progress bar on the page (F1987-6.22): a div of its class of the role progressbar with the range 0 to 1 and the share as
 * its value, around a span of the fill at the width of the share; a fraction null leaves the fill empty and sets no value.
 */
function pageProgressFactory(component) {
  const { fraction } = component.parts;
  const page = component.targets.page.class;
  return [
    `/** Creates ${component.summary} in the document doc${shareWords(component, "null")}. */`,
    `export function ${component.name}Element(doc, ${fraction}) {`,
    '  const el = doc.createElement("div");',
    `  el.className = ${JSON.stringify(page)};`,
    '  el.setAttribute("role", "progressbar");',
    '  el.setAttribute("aria-valuemin", "0");',
    '  el.setAttribute("aria-valuemax", "1");',
    `  const share = ${fraction} === null ? 0 : Math.min(Math.max(${fraction}, 0), 1);`,
    `  if (${fraction} !== null) el.setAttribute("aria-valuenow", String(share));`,
    '  const fill = doc.createElement("span");',
    `  fill.className = ${JSON.stringify(`${page}-fill`)};`,
    "  fill.style.width = `${share * 100}%`;",
    "  el.append(fill);",
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a progress bar on the page: the track of its height with ends round at the step of half of it, a flex box whose fill
 * stretches to its height.
 */
function pageProgressRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { height, track, fill } = component.look;
  return [
    `${selector}{display:flex;height:${pageLength(height)};border-radius:${pageLength(halfStep(height))};background:${cssColor(track)}}`,
    `${selector}-fill{border-radius:inherit;background:${cssColor(fill)}}`,
  ].join("\n");
}

/**
 * The draw method of a progress bar on the Shell of mygo: a row of RoleProgress with the range 0 to 1 and the share, around a box of the
 * fill that grows by the share and a rest that grows by the remainder; a fraction nil sets no range and draws the empty track.
 */
function goProgress(component) {
  const { fraction } = component.parts;
  const { height, track, fill } = component.look;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}${shareWords(component, "nil")}, and returns it.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${fraction} *float64) ui.Element {`,
    `\theight, radius := ${goLength(height)}, ${goLength(halfStep(height))}`,
    `\tbar := ui.Row(c).FillWidth().Height(height).Radius(radius).Background(${goColor(component, track)}).Role(ui.RoleProgress)`,
    "\tshare := float32(0)",
    `\tif ${fraction} != nil {`,
    `\t\tshare = float32(min(max(*${fraction}, 0), 1))`,
    "\t\tbar = bar.Range(0, 1, float64(share))",
    "\t}",
    "\treturn bar.Children(func() {",
    "\t\tif share > 0 {",
    `\t\t\tui.Box(c).Grow(share).Height(height).Radius(radius).Background(${goColor(component, fill)})`,
    "\t\t}",
    "\t\tui.Box(c).Grow(1 - share)",
    "\t})",
    "}",
  ].join("\n");
}

/**
 * The component of a progress bar in gpuikit: a struct of the fraction and the frame look that renders a div of the id of the name of the
 * component, one bar in its holder, given the role ProgressIndicator and the share by progressbar of components.rs, around a div of the
 * fill at the relative width of the share.
 */
function rustProgress(component) {
  const type = rustType(component.name);
  const { fraction } = component.parts;
  const { height, track, fill } = component.look;
  return [
    ...rustDoc("", `${type} is ${component.summary}${shareWords(component, "None")}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    `    ${fraction}: Option<f32>,`,
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    `    pub fn new(${fraction}: Option<f32>, look: FrameLook) -> Self {`,
    `        Self { ${fraction}, look }`,
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    `        let (height, radius) = (${[height, halfStep(height)].map((step) => rustLength(step, (name) => `self.look.length(${JSON.stringify(name)})`)).join(", ")});`,
    `        let share = self.${fraction}.map(|share| share.clamp(0., 1.));`,
    `        let id = ElementId::Name(${JSON.stringify(component.name)}.into());`,
    "        crate::components::progressbar(div().id(id), share)",
    "            .w_full()",
    "            .h(height)",
    "            .flex()",
    "            .flex_row()",
    "            .rounded(radius)",
    `            .bg(${rustColor(component, track)})`,
    "            .child(",
    "                div()",
    "                    // default: a bar without a known share is empty, its fill at no width.",
    "                    .w(relative(share.unwrap_or(0.)))",
    "                    .h_full()",
    "                    .rounded(radius)",
    `                    .bg(${rustColor(component, fill)}),`,
    "            )",
    "    }",
    "}",
  ].join("\n");
}

/** The words of a countdown in a comment: its share left, its time, its hold and the reduced motion that draws none (F1987-6.34). */
const countdownWords = (component, none) => {
  const { left, time, hold } = component.parts;
  return `, from the share ${left} of its full width to none in ${time} milliseconds, which stands while ${hold} is set, or no bar while ${left} is ${none}`
    + " or the motion is reduced";
};

/**
 * The factory of a countdown on the page (F1987-6.34): a div of its class whose rule runs one animation from the share left to none, the
 * share as --countdown-left and the time as its duration, held by data-held; a share null hides it. A color parameter is the color of the
 * holder, which the rule draws as currentColor.
 */
function pageCountdownFactory(component) {
  const { left, time, hold } = component.parts;
  const color = component.look.color;
  const args = component.params.filter((param) => param.name !== color || param.kind !== "color")
    .map((param) => (param.kind === "flag" ? `${param.name} = false` : param.name));
  return [
    `/** Creates ${component.summary} in the document doc${countdownWords(component, "null")}. */`,
    `export function ${component.name}Element(doc, { ${args.join(", ")} } = {}) {`,
    '  const el = doc.createElement("div");',
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    `  if (${left} === null) el.hidden = true;`,
    `  else el.style.setProperty("--countdown-left", String(Math.min(Math.max(${left}, 0), 1)));`,
    `  el.style.animationDuration = \`\${${time}}ms\`;`,
    `  if (${hold}) el.dataset.held = "";`,
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a countdown on the page: a bar absolute along the bottom edge of its holder at the height, the color and the opacity of the
 * look, which one animation shrinks from --countdown-left to none; it stands while held, or while its holder is under the pointer or holds
 * the focus, and shows no bar while the motion is reduced, by the system or by the setting.
 */
function pageCountdownRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { height, color, opacity } = component.look;
  const ink = component.params.some((param) => param.name === color && param.kind === "color") ? "currentColor" : cssColor(color);
  const frames = `${component.name}-countdown`;
  return [
    `${selector}{position:absolute;left:0;right:0;bottom:0;height:${pageLength(height)};background:${ink};opacity:var(--${opacity});transform-origin:left;animation:${frames} linear forwards}`,
    `${selector}[data-held],:hover > ${selector},:focus-within > ${selector}{animation-play-state:paused}`,
    `@keyframes ${frames}{from{transform:scaleX(var(--countdown-left))}to{transform:scaleX(0)}}`,
    `@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) ${selector}{display:none}}`,
    `:root[data-reduce-motion="true"] ${selector}{display:none}`,
  ].join("\n");
}

/**
 * The draw method of a countdown on the Shell of mygo: a box of the share left of the width of its holder, absolute at its bottom left, in
 * the height, the color and the opacity of the look; while it runs it asks for the next frame, so its caller gives the share of each frame.
 * A share nil or reduced motion draws none.
 */
function goCountdown(component) {
  const { left, time, hold } = component.parts;
  const { height, color, opacity } = component.look;
  const type = (param) => (param.name === left ? "*float64" : param.kind === "number" ? "float64" : param.kind === "flag" ? "bool" : "ui.Color");
  const params = goParams([["c", "*ui.Context"], ...component.params.map((param) => [param.name, type(param)])]);
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}${countdownWords(component, "nil")}; while it runs it asks for the next frame.`),
    `func (s *Shell) ${component.name}(${params}) {`,
    `\tif ${left} == nil || effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {`,
    "\t\treturn",
    "\t}",
    `\tshare := float32(min(max(*${left}, 0), 1))`,
    `\tui.Box(c).Absolute().Left(0).Bottom(0).WidthPercent(share * 100).Height(${goLength(height)}).Background(${goColor(component, color)}).Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(opacity)}, "")))`,
    `\tif !${hold} && ${time} > 0 {`,
    "\t\tc.AnimationFrame()",
    "\t}",
    "}",
  ].join("\n");
}

/**
 * The component of a countdown in gpuikit: a struct of its parameters and the frame look whose render draws a div of the share left of the
 * width of its holder, absolute at its bottom left, and while it runs asks the window for the next frame; a share None or the reduced
 * motion of its window draws an empty div.
 */
function rustCountdown(component) {
  const type = rustType(component.name);
  const { left, time, hold } = component.parts;
  const { height, color, opacity } = component.look;
  const field = (param) => (param.name === left ? [param.name, "Option<f32>"] : param.kind === "number" ? [param.name, "f32"]
    : param.kind === "flag" ? [param.name, "bool"] : [param.name, "Rgba"]);
  const fields = [...component.params.map(field), ["look", "FrameLook"]];
  return [
    ...rustDoc("", `${type} is ${component.summary}${countdownWords(component, "None")}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map(([name, kind]) => `    ${name}: ${kind},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(fields.map(([name, kind]) => `${name}: ${kind}`)),
    "        Self {",
    ...fields.map(([name]) => `            ${name === "look" ? rustLookValue(component.look) : name},`),
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    `        let Some(${left}) = self.${left} else {`,
    "            return div();",
    "        };",
    "        if crate::components::reduce_motion(window, cx) {",
    "            return div();",
    "        }",
    `        if !self.${hold} && self.${time} > 0. {`,
    "            window.request_animation_frame();",
    "        }",
    "        div()",
    "            .absolute()",
    "            .left_0()",
    "            .bottom_0()",
    `            .w(relative(${left}.clamp(0., 1.)))`,
    `            .h(${rustLength(height, (name) => `self.look.length(${JSON.stringify(name)})`)})`,
    `            .bg(${rustColor(component, color)})`,
    `            .opacity(declarations().number(${JSON.stringify(opacity)}))`,
    "    }",
    "}",
  ].join("\n");
}

/** The words of a stack in a comment: its forms, its share of the window and its deck (F1987-7.53). */
const stackWords = (component) => {
  const { form, center, deck, spread } = component.parts;
  return `, in the form ${form}: ${component.look.side} from the right edge and ${component.look.bottom} above the status bar, or in the form ${center}`
    + ` centered ${component.look.centerBottom} above it; at most ${component.look.width} wide and ${component.look.share} of the height of the window high,`
    + ` scrolled when taller; in the form ${deck} each item behind the front one rises by ${component.look.lift} at the scale ${component.look.scale}`
    + ` until ${spread} spreads them`;
};

/**
 * The factory of a stack on the page (F1987-7.53): it sets the class of root and marks it by its form and by its spread, which the rules
 * read; the pointer or the focus in the stack spreads it too.
 */
function pageStackFactory(component) {
  const { form, spread } = component.parts;
  const fallback = component.params.find((param) => param.name === form).default;
  const options = `{ ${form} = ${JSON.stringify(fallback)}, ${spread} = false } = {}`;
  // The caller keeps the stack it creates once, so the toasts in it keep their identity, and updates its form and spread on each draw
  // (F1987-36.03).
  return [
    `/** Creates ${component.summary}${stackWords(component)} in the document doc. */`,
    `export function ${component.name}Element(doc, ${options}) {`,
    `  return ${component.name}Update(doc.createElement("div"), { ${form}, ${spread} });`,
    "}",
    "",
    `/** Sets the class of el to the stack ${component.name}, its form ${form} and its spread ${spread}, and returns el. */`,
    `export function ${component.name}Update(el, ${options}) {`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    `  el.dataset.form = ${form};`,
    `  if (${spread}) el.dataset.spread = "";`,
    "  else delete el.dataset.spread;",
    "  return el;",
    "}",
  ].join("\n");
}

// The eight arms of corners in a rectangle, each as [left, top, width, height] of the words of its writer: two at each corner, one along
// the top or bottom edge and one along the side, from the top left corner to the bottom right one (F1987-8.25).
const CORNER_ARMS = Object.freeze([
  ["left", "top", "length", "thick"], ["left", "top", "thick", "length"],
  ["right - length", "top", "length", "thick"], ["right - thick", "top", "thick", "length"],
  ["left", "bottom - thick", "length", "thick"], ["left", "bottom - length", "thick", "length"],
  ["right - length", "bottom - thick", "length", "thick"], ["right - thick", "bottom - length", "thick", "length"],
]);
// The page places each arm by its side: the background position of the arms of CORNER_ARMS.
const CORNER_SIDES = Object.freeze(["left top", "left top", "right top", "right top", "left bottom", "left bottom", "right bottom", "right bottom"]);

/** Sets the class of root, which its caller places over a rectangle, to corners (F1987-8.25), and returns root. */
function pageCornersFactory(component) {
  return [
    "/**",
    ...commentLines(" *", `Sets the class of root to ${component.summary}, and returns root; its caller places root over the rectangle that it marks.`),
    " */",
    `export function ${component.name}Element(root) {`,
    `  root.className = ${JSON.stringify(component.targets.page.class)};`,
    "  return root;",
    "}",
  ].join("\n");
}

/**
 * The rule of corners on the page: an absolute box over the layers of the plane that takes no pointer, whose eight backgrounds of the color
 * draw the arms of CORNER_ARMS, each the length long and the thickness thick, at its corner.
 */
function pageCornersRules(component) {
  const { color, length, thick } = component.look;
  const fill = `linear-gradient(var(--${color}),var(--${color}))`;
  const size = (arm) => `${arm[2] === "length" ? `var(--${length})` : `var(--${thick})`} ${arm[3] === "length" ? `var(--${length})` : `var(--${thick})`}`;
  return `.${component.targets.page.class}{position:absolute;z-index:80;pointer-events:none;background-image:${CORNER_ARMS.map(() => fill).join(",")};`
    + `background-size:${CORNER_ARMS.map(size).join(",")};background-position:${CORNER_SIDES.join(",")};background-repeat:no-repeat}`;
}

/** The paint method of corners on the Shell of mygo (F1987-8.25): it fills the eight arms of CORNER_ARMS in rect with the painter p. */
function goCorners(component) {
  const { color, length, thick } = component.look;
  const arm = ([x, y, w, h]) => `{X: ${x}, Y: ${y}, W: ${w}, H: ${h}}`;
  return [
    ...commentLines("//", `${component.name} paints ${component.summary} around rect with p: at each corner an arm along the top or bottom edge and one along the side, ${length} long and ${thick} thick, in the color ${color}.`),
    `func (s *Shell) ${component.name}(p *ui.Painter, rect ui.Rect) {`,
    `\tlength, thick := ${goLength(length)}, ${goLength(thick)}`,
    "\tleft, top, right, bottom := rect.X, rect.Y, rect.X+rect.W, rect.Y+rect.H",
    "\tfor _, arm := range []ui.Rect{",
    ...CORNER_ARMS.map((each) => `\t\t${arm(each)},`),
    "\t} {",
    `\t\tp.Fill(arm, ${goColor(component, color)}, 0)`,
    "\t}",
    "}",
  ].join("\n");
}

/** The component of corners in gpuikit (F1987-8.25): a struct of its rectangle in the stage, whose render draws the eight arms of CORNER_ARMS. */
function rustCorners(component) {
  const type = rustType(component.name);
  const { color, length, thick } = component.look;
  return [
    ...rustDoc("", `${type} is ${component.summary}: at each corner of its rectangle an arm along the top or bottom edge and one along the side, ${length} long and ${thick} thick, in the color ${color}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    rect: Bounds<Pixels>,",
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary} around rect in the stage.`),
    "    pub fn new(rect: Bounds<Pixels>, look: FrameLook) -> Self {",
    "        Self { rect, look }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    "        let (length, thick) = (",
    `            self.look.length(${JSON.stringify(length)}),`,
    `            self.look.length(${JSON.stringify(thick)}),`,
    "        );",
    "        let (left, top) = (self.rect.origin.x, self.rect.origin.y);",
    "        let (right, bottom) = (left + self.rect.size.width, top + self.rect.size.height);",
    "        let arms = [",
    ...CORNER_ARMS.map((each) => `            (${each.join(", ")}),`),
    "        ];",
    `        let color = ${rustColor(component, color)};`,
    "        div()",
    "            .absolute()",
    "            .top_0()",
    "            .left_0()",
    "            .size_full()",
    "            .children(arms.map(|(x, y, width, height)| {",
    "                div().absolute().left(x).top(y).w(width).h(height).bg(color)",
    "            }))",
    "    }",
    "}",
  ].join("\n");
}

// ---- border (F1987-8.35) ----------------------------------------------------------------------------------------------------------------

/** Sets the class of root, the box whose edge a border draws (F1987-8.35), and returns root; its caller places root and fills it. */
function pageBorderFactory(component) {
  return [
    "/**",
    ...commentLines(" *", `Sets the class of root to ${component.summary}, and returns root; its caller places root and fills it.`),
    " */",
    `export function ${component.name}Element(root) {`,
    `  root.className = ${JSON.stringify(component.targets.page.class)};`,
    "  return root;",
    "}",
  ].join("\n");
}

/** The rules of a border on the page: the border of its box, the theme border width in its edge color with its radius, square at the seam. */
function pageBorderRules(component) {
  const selector = `.${component.targets.page.class}`;
  return [
    `${selector}{border:var(--bw) solid ${cssColor(component.look.edge)};border-radius:${BORDER_RADII[component.look.radius].page}}`,
    `:root[data-seam=line] ${selector}{border-radius:0}`,
  ].join("\n");
}

/** The method of a border on the Shell of mygo (F1987-8.35): a box at rect in c that draws only its line and takes no pointer. */
function goBorder(component) {
  const { edge, radius } = component.look;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary} along the edge of rect in c: a line of the border width in ${edge} with the radius ${radius}, none at the seam. It takes no pointer.`),
    `func (s *Shell) ${component.name}(c *ui.Context, rect ui.Rect) {`,
    `\tborder, radius := s.palette.BorderWidth, ${BORDER_RADII[radius].mygo}`,
    "\tif s.palette.Seam() {",
    "\t\tradius = 0",
    "\t}",
    "\tui.Box(c).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).BorderWidth(border, border, border, border).",
    `\t\tBorderColor(${goColor(component, edge)}).Radius(radius).PassThrough()`,
    "}",
  ].join("\n");
}

/**
 * The component of a border in gpuikit (F1987-8.35): a struct of the gap of the plane, 0 at the seam, whose render fills the box that holds
 * it with its line.
 */
function rustBorder(component) {
  const type = rustType(component.name);
  const { edge, radius } = component.look;
  return [
    ...rustDoc("", `${type} is ${component.summary}: a line of the border width in ${edge} along the edge of the box that holds it, with the radius ${radius}, none at the seam, the gap 0.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    gap: Pixels,",
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary} at the gap of the plane gap.`),
    "    pub fn new(gap: Pixels, look: FrameLook) -> Self {",
    "        Self { gap, look }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    "        let radius = match self.gap == Pixels::ZERO {",
    "            true => Pixels::ZERO,",
    `            false => ${BORDER_RADII[radius].gpuikit},`,
    "        };",
    "        div()",
    "            .absolute()",
    "            .top_0()",
    "            .left_0()",
    "            .size_full()",
    "            .border(self.look.palette.bw)",
    `            .border_color(${rustColor(component, edge)})`,
    "            .rounded(radius)",
    "    }",
    "}",
  ].join("\n");
}

// ---- seam (F1987-8.32) ---------------------------------------------------------------------------------------------------------------

/**
 * Sets the element name and the grip of root, a seam, the grab area of a divider of the plane (F1987-8.32), and returns root. The layout
 * library makes root: its class, its role separator, its axis, its focus of the keys, data-dragging while a drag holds it, and its
 * gestures, a double press that centers its boundary and a drag that moves it.
 */
function pageSeamFactory(component) {
  const { grip } = component.parts;
  return [
    "/**",
    ...commentLines(" *", `Sets the element name ${component.element} and the flag ${grip} of root, ${component.summary}, and returns root. The layout library makes root with the class ${component.targets.page.class}, the role separator, its axis and its gestures: a double press centers the boundary and a drag moves it.`),
    " */",
    `export function ${component.name}Element(root, { ${component.element}, ${grip} = false } = {}) {`,
    `  if (root.dataset.expose !== ${component.element}) root.dataset.expose = ${component.element};`,
    `  if (root.dataset.${grip} !== String(${grip})) root.dataset.${grip} = String(${grip});`,
    "  return root;",
    "}",
  ].join("\n");
}

/**
 * The rules of a seam on the page: the resize cursor of each axis and the grip at its center, thick across and long along the line, in
 * its fill and in its active color under the pointer, the focus of the keys and a drag, none while its grip flag is false. They follow the
 * sheet of the layout library, which the page prepends, so they win over it at the same weight.
 */
function pageSeamRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { thick, length, fill, active, transition } = component.look;
  return [
    `${selector}::after{content:"";position:absolute;inset:0;margin:auto;border-radius:var(--circle);background:${cssColor(fill)};transition:background var(--${transition})}`,
    `${selector}:hover::after,${selector}:focus-visible::after,${selector}[data-dragging]::after{background:${cssColor(active)}}`,
    `${selector}[data-axis=x]{cursor:col-resize}`,
    `${selector}[data-axis=x]::after{width:var(--${thick});height:var(--${length})}`,
    `${selector}[data-axis=y]{cursor:row-resize}`,
    `${selector}[data-axis=y]::after{width:var(--${length});height:var(--${thick})}`,
    `${selector}[data-${component.parts.grip}=false]::after{content:none}`,
    `@media (prefers-reduced-motion:reduce){${selector}::after{transition:none}}`,
  ].join("\n");
}

/**
 * The method of a seam on the Shell of mygo (F1987-8.32): the element of its name of the role splitter at rect, bound to the press command
 * under its item, with the resize cursor of its axis, which keeps the focus of the keys where it is under a press and takes its gestures,
 * the double press and the drag, through input. It returns its grip, centered in rect, and its color, and whether it shows the grip; the
 * plane paints the grip over the rail with planeDividerGrip.
 */
function goSeam(component) {
  const { axis, grip, held } = component.parts;
  const item = paramsOf(component, "item")[0].name;
  const { thick, length, fill, active, transition } = component.look;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary} at rect in c, the element ${component.element} of the role splitter that the press of command binds under ${item}, with the resize cursor of ${axis}; input takes its gestures, the double press and the drag. It returns its grip, ${thick} across and ${length} along the line at the center of rect, in ${colorWords(fill)} and in ${active} under the pointer, the focus of the keys or while ${held}, and ${grip}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, rect ui.Rect, ${component.element}, command, ${item}, ${axis} string, ${grip}, ${held} bool, input func(ui.InputEvent) bool) (ui.Rect, ui.Color, bool) {`,
    `\ts.binder.Control(c, ${component.element}, command, ${item})`,
    `\tcursor, across, along := ui.CursorResizeEW, ${goLength(thick)}, ${goLength(length)}`,
    `\tif ${axis} == "y" {`,
    "\t\tcursor, across, along = ui.CursorResizeNS, along, across",
    "\t}",
    "\t// The focus stays where it is under a press, as a press on a divider is a drag and not a move of the keys.",
    "\tbox := ui.Box(c).Role(ui.RoleSplitter).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).Cursor(cursor).Focusable().KeepFocus().FocusRing(false).",
    "\t\tHandleInput(input)",
    `\tcolor := ${goColor(component, fill)}`,
    `\tif box.Hovered() || box.FocusVisible() || ${held} {`,
    `\t\tcolor = ${goColor(component, active)}`,
    "\t}",
    `\tcolor = box.AnimateColor("grip", color, ui.Animation{Duration: s.metrics.${goName(transition)}})`,
    `\treturn ui.Rect{X: rect.X + (rect.W-across)/2, Y: rect.Y + (rect.H-along)/2, W: across, H: along}, color, ${grip}`,
    "}",
    "",
    `// ${component.name}Grip paints the grip that ${component.name} returned, moved by dx and dy, with p, round at its ends.`,
    `func ${component.name}Grip(p *ui.Painter, grip ui.Rect, color ui.Color, dx, dy float32) {`,
    "\tgrip.X += dx",
    "\tgrip.Y += dy",
    "\tp.Fill(grip, color, min(grip.W, grip.H)/2)",
    "}",
  ].join("\n");
}

/**
 * The component of a seam in gpuikit (F1987-8.32): the element of its name of the role separator at its rectangle in the stage, keyed by
 * its item, with the resize cursor of its axis and its grip at the center while its grip flag is set, in its fill and in its active color
 * under the pointer or while its held flag is set. It runs its gestures: the binder presses its press command, a double press runs its
 * double press command, and a drag carries its drag command as a DividerDrag, which hold starts at the point of the press along the axis;
 * the stage follows the drag and its release runs the drag command with the position of the line.
 */
function rustSeam(component) {
  const type = rustType(component.name);
  const { axis, grip, held } = component.parts;
  const item = paramsOf(component, "item")[0].name;
  const { thick, length, fill, active } = component.look;
  const element = component.element;
  const builders = GESTURES.map(([gesture, method, variant]) => ["",
    gesture === "press" ? "    /// command makes a press of the binder on the divider run command." : `    /// ${method} makes a ${gesture === "drag" ? "drag" : "double press"} of the divider run command${gesture === "drag" ? ", with the position where the drag leaves the line" : ""}.`,
    `    pub fn ${method}(mut self, command: Command) -> Self {`,
    `        self.commands = self.commands.on(Gesture::${variant}, command);`, "        self", "    }"]).flat();
  return [
    ...rustDoc("", `${type} is ${component.summary}, placed by its caller at its rectangle in the stage, the element of its name of the role separator.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    "    rect: Bounds<Pixels>,",
    `    ${element}: SharedString,`,
    `    ${item}: SharedString,`,
    `    ${axis}: SharedString,`,
    `    ${grip}: bool,`,
    `    ${held}: bool,`,
    "    commands: Gestures,",
    "    hold: Option<DividerHold>,",
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary} at rect in the stage, the element ${element} keyed by ${item} on the ${axis} axis, x or y.`),
    ...rustSignature(["binder: &Rc<Binder>", "rect: Bounds<Pixels>", `${element}: impl Into<SharedString>`, `${item}: impl Into<SharedString>`,
      `${axis}: impl Into<SharedString>`, `(${grip}, ${held}): (bool, bool)`, "look: FrameLook"]),
    "        Self {",
    "            binder: binder.clone(),",
    "            rect,",
    `            ${element}: ${element}.into(),`,
    `            ${item}: ${item}.into(),`,
    `            ${axis}: ${axis}.into(),`,
    `            ${grip},`,
    `            ${held},`,
    "            commands: Gestures::default(),",
    "            hold: None,",
    "            look,",
    "        }",
    "    }",
    ...builders,
    "",
    "    /// on_hold makes the start of a drag run hold with the drag and the point of the pointer along the axis in the stage.",
    "    pub fn on_hold(mut self, hold: DividerHold) -> Self {",
    "        self.hold = Some(hold);",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let (thick, length) = (",
    `            declarations().length(${JSON.stringify(thick)}),`,
    `            declarations().length(${JSON.stringify(length)}),`,
    "        );",
    ...rustAssignAt("        ", "let rest", rustColor(component, fill)),
    `        let active = ${rustColor(component, active)};`,
    `        let (rect, across_y) = (self.rect, self.${axis}.as_ref() == "y");`,
    "        let (across, along) = match across_y {",
    "            true => (length, thick),",
    "            false => (thick, length),",
    "        };",
    `        let group = SharedString::from(format!("{}:{}", self.${element}, self.${item}));`,
    "        let press = self",
    "            .commands",
    "            .press()",
    "            .and_then(|command| self.binder.press(command));",
    "        let double = self",
    "            .commands",
    "            .get(Gesture::DoublePress)",
    "            .and_then(|command| self.binder.press(command));",
    "        let drag = self.commands.get(Gesture::Drag).cloned().zip(self.hold);",
    "        // GPUI starts a drag only past its threshold: the area keeps where the pointer went down, from frame to frame, for the hold.",
    "        let pressed = window.use_keyed_state(",
    '            ElementId::Name(format!("{group}:pressed").into()),',
    "            cx,",
    "            |_, _| std::cell::Cell::new(Point::<Pixels>::default()),",
    "        );",
    "        let down = pressed.clone();",
    "        // The element has no accessible name of its own, as the separator of the page has none.",
    "        let area = crate::components::accessible(",
    "            div().id(ElementId::Name(group.clone())),",
    '            "separator",',
    "            SharedString::default(),",
    "        )",
    "        .group(group.clone())",
    "        .w(rect.size.width)",
    "        .h(rect.size.height)",
    "        .map(|area| match across_y {",
    "            true => area.cursor_row_resize(),",
    "            false => area.cursor_col_resize(),",
    "        })",
    "        .on_mouse_down(MouseButton::Left, move |event, window, cx| {",
    "            cx.stop_propagation();",
    "            down.read(cx).set(event.position);",
    "            if let Some(double) = double.as_ref().filter(|_| event.click_count == 2) {",
    "                double(window, cx);",
    "            }",
    "        })",
    "        .when_some(drag, |area, (command, hold)| {",
    "            // The point of the press along the axis in the stage starts the drag: the area stands at rect in the stage, and the pointer",
    "            // has moved from the press past the threshold when GPUI starts the drag at offset.",
    "            let start = match across_y {",
    "                true => rect.origin.y,",
    "                false => rect.origin.x,",
    "            };",
    "            area.on_drag(",
    "                DividerDrag { command, across_y },",
    "                move |drag, offset, window, cx| {",
    "                    let offset = offset - (window.mouse_position() - pressed.read(cx).get());",
    "                    let along = start + if across_y { offset.y } else { offset.x };",
    "                    hold(drag, f64::from(f32::from(along)), window, cx);",
    "                    // The line follows the pointer, so the pointer carries no view.",
    "                    cx.new(|_| EmptyView)",
    "                },",
    "            )",
    "        })",
    `        .when(self.${grip}, |area| {`,
    "            area.child(",
    "                div()",
    "                    .absolute()",
    "                    .left((rect.size.width - across) / 2.)",
    "                    .top((rect.size.height - along) / 2.)",
    "                    .w(across)",
    "                    .h(along)",
    "                    .rounded(across.min(along) / 2.)",
    `                    .bg(if self.${held} { active } else { rest })`,
    "                    .group_hover(group, |grip| grip.bg(active)),",
    "            )",
    "        });",
    `        let bound = Bound::new(self.binder.clone(), self.${element}.clone(), area).role("separator");`,
    "        div()",
    "            .absolute()",
    "            .left(rect.origin.x)",
    "            .top(rect.origin.y)",
    "            .child(match press {",
    "                Some(press) => bound.on_press(press),",
    "                None => bound,",
    "            })",
    "    }",
    "}",
  ].join("\n");
}

// ---- handle (F1987-8.36) --------------------------------------------------------------------------------------------------------------

/**
 * The factory of a handle on the page (F1987-8.36): a span of the role button that shows its text and its title, the element of its name,
 * marked by the class <class>--lead while its lead flag is set; and <name>Draw, which changes the text and the lead of a handle that
 * stands. Its caller binds its press, and the plane takes its double press and its drag.
 */
function pageHandleFactory(component) {
  const { text, lead, fold } = component.parts;
  // The options of the flags: the lead, and the fold when the handle has one.
  const flags = fold === undefined ? [lead] : [lead, fold];
  return [
    "/**",
    ...commentLines(" *", `Creates ${component.summary} in the document doc, showing ${text}, exposed as the element ${component.element}, a button that drops its start padding while ${lead} is set${fold === undefined ? "" : ` and both its paddings while ${fold} is set`}.`),
    " */",
    `export function ${component.name}Element(doc, { ${component.element}, ${text} = "", ${flags.map((flag) => `${flag} = false`).join(", ")} } = {}) {`,
    "  const el = doc.createElement(\"span\");",
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    "  el.setAttribute(\"role\", \"button\");",
    `  el.dataset.expose = ${component.element};`,
    `  return ${component.name}Draw(el, { ${text}, ${flags.join(", ")} });`,
    "}",
    "",
    "/**",
    ...commentLines(" *", `Shows ${text} in el, ${component.summary}, as its text and its title, and marks its ${flags.join(" and its ")}; an option that is absent keeps what el shows. It returns el.`),
    " */",
    `export function ${component.name}Draw(el, { ${text}, ${flags.join(", ")} } = {}) {`,
    `  if (${text} !== undefined && el.textContent !== ${text}) {`,
    `    el.textContent = ${text};`,
    `    el.title = ${text};`,
    "  }",
    ...flags.map((flag) => `  if (${flag} !== undefined) el.classList.toggle(${JSON.stringify(`${component.targets.page.class}--${flag}`)}, ${flag});`),
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a handle on the page: it grows over the room of its holder, cut with an ellipsis in one line of its scale and its color
 * inside its padding at each end, with the grab cursor and no selection; its lead mark drops the padding at its start.
 */
function pageHandleRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { scale, color, pad } = component.look;
  return [
    `${selector}{flex:1 1 auto;min-width:0;padding-left:var(--${pad});padding-right:var(--${pad});overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:var(--text-${scaleStep(scale)});color:${cssColor(color)};cursor:grab;user-select:none}`,
    `${selector}--${component.parts.lead}{padding-left:0}`,
    ...(component.parts.fold === undefined ? [] : [`${selector}--${component.parts.fold}{padding-left:0;padding-right:0}`]),
  ].join("\n");
}

/**
 * The method of a handle on the Shell of mygo (F1987-8.36): the button of its name that the press of command with params binds under its
 * item, which keeps the focus of the keys where it is, grows over the room of its holder and shows its text at the start in one line cut
 * with an ellipsis, with the grab cursor. double takes its double press and input its drag.
 */
function goHandle(component) {
  const { text, lead, fold } = component.parts;
  const item = paramsOf(component, "item")[0].name;
  const { scale, color, pad } = component.look;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}. It is the button ${component.element} that runs command with params under ${item}, which keeps the focus where it is, grows over the room of its holder and shows ${text} at its start, in one line of ${scale} in ${color} cut with an ellipsis, ${pad} inside each end and none at the start while ${lead} is set, with the grab cursor. double takes its double press and input its drag.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${component.element}, command, ${item} string, params any, ${text} string, ${lead} bool, ${fold === undefined ? "" : `${fold} bool, `}double func(ui.Element), input func(ui.InputEvent) bool) {`,
    `\tpad := ${goLength(pad)}`,
    "\tstart := pad",
    `\tif ${lead} {`,
    "\t\tstart = 0",
    "\t}",
    // The fold drops the padding at both ends.
    ...(fold === undefined ? [] : [`\tif ${fold} {`, "\t\tpad, start = 0, 0", "\t}"]),
    `\thandle := s.binder.Press(c, ${component.element}, command, ${item}, params).Role(ui.RoleButton).Label(${text}).Tooltip(${text}).Cursor(ui.CursorGrab).KeepFocus().`,
    "\t\tGrow(1).Shrink(1).Row().Justify(ui.Start).AlignItems(ui.Center).Padding(0, pad, 0, start)",
    "\tdouble(handle)",
    "\thandle.HandleInput(input)",
    "\thandle.Children(func() {",
    `\t\tui.Text(c, ${text}).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.text${goName(scaleStep(scale), true)}()).TextColor(${goColor(component, color)})`,
    "\t})",
    "}",
  ].join("\n");
}

/**
 * The component of a handle in gpuikit (F1987-8.36): the element of its name of the role button keyed by its item, which grows over the room
 * of its holder and shows its text cut with an ellipsis, with the grab cursor. The binder presses its press command, a double press runs its
 * double press command, and a drag carries its drag command as a HeaderDrag, which hold starts; the release completes the command with the
 * target of the drop.
 */
function rustHandle(component) {
  const type = rustType(component.name);
  const { text, lead, fold } = component.parts;
  const item = paramsOf(component, "item")[0].name;
  const { scale, color, pad } = component.look;
  const element = component.element;
  const builders = GESTURES.map(([gesture, method, variant]) => ["",
    gesture === "press" ? "    /// command makes a press of the binder on the handle run command." : `    /// ${method} makes a ${gesture === "drag" ? "drag" : "double press"} of the handle run command${gesture === "drag" ? ", with the target of the drop" : ""}.`,
    `    pub fn ${method}(mut self, command: Command) -> Self {`,
    `        self.commands = self.commands.on(Gesture::${variant}, command);`, "        self", "    }"]).flat();
  return [
    ...rustDoc("", `${type} is ${component.summary}, the element of its name of the role button.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    `    ${element}: SharedString,`,
    `    ${item}: SharedString,`,
    `    ${text}: SharedString,`,
    `    ${lead}: bool,`,
    ...(fold === undefined ? [] : [`    ${fold}: bool,`]),
    "    commands: Gestures,",
    "    hold: Option<HeaderHold>,",
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary}, the element ${element} keyed by ${item} showing ${text}, with no padding at its start while ${lead} is set.`),
    ...rustSignature(["binder: &Rc<Binder>", `${element}: impl Into<SharedString>`, `${item}: impl Into<SharedString>`,
      `${text}: impl Into<SharedString>`, `${lead}: bool`, ...(fold === undefined ? [] : [`${fold}: bool`]), "look: FrameLook"]),
    "        Self {",
    "            binder: binder.clone(),",
    `            ${element}: ${element}.into(),`,
    `            ${item}: ${item}.into(),`,
    `            ${text}: ${text}.into(),`,
    `            ${lead},`,
    ...(fold === undefined ? [] : [`            ${fold},`]),
    "            commands: Gestures::default(),",
    "            hold: None,",
    "            look,",
    "        }",
    "    }",
    ...builders,
    "",
    "    /// commands sets the commands of all gestures at once.",
    "    pub fn commands(mut self, commands: Gestures) -> Self {",
    "        self.commands = commands;",
    "        self",
    "    }",
    "",
    "    /// on_hold makes the start of a drag run hold with the drag.",
    "    pub fn on_hold(mut self, hold: HeaderHold) -> Self {",
    "        self.hold = Some(hold);",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    `        let pad = declarations().length(${JSON.stringify(pad)});`,
    "        let press = self",
    "            .commands",
    "            .press()",
    "            .and_then(|command| self.binder.press(command));",
    "        let double = self",
    "            .commands",
    "            .get(Gesture::DoublePress)",
    "            .and_then(|command| self.binder.press(command));",
    "        let drag = self.commands.get(Gesture::Drag).cloned().zip(self.hold);",
    "        let clicked = press.clone();",
    `        let id = ElementId::Name(format!("{}/{}", self.${element}, self.${item}).into());`,
    `        let handle = crate::components::accessible(div().id(id), "button", self.${text}.clone())`,
    "            .flex_grow(1.)",
    "            .flex_shrink(1.)",
    "            .min_w(px(0.))",
    ...(fold === undefined ? [`            .pl(if self.${lead} { px(0.) } else { pad })`, "            .pr(pad)"]
      : [`            .pl(if self.${lead} || self.${fold} { px(0.) } else { pad })`, `            .pr(if self.${fold} { px(0.) } else { pad })`]),
    "            .truncate()",
    `            .text_size(self.look.text(${JSON.stringify(scale)}))`,
    `            .text_color(${rustColor(component, color)})`,
    "            .cursor_grab()",
    "            .on_click(move |event, window, cx| {",
    "                // The release of a drag is no press of the handle.",
    "                if cx.has_active_drag() {",
    "                    return;",
    "                }",
    "                match (event.click_count(), double.as_ref(), clicked.as_ref()) {",
    "                    (2, Some(double), _) => double(window, cx),",
    "                    (_, _, Some(press)) => press(window, cx),",
    "                    _ => {}",
    "                }",
    "            })",
    "            .when_some(drag, |handle, (command, hold)| {",
    "                handle.on_drag(HeaderDrag { command }, move |drag, _, window, cx| {",
    "                    hold(drag, window, cx);",
    "                    // The holder stays at its place while it is dragged, and the drop preview shows where it goes, so the pointer",
    "                    // carries no view.",
    "                    cx.new(|_| EmptyView)",
    "                })",
    "            })",
    `            .child(self.${text}.clone());`,
    `        let bound = Bound::new(self.binder.clone(), self.${element}.clone(), handle)`,
    '            .role("button")',
    `            .text(self.${text});`,
    "        match press {",
    "            Some(press) => bound.on_press(press),",
    "            None => bound,",
    "        }",
    "    }",
    "}",
  ].join("\n");
}

// ---- plate (F1987-8.26) ---------------------------------------------------------------------------------------------------------------

/** The flags of a plate, in the order of its parameters. */
const plateFlags = (component) => component.params.filter((param) => param.kind === "flag").map((param) => param.name);
/** The fill of a plate while flag is set, or undefined when its modifier changes no fill. */
const plateFill = (component, flag) => (component.modifiers ?? []).find((modifier) => modifier.modifier === flag)?.look.fill;
/** A Rust identifier for a name of the spec: a raw identifier for a reserved word. */
const rustIdent = (name) => (["virtual", "type", "move", "ref", "box", "final", "override", "priv", "abstract"].includes(name) ? `r#${name}` : name);

/** Sets the class of root to a plate (F1987-8.26) and its data of each flag, and returns root; its caller places root. */
function pagePlateFactory(component) {
  const flags = plateFlags(component);
  const named = component.element !== null;
  const names = named ? [component.element, component.parts.label] : [];
  const options = flags.length + names.length === 0 ? "" : `, { ${[...names, ...flags.map((flag) => `${flag} = false`)].join(", ")} } = {}`;
  return [
    "/**",
    ...commentLines(" *", `Sets the class of root to ${component.summary}, and returns root; its caller places root over its rectangle.`
      + (named ? ` root is the element ${component.element} of the role group and the label ${component.parts.label}.` : "")
      + (component.parts.shape === undefined ? "" : ` The host repeats root over the surfaces as the shape ${component.parts.shape}.`)),
    " */",
    `export function ${component.name}Element(root${options}) {`,
    `  root.className = ${JSON.stringify(component.targets.page.class)};`,
    ...(named ? ['  root.setAttribute("role", "group");', `  root.setAttribute("aria-label", ${component.parts.label});`, `  root.dataset.expose = ${component.element};`] : []),
    ...(component.parts.shape === undefined ? [] : [`  root.dataset.shape = ${JSON.stringify(component.parts.shape)};`]),
    ...flags.map((flag) => `  root.dataset.${flag} = String(${flag});`),
    "  return root;",
    "}",
  ].join("\n");
}

/** The rules of a plate on the page: an absolute box that takes no pointer in its fill, and the fill of each flag by its data. */
function pagePlateRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { border, edge, radius, seam } = component.look;
  const box = [...(border === undefined ? [] : [`border:var(--${border}) solid ${cssColor(edge)}`]), ...(radius === undefined ? [] : [`border-radius:var(--${radius})`])];
  return [
    `${selector}{${["position:absolute", "pointer-events:none", `background:${cssColor(component.look.fill)}`, ...box].join(";")}}`,
    ...(seam === undefined ? [] : [`:root[data-seam=line] ${selector}{border-radius:0;border-width:var(--bw)}`]),
    ...plateFlags(component).filter((flag) => plateFill(component, flag) !== undefined)
      .map((flag) => `${selector}[data-${flag}=true]{background:${cssColor(plateFill(component, flag))}}`),
  ].join("\n");
}

/** The paint method of a plate on the Shell of mygo (F1987-8.26): it fills rect with the painter p in the fill of its flags. */
function goPlate(component) {
  const flags = plateFlags(component);
  const named = component.element !== null;
  const { border, edge, radius, seam } = component.look;
  const args = [...(named ? [`${component.element}, ${component.parts.label} string`] : []), ...(flags.length === 0 ? [] : [`${flags.join(", ")} bool`])]
    .map((arg) => `, ${arg}`).join("");
  const fill = [`\tfill := ${goColor(component, component.look.fill)}`,
    ...flags.filter((flag) => plateFill(component, flag) !== undefined)
      .flatMap((flag) => [`\tif ${flag} {`, `\t\tfill = ${goColor(component, plateFill(component, flag))}`, "\t}"])];
  if (!named) {
    return [
      ...commentLines("//", `${component.name} paints ${component.summary} in rect with p.`),
      `func (s *Shell) ${component.name}(p *ui.Painter, rect ui.Rect${args}) {`,
      ...fill,
      "\tp.Fill(rect, fill, 0)",
      "}",
    ].join("\n");
  }
  // A named plate is a box of the element name in the context c; at the seam its border is the border width and it has no radius.
  const width = border === undefined ? "0" : goLength(border);
  const round = radius === undefined ? "0" : "s.palette.Radius";
  return [
    ...commentLines("//", `${component.name} draws ${component.summary} at rect in c, the element ${component.element} of the role group and the label ${component.parts.label}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, rect ui.Rect${args}) {`,
    ...fill,
    border !== undefined && radius !== undefined ? `\tborder, radius := ${width}, ${round}` : `\tvar border, radius float32 = ${width}, ${round}`,
    ...(seam === undefined ? [] : ["\tif s.palette.Seam() {", "\t\tborder, radius = s.palette.BorderWidth, 0", "\t}"]),
    `\tui.Box(s.binder.Name(c, ${component.element}, "")).Role(ui.RoleGroup).Label(${component.parts.label}).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).`,
    `\t\tRadius(radius).Background(fill).Border(border, ${edge === undefined ? "ui.Transparent" : goColor(component, edge)})`,
    "}",
  ].join("\n");
}

/** The statement `target = value;` at indent as rustfmt writes it: on one line within 100 columns, else one argument of the call a line. */
function rustAssignAt(indent, target, value) {
  const line = `${indent}${target} = ${value};`;
  const call = /^([\w:.]+)\((.*)\)$/.exec(value);
  if (line.length <= 100 || call === null) return [line];
  const args = [];
  let depth = 0;
  let start = 0;
  for (let index = 0; index < call[2].length; index += 1) {
    const ch = call[2][index];
    if (ch === "(") depth += 1;
    if (ch === ")") depth -= 1;
    if (ch === "," && depth === 0) { args.push(call[2].slice(start, index).trim()); start = index + 1; }
  }
  args.push(call[2].slice(start).trim());
  return [`${indent}${target} = ${call[1]}(`, ...args.map((arg) => `${indent}    ${arg},`), `${indent});`];
}

/** The component of a plate in gpuikit (F1987-8.26): a struct of its rectangle in the stage and its flags, whose render fills it. */
function rustPlate(component) {
  if (component.element !== null) return rustNamedPlate(component);
  const type = rustType(component.name);
  const flags = plateFlags(component);
  const fields = flags.map(rustIdent);
  const args = ["rect: Bounds<Pixels>", ...fields.map((field) => `${field}: bool`), "look: FrameLook"];
  const filled = flags.filter((flag) => plateFill(component, flag) !== undefined);
  return [
    ...rustDoc("", `${type} is ${component.summary}, placed by its caller at its rectangle in the stage.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    rect: Bounds<Pixels>,",
    ...fields.map((field) => `    ${field}: bool,`),
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary} at rect in the stage.`),
    ...rustSignature(args),
    // rustfmt keeps a struct literal of at most 18 columns on one line, and else writes a field a line.
    ...(["rect", ...fields, "look"].join(", ").length <= 18 ? [`        Self { ${["rect", ...fields, "look"].join(", ")} }`]
      : ["        Self {", ...["rect", ...fields, "look"].map((field) => `            ${field},`), "        }"]),
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    `        let ${filled.length === 0 ? "" : "mut "}fill = ${rustColor(component, component.look.fill)};`,
    ...filled.flatMap((flag) => [
      `        if self.${rustIdent(flag)} {`,
      ...rustAssignAt("            ", "fill", rustColor(component, plateFill(component, flag))),
      "        }",
    ]),
    "        div()",
    "            .absolute()",
    "            .left(self.rect.origin.x)",
    "            .top(self.rect.origin.y)",
    "            .w(self.rect.size.width)",
    "            .h(self.rect.size.height)",
    "            .bg(fill)",
    "    }",
    "}",
  ].join("\n");
}

/**
 * The component of a named plate in gpuikit (F1987-8.29): the element of its name of the role group at its rectangle in the stage, filled
 * and bordered by its look, and at the seam, which its caller tells, the border width and no radius. A plate of a shape records its box,
 * border included, as that shape of the surface slots in its prepaint, so the host repeats it over the surfaces; it paints nothing more.
 */
function rustNamedPlate(component) {
  const type = rustType(component.name);
  const flags = plateFlags(component);
  const fields = flags.map(rustIdent);
  const { border, edge, radius, seam, fill } = component.look;
  const shape = component.parts.shape;
  const { element, label } = { element: component.element, label: component.parts.label };
  const args = ["binder: &Rc<Binder>", ...(shape === undefined ? [] : ["surfaces: &Rc<SurfaceSlots>"]), "rect: Bounds<Pixels>",
    `${element}: impl Into<SharedString>`, `${label}: impl Into<SharedString>`, ...fields.map((field) => `${field}: bool`),
    ...(seam === undefined ? [] : ["seam: bool"]), "look: FrameLook"];
  const struct = ["binder: Rc<Binder>", ...(shape === undefined ? [] : ["surfaces: Rc<SurfaceSlots>"]), "rect: Bounds<Pixels>",
    `${element}: SharedString`, `${label}: SharedString`, ...fields.map((field) => `${field}: bool`), ...(seam === undefined ? [] : ["seam: bool"]), "look: FrameLook"];
  const inits = ["binder: binder.clone()", ...(shape === undefined ? [] : ["surfaces: surfaces.clone()"]), "rect", `${element}: ${element}.into()`,
    `${label}: ${label}.into()`, ...fields, ...(seam === undefined ? [] : ["seam"]), "look"];
  const filled = flags.filter((flag) => plateFill(component, flag) !== undefined);
  const width = border === undefined ? "Pixels::ZERO" : `declarations().length(${JSON.stringify(border)})`;
  const round = radius === undefined ? "Pixels::ZERO" : "self.look.palette.r";
  const line = edge === undefined ? "crate::components::transparent()" : rustColor(component, edge);
  const sized = ["            .w(self.rect.size.width)", "            .h(self.rect.size.height)"];
  return [
    ...rustDoc("", `${type} is ${component.summary}, placed by its caller at its rectangle in the stage, the element of its name of the role group.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...struct.map((field) => `    ${field},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary} at rect in the stage.`),
    ...rustSignature(args),
    "        Self {",
    ...inits.map((field) => `            ${field},`),
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    ...rustAssignAt("        ", `let ${filled.length === 0 ? "" : "mut "}fill`, rustColor(component, fill)),
    ...filled.flatMap((flag) => [
      `        if self.${rustIdent(flag)} {`,
      ...rustAssignAt("            ", "fill", rustColor(component, plateFill(component, flag))),
      "        }",
    ]),
    ...(seam === undefined ? [`        let (border, radius) = (${width}, ${round});`]
      : ["        let (border, radius) = match self.seam {", "            true => (self.look.palette.bw, Pixels::ZERO),", `            false => (${width}, ${round}),`, "        };"]),
    `        let line = ${line};`,
    ...(shape === undefined ? [] : ["        let surfaces = self.surfaces.clone();"]),
    "        div()",
    "            .absolute()",
    "            .left(self.rect.origin.x)",
    "            .top(self.rect.origin.y)",
    "            .w(self.rect.size.width)",
    "            .h(self.rect.size.height)",
    "            .child(",
    "                Bound::new(",
    "                    self.binder.clone(),",
    `                    self.${element}.clone(),`,
    "                    crate::components::accessible(",
    `                        div().id(ElementId::Name(self.${element}.clone())),`,
    '                        "group",',
    `                        self.${label}.clone(),`,
    "                    )",
    ...sized.map((each) => `        ${each}`),
    "                    .bg(fill)",
    "                    .border(border)",
    "                    .border_color(line)",
    "                    .rounded(radius),",
    "                )",
    '                .role("group"),',
    "            )",
    ...(shape === undefined ? [] : [
      "            // The canvas fills the box of the plate, border included, and records it in its prepaint as the native view element records",
      "            // its slot; it paints nothing.",
      "            .child(",
      "                gpui_kit::canvas(",
      "                    move |bounds, window, _| {",
      "                        surfaces.record_shape(crate::surfaces::Shape {",
      `                            id: ${JSON.stringify(shape)}.into(),`,
      "                            bounds,",
      "                            scale: window.scale_factor(),",
      "                            radius,",
      "                            line_width: border,",
      "                            fill: crate::components_plane::srgb(fill),",
      "                            line: crate::components_plane::srgb(line),",
      "                        });",
      "                    },",
      "                    |_, (), _, _| {},",
      "                )",
      "                .absolute()",
      "                .left_0()",
      "                .top_0()",
      "                .size_full(),",
      "            )",
    ]),
    "    }",
    "}",
  ].join("\n");
}

/**
 * The rules of a stack on the page: a reversed column fixed above the status bar (absolute in a native modal dialog), the first child the
 * lowest, at most its share of the height of the window high and scrolled when taller, wider by the bleed on each side and padded by it so
 * the box that scrolls does not clip the shadows of its items; it passes the pointer through outside its items, and its items of the class
 * stretch fill its width. The centered form lies at the center; the deck lifts and scales each item behind the first one until the pointer,
 * the focus or data-spread spreads them.
 */
function pageStackRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { center, deck } = component.parts;
  const v = (key) => `var(--${component.look[key]})`;
  const bleed = v("bleed");
  return [
    `${selector}{position:fixed;bottom:calc(var(--statusbar-h) + ${v("bottom")} - ${bleed});right:calc(${v("side")} - ${bleed});z-index:190;box-sizing:border-box;display:flex;flex-direction:column-reverse;align-items:flex-end;gap:${v("gap")};width:calc(${v("width")} + ${bleed} + ${bleed});max-width:calc(var(--fill) - ${v("side")} - ${v("side")} + ${bleed} + ${bleed});max-height:calc(var(--viewport-h) * ${v("share")} + ${bleed} + ${bleed});padding:${bleed};overflow-y:auto;pointer-events:none}`,
    `${selector}[data-form="${center}"]{bottom:calc(var(--statusbar-h) + ${v("centerBottom")} - ${bleed});right:auto;left:var(--center);transform:translateX(calc(0% - var(--center)));align-items:center}`,
    `${selector} > *{flex:none;pointer-events:auto}`,
    ...(component.targets.page.stretch === undefined ? [] : [`${selector} > .${component.targets.page.stretch}{align-self:stretch}`]),
    `${selector}[data-form="${deck}"] > :first-child{z-index:1}`,
    `${selector}[data-form="${deck}"] > :not(:first-child){margin-bottom:${v("lift")};transform:scale(${v("scale")})}`,
    `${selector}[data-form="${deck}"]:is(:hover,:focus-within,[data-spread]) > :not(:first-child){margin-bottom:${v("gap")};transform:none}`,
    `[data-native-modal="dialog"] > ${selector}{position:absolute}`,
  ].join("\n");
}

/**
 * The draw methods of a stack on the Shell of mygo (F1987-7.53): the stack is an absolute column of the height content of its items, which
 * mygo measures, at most its share of the height of the window, a scroll when its items are taller, that passes the pointer through; the
 * method <name>Behind lifts and scales one item behind the front one of the deck, or spreads it while spread is set. A box of mygo that
 * does not scroll does not clip, so the stack takes no bleed.
 */
function goStack(component) {
  const { form, center, spread, children } = component.parts;
  const { width, side, bottom, centerBottom, gap, lift, scale, share } = component.look;
  // A chrome metric that is a length is declared with its unit, px, which ChromeNumber strips (34px reads as 34).
  const number = (key) => `float32(s.options.Declared.ChromeNumber(${JSON.stringify(key)}, ${JSON.stringify(String(CHROME_METRICS[key] ?? "").endsWith("px") ? "px" : "")}))`;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}${stackWords(component)}; content is the height of its items, scroll keeps the offset of the stack that scrolls, which starts at the end, the newest item, and follows it while the person has not scrolled away (F1987-7.54), and ${children} draws them from the top, the newest last.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${form} string, content float32, scroll *ui.ScrollState, ${children} func()) {`,
    "\twidth, height := c.Size()",
    `\twide := min(${goLength(width)}, width-2*${goLength(side)})`,
    `\tbottom := s.statusBarHeight() + ${goLength(bottom)}`,
    `\tleft := width - ${goLength(side)} - wide`,
    "\talign := ui.End",
    `\tif ${form} == ${JSON.stringify(center)} {`,
    `\t\tbottom = s.statusBarHeight() + ${goLength(centerBottom)}`,
    "\t\tleft = (width - wide) / 2",
    "\t\talign = ui.Center",
    "\t}",
    `\tvisible := min(content, height*${number(share)})`,
    "\tvar stack ui.Element",
    "\tif content > visible {",
    "\t\tif scroll.Y >= scroll.MaxY {",
    "\t\t\tscroll.Y = content",
    "\t\t}",
    "\t\tstack = ui.Scroll(c).TrackScroll(scroll)",
    "\t} else {",
    "\t\tstack = ui.Box(c)",
    "\t}",
    `\tstack.Absolute().Top(height-bottom-visible).Left(left).Size(wide, visible).PassThrough().Column().AlignItems(align).Gap(${goLength(gap)}).Children(${children})`,
    "}",
    "",
    ...commentLines("//", `${component.name}Behind lifts item, an item behind the front one of the deck, by ${lift} at the scale ${scale}, or spreads it ${gap} apart while ${spread} is set.`),
    `func (s *Shell) ${component.name}Behind(item ui.Element, ${spread} bool) {`,
    `\tif ${spread} {`,
    `\t\titem.Margin(0, 0, ${goLength(gap)}, 0)`,
    "\t\treturn",
    "\t}",
    `\tscale := ${number(scale)}`,
    `\titem.Margin(0, 0, ${goLength(lift)}, 0).Scale(scale, scale)`,
    "}",
  ].join("\n");
}

/**
 * The component of a stack in gpuikit (F1987-7.53): a struct of its form, its spread, the width of the window, the top of its status bar,
 * the height of the window and its items, whose render draws an absolute column that scrolls, at most its share of the height of the
 * window high, widened and padded by the bleed so the scroll does not clip the shadows of its items, that starts at its end, the newest
 * item, and follows it while the person has not scrolled away (F1987-7.54). In the deck form each item behind the last, the front one,
 * rises by the lift, or spreads by the gap, centered in the width of the stack; gpui gives no element a transform, so the caller draws such
 * an item by the look of behind, whose frame factor is times the scale.
 */
function rustStackComponent(component) {
  const type = rustType(component.name);
  const { form, center, deck, spread } = component.parts;
  const look = component.look;
  const length = (key) => `self.look.length(${JSON.stringify(look[key])})`;
  return [
    ...rustDoc("", `${type} is ${component.summary}${stackWords(component)}. Its items are its children from the top, the newest last; scroll keeps its offset, which starts at the newest item.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    `    ${form}: SharedString,`,
    `    ${spread}: bool,`,
    "    width: Pixels,",
    "    bottom: Pixels,",
    "    height: Pixels,",
    "    items: Vec<AnyElement>,",
    "    scroll: ScrollHandle,",
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    ...rustDoc("    ", `new returns ${component.summary}, in the form ${form}, in a window width wide and height high whose status bar starts at bottom, scrolled by scroll.`),
    ...rustSignature([`${form}: impl Into<SharedString>`, `${spread}: bool`, "width: Pixels", "bottom: Pixels", "height: Pixels", "scroll: ScrollHandle", "look: FrameLook"]),
    "        Self {",
    `            ${form}: ${form}.into(),`,
    `            ${spread},`,
    "            width,",
    "            bottom,",
    "            height,",
    "            items: Vec::new(),",
    "            scroll,",
    `            ${rustLookValue(look)},`,
    "        }",
    "    }",
    "",
    ...rustDoc("    ", `behind returns look scaled by ${look.scale} for an item behind the front one of the deck, its lengths, paddings, texts and radii by the frame factor, as gpui gives no element a transform, or look while ${spread} spreads the deck.`),
    `    pub fn behind(look: FrameLook, ${spread}: bool) -> FrameLook {`,
    `        let scale = match ${spread} {`,
    "            true => 1.,",
    `            false => declarations().number(${JSON.stringify(look.scale)}),`,
    "        };",
    "        FrameLook {",
    "            frame: look.frame * scale,",
    "            ..look",
    "        }",
    "    }",
    "",
    "    /// part adds item as its next item, below the items before it.",
    "    pub fn part(mut self, item: impl IntoElement) -> Self {",
    "        self.items.push(item.into_any_element());",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    `        let center = self.${form}.as_ref() == ${JSON.stringify(center)};`,
    `        let deck = self.${form}.as_ref() == ${JSON.stringify(deck)};`,
    `        let bleed = ${length("bleed")};`,
    `        let side = ${length("side")};`,
    `        let wide = ${length("width")}.min(self.width - side * 2.);`,
    `        let centered = ${length("centerBottom")};`,
    `        let above = ${length("bottom")};`,
    "        let (left, above) = match center {",
    "            true => ((self.width - wide) / 2., centered),",
    "            false => (self.width - side - wide, above),",
    "        };",
    `        let rise = match self.${spread} {`,
    `            true => ${length("gap")},`,
    `            false => ${length("lift")},`,
    "        };",
    "        let count = self.items.len();",
    "        let mut items = Vec::with_capacity(count);",
    "        for (at, item) in self.items.into_iter().enumerate() {",
    "            items.push(match deck && at + 1 < count {",
    "                true => div()",
    "                    .flex_none()",
    "                    .mb(rise)",
    "                    .w_full()",
    "                    .flex()",
    "                    .justify_center()",
    "                    .child(item)",
    "                    .into_any_element(),",
    "                false => item,",
    "            });",
    "        }",
    "        if self.scroll.offset().y <= -self.scroll.max_offset().y {",
    "            self.scroll.scroll_to_bottom();",
    "        }",
    "        let stack = div()",
    `            .id(${JSON.stringify(component.targets.page.class)})`,
    "            .track_scroll(&self.scroll)",
    "            .absolute()",
    "            .left(left - bleed)",
    "            .bottom(self.height - self.bottom + above - bleed)",
    "            .w(wide + bleed * 2.)",
    `            .max_h(self.height * declarations().number(${JSON.stringify(look.share)}) + bleed * 2.)`,
    "            .p(bleed)",
    "            .overflow_y_scroll()",
    "            .flex()",
    "            .flex_col()",
    `            .gap(${length("gap")});`,
    "        match center {",
    "            true => stack.items_center(),",
    "            false => stack.items_end(),",
    "        }",
    "        .children(items)",
    "    }",
    "}",
  ].join("\n");
}

/** The factory of a space on the page: an empty span of its class. */
/**
 * The factory of an icon part on the page (F1987-7.87): a span of its class that holds the markup of its declared icon, hidden from the
 * accessibility tree as a mark of the design. The caller passes the markup, as designIcon of icons.js draws it on the page and iconOf of the
 * element draws it in a plugin, since the shapes of a plugin import nothing.
 */
function pageIconPartFactory(component) {
  const { icon, stroke } = component.look;
  const choice = component.parts.icon;
  // The icon of a table is the icon of the value of its choice; the caller passes iconOf, which draws a declared icon at a stroke, and the
  // value marks the span for the rules of its modifiers (F1987-12.18).
  if (choice !== undefined) {
    return [
      `/** The declared icon of each value of ${choice} of ${component.name}, the table of the spec. */`,
      `const ${component.name}Icons = Object.freeze(${JSON.stringify(component.parts.icons)});`,
      "",
      `/** Creates ${component.summary} in the document doc: the icon of ${choice} of the table ${component.name}Icons, which iconOf draws at the stroke ${stroke}. */`,
      `export function ${component.name}Element(doc, { ${choice}, iconOf }) {`,
      `  const el = doc.createElement("span");`,
      `  el.className = ${JSON.stringify(component.targets.page.class)};`,
      `  el.setAttribute("aria-hidden", "true");`,
      `  el.dataset.${choice} = ${choice};`,
      `  const icon = ${component.name}Icons[${choice}];`,
      `  el.innerHTML = iconOf(icon, ${JSON.stringify(stroke)});`,
      "  return el;",
      "}",
    ].join("\n");
  }
  return [
    `/** Creates ${component.summary} in the document doc: icon is the markup of the declared icon ${icon} at the stroke ${stroke}. */`,
    `export function ${component.name}Element(doc, { icon }) {`,
    `  const el = doc.createElement("span");`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    `  el.setAttribute("aria-hidden", "true");`,
    "  el.innerHTML = icon;",
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of the turn of an icon part (F1987-12.19): the svg of the value of the turn turns once in its period, and stands still under
 * the reduced-motion media rule unless the root sets data-reduce-motion, and while the root sets data-reduce-motion="true".
 */
function pageIconTurnRules(component) {
  const turn = component.parts.turn;
  if (turn === undefined) return [];
  const page = component.targets.page.class;
  const turns = `.${page}[data-${component.parts.icon}=${JSON.stringify(turn.value)}] > svg`;
  return [`@keyframes ${page}-turn{to{transform:rotate(360deg)}}`, `${turns}{animation:${page}-turn var(--${turn.period}) linear infinite}`,
    `@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) ${turns}{animation:none}}`,
    `:root[data-reduce-motion="true"] ${turns}{animation:none}`];
}

/** The rules of an icon part on the page: a box of its size that keeps its size in a row, in its color, and its svg filling the box. */
function pageIconPartRules(component) {
  const selector = `.${component.targets.page.class}`;
  const { size, color } = component.look;
  // inline-flex keeps an icon in the line of a text that follows it, as the mark before the title of a toast; in a row it is a flex item.
  return [`${selector}{display:inline-flex;flex:none;width:${pageLength(size)};height:${pageLength(size)};color:${cssColor(color)}}`,
    `${selector} > svg{width:var(--fill);height:var(--fill)}`,
    // A modifier of the choice of a table colors the icon of its value (F1987-12.18).
    ...overLooks(component).map((each) => `${selector}${each.page}{${pageOver(component, each.look)}}`),
    ...pageIconTurnRules(component)].join("\n");
}

function pageSpaceFactory(component) {
  return [
    `/** Creates ${component.summary} in the document doc. */`,
    `export function ${component.name}Element(doc) {`,
    `  const el = doc.createElement("span");`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The options of the page factory of a text or a button, one object after doc: its element name, its texts, its flags, its choices and
 * its depth in the order of the spec, so a new parameter moves no other one.
 */
const pageOptions = (component) => component.params.filter((param) => param.held !== true && (["element", "text", "icon", "flag", "choice", "tone", "depth", "number", "svg"].includes(param.kind)
  || (param.kind === "item" && (namedChildren(component) || component.parts?.kind === "button"))
  // A children parameter of a slot child is an option; a badge is one of its own (F1987-7.38).
  || (param.kind === "children" && (childrenOf(component) ?? []).some((child) => child.kind === "slot" && child.children === param.name))));

/** Whether a button of children has a child of an element name of its own, which the item of the button binds apart (F1987-6.35). */
const namedChildren = (component) => (childrenOf(component) ?? []).some((child) => child.name !== undefined);

/**
 * The factory of a text or a button on the page: doc and one object of its options (pageOptions), all of which may be absent; or, for
 * kit, the factory of the kit shape (pageKitFactory), whose options hold no element name.
 */
function pageTextFactory(component, kit = false) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const arg = (param) => {
    // The item of a button is its key, empty when the caller names none.
    if (param.kind === "item") return `${param.name} = ""`;
    // A text without its tone keeps the default fill of its box, the default token of the tone.
    if (param.kind === "tone") return `${param.name} = null`;
    if (param.kind === "depth") return `${param.name} = 0`;
    // The parts of a slot child are none by default.
    if (param.kind === "children") return `${param.name} = []`;
    // A markup icon is the markup of its icon, so its default name is not a parameter default in the page (F1987-8.100).
    if (param.default !== undefined && param.markup !== true) return `${param.name} = ${JSON.stringify(param.default)}`;
    if (param.optional) return `${param.name} = null`;
    if (param.kind === "flag") return `${param.name} = false`;
    return param.name;
  };
  const tag = component.parts.kind === "button" ? "button" : component.role === "heading" ? `h${component.level}`
    : component.role === "paragraph" ? "p" : (component.targets.page.tag ?? "span");
  // A text of no element name is exposed as no element.
  const exposed = element === undefined ? "" : `, exposed ${element.optional ? `when ${element.name} is a string` : `as the element ${element.name}`}`;
  const options = component.params.filter((param) => ["text", "flag", "choice"].includes(param.kind));
  const lines = kit ? [
    ...(component.title === undefined ? [] : [...pageTitleFunction(component), ""]),
    `/** Creates ${component.summary} in the document doc, showing ${text.name}; the kit binds its element name and its command. */`,
    `export function ${component.targets.page.kit}(doc, { ${options.map(arg).join(", ")} }) {`,
  ] : [
    ...(component.title === undefined ? [] : [...pageTitleFunction(component), ""]),
    `/** Creates ${component.summary} in the document doc, showing ${text.name}${toneWords(component)}${exposed}. */`,
    `export function ${component.name}Element(doc, { ${pageOptions(component).map(arg).join(", ")} } = {}) {`,
  ];
  lines.push(
    `  const el = doc.createElement(${JSON.stringify(tag)});`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
  );
  if (tag === "button") lines.push(`  el.type = "button";`);
  // A followed text shows its end once the caller has placed it, while its flag is set.
  if (component.follow !== undefined) lines.push("  // silent: a DOM without scrollIntoView only skips the scroll to the tail.", `  if (${component.follow}) queueMicrotask(() => el.scrollIntoView?.({ block: "end" }));`);
  if (component.role === "radio" || component.role === "tab") lines.push(`  el.setAttribute("role", ${JSON.stringify(component.role)});`);
  lines.push(...pageMarks(component));
  // The tone of a box is its data attribute, which a rule of each value of the tone fills (F1987-6.23).
  const tone = toneOf(component);
  if (tone !== undefined) lines.push(`  if (${tone.name} !== null) el.dataset.${tone.name} = ${tone.name};`);
  // The rule of the part reads the levels of the depth from --depth of the element.
  for (const param of paramsOf(component, "depth")) lines.push(`  el.style.setProperty("--depth", String(${param.name}));`);
  if (element !== undefined && !kit) {
    lines.push(element.optional ? `  if (${element.name} !== null) el.dataset.expose = ${element.name};` : `  el.dataset.expose = ${element.name};`);
  }
  // The item of a button of named children is its key, which the layer reads back. A button part keys itself only by an item that is not
  // empty, as mygo and gpuikit expose an empty item as no key, so a button called without its item has no data-key.
  if (namedChildren(component) && !kit) for (const param of paramsOf(component, "item")) lines.push(`  el.dataset.key = ${param.name};`);
  else if (component.parts?.kind === "button" && !kit) for (const param of paramsOf(component, "item")) lines.push(`  if (${param.name} !== "") el.dataset.key = ${param.name};`);
  // A text into href is the address of the anchor, and a text into title the title of the element.
  // An optional text sets its place only while it is given; the label is the accessible name of the element, aria-label.
  for (const place of INTOS) {
    const param = intoOf(component, place);
    if (param === undefined) continue;
    const set = place === "label" ? `el.setAttribute("aria-label", ${param.name});` : `el.${place} = ${param.name};`;
    lines.push(param.optional ? `  if (${param.name} !== null) ${set}` : `  ${set}`);
  }
  // A title of the component is the result of its title function, which follows the flag of a state of its own title.
  const title = titleOf(component);
  if (title !== undefined) lines.push(`  el.title = ${component.name}Title(${[...title.texts, ...(title.flag === undefined ? [] : [title.flag])].join(", ")});`);
  if (component.look.wrap === "elide-start" || (component.modifiers ?? []).some((each) => each.look.wrap === "elide-start")) {
    // A text cut at its start, by its look or by a modifier (F1987-9.25), runs left to right in a run of its own inside the box that runs right to left, so the box cuts the start
    // of the text and keeps its order; the whole text is the title (F1987-6.7).
    lines.push(`  el.title = ${text.name};`, `  const run = doc.createElement("bdi");`, `  run.dir = "ltr";`, `  run.textContent = ${text.name};`, "  el.append(run);");
  } else if (childrenOf(component) !== undefined) {
    // A button of children holds a span of the class <class>__<text> for each text child, in the order of the spec; an icon child is the
    // declared icon at its named stroke, which designIcon of icons.js draws into the button in its place.
    // An svg child is an svg of the view box of its box, 0 0 16 16 when it names none, that holds the elements of its parameter; a named
    // child carries its element name.
    lines.push(...pageChildNodes(component, childrenOf(component), "el", false, kit));
    if (textAsFlag(component) !== undefined) lines.push(`  if (${textAsFlag(component)}) {`, `    el.setAttribute("aria-label", ${component.parts.text});`, `    el.title = ${component.parts.text};`, "  }");
  } else if (component.look.breaks === "keep") {
    // A text that keeps its breaks is one paragraph, which holds no blank line: each line without the space at its ends and with one
    // space between words, and no empty line (F1987-7.29).
    lines.push(`  el.textContent = ${text.name}.split("\\n").map((line) => line.replace(/\\s+/g, " ").trim()).filter((line) => line !== "").join("\\n");`);
  } else if (component.look.breaks === "path") {
    // A text of a path breaks after each space, hyphen, slash and backslash, a wbr after each of them (F1987-8.18).
    lines.push(`  el.replaceChildren(...${text.name}.split(/(?<=[ \\-/\\\\])/).flatMap((part, index) => (index === 0 ? [part] : [doc.createElement("wbr"), part])));`);
  } else lines.push(`  el.textContent = ${text.name};`);
  // A fill of a hue is the hue of the hash of its text parameter, which folds the first UTF-16 code unit of each code point with the
  // multiplier 31 modulo 360, as the design (pIcon) reads a string (F1987-34.05).
  const hue = typeof component.look.fill === "object" ? component.look.fill.hue : undefined;
  if (hue !== undefined) {
    lines.push("  let hue = 0;", `  for (const ch of ${hue}) hue = (hue * 31 + ch.charCodeAt(0)) % 360;`, '  el.style.setProperty("--hue", String(hue));');
  }
  lines.push("  return el;", "}");
  return lines.join("\n");
}

/**
 * The statements that create the nodes of a list of nested parts in the document doc and add them to the holder, in the order of the spec
 * (F1987-18.00): a text child is a span of the class <class>__<text>, an icon child the declared icon at its named stroke, which
 * designIcon of icons.js draws into the holder in its place, an svg child an svg of the view box of its box, 0 0 16 16 when it names none,
 * that holds the elements of its parameter, and a nested row a div of the class <class>__<key> that holds its own list. A slot child of a
 * button is a span of the class <class>__<children> that holds the parts of its children parameter; a slot of a row is no box, so the
 * parts of its children parameter are items of the row itself. A named child carries its element name.
 */
function pageChildNodes(component, list, holder, row, kit = false) {
  const lines = [];
  const icons = list.some((child) => child.kind === "icon");
  const node = (child) => (child.kind === "slot" && row ? `...${child.children}` : `${child.kind === "row" ? child.key : child.svg ?? child.text ?? child.children}El`);
  for (const child of list) {
    if (child.kind === "icon") {
      // A page file that imports nothing takes the markup of the icon from its caller, as the icon part does; the other files draw the
      // declared icon with designIcon of icons.js (F1987-7.113).
      // An icon parameter of markup is the markup itself, which the caller gives.
      const markup = FAMILIES[component.family]?.page === "packages/workbench/components-form.js" || component.params.find((param) => param.name === child.icon)?.markup === true ? child.icon : `designIcon(${child.icon}, ${JSON.stringify(child.look.stroke)})`;
      lines.push(`  ${optionalIcon(component, child) ? `if (${child.icon}) ` : ""}${holder}.insertAdjacentHTML("beforeend", ${markup});`);
      continue;
    }
    if (child.kind === "slot" && row) {
      if (icons) lines.push(`  ${holder}.append(${node(child)});`);
      continue;
    }
    if (child.kind === "slot") {
      lines.push(`  const ${node(child)} = doc.createElement("span");`, `  ${node(child)}.className = ${JSON.stringify(childClass(component, child))};`);
      // The lead of a slot is a span of the class <class>__<text> before its parts, which the rules hide while it is empty or while
      // its flag state is set.
      const { lead } = child;
      if (lead !== undefined) {
        lines.push(`  const ${lead.text}El = doc.createElement("span");`, `  ${lead.text}El.className = ${JSON.stringify(childClass(component, lead))};`,
          `  ${lead.text}El.textContent = ${lead.text};`);
      }
      lines.push(`  ${node(child)}.append(${lead === undefined ? "" : `${lead.text}El, `}...${child.children});`);
      if (icons) lines.push(`  ${holder}.append(${node(child)});`);
      continue;
    }
    if (child.kind === "row") {
      // A nested row states its role and its accessible name, its label, as a named row of the page does.
      lines.push(`  const ${node(child)} = doc.createElement("div");`, `  ${node(child)}.className = ${JSON.stringify(childClass(component, child))};`);
      if (child.name !== undefined) lines.push(`  ${node(child)}.dataset.expose = ${JSON.stringify(child.name)};`);
      if (child.role !== undefined) lines.push(`  ${node(child)}.setAttribute("role", ${JSON.stringify(child.role)});`);
      if (child.label !== undefined) lines.push(`  ${node(child)}.setAttribute("aria-label", ${child.label});`);
      lines.push(...pageChildNodes(component, child.children, node(child), true, kit));
      if (icons) lines.push(`  ${holder}.append(${node(child)});`);
      continue;
    }
    if (child.kind === "svg") {
      lines.push(`  const ${node(child)} = doc.createElementNS("http://www.w3.org/2000/svg", "svg");`,
        `  ${node(child)}.setAttribute("viewBox", ${child.box ?? '"0 0 16 16"'});`, `  ${node(child)}.setAttribute("aria-hidden", "true");`);
    } else lines.push(`  const ${node(child)} = doc.createElement("span");`, `  ${node(child)}.className = ${JSON.stringify(childClass(component, child))};`);
    if (child.name !== undefined) lines.push(`  ${node(child)}.dataset.expose = ${JSON.stringify(child.name)};`);
    // A named part of an item is keyed by the item, as mygo keys it Exposed{Name, Item} and gpuikit records it in its Bound (F2117).
    if (child.name !== undefined && !kit) for (const param of paramsOf(component, "item")) lines.push(`  ${node(child)}.dataset.key = ${param.name};`);
    lines.push(child.kind === "svg" ? `  ${node(child)}.innerHTML = ${child.svg};` : `  ${node(child)}.textContent = ${child.text};`);
    if (icons) lines.push(textAsFlag(component) !== undefined && child.kind === "text" ? `  if (!${textAsFlag(component)}) ${holder}.append(${node(child)});` : `  ${holder}.append(${node(child)});`);
  }
  if (!icons) lines.push(`  ${holder}.append(${list.map(node).join(", ")});`);
  return lines;
}

/** Whether look is the look of a text button of no box and no children that names its own height (F1987-27.54). */
const textButtonHeight = (component, look) => look.height === component.look?.height && component.parts?.kind === "button" && childrenOf(component) === undefined
  && !isBox(look) && typeof look.height === "string";

/**
 * The CSS declarations of a look on the page. A color parameter draws its default token, or the color of the bar when it has none. The
 * font mono is --font-mono, the stack of mono-system; a scale is the text size --text-<scale>; a text that wraps needs no declaration.
 */
function pageDeclarations(component, look) {
  const out = [];
  if (look.font !== undefined) out.push(`font-family:var(--${look.font})`);
  if (look.mono === true) out.push("font-family:var(--font-mono)");
  if (look.size !== undefined) out.push(`font-size:${pageLength(look.size)}`);
  if (look.scale !== undefined) out.push(`font-size:${pageScale(look.scale)}`);
  if (look.weight !== undefined) out.push(`font-weight:${pageWeight(look.weight)}`);
  if (look.line !== undefined) out.push(`line-height:var(--${look.line})`);
  if (look.tracking !== undefined) out.push(`letter-spacing:var(--${look.tracking})`);
  if (look.grow === 1) out.push("flex:1");
  if (look.wrap === "none") out.push("flex:none", "white-space:nowrap");
  if (look.wrap === "anywhere") out.push("overflow-wrap:anywhere");
  // The text layout of mygo and gpuikit breaks a line at each newline; the page keeps the newlines and still wraps (F1987-7.26).
  if (look.breaks === "keep") out.push("white-space:pre-line");
  if (look.wrap === "pre") out.push("white-space:pre-wrap", "overflow-wrap:anywhere");
  if (look.selectable === true) out.push("user-select:text");
  if (look.underline === true) out.push("text-decoration:underline");
  if (ELIDES.includes(look.wrap)) out.push("min-width:0", "overflow:hidden", "text-overflow:ellipsis", "white-space:nowrap");
  if (look.wrap === "elide-start") out.push("direction:rtl", "text-align:left");
  if (look.align === "center" && look.fill === undefined) out.push("text-align:center");
  // The height of a text button of no box: a button centers its label across its height (F1987-27.54).
  if (textButtonHeight(component, look)) out.push(`height:${pageLength(look.height)}`);
  out.push(...pageStructure(look));
  return out;
}

/** The CSS declarations of the structure fields of a look on the page: each step is its custom property, and u-0 is 0. */
function pageStructure(look) {
  const out = [];
  const length = (step) => (step === "u-0" ? "0" : `var(--${step})`);
  if (look.padding !== undefined) out.push(`padding:${look.padding.map(length).join(" ")}`);
  if (look.margin !== undefined) out.push(`margin:${look.margin.map(length).join(" ")}`);
  // An indent grows the start side by its step for each level of --depth; the start side follows the writing direction.
  if (look.indent !== undefined) {
    const start = paddingSides(look.padding)[3];
    out.push(`padding-inline-start:calc(${start === "u-0" ? "" : `var(--${start}) + `}var(--depth) * var(--${look.indent}))`);
  }
  for (const key of WIDTH_KEYS) {
    if (look[key] === undefined) continue;
    const value = typeof look[key] === "object" ? `calc(var(--${look[key].ratio}) * 100%)` : `var(--${look[key]})`;
    out.push(`${key.replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`)}:${value}`);
  }
  if (look.alignSelf !== undefined) out.push(`align-self:${SELF_ALIGNS[look.alignSelf].page}`);
  if (look.shrink === "width" || look.shrink === "both") out.push("min-width:0");
  if (look.shrink === "height" || look.shrink === "both") out.push("min-height:0");
  // The opacity of a button of children is a chrome ratio of its look, the opacity of its box (F1987-20.00).
  if (look.opacity !== undefined) out.push(`opacity:var(--${look.opacity})`);
  return out;
}

/** The CSS value of a length of a look: a step or a metric of the root, or a named ratio of one as their product. */
function pageLength(value) {
  return typeof value === "object" ? `calc(${pageLength(value.of)} * var(--${value.ratio}))` : `var(--${value})`;
}

/**
 * The CSS declarations of the box of a look on the page: its height, which is the line of its text too, the alignment of its text, its
 * radius and its fill, the default token of a tone; its padding is a structure field. The page zooms the row of the frame that holds a box
 * of the frame, so the frame adds no declaration.
 */
function pageBox(component, look) {
  if (!isBox(look)) return [];
  const tone = toneOf(component);
  // A text of children lays them in its row, whose height the rule of the text writes (F1987-30.06).
  const height = look.height === undefined || childrenOf(component) !== undefined ? [] : ["display:inline-block", `height:var(--${look.height})`, `line-height:var(--${look.height})`];
  return [...height, ...(look.align === "center" ? ["text-align:center"] : []), `border-radius:var(--${look.radius})`,
    ...(look.fill === undefined ? [] : [`background:${tone === undefined ? cssColor(look.fill) : cssColor(toneToken(tone.default, "fill"))}`]),
    ...(look.border === undefined ? [] : [`border:var(--bw) solid ${cssColor(tone !== undefined && look.border === tone.name ? toneToken(tone.default, "border") : look.border)}`])];
}

/**
 * The CSS color of a theme token, or of a color at a mix step or an alpha step: a color-mix of the theme colors that reads the step from
 * the root, so a change of a token or of the scale gives the new color without a new rule.
 */
function cssColor(value) {
  if (value === "none") return "transparent";
  if (typeof value === "string") return `var(--${value})`;
  if (value.chrome !== undefined) return `var(--${value.chrome})`;
  // The factory sets --hue on the element from the hash of its text parameter (F1987-34.05).
  if (value.hue !== undefined) return `hsl(var(--hue) var(--${value.saturation}) var(--${value.lightness}))`;
  if (value.mix !== undefined) return `color-mix(in srgb, var(--${value.of}) var(--${value.mix}), var(--${value.with}))`;
  // An alpha step and a chrome share are both a percentage on the page (scaleProperties writes alpha-k as a percentage).
  return `color-mix(in srgb, var(--${value.of}) var(--${value.alpha}), transparent)`;
}

/** The words of a color in a comment: its token, or the mix or the alpha step and its theme colors. */
function colorWords(value) {
  if (value === undefined || typeof value === "string") return `${value}`;
  if (value.chrome !== undefined) return `the chrome color ${value.chrome}`;
  if (value.hue !== undefined) return `the hue of ${value.hue}`;
  return value.mix !== undefined ? `${value.of} mixed with ${value.with} at ${value.mix}` : `${value.of} at ${value.alpha}`;
}

/**
 * The CSS color of a color parameter of a row without a default, which the caller gives per instance and the factory sets on the element
 * as the custom property --<class>-<param>, as a theme swatch draws the colors of its theme; null for any other value (F1987-40.01).
 */
function rowColorParam(component, value) {
  if (component.parts.kind !== "row") return null;
  const param = component.params.find((item) => item.name === value && item.kind === "color" && item.default === undefined);
  return param === undefined ? null : `var(${rowColorProperty(component, param)})`;
}
/** The percent of a radius of a chrome share, as circle is 50, which rounds a row of one chrome width and height; undefined for another radius. */
const radiusShare = (look) => (typeof look.radius === "string" ? /^(\d*\.?\d+)%$/.exec(CHROME_METRICS[look.radius] ?? "")?.[1] : undefined);
const rowColorProperty = (component, param) => `--${component.targets.page.class}-${kebab(param.name)}`;
/** The color parameters of a row that its caller gives per instance. */
const rowColors = (component) => (component.parts.kind !== "row" ? [] : component.params.filter((param) => param.kind === "color" && param.default === undefined));

/** The CSS color of a look on the page, or null when the element takes the color of its bar. */
function pageColor(component, value) {
  if (value === undefined) return null;
  if (typeof value === "object" || value === "none") return cssColor(value);
  // A color of a tone is the color of its default, and a rule of each value of the tone gives its own (F1987-6.26).
  const tone = component.params.find((item) => item.name === value && item.kind === "tone");
  if (tone !== undefined) return cssColor(toneToken(tone.default, "color"));
  const param = component.params.find((item) => item.name === value && item.kind === "color");
  if (param === undefined) return `var(--${value})`;
  return param.default === undefined ? null : `var(--${param.default})`;
}

/** The lines that mark the element of a factory: each state of a flag, then the class of a flag modifier and the data of a choice. */
/**
 * The title of a component: its template, and the state of a flag that holds its own template with the flag that sets the state; the
 * texts are the text parameters that the templates name, in the order of the parameters (docs/spec/host-parity.md#components-from-one-spec).
 */
function titleOf(component) {
  if (component.title === undefined) return undefined;
  const state = component.states.find((each) => each.title !== undefined);
  const named = new Set([component.title, state?.title ?? ""].flatMap((template) => [...template.matchAll(/\{([^}]*)\}/g)].map((match) => match[1])));
  return { base: component.title, state: state?.title, flag: state === undefined ? undefined : flagOf(component, state.state).name,
    texts: component.params.filter((param) => named.has(param.name)).map((param) => param.name) };
}

/** The pieces of a title template: a text between its names, then a name, in order. */
const titlePieces = (template) => template.split(/\{([^}]*)\}/).map((piece, index) => ({ name: index % 2 === 1, piece })).filter((each) => each.name || each.piece !== "");

/** The function <name>Title of the page that gives the title of the element, which a menu of a folded head also shows. */
function pageTitleFunction(component) {
  const title = titleOf(component);
  const literal = (template) => `\`${titlePieces(template).map(({ name, piece }) => (name ? `\${${piece}}` : piece.replace(/[`\\$]/g, "\\$&"))).join("")}\``;
  const value = title.state === undefined ? literal(title.base) : `${title.flag} ? ${literal(title.state)} : ${literal(title.base)}`;
  return [`/** The title of ${component.summary}, its tooltip. */`, `export function ${component.name}Title(${[...title.texts, ...(title.flag === undefined ? [] : [title.flag])].join(", ")}) {`,
    `  return ${value};`, "}"];
}

function pageMarks(component) {
  const lines = flagStates(component).map((state) => `  ${flagState(component, state.state).mark(flagOf(component, state.state).name)}`);
  // A flag of a modifier marks the element by the class <class>--<flag>, and a choice by its data attribute.
  // A flag of a holder rule is the context of the part on the page, which marks nothing (F1987-12).
  for (const param of component.params.filter((each) => each.held !== true && (component.modifiers ?? []).some((modifier) => modifier.modifier === each.name))) {
    lines.push(param.kind === "flag" ? `  el.classList.toggle(${JSON.stringify(`${component.targets.page.class}--${param.name}`)}, ${param.name});`
      : `  el.dataset.${param.name} = ${param.name};`);
  }
  return lines;
}

/** The factory of a field on the page: an input of its type that shows the value, with its placeholder and its marks. */
function pageFieldFactory(component) {
  const element = component.params.find((param) => param.name === component.element);
  const value = component.parts.value;
  const placeholder = component.params.find((param) => param.name === component.parts.placeholder);
  // The value of a field is empty while it is absent, as an input shows no text of an absent value.
  const arg = (param) => (param.default !== undefined ? `${param.name} = ${JSON.stringify(param.default)}` : param.optional ? `${param.name} = null`
    : param.kind === "flag" || param.kind === "item" ? `${param.name} = ${param.kind === "flag" ? "false" : '""'}` : param.name === value ? `${param.name} = ""` : param.name);
  const kit = component.targets.page.kit;
  const exposed = kit !== undefined ? "for the view component kit, which binds it" : element.optional ? `exposed when ${element.name} is a string` : `exposed as the element ${element.name}`;
  const { secret, lines: several, maxLength, label } = component.parts;
  const rows = several?.rows;
  const most = several?.maxRows;
  const type = secret === undefined ? JSON.stringify(component.parts.type) : `${secret} ? "password" : ${JSON.stringify(component.parts.type)}`;
  // The kit factory takes no element name, which the kit binds with the command (S1).
  const options = pageOptions(component).filter((param) => kit === undefined || param.name !== element.name);
  const lines = [
    `/** Creates ${component.summary} in the document doc, showing ${value}, ${exposed}. */`,
    `export function ${kit ?? `${component.name}Element`}(doc, { ${options.map(arg).join(", ")} } = {}) {`,
    `  const el = doc.createElement(${rows === undefined ? '"input"' : `${rows} === null ? "input" : "textarea"`});`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
  ];
  if (rows === undefined) lines.push(`  el.type = ${type};`);
  else {
    // A field of lines shows at least one row and is never secret; it stays as high as its content (fitLines) up to its maxRows, past
    // which it scrolls (F1987-6.39).
    lines.push(`  if (${rows} !== null) {`, ...(secret === undefined ? [] : [`    if (${secret}) throw new Error(${JSON.stringify(`${component.name}: a secret field is one line`)});`]),
      `    if (!Number.isInteger(${rows}) || ${rows} < 1) throw new Error(\`${component.name}: a field of lines shows at least 1 row, not \${String(${rows})}\`);`,
      `    el.rows = ${rows};`, ...(most === undefined ? [] : [`    if (${most} !== null) el.style.setProperty("--rows-most", String(Math.max(${most}, ${rows})));`]),
      "    fitLines(doc, el);", `  } else el.type = ${type};`);
  }
  lines.push(...pageMarks(component));
  if (kit === undefined) lines.push(element.optional ? `  if (${element.name} !== null) el.dataset.expose = ${element.name};` : `  el.dataset.expose = ${element.name};`);
  // A field takes no spell check and no autocomplete of the browser, which no native host draws (F1987-6.39).
  lines.push("  el.spellcheck = false;", '  el.autocomplete = "off";');
  // A field holds maxLength characters, Unicode scalar values, by cutAtLength of components-form.js, where the maxlength attribute would
  // count UTF-16 units (F2063).
  if (maxLength !== undefined) lines.push(`  if (${maxLength} !== null) cutAtLength(el, ${maxLength});`);
  if (label !== undefined) {
    const param = component.params.find((each) => each.name === label);
    lines.push(param.optional ? `  if (${label} !== null) el.setAttribute("aria-label", ${label});` : `  el.setAttribute("aria-label", ${label});`);
  }
  if (placeholder !== undefined) {
    lines.push(placeholder.optional ? `  if (${placeholder.name} !== null) el.placeholder = ${placeholder.name};` : `  el.placeholder = ${placeholder.name};`);
  }
  lines.push(`  el.value = ${value};`, "  return el;", "}");
  return lines.join("\n");
}

/**
 * The factory of a range on the page: an input of the type range of its bounds, its step, its value and its label, with its marks, whose
 * fill runs to the custom property --fill-to, which the factory sets from the value and at each input (F1987-6.10).
 */
function pageRangeFactory(component) {
  const element = component.params.find((param) => param.name === component.element);
  const { value, min, max, step, label } = component.parts;
  const arg = (param) => (param.default !== undefined ? `${param.name} = ${JSON.stringify(param.default)}` : param.kind === "flag" ? `${param.name} = false` : param.name);
  const numbers = [["min", min], ["max", max], ...(step === undefined ? [] : [["step", step]]), ["value", value]];
  const { change } = component.parts;
  const options = [...pageOptions(component).map(arg), ...(change === undefined ? [] : [`${change} = null`])];
  return [
    `/** Creates ${component.summary} in the document doc, showing ${value} from ${min} to ${max}, exposed as the element ${element.name}${change === undefined ? "" : `; ${change} runs with the value and whether it is done at each input and at the change`}. */`,
    `export function ${component.name}Element(doc, { ${options.join(", ")} } = {}) {`,
    '  const el = doc.createElement("input");',
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    '  el.type = "range";',
    ...pageMarks(component),
    `  el.dataset.expose = ${element.name};`,
    `  el.setAttribute("aria-label", ${label});`,
    // The bounds go first, so the input keeps a value between them.
    `  Object.assign(el, { ${numbers.map(([key, name]) => `${key}: String(${name})`).join(", ")} });`,
    "  // The fill runs to the share of the value in the range, at each input too.",
    `  const fill = () => el.style.setProperty("--fill-to", \`\${((Number(el.value) - ${min}) / (${max} - ${min})) * 100}%\`);`,
    "  fill();",
    '  el.addEventListener("input", fill);',
    ...(change === undefined ? [] : [`  if (${change} !== null) {`, `    el.addEventListener("input", () => ${change}(Number(el.value), false));`,
      `    el.addEventListener("change", () => ${change}(Number(el.value), true));`, "  }"]),
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The factory of a button of an icon on the page (F1987-6.9): doc and one object of its options; the button draws the declared icon at
 * the named stroke of its look with designIcon of icons.js, which the file of the family imports, and its text is its title and its
 * aria-label. A flag state marks it, and the caller binds its command.
 */
function pageIconFactory(component) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  // The item of a button is its key, empty when the caller names none.
  const arg = (param) => (param.default !== undefined ? `${param.name} = ${JSON.stringify(param.default)}` : param.kind === "flag" ? `${param.name} = false`
    : param.kind === "item" ? `${param.name} = ""` : param.name);
  const options = [...pageOptions(component).map(arg), ...(component.parts.badge === undefined ? [] : [`${component.parts.badge} = null`])];
  return [
    `/** Creates ${component.summary} in the document doc, drawing the declared icon ${component.parts.icon} with ${text.name} as its name and tooltip, exposed as the element ${element.name}. */`,
    `export function ${component.name}Element(doc, { ${options.join(", ")} } = {}) {`,
    '  const el = doc.createElement("button");',
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
    '  el.type = "button";',
    ...flagStates(component).map((state) => `  ${flagState(component, state.state).mark(flagOf(component, state.state).name)}`),
    `  el.dataset.expose = ${element.name};`,
    // The item keys the button as mygo and gpuikit key it, only while it is not empty (F2117).
    ...paramsOf(component, "item").map((param) => `  if (${param.name} !== "") el.dataset.key = ${param.name};`),
    `  el.title = ${text.name};`,
    `  el.setAttribute("aria-label", ${text.name});`,
    // An icon of a scale is an image of its own colors in its declared box, which iconMarkup draws without a paint (F1987-6.24).
    component.look.icon.scale === undefined ? `  el.innerHTML = designIcon(${component.parts.icon}, ${JSON.stringify(component.look.icon.stroke)});`
      : `  el.innerHTML = iconMarkup(${component.parts.icon});`,
    // The badge is a span of the class <class>__badge after the icon, which holds the element of the badge parameter when it is given.
    ...(component.parts.badge === undefined ? [] : [`  const ${component.parts.badge}El = doc.createElement("span");`,
      `  ${component.parts.badge}El.className = ${JSON.stringify(`${component.targets.page.class}__badge`)};`,
      `  if (${component.parts.badge} !== null) ${component.parts.badge}El.append(${component.parts.badge});`, `  el.append(${component.parts.badge}El);`]),
    "  return el;",
    "}",
  ].join("\n");
}

/**
 * The rules of a range on the page: the track of its look, which takes the free width of its row, with the fill as a background up to
 * --fill-to; the thumb; the state disabled; and the focus of a part while the keys focus it.
 */
function pageRangeRules(component) {
  const selector = `input.${component.targets.page.class}`;
  const { height, radius, minWidth, cursor, track, fill, thumb } = component.look;
  const rule = ["flex:1 1 auto", ...(minWidth === undefined ? [] : [`min-width:var(--${minWidth})`]), `height:var(--${height})`, "margin:0",
    `border-radius:var(--${radius})`, `background-color:${pageColor(component, track)}`, `background-image:linear-gradient(${pageColor(component, fill)}, ${pageColor(component, fill)})`,
    "background-repeat:no-repeat", "background-size:var(--fill-to) 100%", ...(cursor === undefined ? [] : [`cursor:${cursor}`]), "appearance:none"];
  const knob = [`width:var(--${thumb.diameter})`, `height:var(--${thumb.diameter})`, `border:var(--${thumb.ring}) solid ${pageColor(component, thumb.ringColor)}`,
    "border-radius:var(--circle)", `background:${pageColor(component, thumb.color)}`, ...(thumb.edge === undefined ? [] : [`box-shadow:0 0 0 var(--bw) ${pageColor(component, thumb.edge)}`]),
    "-webkit-appearance:none"];
  const rules = [`${selector}{${rule.join(";")}}`, `${selector}::-webkit-slider-thumb{${knob.join(";")}}`];
  for (const each of overLooks(component)) rules.push(`${selector}${each.page}{${pageOver(component, each.look)}}`);
  rules.push(pageFocus(`${selector}:focus-visible`));
  return rules.join("\n");
}

/** The declarations that a state or a modifier draws over the look of a part. */
function pageOver(component, look) {
  const out = [];
  const overColor = pageColor(component, look.color);
  if (overColor !== null) out.push(`color:${overColor}`);
  if (look.weight !== undefined) out.push(`font-weight:${pageWeight(look.weight)}`);
  if (look.underline === true) out.push("text-decoration:underline");
  if (look.background !== undefined) out.push(`background:${pageColor(component, look.background)}`);
  if (look.border !== undefined) out.push(`border-color:${pageColor(component, look.border)}`);
  if (look.opacity !== undefined) out.push(`opacity:var(--${look.opacity})`);
  if (look.cursor !== undefined) out.push(`cursor:${look.cursor}`);
  return out.join(";");
}

/**
 * The height of a look on the page: a chrome metric, or the line of a text step and twice a space step, which the page sums as the step
 * twice, as a page height of steps is summed.
 */
const pageHeight = (height) => (typeof height === "string" ? `height:var(--${height})` : height.space === "u-0" ? `height:var(--line-${height.text})`
  : `height:calc(var(--line-${height.text}) + var(--${height.space}) + var(--${height.space}))`);

/**
 * The rules of a field on the page: the input of its look, its placeholder, its hover while no focus, no modifier and no state of a flag
 * holds, each modifier and then each state of a flag over the look, and the focus of a part while it holds the focus, by mouse or by key.
 */
function pageFieldRules(component) {
  // A field of several lines is an input or a textarea of its class (F1987-6.39).
  const several = component.parts.lines;
  const selector = several === undefined ? `input.${component.targets.page.class}` : `.${component.targets.page.class}`;
  const look = lookOf(component, "page");
  // An input of the page keeps the font of the browser unless a rule says otherwise, so the field takes the font of its place first and
  // then its own (F1987-7.75).
  const declarations = ["box-sizing:border-box", "font:inherit", "letter-spacing:inherit", ...(look.height === undefined ? [] : [pageHeight(look.height)]),
    ...pageDeclarations(component, look)];
  if (look.align === "end") declarations.push("text-align:right");
  // An input that fills a row keeps its own width unless its minimum width is 0 (F1987-7.73).
  if (look.width === "fill") declarations.push("min-width:0");
  // A field of no border is bare in the row that holds it: it draws no border and no background of the input (F1987-6.12).
  const bare = look.border === undefined;
  if (bare) declarations.push("border:0", ...(look.background === undefined ? ["background:none"] : []));
  for (const [key, value] of [["color", look.color], ["background", look.background]]) if (value !== undefined) declarations.push(`${key}:${pageColor(component, value)}`);
  if (look.border !== undefined) declarations.push(`border:var(--bw) solid ${pageColor(component, look.border)}`);
  if (look.radius !== undefined) declarations.push(`border-radius:var(--${look.radius})`);
  const rules = [`${selector}{${declarations.join(";")}}`];
  if (look.placeholder !== undefined) rules.push(`${selector}::placeholder{color:${pageColor(component, look.placeholder)}}`);
  // The rows of a field of several lines wrap their content, which the field holds whole, and grow downward by the handle.
  if (several !== undefined) {
    rules.push(`textarea.${component.targets.page.class}{display:block;height:auto;padding-top:var(--${several.padding});padding-bottom:var(--${several.padding});`
      + "line-height:var(--line-height);white-space:pre-wrap;overflow-wrap:anywhere;overflow:hidden;resize:vertical}");
    if (several.maxRows !== undefined) {
      rules.push(`textarea.${component.targets.page.class}[style*="--rows-most"]{max-height:calc(var(--rows-most) * var(--line-box) + var(--${several.padding}) + var(--${several.padding}) + var(--bw) + var(--bw))}`);
    }
  }
  const overs = overLooks(component);
  const hover = component.states.find((state) => state.state === "hover");
  if (hover !== undefined) rules.push(`${selector}:hover:not(:focus)${hoverHolds(component, hover).map((each) => `:not(${each.page})`).join("")}{${pageOver(component, hover.look)}}`);
  // The row of a bare field draws its focus by focus-within, so the field draws none, not even the outline of the input. A field of a
  // border draws the line of the focus as its border and the ring outside it, before the modifiers, whose border holds (F1987-6.38).
  rules.push(bare ? `${selector}:focus{outline:none}`
    : `${selector}:focus{outline:none;border-color:var(--${FOCUS.edge});box-shadow:0 0 0 var(--${FOCUS.width}) var(--${FOCUS.ring})}`);
  // A modifier draws its font and its text size after its colors.
  const fonts = (look) => [...(look.font === undefined ? [] : [`font-family:var(--${look.font})`]), ...(look.mono === true ? ["font-family:var(--font-mono)"] : []),
    ...(look.size === undefined ? [] : [`font-size:${pageLength(look.size)}`])];
  for (const each of overs) {
    rules.push(`${selector}${each.page}{${[pageOver(component, each.look), ...fonts(each.look)].filter((part) => part !== "").join(";")}}`);
    if (each.look.ring !== undefined) rules.push(`${selector}${each.page}:focus{box-shadow:0 0 0 var(--${FOCUS.width}) ${pageColor(component, each.look.ring)}}`);
  }
  return rules.join("\n");
}

/**
 * The rules of a button of an icon on the page: the box of its width and height, the icon at its size, its radius and color, the looks of
 * its states (a state of no look draws no rule) and the focus of a part. The page zooms the row of the frame that holds it, so frame adds
 * no rule here.
 */
function pageIconRules(component) {
  const selector = `button.${component.targets.page.class}`;
  const { icon, radius, color } = component.look;
  // A mode color is the chrome value of the dark mode, and a rule of the light mode gives the other one (F1987-6.24).
  const mode = color?.mode;
  // A square icon box is the size of its text step and the space step taken twice on the whole pixel, a half up (iconBoxOf of scale.js).
  const side = icon.square === undefined ? undefined : icon.square.space === "u-0" ? `round(nearest, var(--size-${icon.square.text}), var(--pixel))`
    : `round(nearest, calc(var(--size-${icon.square.text}) + var(--${icon.square.space}) + var(--${icon.square.space})), var(--pixel))`;
  const box = side !== undefined ? [`width:${side}`, `height:${side}`] : icon.width === undefined ? [] : [`width:${pageLength(icon.width)}`, `height:${pageLength(icon.height)}`];
  const base = ["display:inline-flex", "align-items:center", "justify-content:center", "flex:none", ...box, "padding:0", "border:0",
    ...(radius === undefined ? [] : [`border-radius:var(--${radius})`]), "background:none",
    ...(mode !== undefined ? [`color:var(--${mode}-dark)`] : color === undefined ? [] : [`color:${pageColor(component, color)}`]),
    ...(component.behaviors.includes("press") ? ["cursor:pointer"] : []),
    // The badge is placed over the top end corner of the button, which holds it (F1987-7.12).
    ...(component.parts.badge === undefined ? [] : ["position:relative"]),
    ...(component.look.start === undefined ? [] : [`margin-left:${pageLength(component.look.start)}`])];
  // An icon of a scale is as high as the size setting times its metric over text-base, and its box gives its width.
  const svg = icon.scale === undefined ? `width:${pageLength(icon.size)};height:${pageLength(icon.size)}`
    : `height:calc(var(--size) * var(--${icon.scale}) / var(--text-base));width:auto`;
  const rules = [`${selector}{${base.join(";")}}`, ...(mode === undefined ? [] : [`:root[data-mode=light] ${selector}{color:var(--${mode}-light)}`]),
    `${selector} > svg{${svg}}`,
    ...(component.parts.badge === undefined ? [] : [`${selector} > .${component.targets.page.class}__badge{position:absolute;${badgeAt(component.look.badge, pageLength)};display:flex}`])];
  const ordered = [...component.states.filter((state) => state.state !== "hover"), ...component.states.filter((state) => state.state === "hover")];
  for (const state of ordered) {
    const out = [...(state.look.color === undefined ? [] : [`color:${pageColor(component, state.look.color)}`]),
      ...(state.look.background === undefined ? [] : [`background:${pageColor(component, state.look.background)}`])];
    if (out.length === 0) continue;
    // A disabled button draws no hover, as the design draws a hover by :hover:not(:disabled) (F1987-6.17).
    const enabled = state.state === "hover" && flagOf(component, "disabled") !== undefined ? ":not(:disabled)" : "";
    rules.push(`${selector}${Object.hasOwn(FLAG_STATES, state.state) ? flagState(component, state.state).selector : `:${state.state}${enabled}`}{${out.join(";")}}`);
  }
  if (component.behaviors.includes("press")) rules.push(pageFocus(`${selector}:focus-visible`));
  return rules.join("\n");
}

/**
 * The placement of an overlay row (F1987-6.90): its edge (top or bottom), whether it lies outside its holder beyond that edge, and how it
 * lays its items along the edge (start, center or end).
 */
function overlayPlace(overlay) {
  const [edge, along = "center"] = overlay.anchor.split("-");
  return { edge, outside: overlay.over === "outside", along };
}

/** Whether a part other than a row is placed, staged or layered (F1987-14.12). */
const placedPart = (component) => !["row", "radios"].includes(component.parts.kind) && PLACEMENT_KEYS.some((key) => component.look?.[key] !== undefined);

/** The rules of a component on the page, one per line as app.css writes them. */
function pageRules(component) {
  const rules = pageRulesOf(component);
  return component.targets.page.frame === "carried" ? rules.split("\n").map(carryFrame).join("\n") : rules;
}

/** Whether the page zooms a part of the frame: neither its container zooms it nor its layer carries the frame factor. */
const zooms = (component) => lookOf(component, "page").frame === true && component.targets.page.frame !== "carried";

// The properties of a length or a text size that a part of a carried frame multiplies by --frame-text (F1987-6.31).
// A shadow carries the factor on its lengths and keeps its color (F1987-8.65).
const CARRIED_PROPERTIES = new Set(["gap", "padding", "padding-inline-start", "width", "min-width", "max-width", "height", "max-height", "font-size", "border-radius",
  "box-shadow"]);

/** The values of a CSS value at its top level, apart at the spaces outside parentheses. */
function cssValues(value) {
  const out = [""];
  let depth = 0;
  for (const ch of value) {
    if (ch === " " && depth === 0) out.push("");
    else {
      depth += ch === "(" ? 1 : ch === ")" ? -1 : 0;
      out[out.length - 1] += ch;
    }
  }
  return out;
}

/**
 * A rule of a part of a carried frame: each length and text size times --frame-text, a calc of a calc in parentheses, so the factor
 * applies once; 0 and the width fill stay as they are.
 */
function carryFrame(rule) {
  return rule.replace(/\{([^}]*)\}/, (_, body) => `{${body.split(";").map((declaration) => {
    const at = declaration.indexOf(":");
    const property = declaration.slice(0, at);
    if (!CARRIED_PROPERTIES.has(property)) return declaration;
    const times = (value) => (value === "0" || value === "var(--fill)" || value.startsWith("rgb(") || value.startsWith("min(")
      // The radius of a ratio is the theme radius, which no frame factor scales, as each host draws it (F1987-8.68).
      || value.startsWith("round(") ? value
      : value.startsWith("calc(") ? `calc(${value.slice(4)} * var(--frame-text))` : `calc(${value} * var(--frame-text))`);
    return `${property}:${cssValues(declaration.slice(at + 1)).map(times).join(" ")}`;
  }).join(";")}}`);
}

/** The rules of a component on the page with the placement of a placed part, before a carried frame multiplies their lengths. */
function pageRulesOf(component) {
  // A style sheet draws nothing, so it has no rule; a copy of a part takes the display of the classes of the part, in its own box
  // (F1987-36.10).
  if (component.targets.page.tag === "style") return "";
  const own = pagePartRules(component);
  const rules = component.parts.markup === undefined ? own : own.replace(/(^|;|\{)display:flex(?=;|\})/, "$1box-sizing:border-box;margin:0");
  // A row that its caller places stands at the position of its place, which Place sets the lengths of (F1987-36.09).
  if (component.place?.position !== undefined) {
    const cls = component.targets.page.class;
    const head = new RegExp(`^(\\.${cls.replace(/-/g, "\\-")})\\{([^\\n]*)\\}$`, "m");
    // A box that measures stays out of sight and wraps its text as a field does; its anchor gives it the box and the font of the field.
    // A box that measures lays its text out in lines, as the field does, so it is a block and no flex row.
    const measure = component.place.measure === true ? ["visibility:hidden", "white-space:pre-wrap", "overflow-wrap:break-word", "overflow:hidden", "height:auto"] : [];
    const decl = (body) => [...(/(^|;)position:/.test(body) ? [] : [`position:${component.place.position}`]), ...(body === "" ? [] : [body]), ...measure,
      ...(measure.length > 0 ? ["display:block"] : [])].join(";");
    return head.test(rules) ? rules.replace(head, (_, selector, body) => `${selector}{${decl(body)}}`) : [`.${cls}{${decl("")}}`, rules].filter((text) => text !== "").join("\n");
  }
  if (!placedPart(component)) return rules;
  // A placed text or button takes the declarations of its placement on the rule of its class.
  const look = component.look;
  const decls = [...pagePlace(look), ...(look.level === undefined ? [] : [`z-index:${LAYERS[look.level]}`])];
  const cls = component.targets.page.class;
  const head = new RegExp(`^((?:button)?\\.${cls.replace(/-/g, "\\-")})\\{([^\\n]*)\\}$`, "m");
  if (!head.test(rules)) return [`.${cls}{${decls.join(";")}}`, rules].filter((text) => text !== "").join("\n");
  return rules.replace(head, (_, selector, body) => `${selector}{${body === "" ? "" : `${body};`}${decls.join(";")}}`);
}

/** The rules of a component on the page by its part. */
// The gaps of a row: one gap on both axes, or the column gap gap and the row gap gapY of the look (F1987-25.35).
const pageGaps = (look) => (look.gap === undefined ? [] : look.gapY === undefined ? [`gap:${pageLength(look.gap)}`]
  : [`column-gap:${pageLength(look.gap)}`, `row-gap:${pageLength(look.gapY)}`]);
const goGapChain = (look, length) => (look.gapY === undefined ? `.Gap(${length(look.gap)})` : `.GapX(${length(look.gap)}).GapY(${length(look.gapY)})`);
const rustGapCalls = (look, rowLength) => (look.gapY === undefined ? [`.gap(${rowLength(look.gap)})`]
  : [`.gap_x(${rowLength(look.gap)})`, `.gap_y(${rowLength(look.gapY)})`]);

function pagePartRules(component) {
  unwritten(component, "page");
  const selector = `.${component.targets.page.class}`;
  if (component.parts.kind === "select") return pageSelectRules(component);
  if (component.parts.kind === "radios") return pageRadiosRules(component);
  if (component.parts.kind === "space") return `${selector}{flex:1 1 auto}`;
  if (component.parts.kind === "toggle") return pageToggleRules(component);
  if (component.parts.kind === "dot") return pageDotRules(component);
  if (component.parts.kind === "rule") return pageRuleRules(component);
  if (component.parts.kind === "icon") return pageIconPartRules(component);
  if (component.parts.kind === "image") return pageImageRules(component);
  if (component.parts.kind === "progress") return pageProgressRules(component);
  if (component.parts.kind === "field") return pageFieldRules(component);
  if (component.parts.kind === "range") return pageRangeRules(component);
  if (component.parts.kind === "mark") return pageMarkRules(component);
  if (component.parts.kind === "rich") return pageRichRules(component);
  if (component.parts.kind === "divider") return pageDividerRules(component);
  if (component.parts.kind === "countdown") return pageCountdownRules(component);
  if (component.parts.kind === "stack") return pageStackRules(component);
  if (component.parts.kind === "suggest") return pageSuggestRules(component);
  if (component.parts.kind === "corners") return pageCornersRules(component);
  if (component.parts.kind === "border") return pageBorderRules(component);
  if (component.parts.kind === "plate") return pagePlateRules(component);
  if (component.parts.kind === "seam") return pageSeamRules(component);
  if (component.parts.kind === "handle") return pageHandleRules(component);
  if (component.parts.icon !== undefined) return pageIconRules(component);
  if (component.parts.kind === "row") {
    const look = component.look;
    const track = (value) => (isShrinkTrack(value) ? `minmax(0,var(--${value.shrink}))` : typeof value === "object" ? `repeat(auto-fill,minmax(var(--${value.fill}),1fr))`
      : value === "fr" ? "minmax(0,1fr)" : value === "auto" ? "auto" : `var(--${value})`);
    const out = look.columns === undefined ? ["display:flex"] : ["display:grid", `grid-template-columns:${look.columns.map(track).join(" ")}`];
    // A layer covers the window over every other layer of the page at its chrome z-index (F1987-8.64).
    if (look.layer !== undefined) out.push("position:fixed", "inset:0", `z-index:var(--${look.layer})`);
    if (look.rows !== undefined) out.push(`grid-template-rows:${look.rows.map(track).join(" ")}`);
    if (look.direction === "column") out.push(look.reverse === true ? "flex-direction:column-reverse" : "flex-direction:column");
    if (look.reverse === true) out.push("align-content:flex-start");
    // A list resets the margin, the indent and the marks of an ol or a ul that the page gives it (F1987-17.04).
    if (component.role === "list") out.push("margin:0", ...(look.padding === undefined ? ["padding:0"] : []), "list-style:none");
    if (look.align === "center") out.push("align-items:center");
    if (look.align === "start") out.push("align-items:flex-start");
    if (look.align === "end") out.push("align-items:flex-end");
    if (look.align === "stretch") out.push("align-items:stretch");
    if (look.justify === "between") out.push("justify-content:space-between");
    if (look.justify === "center") out.push("justify-content:center");
    out.push(...pageGaps(look));
    if (look.fixed === true) out.push("flex:0 0 auto");
    if (look.grow === true) out.push(look.basis === undefined ? "flex:1 1 0" : `flex:1 1 var(--${look.basis})`, "min-width:0", "min-height:0");
    if (look.push === "end") out.push("margin-inline-start:auto");
    if (look.wrap !== undefined) out.push("flex-wrap:wrap");
    if (look.clip === true) out.push("position:relative", "overflow:hidden");
    out.push(...pagePlace(look));
    if (look.level !== undefined) out.push(`z-index:${LAYERS[look.level]}`);
    if (component.targets.page.scroll === true) out.push("overflow-y:auto", "scrollbar-width:thin");
    // A sticky row stays at the top of its scrolling pane, above the rows that scroll under it (F1987-7.16).
    if (look.sticky === true) out.push("position:sticky", "top:0", "z-index:1");
    if (look.span === "all") out.push("grid-column:1/-1");
    if (look.branch !== undefined) out.push("position:relative");
    if (look.minHeight !== undefined) out.push(`min-height:var(--${look.minHeight})`);
    const padded = paddedHeight(look);
    // The page lays a row of a measured height out itself, so its rule names no height (F1987-25.17).
    if (typeof look.height === "string") {
      if (!paramsOf(component, "length").some((param) => param.name === look.height)) out.push(`height:var(--${look.height})`);
    }
    else if (padded !== undefined) out.push(`height:var(--${kebab(component.name)}-height)`, "box-sizing:border-box");
    else if (look.height !== undefined) {
      out.push(look.height.space === "u-0" ? `height:var(--line-${look.height.text})` : `height:calc(var(--line-${look.height.text}) + var(--${look.height.space}) + var(--${look.height.space}))`);
    }
    // A dialog card is at most its chrome share vh of the window high.
    if (look.maxHeight !== undefined) out.push(`max-height:var(--${look.maxHeight})`);
    if (look.padX !== undefined) out.push(`padding:0 var(--${look.padX})`);
    out.push(...pageStructure(look));
    if (look.borderTop !== undefined) {
      const width = component.params.find((param) => param.name === look.borderTop.width);
      out.push(`border-top:var(--${width.default}) solid ${cssColor(look.borderTop.color)}`);
    }
    if (look.border !== undefined) {
      const line = `${look.border.width === undefined ? "var(--bw)" : `var(--${look.border.width})`} ${look.border.style ?? "solid"} ${rowColorParam(component, look.border.color) ?? (component.params.some((each) => each.name === look.border.color && each.kind === "color") ? pageColor(component, look.border.color) : cssColor(look.border.color))}`;
      if (look.border.sides.length === BORDER_SIDES.length) out.push(`border:${line}`);
      else for (const side of BORDER_SIDES.filter((each) => look.border.sides.includes(each))) out.push(`border-${side}:${line}`);
    }
    // The radius of a ratio is the theme radius at the chrome ratio, rounded to the pixel, as --r-sm of app.css.
    if (typeof look.radius === "object") out.push(`border-radius:round(calc(var(--r) * var(--${look.radius.ratio})),var(--pixel))`);
    else if (look.radius !== undefined) out.push(`border-radius:var(--${look.radius})`);
    if (look.background !== undefined) out.push(`background:${rowColorParam(component, look.background) ?? cssColor(look.background)}`);
    // An overlay row is placed absolutely in its holder, from the inset of both sides, at its edge or beyond it with the inset as its
    // padding toward the edge; it lets the pointer through where it has no item, and lies over the items of its holder (F1987-6.90).
    let overlay = [];
    if (look.overlay !== undefined) {
      const place = overlayPlace(look.overlay);
      const inset = `var(--${look.overlay.inset})`;
      const other = place.edge === "top" ? "bottom" : "top";
      out.push("position:absolute", `left:${inset}`, `right:${inset}`, ...(place.outside ? [`${other}:100%`, `padding-${other}:${inset}`] : [`${place.edge}:${inset}`]),
        `justify-content:${{ start: "flex-start", center: "center", end: "flex-end" }[place.along]}`, "pointer-events:none", "z-index:1");
      // The holder places it unless it is placed itself: a rule of no specificity, which a position of the holder overrides.
      overlay = [`:where(:has(> ${selector})){position:relative}`, `${selector} > *{pointer-events:auto}`];
    }
    // A layer dims what lies under it in black at its chrome alpha, unless the dialog document of the native modal dims the window.
    if (look.dim !== undefined && component.targets.page.dim !== "document") out.push(`background:rgb(0 0 0 / var(--${look.dim}))`);
    if (typeof look.shadow === "object") out.push(`box-shadow:0 var(--${look.shadow.y}) var(--${look.shadow.blur}) rgb(0 0 0 / var(--${look.shadow.opacity}))`);
    else if (look.shadow !== undefined) out.push(`box-shadow:0 var(--${look.shadow}-y) var(--${look.shadow}-blur) rgb(0 0 0 / var(--${look.shadow}-opacity))`);
    // The texts of a dialog card inherit its line height.
    if (look.line !== undefined) out.push(`line-height:var(--${look.line})`);
    if (look.color !== undefined) out.push(`color:${cssColor(look.color)}`);
    if (look.container === true) out.push("container-type:inline-size");
    if (look.fillHeight === true) out.push("height:var(--fill)");
    if (look.cursor === "pointer") out.push("cursor:pointer");
    if (look.scroll === true) out.push(...(look.grow === true ? [] : ["min-height:0"]), "overflow:auto");
    // The page gives its items the text look of the row by inheritance; mygo and gpuikit items state their own.
    if (look.text !== undefined) {
      out.push(...pageDeclarations(component, look.text));
      if (look.text.color !== undefined) out.push(`color:${pageColor(component, look.text.color)}`);
    }
    // A row of the frame zooms by the frame text factor while the root holds it, unless its container zooms.
    const frame = zooms(component) ? [`:root[data-frame-text] ${selector}{zoom:var(--frame-text)}`] : [];
    const focus = look.focusWithin === true ? [pageFocus(`${selector}:focus-within`)]
      : look.focusWithin === "field" ? [`${selector}:focus-within{outline:none;border-color:var(--${FOCUS.edge});box-shadow:0 0 0 var(--${FOCUS.width}) var(--${FOCUS.ring})}`] : [];
    // A state of a flag frames the row while the flag marks it: its background and a line of bw on every side.
    const states = flagStates(component).map((state) => `${selector}${state.state === "disabled" ? ROW_DISABLED.selector : flagState(component, state.state).selector}{${[
      ...(state.look.opacity === undefined ? [] : [`opacity:var(--${state.look.opacity})`]),
      ...(state.look.background === undefined ? [] : [`background:${cssColor(state.look.background)}`]),
      ...(state.look.border === undefined ? [] : [`border:var(--bw) solid ${cssColor(state.look.border)}`])].join(";")}}`);
    // The row fills its holder, so the holder is the container whose width each breakpoint asks; a container query takes no custom
    // property, and a width of the scale does not follow the text size, so it is the width of the declaration (F1987-6.88).
    const breakpoints = look.breakpoints === undefined ? [] : [`:has(> ${selector}){container-type:inline-size}`,
      ...look.breakpoints.map((breakpoint) => `@container (width < ${BREAKPOINT_WIDTHS[breakpoint.below]}px){${selector}{${[
        ...(breakpoint.look.direction === "column" ? ["flex-direction:column"] : []),
        ...(breakpoint.look.gap === undefined ? [] : [`gap:${pageLength(breakpoint.look.gap)}`])].join(";")}}}`)];
    // A flag modifier of a bound bounds the row while its class marks it; a carried frame scales the bounds and keeps the window: the
    // smaller of a length and the window less a margin scales the length and the margin here, which carryFrame leaves as it is (F1987-8.67).
    const carried = component.targets.page.frame === "carried";
    const framed = (value) => (carried ? `calc(${value} * var(--frame-text))` : value);
    const bounds = (component.modifiers ?? []).filter((modifier) => ROW_BOUND_KEYS.some((key) => modifier.look[key] !== undefined)).map((modifier) => {
      const { maxWidth, maxHeight } = modifier.look;
      const bound = typeof maxHeight === "object" ? maxHeight : { length: maxHeight };
      const height = bound.margin === undefined ? `var(--${bound.length})`
        : `min(${framed(`var(--${bound.length})`)},calc(var(--viewport-h) - ${framed(`var(--${bound.margin})`)}))`;
      return `${selector}--${kebab(modifier.modifier)}{${[...(maxWidth === undefined ? [] : [`max-width:var(--${maxWidth})`]),
        ...(maxHeight === undefined ? [] : [`max-height:${height}`])].join(";")}}`;
    });
    states.push(...bounds);
    // A row of reveal is at no opacity until a flag of it or the hover of the holder of its group shows it (F1987-6.67).
    const { reveal } = look;
    // A row of reveal that leaves takes no place until it shows (F1987-25.12).
    if (reveal !== undefined) out.push(reveal.leave === true ? "display:none" : "opacity:0");
    const shown = reveal === undefined ? []
      : [`${[...reveal.flags.map((flag) => `${selector}[data-${flag}="true"]`), ...(reveal.hover === undefined ? [] : [`.${reveal.hover}:hover ${selector}`])].join(",")}{${reveal.leave === true ? "display:flex" : "opacity:var(--opaque)"}}`];
    // The height of the padding is a property of the root, which a rule of a layout reads too.
    const root = padded === undefined ? [] : [`:root{--${kebab(component.name)}-height:calc(${padded.map((term) => (typeof term === "string" ? `var(--${term})` : `round(up, calc(var(--size) * var(--${term.scale}) / var(--text-base) * var(--${term.line})), var(--pixel))`)).join(" + ")})}`];
    // A modifier of a row draws the alignment of its items, its growth and its scroll on y over the look.
    const rowCss = { align: { start: "align-items:flex-start", center: "align-items:center", end: "align-items:flex-end" }, grow: { true: "flex:1 1 0;min-width:0;min-height:0" },
      scroll: { y: "overflow-y:auto;min-height:0" }, flow: { wrap: "flex-direction:row;flex-wrap:wrap;align-items:flex-start" } };
    // Its colors draw the background and the color and the style of the border of the look (F1987-6.98).
    const rowCssOf = (key, value) => ({ background: () => `background:${cssColor(value)}`, border: () => `border-color:${cssColor(value)}`,
      dashed: () => "border-style:dashed",
      // The sides of a modifier draw the line of the look on those sides alone.
      sides: () => `border-width:${BORDER_SIDES.map((side) => (value.includes(side) ? "var(--bw)" : "0")).join(" ")};border-style:${look.border?.style ?? "solid"}${look.border === undefined ? "" : `;border-color:${cssColor(look.border.color)}`}`,
      opacity: () => `opacity:var(--${value})`, padEnd: () => `padding-right:var(--${value})`,
      strike: () => `text-decoration:line-through;text-decoration-color:${pageColor(component, value)}` })[key]?.() ?? rowCss[key][String(value)];
    const modified = rowModifiers(component).map((each) => `${selector}${each.page}{${Object.entries(each.look).map(([key, value]) => rowCssOf(key, value)).join(";")}}`);
    // The line between two items is the top line of each item after the first, which the page draws in the box of the item.
    const between = look.between === undefined ? [] : [`${selector}>*+*{border-top:var(--bw) solid ${cssColor(look.between)}}`];
    // The hover of a framed row draws its border while the row is not disabled, before the focus of a field, which draws over it (F1987-7.84).
    const rowHover = component.states.find((state) => state.state === "hover");
    const disabled = flagStates(component).some((state) => state.state === "disabled") ? `:not(${ROW_DISABLED.selector})` : "";
    // The hover of a row of a background fills it before the modifiers, whose backgrounds draw over it (F1987-34.21).
    const hover = rowHover === undefined ? [] : rowHover.look.background !== undefined ? [`${selector}:hover${disabled}{background:${cssColor(rowHover.look.background)}}`]
      : [`${selector}:hover${disabled}{border-color:${cssColor(rowHover.look.border)}}`];
    // Each item of a row that wraps at a basis starts at the basis and grows into the rest of its line (F1987-7.15).
    const items = look.wrap?.basis === undefined ? [] : [`${selector} > *{flex:1 1 ${pageLength(look.wrap.basis)};min-width:0}`];
    const { branch } = look;
    const branchRule = branch === undefined ? [] : [`${selector}::before{content:"";position:absolute;left:var(--${branch.x});top:calc(0px - var(--bw));height:calc(var(--center) + var(--bw));width:var(--${branch.width});border-left:var(--bw) solid ${cssColor(branch.color)};border-bottom:var(--bw) solid ${cssColor(branch.color)};border-bottom-left-radius:var(--${branch.radius});pointer-events:none}`];
    // skipFirst: the first child of the holder draws no top line, as the first row of a box of the design (F1987-25.36).
    const firstTop = component.look.borderTop?.skipFirst === true ? [`${selector}:first-child{border-top-style:none}`] : [];
    return [...root, `${selector}{${out.join(";")}}`, ...firstTop, ...branchRule, ...items, ...between, ...frame, ...hover, ...focus, ...states, ...shown, ...breakpoints, ...overlay, ...modified,
      ...pageChildRules(component, rowChildren(component) ?? [], selector, true)].join("\n");
  }
  return pageTextRules(component);
}

/** The declarations that place a row of place or stage on the page (PLACE_ANCHORS). */
function pagePlace(look) {
  if (look.stage === true) return ["position:relative"];
  const place = look.place;
  if (place === undefined) return [];
  const out = [`position:${place.over === "window" ? "fixed" : "absolute"}`];
  const offset = (value) => (value === undefined || value === "u-0" ? "0" : `var(--${value})`);
  const sides = anchorSides(place.anchor);
  if (place.anchor === "fill") {
    out.push(place.x === undefined && place.y === undefined ? "inset:0" : `inset:${offset(place.y)} ${offset(place.x)}`);
    return out;
  }
  if (sides.y !== null) out.push(`${sides.y}:${offset(place.y)}`);
  else out.push("top:50%");
  if (sides.x !== null) out.push(`${sides.x}:${offset(place.x)}`);
  else out.push("left:50%");
  if (sides.x === null && sides.y === null) out.push("transform:translate(-50%,-50%)");
  else if (sides.x === null) out.push("transform:translateX(-50%)");
  else if (sides.y === null) out.push("transform:translateY(-50%)");
  return out;
}

/**
 * The rule of the focus of a part at selector: the edge as the outline around the box, which the page draws over the ring, a shadow as
 * wide as the edge and the ring together, as the focus of a settings slider draws them.
 */
const pageFocus = (selector) => `${selector}{outline:var(--${FOCUS.edgeWidth}) solid var(--${FOCUS.edge});outline-offset:0;`
  + `box-shadow:0 0 0 calc(var(--${FOCUS.edgeWidth}) + var(--${FOCUS.width})) var(--${FOCUS.ring})}`;

/**
 * The rules of a list of nested parts under the selector of their holder: each child draws in its own look, a text or an icon in its color,
 * else that of the button, or fg in a row, which has no color (F1987-18.00); a nested row lays its own list by its look.
 */
function pageChildRules(component, list, selector, row) {
  const rules = [];
  // A child in the color of the tone inherits it from the part, whose rule of each value of the tone sets it (F1987-30.06).
  const toned = (value) => component.params.some((item) => item.name === value && item.kind === "tone");
  const tint = (value) => (toned(value) ? null : pageColor(component, value) ?? (row ? "var(--fg)" : null));
  for (const child of list) {
    // The slot of a row is no box: the parts of the caller are items of the row.
    if (child.kind === "slot" && row) continue;
    // A nested row lays its list as the row of a component does, in a div of the class <class>__<key>.
    if (child.kind === "row") {
      const look = child.look ?? {};
      const out = ["display:flex", ...(look.direction === "column" ? ["flex-direction:column"] : []), ...pageStructure(look),
        ...(look.align === undefined ? [] : [`align-items:${{ start: "flex-start", center: "center", end: "flex-end" }[look.align]}`]),
        ...pageGaps(look), ...(look.fixed === true ? ["flex:0 0 auto"] : []),
        ...(look.grow === true ? ["flex:1 1 0", "min-width:0", "min-height:0"] : []), ...(look.wrap === true ? ["flex-wrap:wrap"] : [])];
      rules.push(`.${childClass(component, child)}{${out.join(";")}}`, ...pageChildRules(component, child.children, `.${childClass(component, child)}`, true));
      continue;
    }
    // An icon child is the svg of the button at the size of its look, which keeps its size in the row.
    if (child.kind === "icon") {
      // An icon of a color of its own draws in it, and an icon that turns turns over the duration of its turn while its state is set.
      const { turn } = child.look;
      rules.push(`${selector} > svg{width:${pageLength(child.look.size)};height:${pageLength(child.look.size)};flex:none${
        tint(child.look.color) === null ? "" : `;color:${tint(child.look.color)}`}${turn?.duration === undefined ? "" : `;transition:transform var(--${turn.duration})`}}`);
      if (turn !== undefined) rules.push(`${selector}${flagState(component, turn.state).selector} > svg{transform:rotate(${turn.angle}deg)}`);
      continue;
    }
    // A slot child lays its parts in a row at its center at the end of the button (.c-nav-i .end of the design), a gap apart; its lead
    // hides while it is empty and while its state is set.
    // The slot of a column stands across the width of the button, a column of its parts (F1987-40.01).
    if (child.kind === "slot" && component.look.direction === "column") {
      rules.push(`.${childClass(component, child)}{display:flex;flex-direction:column;align-self:stretch}`);
      continue;
    }
    if (child.kind === "slot") {
      rules.push(`.${childClass(component, child)}{display:flex;align-items:center;margin-inline-start:auto${child.look?.fixed === true ? ";flex:none" : ""}${
        child.look?.gap === undefined ? "" : `;gap:var(--${child.look.gap})`}}`);
      const { lead } = child;
      if (lead !== undefined) {
        const own = [...pageDeclarations(component, lead.look ?? {}), ...(pageColor(component, lead.look?.color) === null ? [] : [`color:${pageColor(component, lead.look.color)}`])];
        if (own.length > 0) rules.push(`.${childClass(component, lead)}{${own.join(";")}}`);
        rules.push(`.${childClass(component, lead)}:empty{display:none}`, `${selector}${flagState(component, lead.unless).selector} .${childClass(component, lead)}{display:none}`);
      }
      continue;
    }
    // An svg child draws the lines of its elements in the color of the button at its named stroke.
    if (child.kind === "svg") {
      rules.push(`${selector} > svg{width:${pageLength(child.look.size)};height:${pageLength(child.look.size)};flex:none;fill:none;stroke:currentColor;`
        + `stroke-width:var(--icon-stroke-${child.look.stroke});stroke-linecap:round;stroke-linejoin:round${row ? ";color:var(--fg)" : ""}}`);
      continue;
    }
    const own = [...pageDeclarations(component, child.look), ...(tint(child.look.color) === null ? [] : [`color:${tint(child.look.color)}`]),
      ...(child.place === "end" ? ["margin-inline-start:auto"] : [])];
    if (own.length > 0) rules.push(`.${childClass(component, child)}{${own.join(";")}}`);
  }
  return rules;
}

/** The rules of a text or a button on the page. */
function pageTextRules(component) {
  const page = component.targets.page;
  const selector = component.parts.kind === "button" ? `button.${page.class}` : `.${page.class}`;
  // A button of children lays them in a row at its center, its gap apart.
  const children = childrenOf(component);
  const row = children === undefined ? [] : [...(component.look.reset === "font" ? ["font:inherit", "letter-spacing:inherit"] : []), "display:flex", ...(component.look.direction === "column" ? ["flex-direction:column"] : []), "align-items:center", ...(component.look.fixed === true ? ["flex:0 0 auto"] : []),
    ...(component.look.gap === undefined ? [] : [`gap:var(--${component.look.gap})`]),
    ...(component.look.after === undefined ? [] : [`margin:0 0 ${pageLength(component.look.after)}`])];
  const declarations = [...row, ...pageDeclarations(component, lookOf(component, "page")), ...pageBox(component, component.look)];
  // The browser gives h<level> and p a margin, and mygo and gpuikit draw no space around a text, so a heading and a paragraph take none.
  if (["heading", "paragraph"].includes(component.role) || component.targets.page.tag === "pre") declarations.push("margin:0");
  // A button part draws no box of the system: no border, no background and no padding, and a press shows the pointer. A part with a
  // state of a border keeps a transparent line as wide as bw, so the state does not move what is around it.
  const edged = drawsOver(component, "border") || component.look.edge === true;
  // A button part keeps the padding of its look; a part of a height of a modifier counts its border and its padding in the height.
  // A button of children may fill and frame its box at rest, as the toggle of a tab overlay does.
  const rest = children === undefined ? {} : component.look;
  if (component.parts.kind === "button") {
    // A button of a box draws its fill and its corner by pageBox, in place of no background (F1987-6.26).
    const fill = component.look.fill !== undefined;
    declarations.push(edged ? `border:var(--bw) solid ${rest.border === undefined ? "transparent" : cssColor(rest.border)}` : "border:0",
      ...(fill ? [] : [`background:${rest.background === undefined ? "none" : cssColor(rest.background)}`]), ...(component.look.padding === undefined ? ["padding:0"] : []));
  }
  // A button part takes the corner of its look, a radius step or a chrome metric.
  if (component.parts.kind === "button" && component.look.radius !== undefined && component.look.fill === undefined) declarations.push(`border-radius:${pageLength(component.look.radius)}`);
  // The height of a button of children counts its border and its padding, as the height of a modifier does.
  const height = children === undefined ? undefined : component.look.height;
  if (typeof height === "string") declarations.push(`height:var(--${height})`);
  else if (height !== undefined) {
    declarations.push(height.space === "u-0" ? `height:var(--line-${height.text})` : `height:calc(var(--line-${height.text}) + var(--${height.space}) + var(--${height.space}))`);
  }
  if (boxed(component) || height !== undefined) declarations.push("box-sizing:border-box");
  // A button of children lays its row at the start, so a box of a modifier centers the row, as a button of the page centers its text.
  if (children !== undefined && boxed(component)) declarations.push("justify-content:center");
  const color = pageColor(component, component.look.color);
  if (color !== null) declarations.push(`color:${color}`);
  if (component.behaviors.includes("press")) declarations.push("cursor:pointer");
  const rules = [`${selector}{${declarations.join(";")}}`];
  if (component.look.selectable === true) rules.push(`${selector}::selection{background:${cssColor(SELECTION)}}`);
  // A rule fills the box for each value of its tone.
  const tone = toneOf(component);
  if (tone !== undefined) {
    // A tone of objects sets the color of the text with the fill (F1987-6.26).
    for (const [value, token] of Object.entries(tone.tones)) {
      const color = toneToken(token, "color");
      const border = toneToken(token, "border");
      rules.push(`${selector}[data-${tone.name}=${JSON.stringify(value)}]{background:${cssColor(toneToken(token, "fill"))}${color === undefined ? "" : `;color:${cssColor(color)}`}${border === undefined ? "" : `;border-color:${cssColor(border)}`}}`);
    }
  }
  // Each child draws its text in its own look, its color or that of the button, and a child placed at the end takes the free space before it.
  rules.push(...pageChildRules(component, children ?? [], selector, false));
  const over = (look) => pageOver(component, look);
  // The modifiers draw before the states, so a state draws over a modifier.
  // The sizes of a modifier: the text size, the height of a text step and a space step, the padding, the width and a square box.
  const sizes = (look) => {
    const out = [];
    if (look.size !== undefined) out.push(`font-size:${pageLength(look.size)}`);
    if (look.font !== undefined) out.push(`font-family:var(--${look.font})`);
    if (look.mono === true) out.push("font-family:var(--font-mono)");
    // A height of a chrome metric is the height that the design gives a placement; the width fill is the chrome metric fill.
    if (look.height !== undefined) out.push(pageHeight(look.height));
    out.push(...pageStructure(look));
    if (look.square === true) out.push("aspect-ratio:1");
    // A wrap of a modifier cuts the text to one line, at its start in a box that runs right to left (F1987-9.25).
    if (ELIDES.includes(look.wrap)) out.push("min-width:0", "overflow:hidden", "text-overflow:ellipsis", "white-space:nowrap");
    if (look.wrap === "elide-start") out.push("direction:rtl", "text-align:left");
    return out;
  };
  // The rule of the class of a flag modifier of a text is that class alone, as .set-value--mono, which draws over the rule of the text,
  // whose selector is its class alone, by its place after it; a button names its tag, and a choice is a data attribute of the class.
  const marked = (each) => (each.held !== undefined ? `${each.held} ${selector}`
    : component.parts.kind !== "button" && each.page.startsWith(".") ? each.page : `${selector}${each.page}`);
  for (const each of overLooks(component).filter((each) => each.state === undefined)) {
    const declarations = [over(each.look), ...sizes(each.look)].filter((part) => part !== "");
    if (declarations.length > 0) rules.push(`${marked(each)}{${declarations.join(";")}}`);
    // The slot of a modifier widens the svg child, which holds its elements at its size at the center (F1987-6.35).
    if (each.look.slot !== undefined) rules.push(`button${each.page} > svg{width:var(--${each.look.slot})}`);
  }
  // The states draw in the order of the spec, a later state over an earlier one, as the design orders its rules of one weight
  // (.br-row:hover before .br-row.sel, F1987-6.35).
  // A disabled part draws no hover, as the design draws its hover by :hover:not(:disabled) (F1987-6.15).
  // A selected part draws no hover either, as the design draws .c-nav-i.on after .c-nav-i:hover (F1987-7.38).
  const enabled = quietStates(component).map((state) => `:not(${flagState(component, state.state).selector})`).join("");
  // The highlighted state of a button of the behavior focus is the focus of the keys, which it draws without an outline in place of the
  // focus of a part.
  const focus = component.behaviors.includes("focus");
  for (const state of component.states) {
    const keys = focus && state.state === "highlighted";
    const stateSelector = Object.hasOwn(FLAG_STATES, state.state) ? `${selector}${flagState(component, state.state).selector}${keys ? `,${selector}:focus-visible` : ""}`
      : `${selector}:${state.state}${state.state === "hover" ? enabled : ""}`;
    // A state that draws nothing over the look, as the state expanded that only turns an icon, writes no rule.
    if (keys || over(state.look) !== "") rules.push(`${stateSelector}{${keys ? "outline:0;" : ""}${over(state.look)}}`);
  }
  // A modifier draws over the hover after the hover of the part.
  // A size modifier of a button of children sets the text size of its text children, whose own rule of the look is less specific (F1987-7.100).
  for (const each of overLooks(component).filter((item) => item.state === undefined && item.look.size !== undefined)) {
    for (const child of children ?? []) if (child.kind === "text") rules.push(`${selector}${each.page} > .${childClass(component, child)}{font-size:${pageLength(each.look.size)}}`);
  }
  for (const each of modifierHovers(component)) rules.push(`${marked(each)}:hover${enabled}{${over(each.hover)}}`);
  // A press part that the keys focus draws the focus of a part in place of the ring of the browser.
  if (component.behaviors.includes("press") && !focus) rules.push(pageFocus(`${selector}:focus-visible`));
  // A part of the frame zooms by the frame text factor while the root holds it, as a row of the frame does, unless its container zooms.
  if (zooms(component)) rules.push(`:root[data-frame-text] ${selector}{zoom:var(--frame-text)}`);
  return rules.join("\n");
}

// ---- mygo ----------------------------------------------------------------------------------------------------------------------------

/** The Go name of a declared name: statusbar-text is statusbarText, and fg2 with upper is Fg2. */
const goName = (name, upper = false) => {
  const camel = name.replace(/-(\w)/g, (_, ch) => ch.toUpperCase());
  return upper ? camel[0].toUpperCase() + camel.slice(1) : camel;
};

/** Wraps a comment text into lines of at most 140 columns that start with prefix. */
function commentLines(prefix, text) {
  const lines = [];
  let line = prefix;
  for (const word of text.split(" ")) {
    if (line !== prefix && `${line} ${word}`.length > 140) {
      lines.push(line);
      line = prefix;
    }
    line = line === prefix ? `${prefix} ${word}` : `${line} ${word}`;
  }
  lines.push(line);
  return lines;
}

/** The Go color of a look: a color parameter by its name, a theme token from the palette of the shell. */
function goColor(component, value) {
  if (typeof value === "object") {
    if (value.chrome !== undefined) return `ui.Hex(s.options.Declared.ChromeValue(${JSON.stringify(value.chrome)}))`;
    if (value.hue !== undefined) return `hueColor(${value.hue}, s.chromePercent(${JSON.stringify(value.saturation)}), s.chromePercent(${JSON.stringify(value.lightness)}))`;
    // A mix of a chrome share mixes at the percentage of the metric (F1987-6.20).
    if (value.mix !== undefined && !isStep(value.mix)) return `mixed(${goColor(component, value.of)}, ${goColor(component, value.with)}, s.chromePercent(${JSON.stringify(value.mix)}))`;
    return value.mix !== undefined ? `s.mix(${goColor(component, value.of)}, ${JSON.stringify(value.mix)}, ${goColor(component, value.with)})`
      : isStep(value.alpha) ? `s.alpha(${goColor(component, value.of)}, ${JSON.stringify(value.alpha)})`
        : `faded(${goColor(component, value.of)}, s.chromePercent(${JSON.stringify(value.alpha)}))`;
  }
  // The theme color inset is fg at inset-mix over the background, as the hover of the head buttons draws it.
  if (value === "inset") return "faded(s.palette.Fg, s.metrics.insetMix)";
  // A color of a tone is the variable color, which the switch on the tone sets (F1987-6.26).
  if (component.params.some((param) => param.name === value && param.kind === "tone")) return "color";
  if (value === "none") return "ui.Transparent";
  return component.params.some((param) => param.name === value && param.kind === "color") ? value : `s.palette.${goName(value, true)}`;
}

/** The Go value of a length of a look in mygo: a step of the scale of the shell, or a chrome metric, at the frame factor when frame. */
/**
 * The fields of the metrics struct of the mygo shell (packages/workbench-mygo/src/shell.go), which the shell fills by hand: a chrome
 * metric that it lacks is read by its declared number in pixels (F1987-27).
 */
// The metrics of the shell of four sides ([4]float32), a padding of one chrome metric of several values (notice-filter-pad 0 9px).
const GO_METRIC_SIDES = new Set();
const GO_METRIC_FIELDS = (() => {
  let text;
  try {
    text = readFileSync(join(ROOT, "packages/workbench-mygo/src/shell.go"), "utf8");
  } catch {
    return new Set();
  }
  const body = /\ntype metrics struct \{\n([\s\S]*?)\n\}/.exec(text)?.[1] ?? "";
  const fields = new Set();
  // A field is a length only when its group is of the type float32: the names of a group run over lines up to the line of its type.
  let group = [];
  for (const line of body.split("\n")) {
    const code = line.replace(/\/\/.*$/, "").trim();
    if (code === "") continue;
    const typed = /^(.*?)\s+(float32|string|int|bool|[*\w.\[\]]+)$/.exec(code);
    group.push(...(typed === null ? code : typed[1]).split(",").map((name) => name.trim()).filter((name) => /^\w+$/.test(name)));
    if (typed === null) continue;
    if (typed[2] === "float32") for (const name of group) fields.add(name);
    if (typed[2] === "[4]float32") for (const name of group) GO_METRIC_SIDES.add(name);
    group = [];
  }
  return fields;
})();

const goLength = (value, frame = false) => {
  // A length of the frame is the length times the frame factor of the shell.
  if (frame) return `s.frameLength(${goLength(value)})`;
  if (typeof value === "object") return `${goLength(value.of)} * s.step(${JSON.stringify(value.ratio)})`;
  if (isStep(value)) return `s.step(${JSON.stringify(value)})`;
  return GO_METRIC_FIELDS.has(goName(value)) ? `s.metrics.${goName(value)}` : `float32(s.options.Declared.ChromeNumber(${JSON.stringify(value)}, "px"))`;
};

/** The builder calls of a wrap of a text in mygo, which goText draws for its look and a modifier of a wrap for itself (F1987-9.25). */
function goWrap(wrap) {
  if (wrap === "wrap") return ".Wrap()";
  // A text anywhere shrinks to any width, and its lines break a word that no line holds, as overflow-wrap anywhere.
  if (wrap === "anywhere") return ".Wrap().MinWidth(0).Shrink(1)";
  if (wrap === "ellipsis") return '.SingleLine().Ellipsis("…").MinWidth(0).Shrink(1)';
  if (wrap === "elide-start") return '.SingleLine().Ellipsis("…").EllipsisStart().MinWidth(0).Shrink(1)';
  return "";
}

/** The builder chain of a text of a look in mygo, after ui.Text. */
function goText(component, look, weight = undefined, size = undefined, font = undefined, frame = false) {
  let chain = "";
  // A text of the frame reads each length and text size at the frame factor.
  const length = (value) => goLength(value, frame);
  const scaled = (value) => (frame ? `s.frameLength(${value})` : value);
  if (look.grow === 1) chain += ".Grow(1)";
  if (look.wrap === "none") chain += ".SingleLine()";
  if (look.wrap === "wrap") chain += ".Wrap()";
  // A text anywhere shrinks to any width, and its lines break a word that no line holds, as overflow-wrap anywhere.
  if (look.wrap === "anywhere") chain += ".Wrap().MinWidth(0).Shrink(1)";
  // A text pre keeps its lines, which ui.Text does, and wraps each as anywhere.
  if (look.wrap === "pre") chain += ".Wrap().MinWidth(0).Shrink(1)";
  if (look.selectable === true) chain += `.Selectable().SelectionColor(${goColor(component, SELECTION)})`;
  if (look.underline === true) chain += ".Underline()";
  if (look.wrap === "ellipsis") chain += '.SingleLine().Ellipsis("…").MinWidth(0).Shrink(1)';
  if (look.wrap === "elide-start") chain += '.SingleLine().Ellipsis("…").EllipsisStart().MinWidth(0).Shrink(1)';
  // A modifier of the mono font gives the font in the variable font.
  if (font !== undefined) chain += `.Font(${font})`;
  else if (look.font !== undefined) chain += `.Font(s.options.Declared.ChromeValue(${JSON.stringify(look.font)}))`;
  else if (look.mono === true) chain += '.Font(s.fontStack("mono-system"))';
  // A modifier of the size gives the text size in the variable size, and the line follows it.
  if (look.size !== undefined) chain += `.FontSize(${size ?? length(look.size)})`;
  // A modifier of the size gives the size of a scale look in the variable size too (F1987-9.23).
  if (look.scale !== undefined) chain += `.FontSize(${size ?? scaled(goScale(look.scale))})`;
  // The line of a box of a height is the height, which the method holds in height (F1987-6.23).
  if (look.height !== undefined && isBox(look)) chain += ".FixedLineHeight(height)";
  if (look.line !== undefined && isStep(look.line)) chain += `.FixedLineHeight(${length(look.line)})`;
  else if (look.line !== undefined) {
    // The line of a scale multiplies the text size of the shell at that step.
    const base = size ?? (look.scale !== undefined ? scaled(goScale(look.scale)) : length(look.size));
    // A chrome line other than line-height is a line of whole points (the caption line of the design), rounded up (lineUp).
    chain += look.line === "line-height" ? `.FixedLineHeight(lineBox(${base}, s.metrics.${goName(look.line)}))` : `.FixedLineHeight(s.lineUp(${base}, s.metrics.${goName(look.line)}))`;
  }
  if (weight !== undefined) chain += `.FontWeight(${weight})`;
  else if (look.weight !== undefined) chain += `.FontWeight(${goWeight(look.weight)})`;
  // The tracking is its em share of the text size, as CSS letter-spacing of an em length.
  if (look.tracking !== undefined) {
    const base = size ?? (look.scale !== undefined ? scaled(`s.text${goName(scaleStep(look.scale), true)}()`) : length(look.size));
    chain += `.LetterSpacing(${base} * float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.tracking)}, "em")))`;
  }
  return chain;
}

/**
 * The builder chain of the structure fields of a look in mygo: each step of the shell, and 0 for u-0. The box of a text draws the padding
 * of the look around the text, so the text itself takes none.
 */
/**
 * The mygo call of a width key of a look: FillWidth for the width fill (F1987-6.68), the percent of a ratio of the scale of the width of
 * the holder (F1987-6.85), else the call of its length.
 */
const goWidth = (look, key, frame) => {
  const call = `${key[0].toUpperCase()}${key.slice(1)}`;
  if (key === "width" && look[key] === "fill") return ".FillWidth()";
  if (typeof look[key] === "object") return `.${call}Percent(100 * s.step(${JSON.stringify(look[key].ratio)}))`;
  return `.${call}(${goLength(look[key], frame)})`;
};

// The padding of a box is drawn by its box (a text or a button of a box), and a field or a row draws its own padding inside its border, so a
// caller names box (F1987-9.02).
function goStructure(look, frame = false, depth = "depth", box = false) {
  let chain = "";
  const length = (step) => (step === "u-0" ? "0" : goLength(step, frame));
  const whole = Array.isArray(look.padding) && look.padding.length === 1 && GO_METRIC_SIDES.has(goName(look.padding[0])) ? goName(look.padding[0]) : null;
  const sides = look.padding === undefined ? [] : whole !== null
    ? [0, 1, 2, 3].map((side) => (frame ? `s.frameLength(s.metrics.${whole}[${side}])` : `s.metrics.${whole}[${side}]`))
    : paddingSides(look.padding).map(length);
  // An indent grows the left side by its step for each level of the depth: mygo has no writing direction, so the start side is the left.
  // gofmt writes a sum among the arguments of a call without spaces.
  if (look.indent !== undefined) sides[3] = `${sides[3] === "0" ? "" : `${sides[3]}+`}float32(${depth})*${goLength(look.indent, frame)}`;
  if (look.padding !== undefined && !box) chain += `.Padding(${sides.join(", ")})`;
  if (look.margin !== undefined) chain += `.Margin(${paddingSides(look.margin).map(length).join(", ")})`;
  // The widths of a box are those of the box, which the method draws around the text.
  if (!box) for (const key of WIDTH_KEYS) if (look[key] !== undefined) chain += goWidth(look, key, frame);
  // A part that shrinks has the least size zero in that axis; a ui node keeps the least size of its content otherwise, as flex items do.
  if (look.shrink === "width" || look.shrink === "both") chain += ".MinWidth(0)";
  if (look.shrink === "height" || look.shrink === "both") chain += ".MinHeight(0)";
  // The opacity of a button of children is a chrome ratio of its look, as the page and gpuikit draw it (F1987-20.00).
  if (look.opacity !== undefined) chain += `.Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.opacity)}, "")))`;
  return chain;
}

/** The call of the self alignment of a look in mygo, on the outer element of a text or a row (F1987-6.83). */
const goSelf = (look) => (look.alignSelf === undefined ? "" : `.AlignSelf(ui.${SELF_ALIGNS[look.alignSelf].mygo})`);

/** The Go value of a weight of a look: a step of the scale of the shell, a declared chrome metric, or a number. */
const goWeight = (value) => (isStep(value) ? `s.weight(${JSON.stringify(value)})`
  : typeof value === "string" ? `int(s.options.Declared.ChromeNumber(${JSON.stringify(value)}, ""))` : String(value));

/** The parameters of a Go function as Go writes them: consecutive parameters of one type share it. */
function goParams(params) {
  const groups = [];
  for (const [name, type] of params) {
    if (groups.length > 0 && groups.at(-1).type === type) groups.at(-1).names.push(name);
    else groups.push({ names: [name], type });
  }
  return groups.map(({ names, type }) => `${names.join(", ")} ${type}`).join(", ");
}

// The plus of a sum in an argument of a chain, which gofmt spaces by the calls after it (goSpaced).
const GO_PLUS = "\u0000+\u0000";

/** The number of the arguments of the outermost call of a call text .Name(args). */
function goArgCount(call) {
  let depth = 0;
  let count = 1;
  for (const ch of call.slice(call.indexOf("(") + 1, -1)) {
    if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    else if (ch === ")" || ch === "]" || ch === "}") depth -= 1;
    else if (ch === "," && depth === 0) count += 1;
  }
  return count;
}

/**
 * A chain of calls with each sum of GO_PLUS as gofmt prints it: a call that a later call of several arguments holds prints its sum
 * without spaces, and else with spaces.
 */
function goSpaced(chain) {
  const calls = [];
  let depth = 0;
  let start = 0;
  for (let at = 0; at < chain.length; at += 1) {
    const ch = chain[at];
    if (ch === "(") depth += 1;
    else if (ch === ")") depth -= 1;
    else if (ch === "." && depth === 0 && at > start) calls.push(chain.slice(start, at)), start = at;
  }
  calls.push(chain.slice(start));
  return calls.map((call, at) => call.replaceAll(GO_PLUS, calls.slice(at + 1).some((later) => goArgCount(later) > 1) ? "+" : " + ")).join("");
}

/**
 * The draw method of a field: a text input of the value that the caller keeps, the element of its name, which it returns so the caller
 * reads its events. The variables of the colors hold the look; the hover sets them while no focus, no modifier and no state of a flag
 * holds, and then each modifier and each state of a flag sets them while the caller chooses it.
 */
/**
 * The flag parameters of a mygo field: a run of flags shares its type, and the flag that checks the value is a function of the text, named
 * with the suffix Of, which the field calls on the value after the edit of the frame (F1987-7.79).
 */
function goFlags(flags, check) {
  const out = [];
  let run = [];
  for (const name of flags) {
    if (name !== check) run.push(name);
    else {
      if (run.length > 0) out.push(`${run.join(", ")} bool`);
      run = [];
      out.push(`${name}Of func(string) bool`);
    }
  }
  if (run.length > 0) out.push(`${run.join(", ")} bool`);
  return out;
}

function goField(component) {
  const element = component.params.find((param) => param.name === component.element);
  const value = component.parts.value;
  const placeholder = component.parts.placeholder;
  const look = lookOf(component, "mygo");
  const strings = paramsOf(component, "text").map((param) => param.name).filter((name) => name !== value);
  const colors = paramsOf(component, "color").map((param) => param.name);
  const flags = paramsOf(component, "flag").map((param) => param.name);
  const choices = paramsOf(component, "choice").map((param) => param.name);
  // The rows and the maximum length of a field are counts, 0 while absent (F1987-6.39).
  const counts = paramsOf(component, "number").map((param) => param.name);
  const hover = component.states.find((state) => state.state === "hover");
  const overs = overLooks(component);
  const params = [`${element.name} string`, `${value} *string`, ...(strings.length > 0 ? [`${strings.join(", ")} string`] : []),
    ...(colors.length > 0 ? [`${colors.join(", ")} ui.Color`] : []), ...goFlags(flags, component.parts.check),
    ...(counts.length > 0 ? [`${counts.join(", ")} int`] : []), ...(choices.length > 0 ? [`${choices.join(", ")} string`] : [])];
  const { secret, lines: several, maxLength, label, check } = component.parts;
  // A spin button has the role of a stepper, which the role table names spinbutton and whose increment and decrement are Up and Down.
  const spin = component.role === "spinbutton";
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}, a text input of ${value} in the color ${colorWords(look.color)}. It is the element ${element.name}; the caller keeps ${value} and reads the field that it returns.${spin ? " It is a spin button, and the step that it returns is 1 for the key Up, -1 for Down and 0 for none, which the caller runs." : ""}`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${params.join(", ")}) ${spin ? "(ui.Element, int)" : "ui.Element"} {`,
    // A field of lines is a text area of at least one row, as high as its text up to maxRows.
    ...(several === undefined ? [`\tfield := s.binder.Bound(ui.TextInputBase(c, ${value}), ${element.name})`]
      : ["\tbase := ui.TextInputBase", `\tif ${several.rows} >= 1 {`, "\t\tbase = ui.TextAreaBase", "\t}", `\tfield := s.binder.Bound(base(c, ${value}), ${element.name})`,
        `\tif ${several.rows} >= 1 {`, `\t\tfield.Lines(${several.rows}, max(${several.rows}, ${several.maxRows ?? several.rows}))`, "\t}"]),
    ...(spin ? ["\tfield.Role(ui.RoleStepper)"] : []),
    ...(secret === undefined ? [] : [`\tif ${secret} {`, "\t\tfield.Password()", "\t}"]),
    ...(maxLength === undefined ? [] : [`\tif ${maxLength} > 0 {`, `\t\tfield.MaxLength(${maxLength})`, "\t}"]),
    ...(label === undefined ? [] : [`\tif ${label} != "" {`, `\t\tfield.Label(${label})`, "\t}"]),
    // The base takes the key of the frame into the value, so a checked flag reads the value after it, in the same frame (F1987-7.79).
    ...(check === undefined ? [] : [`\t${check} := ${check}Of != nil && ${check}Of(*${value})`]),
  ];
  // The colors that the hover, a modifier or a state draws are variables that start at the look.
  const drawn = (key) => drawsOver(component, key);
  // The weight starts at the weight of the look, or the regular weight of a look of none.
  const variables = [["color", "color", look.color && goColor(component, look.color)], ["weight", "weight", goWeight(look.weight ?? "weight-regular")],
    ["background", "background", look.background && goColor(component, look.background)], ["border", "edge", look.border && goColor(component, look.border)],
    // The opacity starts whole.
    ["opacity", "opacity", "float32(1)"]]
    // A field of a border draws the line of its focus as its border, so its border is a variable (F1987-6.38).
    .filter(([key, , base]) => base !== undefined && (key === "opacity" ? component.states.some((state) => state.look.opacity !== undefined) : drawn(key) || key === "border"));
  const valueOf = (key, variable, base) => (variables.some(([each]) => each === key) ? variable : goColor(component, base));
  if (variables.length > 0) {
    lines.push(`\t${variables.map(([, variable]) => variable).join(", ")} := ${variables.map(([, , base]) => base).join(", ")}`);
  }
  // The ring of the focus of a field of a border, which a modifier may color (F1987-6.38).
  if (look.border !== undefined) lines.push(`\tring := ${goColor(component, FOCUS.ring)}`);
  // The font and the text size of a modifier replace those of the look, so the field reads them from the variables font and size.
  const fontOf = (each) => (each.mono === true ? 's.fontStack("mono-system")' : `s.options.Declared.ChromeValue(${JSON.stringify(each.font)})`);
  const fonted = modifies(component, "font") || modifies(component, "mono");
  const sized = modifies(component, "size");
  const typed = [...(fonted ? [["font", fontOf(look)]] : []), ...(sized ? [["size", goLength(look.size)]] : [])];
  if (typed.length > 0) lines.push(`\t${typed.map(([variable]) => variable).join(", ")} := ${typed.map(([, base]) => base).join(", ")}`);
  const assign = (over, indent) => {
    const names = [];
    const values = [];
    for (const [key, variable] of [["color", "color"], ["weight", "weight"], ["background", "background"], ["border", "edge"], ["opacity", "opacity"]]) {
      if (over[key] === undefined) continue;
      names.push(variable);
      values.push(key === "weight" ? goWeight(over[key]) : key === "opacity" ? goLength(over[key]) : goColor(component, over[key]));
    }
    if (over.font !== undefined || over.mono === true) names.push("font"), values.push(fontOf(over));
    if (over.size !== undefined) names.push("size"), values.push(goLength(over.size));
    if (over.ring !== undefined) names.push("ring"), values.push(goColor(component, over.ring));
    return names.length === 0 ? [] : [`${indent}${names.join(", ")} = ${values.join(", ")}`];
  };
  const free = (hover === undefined ? [] : hoverHolds(component, hover)).map((each) => (each.go.includes(" == ") ? ` && ${each.go.replace(" == ", " != ")}` : ` && !${each.go}`)).join("");
  if (hover !== undefined) {
    lines.push(...commentLines("\t//", `The hover draws ${hoverText(hover)}${hover.design === undefined ? "" : ` (${hover.design})`} while no focus, no modifier and no state of a flag holds.`),
      `\tif field.Hovered() && !field.Focused()${free} {`, ...assign(hover.look, "\t\t"), "\t}");
  }
  // The focus draws its line as the border of the field, under the border of a modifier (F1987-6.38).
  if (look.border !== undefined) lines.push("\tif field.Focused() {", `\t\tedge = ${goColor(component, FOCUS.edge)}`, "\t}");
  for (const each of overs) {
    const set = assign(each.look, "\t\t");
    if (set.length > 0) lines.push(`\tif ${each.go} {`, ...set, "\t}");
  }
  const height = look.height === undefined ? "" : typeof look.height === "string" ? `.Height(${goLength(look.height)})`
    : `.Height(${goLength(`line-${look.height.text}`)}${look.height.space === "u-0" ? "" : `${GO_PLUS}2*${goLength(look.height.space)}`})`;
  const weighted = variables.some(([key]) => key === "weight");
  const { color, background, border, radius, ...text } = look;
  const own = { ...text, ...(weighted ? { weight: undefined } : {}), ...(fonted ? { font: undefined, mono: undefined } : {}), ...(sized ? { size: undefined } : {}) };
  // A field draws its own border and padding, so its look is no box of a text whose padding the box takes (F1987-6.12).
  let chain = `${height}${goStructure({ ...look, border: undefined, fill: undefined })}${fonted ? ".Font(font)" : ""}${sized ? ".FontSize(size)" : ""}${goText(component, own)}${weighted ? ".FontWeight(weight)" : ""}`;
  if (color !== undefined) chain += `.TextColor(${valueOf("color", "color", color)})`;
  if (look.placeholder !== undefined) chain += `.PlaceholderColor(${goColor(component, look.placeholder)})`;
  if (background !== undefined) chain += `.Background(${valueOf("background", "background", background)})`;
  if (border !== undefined) chain += `.Border(s.palette.BorderWidth, ${valueOf("border", "edge", border)})`;
  if (radius !== undefined) chain += `.Radius(${goLength(radius)})`;
  if (variables.some(([key]) => key === "opacity")) chain += ".Opacity(opacity)";
  if (placeholder !== undefined) chain += `.Placeholder(${placeholder})`;
  if (look.align === "end") chain += ".TextAlign(ui.End)";
  // A field of no border is bare in the row that holds it, which draws its focus (F1987-6.12).
  const bare = border === undefined;
  if (bare) chain += ".FocusRing(false)";
  chain += flagStates(component).map((state) => flagState(component, state.state).mygo(flagOf(component, state.state).name)).join("");
  if (chain !== "") lines.push(`\tfield${goSpaced(chain)}`);
  // An explicit cursor of the element takes the place of the text cursor of an editable element (mygo ui/runtime.go:1471).
  const cursors = [...(hover === undefined ? [] : [{ go: `field.Hovered() && !field.Focused()${free}`, look: hover.look }]), ...overs];
  for (const each of cursors.filter((item) => item.look.cursor !== undefined)) lines.push(`\tif ${each.go} {`, "\t\tfield.Cursor(ui.CursorNotAllowed)", "\t}");
  // The field draws the focus of a part while it holds the focus, by mouse or by key, as the page draws it at :focus.
  if (!bare) lines.push(`\ts.edgeFocus(field, field.Focused(), ${radius === undefined ? "0" : goLength(radius)}, ring)`);
  // The keys Up and Down step a spin button, as the arrows step an input of the type number on the page; a disabled field takes no key.
  if (spin) lines.push("\tstep := 0", "\tif field.Shortcut(0, ui.KeyUp) {", "\t\tstep = 1", "\t}", "\tif field.Shortcut(0, ui.KeyDown) {", "\t\tstep = -1", "\t}", "\treturn field, step", "}");
  else lines.push("\treturn field", "}");
  return lines.join("\n");
}

/**
 * The draw method of a range: a SliderBase of the value that the caller keeps, the element of its name, as tall as its track and padded by
 * half the thumb, which paints the track, the fill and the thumb and which it returns so the caller reads its events. A disabled range
 * keeps its opacity, which only its state draws, and draws the focus of a part while the keys focus it (F1987-6.10).
 */
function goRange(component) {
  const element = component.params.find((param) => param.name === component.element);
  const { value, min, max, step, label } = component.parts;
  const { height, radius, minWidth, cursor, track, fill, thumb } = component.look;
  const numbers = component.params.filter((param) => param.kind === "number" && param.name !== value).map((param) => param.name);
  const flag = flagOf(component, "disabled");
  const disabled = flagStates(component).find((state) => state.state === "disabled");
  const { change } = component.parts;
  const params = [`${element.name} string`, `${value} *float64`, `${numbers.join(", ")} float64`, `${label} string`, ...(flag === undefined ? [] : [`${flag.name} bool`]),
    ...(change === undefined ? [] : [`${change} func(value float64, done bool)`])];
  let chain = `s.binder.Bound(ui.SliderBase(c, ${value}, ${min}, ${max}), ${element.name})${step === undefined ? "" : `.Step(${step})`}.Label(${label}).Grow(1)`;
  if (minWidth !== undefined) chain += `.MinWidth(${goLength(minWidth)})`;
  chain += ".Height(height).HitOutset(reach).PaddingX(thumb / 2)";
  if (cursor === "pointer") chain += ".Cursor(ui.CursorPointer)";
  if (flag !== undefined) chain += `.Disabled(${flag.name}).DimDisabled(false)`;
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}, a range of ${value} from ${min} to ${max} on a track in ${colorWords(track)} filled in ${colorWords(fill)} up to the value, with a thumb in ${colorWords(thumb.color)}. It is the element ${element.name}; the caller keeps ${value} and reads the range that it returns.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${params.join(", ")}) ui.Element {`,
    `\theight, radius, thumb, ring := ${goLength(height)}, ${goLength(radius)}, ${goLength(thumb.diameter)}, ${goLength(thumb.ring)}`,
    "\t// The range is as tall as its track, and takes the pointer over the thumb that stands out of it.",
    "\treach := (thumb - height) / 2",
    `\tslider := ${chain}`,
    `\tshare := float32((*${value} - ${min}) / (${max} - ${min}))`,
    "\tslider.Draw(func(p *ui.Painter, r ui.Rect) {",
    "\t\t// The track, and its part up to the value.",
    `\t\tp.Fill(r, ${goColor(component, track)}, radius)`,
    `\t\tp.Fill(ui.Rect{X: r.X, Y: r.Y, W: r.W * share, H: r.H}, ${goColor(component, fill)}, radius)`,
    "\t\t// The thumb moves inside the track: its center runs from half its diameter after the start to half its diameter before the end.",
    "\t\tcx, cy := r.X+(r.W-thumb)*share+thumb/2, r.Y+r.H/2",
    "\t\tcircle := func(d float32, color ui.Color) {",
    "\t\t\tp.Fill(ui.Rect{X: cx - d/2, Y: cy - d/2, W: d, H: d}, color, d/2)",
    "\t\t}",
    ...(thumb.edge === undefined ? [] : [`\t\tcircle(thumb+2*s.palette.BorderWidth, ${goColor(component, thumb.edge)})`]),
    `\t\tcircle(thumb, ${goColor(component, thumb.ringColor)})`,
    `\t\tcircle(thumb-2*ring, ${goColor(component, thumb.color)})`,
    "\t})",
  ];
  // The state disabled draws its opacity and its cursor while its flag is set.
  const over = `${disabled?.look.opacity === undefined ? "" : `.Opacity(${goLength(disabled.look.opacity)})`}${disabled?.look.cursor === undefined ? "" : `.Cursor(${goCursor(disabled.look.cursor)})`}`;
  if (over !== "") lines.push(`\tif ${flag.name} {`, `\t\tslider${over}`, "\t}");
  lines.push("\ts.partFocus(slider, slider.FocusVisible(), radius)");
  // The change runs with the value at each move of a press, done at its release unless the press is canceled, and done at a change of
  // the keys; the range keeps whether it was pressed on its element (F1987-30.12).
  if (change !== undefined) {
    lines.push(`\tif ${change} != nil {`, '\t\tpressed := ui.Local(slider, "pressed", func() bool { return false })', "\t\tswitch {",
      "\t\tcase slider.Pressed():", "\t\t\t*pressed = true", "\t\t\tif slider.Changed() {", `\t\t\t\t${change}(*${value}, false)`, "\t\t\t}",
      "\t\tcase *pressed:", "\t\t\t*pressed = false", "\t\t\tif !slider.PressCanceled() {", `\t\t\t\t${change}(*${value}, true)`, "\t\t\t}",
      "\t\tcase slider.Changed():", `\t\t\t${change}(*${value}, true)`, "\t\t}", "\t}");
  }
  lines.push("\treturn slider", "}");
  return lines.join("\n");
}

/**
 * The draw method of radios: ui.RadioGroup, whose arrows, Home and End move the focus and press the radio that they reach, as the box
 * of the role radiogroup under the element name, and one pressed element of the role radio per choice under the element name of the
 * item, with the item <item>:<value> and the params that press gives for the value, checked when its value is now. A now that is no
 * value and an empty list are reported once through partError, and the group is then disabled with no radio checked.
 */
function goRadios(component) {
  const { options, now, item } = component.parts;
  const look = component.look;
  const itemLook = item.look;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const state = (name) => (item.states ?? []).find((each) => each.state === name)?.look ?? {};
  const [hover, checked, dim] = [state("hover"), state("checked"), state("disabled")];
  const args = [[component.element, "string"], [item.element, "string"], ...(label === undefined ? [] : [[label.name, "string"]]), ["item", "string"],
    [options, "[]RadioChoice"], [now, "*string"], ...(disabled === undefined ? [] : [[disabled.name, "bool"]]), ["command", "string"],
    ["press", "func(value string) map[string]any"]];
  const pad = paddingSides(itemLook.padding ?? ["u-0"]).map((side) => (side === "u-0" ? "0" : goLength(side)));
  const box = look.padding === undefined ? undefined : paddingSides(look.padding).map((side) => (side === "u-0" ? "0" : goLength(side)));
  const count = item.count;
  const countChecked = (count?.states ?? []).find((each) => each.state === "checked")?.look;
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}: the box of the role radiogroup under the element name ${component.element} and a radio under the element name ${item.element} per choice of ${options}, the one of ${now} checked; item tells the radios of one group apart, and press gives the params of the command of a radio with its value. The arrows, Home and End move the focus and choose (ui.RadioGroup). A ${now} that is no value and an empty list are reported once, and the group is then disabled with no radio checked.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${goParams(args)}) {`,
    "\tknown := false",
    `\tfor _, option := range ${options} {`,
    `\t\tknown = known || ${now} != nil && option.Value == *${now}`,
    "\t}",
    `\tfailed := len(${options}) == 0 || ${now} != nil && !known`,
    `\tif len(${options}) == 0 {`,
    `\t\ts.partError(${JSON.stringify(RADIOS_EMPTY(component))})`,
    `\t} else if failed {`,
    `\t\ts.partError(${JSON.stringify(RADIOS_NOW(component))} + *${now} + ${JSON.stringify(RADIOS_NOW_END)})`,
    "\t}",
    `\toff := ${disabled === undefined ? "" : `${disabled.name} || `}failed`,
    `\tgroup := ui.RadioGroup(s.binder.Name(c, ${component.element}, item), func() {`,
    `\t\tfor _, option := range ${options} {`,
    `\t\t\ton := !failed && ${now} != nil && option.Value == *${now}`,
    `\t\t\tbutton := s.binder.Press(c, ${item.element}, command, item+":"+option.Value, press(option.Value)).Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)`,
    "\t\t\t// A choice of its own field Disabled is drawn disabled as the group is (F1987-17.01).",
    "\t\t\tdead := off || option.Disabled",
  ];
  if (dim.opacity !== undefined) {
    lines.push("\t\t\tif dead {", `\t\t\t\tbutton.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(dim.opacity)}, "")))`, "\t\t\t}");
  } else lines.push("\t\t\tbutton.Disabled(dead)");
  lines.push(`\t\t\tcolor := ${goColor(component, itemLook.color)}`);
  if (itemLook.border !== undefined) lines.push(`\t\t\tborder := ${goColor(component, itemLook.border)}`);
  if (itemLook.background !== undefined) lines.push(`\t\t\tbutton.Background(${goColor(component, itemLook.background)})`);
  if (count !== undefined) lines.push(`\t\t\tcountColor := ${goColor(component, count.look?.color ?? itemLook.color)}`);
  lines.push("\t\t\tif on {");
  if (checked.color !== undefined) lines.push(`\t\t\t\tcolor = ${goColor(component, checked.color)}`);
  if (checked.border !== undefined && itemLook.border !== undefined) lines.push(`\t\t\t\tborder = ${goColor(component, checked.border)}`);
  if (countChecked?.color !== undefined) lines.push(`\t\t\t\tcountColor = ${goColor(component, countChecked.color)}`);
  if (checked.ring !== undefined) {
    lines.push(`\t\t\t\tring := ${goColor(component, checked.ring)}`);
    lines.push(`\t\t\t\tbutton.${checked.background === undefined ? "" : `Background(${goColor(component, checked.background)}).`}DrawOver(func(painter *ui.Painter, box ui.Rect) {`,
      `\t\t\t\t\tpainter.Stroke(box, ring, ${itemLook.radius === undefined ? "0" : goLength(itemLook.radius)}, s.palette.BorderWidth)`, "\t\t\t\t})");
  } else if (checked.background !== undefined) lines.push(`\t\t\t\tbutton.Background(${goColor(component, checked.background)})`);
  lines.push("\t\t\t}");
  const hovered = [...(hover.color === undefined ? [] : [`\t\t\t\tcolor = ${goColor(component, hover.color)}`]),
    ...(hover.border === undefined || itemLook.border === undefined ? [] : [`\t\t\t\tborder = ${goColor(component, hover.border)}`])];
  if (hovered.length > 0) lines.push(`\t\t\tif !on && !dead && button.Hovered() {`, ...hovered, "\t\t\t}");
  lines.push(
    `\t\t\tsize := ${goLength(itemLook.size)}`,
    `\t\t\tbutton.Row()${itemLook.height === undefined ? "" : `.Height(${goLength(itemLook.height)})`}.Padding(${pad.join(", ")})${itemLook.gap === undefined ? "" : `.Gap(${goLength(itemLook.gap)})`}${itemLook.radius === undefined ? "" : `.Radius(${goLength(itemLook.radius)})`}${itemLook.border === undefined ? "" : ".Border(s.palette.BorderWidth, border)"}.AlignItems(ui.Center).FontSize(size).Children(func() {`,
    '\t\t\t\tif option.Icon != "" {',
    "\t\t\t\t\tui.Icon(c, s.designIcon(option.Icon)).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(color)",
    "\t\t\t\t}",
    `\t\t\t\ttext := ui.Text(c, option.Text)${itemLook.wrap === "none" ? ".NoWrap()" : ""}${itemLook.font === undefined ? "" : `.Font(s.options.Declared.ChromeValue(${JSON.stringify(itemLook.font)}))`}.FontSize(size).TextColor(color)`,
  );
  if (checked.weight !== undefined) lines.push("\t\t\t\tif on {", `\t\t\t\t\ttext.FontWeight(${goWeight(checked.weight)})`, "\t\t\t\t}");
  // The count of the choice follows its text in its own look (F1987-17.01).
  if (count !== undefined) {
    const countLook = count.look ?? {};
    lines.push(`\t\t\t\tui.Text(c, strconv.Itoa(option.Count)).NoWrap()${countLook.font === undefined ? "" : `.Font(s.options.Declared.ChromeValue(${JSON.stringify(countLook.font)}))`}.FontSize(${countLook.size === undefined ? "size" : goLength(countLook.size)}).TextColor(countColor)`);
  }
  // A box that wraps lays its radios in lines and draws no box of its own unless its look names one (F1987-17.01).
  const boxCalls = [...(look.wrap === true ? [".Wrap()"] : [".Shrink(0)"]), ...(look.height === undefined ? [] : [`.Height(${goLength(look.height)})`]), `.Gap(${goLength(look.gap)})`,
    ...(box === undefined ? [] : [`.Padding(${box.join(", ")})`]), ...(look.wrap === true ? [] : [".AlignItems(ui.Stretch)"]),
    ...(look.border === undefined ? [] : [`.Border(s.palette.BorderWidth, ${goColor(component, look.border.color)})`]),
    ...(look.radius === undefined ? [] : [`.Radius(${goLength(look.radius)})`]), ...(look.background === undefined ? [] : [`.Background(${goColor(component, look.background)})`])];
  lines.push(
    "\t\t\t})",
    "\t\t}",
    `\t}).Row()${boxCalls.join("")}`,
  );
  if (label !== undefined) lines.push(`\tif ${label.name} != "" {`, `\t\tgroup.Label(${label.name})`, "\t}");
  else lines.push("\t_ = group");
  lines.push("}");
  return lines.join("\n");
}

/**
 * The draw method of a select in mygo (F1987-6.27) on ui.SelectBase of the fork (ui/base.go): the trigger is the box of the role combobox
 * under the element name, Popup the list, which the library places under the box, at least as wide, over it while no room is below, and
 * closes on a press outside and on Escape. The method gives the list the gap as its top margin and the edge as AttachEdgeMargin, moves
 * the highlight round at the ends by Highlight (the library stops at the ends), closes the list on Tab as the focus leaves the box, and
 * runs the command with press(value) on Changed, which the library reports for a new value only. It returns the box, which the caller
 * sizes. An option is no element of its element name: Item builds its row in the context of the select.
 */
function goSelect(component) {
  // The texts of the select take the look of its box without its height, which is the height of the box and not the line of a text box.
  const { options, now, item, chevron } = component.parts;
  const listLook = component.parts.list.look;
  const look = component.look;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const state = (name) => component.states.find((each) => each.state === name)?.look;
  const [hover, expanded, dim] = ["hover", "expanded", "disabled"].map(state);
  const highlighted = (item.states ?? []).find((each) => each.state === "highlighted")?.look;
  const sides = (padding) => paddingSides(padding ?? ["u-0"]).map((side) => (side === "u-0" ? "0" : goLength(side))).join(", ");
  const current = component.parts.value?.element;
  const args = [[component.element, "string"], [item.element, "string"], ...(current === undefined ? [] : [[current, "string"]]),
    ...(label === undefined ? [] : [[label.name, "string"]]), ["item", "string"], [options, "[]RadioChoice"], [now, "*string"], ...(disabled === undefined ? [] : [[disabled.name, "bool"]]), ["command", "string"],
    ["press", "func(value string) map[string]any"]];
  const icon = (part) => `ui.Icon(c, s.declaredIcon(${JSON.stringify(part.icon)}, ${JSON.stringify(part.stroke)})).Size(${goLength(part.size)}, ${goLength(part.size)})`;
  const { gap: hintGap, ...hintText } = item.hint ?? {};
  const shadow = listLook.shadow;
  const [top, , bottom] = paddingSides(listLook.padding);
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}: the box of the role combobox under the element name ${component.element} that shows the chosen choice of ${options} and its list of an option per choice (ui.SelectBase), ${item.element} names each option by its value, as Item builds its row in the context of the select; item tells the selects of one name apart, and press gives the params of the command of a choice of a new value. A ${now} that is no value and an empty list are reported once, and the box is then disabled and shows no text. It returns the box, which the caller sizes.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${goParams(args)}) ui.Element {`,
    "\tknown := false",
    `\tfor _, choice := range ${options} {`,
    `\t\tknown = known || ${now} != nil && choice.Value == *${now}`,
    "\t}",
    `\tfailed := len(${options}) == 0 || ${now} != nil && !known`,
    `\tif len(${options}) == 0 {`,
    `\t\ts.partError(${JSON.stringify(RADIOS_EMPTY(component))})`,
    "\t} else if failed {",
    `\t\ts.partError(${JSON.stringify(RADIOS_NOW(component))} + *${now} + ${JSON.stringify(RADIOS_NOW_END)})`,
    "\t}",
    `\toff := ${disabled === undefined ? "" : `${disabled.name} || `}failed`,
    `\t// An absent ${now} shows the text of the first choice and checks no option.`,
    "\tvalue, shown := \"\", \"\"",
    "\tif known {",
    `\t\tvalue = *${now}`,
    "\t}",
    `\tfor at, choice := range ${options} {`,
    "\t\tif !failed && (known && choice.Value == value || !known && at == 0) {",
    "\t\t\tshown = choice.Text",
    "\t\t}",
    "\t}",
    `\trun := s.binder.Control(c, ${component.element}, command, item)`,
    "\tselector := ui.SelectBase(c, &value)",
    `\ttrigger := s.binder.Bound(selector.Trigger, ${component.element}).Role(ui.RoleComboBox).Cursor(ui.CursorPointer)`,
    ...(label === undefined ? [] : [`\tif ${label.name} != "" {`, `\t\ttrigger.Label(${label.name})`, "\t}"]),
    // The combobox is a leaf of the tree of the fork (leafRole of ui/access.go), so the text of its value is an element only when it shows
    // its children.
    ...(current === undefined ? [] : ["\ttrigger.ShowChildren()"]),
    "\topen := selector.Open()",
    // Tab closes the list, as a native select's list does. The focus leaving the box keeps it open: the debug view's card takes the
    // focus while the list shows, and an open list stays open (docs/spec/debug.md).
    "\tif open && trigger.Shortcut(0, ui.KeyTab) {",
    "\t\tselector.SetOpen(false)",
    "\t\topen = false",
    "\t}",
    "\t// Down and Up move the highlight round at the ends while the list is open; ui.SelectBase stops at the ends.",
    '\tat := ui.Local(trigger, "at", func() int { return 0 })',
    `\tif open && len(${options}) > 0 {`,
    "\t\tif trigger.Shortcut(0, ui.KeyDown) {",
    `\t\t\tselector.Highlight(${options}[(*at+1)%len(${options})].Value)`,
    "\t\t} else if trigger.Shortcut(0, ui.KeyUp) {",
    `\t\t\tselector.Highlight(${options}[(*at+len(${options})-1)%len(${options})].Value)`,
    "\t\t}",
    "\t}",
    `\tedge := ${goColor(component, look.border)}`,
    ...(expanded === undefined ? [] : ["\tif open {", `\t\tedge = ${goColor(component, expanded.border)}`, "\t}"]),
    ...(hover?.border === undefined ? [] : [`\tif !open && !off && trigger.Hovered() {`, `\t\tedge = ${goColor(component, hover.border)}`, "\t}"]),
    `\ttrigger.Row().Height(${goLength(look.height)}).Padding(${sides(look.padding)}).Gap(${goLength(look.gap)}).Radius(${goLength(look.radius)}).Border(s.palette.BorderWidth, edge).Background(${goColor(component, look.background)}).AlignItems(ui.Center)`,
    expanded === undefined ? `\ts.partFocus(trigger, trigger.FocusVisible(), ${goLength(look.radius)})`
      : `\ts.selectFocus(trigger, open, trigger.FocusVisible(), ${goLength(look.radius)}, ${goColor(component, expanded.ring.color)}, ${goLength(expanded.ring.width)})`,
    "\tif off {",
    `\t\ttrigger.Disabled(true).DimDisabled(false)${dim?.opacity === undefined ? "" : `.Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(dim.opacity)}, "")))`}${dim?.cursor === undefined ? "" : `.Cursor(${goCursor(dim.cursor)})`}`,
    "\t}",
    "\ttrigger.Children(func() {",
    `\t\tui.Text(${current === undefined ? "c" : `s.binder.Name(c, ${current}, item)`}, shown)${goText(component, { ...look, height: undefined, wrap: "ellipsis" })}.TextColor(${goColor(component, look.color ?? "fg")}).Grow(1)`,
    `\t\t${icon(chevron)}.Shrink(0).TextColor(${goColor(component, chevron.color)})`,
    "\t})",
    "\tselector.Popup(func(panel ui.Element) {",
    `\t\tpanel.Padding(${sides(listLook.padding)}).Background(${goColor(component, listLook.background)}).Border(s.palette.BorderWidth, ${goColor(component, listLook.border)}).Radius(${goLength(listLook.radius)}).`
      + `Shadow(0, ${goLength(`${shadow}-y`)}, ${goLength(`${shadow}-blur`)}, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber(${JSON.stringify(`${shadow}-opacity`)}, ""))))`
      + `.AttachEdgeMargin(${goLength(listLook.edge)}).Margin(${goLength(listLook.gap)}, 0, 0, 0)`,
    "\t\t// The options past the most height of the list scroll.",
    `\t\tui.Scroll(c).FillWidth().MaxHeight(${goLength(listLook.maxHeight)} - ${top === "u-0" ? "0" : goLength(top)} - ${bottom === "u-0" ? "0" : goLength(bottom)} - 2*s.palette.BorderWidth).Children(func() {`,
    `\t\t\tfor index, choice := range ${options} {`,
    // The key of the next element built in the context names the row that Item builds first, as Item builds no other element before it.
    `\t\t\t\ts.binder.Name(c, ${item.element}, choice.Value)`,
    `\t\t\t\trow := selector.Item(choice.Value).Height(${goLength(item.look.height)}).Padding(${sides(item.look.padding)})${item.look.gap === undefined ? "" : `.Gap(${goLength(item.look.gap)})`}${item.look.radius === undefined ? "" : `.Radius(${goLength(item.look.radius)})`}.AlignItems(ui.Center).Cursor(ui.CursorPointer)`,
    "\t\t\t\tif row.Highlighted() {",
    "\t\t\t\t\t*at = index",
    ...(highlighted?.background === undefined ? [] : [`\t\t\t\t\trow.Background(${goColor(component, highlighted.background)})`]),
    "\t\t\t\t}",
    "\t\t\t\ton := known && choice.Value == *now",
    "\t\t\t\trow.Children(func() {",
    `\t\t\t\t\tmark := ui.Box(c).Size(${goLength(item.check.size)}, ${goLength(item.check.size)}).Shrink(0)`,
    "\t\t\t\t\tif on {",
    "\t\t\t\t\t\tmark.Children(func() {",
    `\t\t\t\t\t\t\t${icon(item.check)}.TextColor(${goColor(component, item.check.color)})`,
    "\t\t\t\t\t\t})",
    "\t\t\t\t\t}",
    `\t\t\t\t\tui.Text(c, choice.Text)${goText(component, { ...look, height: undefined, wrap: "none" })}.TextColor(${goColor(component, item.look.color ?? "fg")})`,
  ];
  if (item.hint !== undefined) {
    lines.push('\t\t\t\t\tif choice.Hint != "" {', "\t\t\t\t\t\tui.Spacer(c).Grow(1)",
      `\t\t\t\t\t\tui.Text(c, choice.Hint)${hintGap === undefined ? "" : `.Margin(0, 0, 0, ${goLength(hintGap)})`}${goText(component, hintText)}${hintText.color === undefined ? "" : `.TextColor(${goColor(component, hintText.color)})`}`,
      "\t\t\t\t\t}");
  }
  lines.push(
    "\t\t\t\t})",
    "\t\t\t}",
    "\t\t})",
    "\t})",
    "\tif trigger.Changed() && !off {",
    "\t\trun(press(value))",
    "\t}",
    "\treturn trigger",
    "}",
  );
  return lines.join("\n");
}

/**
 * The draw method of a suggestion list of mygo: in the top layer, attached above anchor, the text area, and below it where above has no
 * room (AttachTo flips to the side that overflows less), at no distance from the window edge; it keeps the focus in the text area.
 */
function goSuggest(component) {
  const { list, item } = component.parts;
  const listLook = list.look;
  const itemLook = item.look;
  const highlighted = item.states.find((each) => each.state === "highlighted").look;
  const sides = (padding) => paddingSides(padding).map((side) => (side === "u-0" ? "0" : goLength(side))).join(", ");
  const [top, , bottom] = paddingSides(listLook.padding);
  const shadow = listLook.shadow;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}: in the top layer, attached above anchor, the text area, or below it where above overflows more, at no distance from the window edge, a row of the role option per key of keys, the row of mark highlighted, whose content row(index) draws. A press of a row runs pick(key) and keeps the focus in the text area; the pointer over another row runs hover(key).`),
    `func (s *Shell) ${component.name}(c *ui.Context, anchor ui.Element, name string, keys []string, mark string, row func(index int), pick, hover func(key string)) {`,
    "\tui.Overlay(c, func() {",
    `\t\tlist := ui.Column(c).AttachTo(anchor, ui.AnchorTopLeft, ui.AnchorBottomLeft).AttachEdgeMargin(${listLook.edge === "u-0" ? "0" : goLength(listLook.edge)}).Margin(0, 0, ${goLength(listLook.gap)}, 0).KeepFocus().Role(ui.RoleListBox)`,
    `\t\tlist.Padding(${sides(listLook.padding)}).Background(${goColor(component, listLook.background)}).Border(s.palette.BorderWidth, ${goColor(component, listLook.border)}).Radius(${goLength(listLook.radius)}).`
      + `Shadow(0, ${goLength(`${shadow}-y`)}, ${goLength(`${shadow}-blur`)}, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber(${JSON.stringify(`${shadow}-opacity`)}, ""))))`,
    "\t\tlist.Children(func() {",
    "\t\t\t// The rows past the most height of the list scroll.",
    `\t\t\tui.Scroll(c).FillWidth().MaxHeight(${goLength(listLook.maxHeight)} - ${top === "u-0" ? "0" : goLength(top)} - ${bottom === "u-0" ? "0" : goLength(bottom)} - 2*s.palette.BorderWidth).Children(func() {`,
    "\t\t\t\tfor index, key := range keys {",
    "\t\t\t\t\t// Each row is the element name of the list, the item of its row key, which a press of the element picks.",
    "\t\t\t\t\tat := c",
    '\t\t\t\t\tif name != "" {',
    "\t\t\t\t\t\tat = s.binder.Name(c, name, key)",
    "\t\t\t\t\t}",
    `\t\t\t\t\toption := ui.ButtonBase(at).Role(ui.RoleOption).Justify(ui.Start).AlignItems(ui.Center).Padding(${sides(itemLook.padding)})${itemLook.gap === undefined ? "" : `.Gap(${goLength(itemLook.gap)})`}${itemLook.radius === undefined ? "" : `.Radius(${goLength(itemLook.radius)})`}${itemLook.color === undefined ? "" : `.TextColor(${goColor(component, itemLook.color)})`}.Cursor(ui.CursorPointer)`,
    "\t\t\t\t\tif key == mark {",
    `\t\t\t\t\t\toption.Background(${goColor(component, highlighted.background)})`,
    "\t\t\t\t\t} else if option.Hovered() {",
    "\t\t\t\t\t\thover(key)",
    "\t\t\t\t\t}",
    "\t\t\t\t\toption.OnClick(func() { pick(key) })",
    "\t\t\t\t\toption.Children(func() { row(index) })",
    "\t\t\t\t}",
    "\t\t\t})",
    "\t\t})",
    "\t})",
    "}",
  ].join("\n");
}

/** The Go code of a component of mygo, by its part. */
function goMethod(component) {
  const text = goMethodOf(component);
  if (!placedPart(component)) return text;
  // A placed text or button takes the calls of its placement on its element: a statement on the element it names, else the end of the
  // chain of its text.
  const look = component.look;
  const calls = goPlace(look, (value) => goLength(value)) + (look.level === undefined ? "" : `.ZIndex(${LAYERS[look.level]})`);
  if (calls === "") return text;
  const lines = text.split("\n");
  const named = lines.findIndex((line) => /^\t\w+ := /.test(line));
  if (named >= 0) lines.splice(named + 1, 0, `\t${/^\t(\w+) := /.exec(lines[named])[1]}${calls}`);
  else {
    const chain = lines.findIndex((line) => line.startsWith("\tui.Text("));
    if (chain < 0) throw new Error(`${component.name}: mygo finds no element to place`);
    lines[chain] += calls;
  }
  return lines.join("\n");
}

function goMethodOf(component) {
  unwritten(component, "mygo");
  if (component.parts.kind === "select") return goSelect(component);
  if (component.parts.kind === "radios") return goRadios(component);
  if (component.parts.kind === "row") return goRow(component);
  if (component.parts.kind === "space") return goSpace(component);
  if (component.parts.kind === "toggle") return goToggle(component);
  if (component.parts.kind === "dot") return goDot(component);
  if (component.parts.kind === "rule") return goRule(component);
  if (component.parts.kind === "icon") return goIconPart(component);
  if (component.parts.kind === "image") return goImage(component);
  if (component.parts.kind === "progress") return goProgress(component);
  if (component.parts.kind === "field") return goField(component);
  if (component.parts.kind === "range") return goRange(component);
  if (component.parts.kind === "mark") return goMark(component);
  if (component.parts.kind === "rich") return goRich(component);
  if (component.parts.kind === "divider") return goDivider(component);
  if (component.parts.kind === "countdown") return goCountdown(component);
  if (component.parts.kind === "stack") return goStack(component);
  if (component.parts.kind === "suggest") return goSuggest(component);
  if (component.parts.kind === "corners") return goCorners(component);
  if (component.parts.kind === "border") return goBorder(component);
  if (component.parts.kind === "plate") return goPlate(component);
  if (component.parts.kind === "seam") return goSeam(component);
  if (component.parts.kind === "handle") return goHandle(component);
  if (component.parts.icon !== undefined) return goIconMethod(component);
  return [goTextMethod(component), ...(component.title === undefined ? [] : ["", goTitleFunction(component)])].join("\n");
}

/** The function <name>Title of mygo that gives the title of the element, which a menu of a folded head also shows. */
function goTitleFunction(component) {
  const title = titleOf(component);
  const value = (template) => titlePieces(template).map(({ name, piece }) => (name ? piece : JSON.stringify(piece))).join(" + ");
  const args = [...(title.texts.length === 0 ? [] : [`${title.texts.join(", ")} string`]), ...(title.flag === undefined ? [] : [`${title.flag} bool`])];
  return [...commentLines("//", `${component.name}Title is the title of ${component.summary}, its tooltip.`), `func ${component.name}Title(${args.join(", ")}) string {`,
    ...(title.state === undefined ? [] : [`\tif ${title.flag} {`, `\t\treturn ${value(title.state)}`, "\t}"]), `\treturn ${value(title.base)}`, "}"].join("\n");
}

/**
 * The draw method of a row: a ui.Row that is the element of its name with the role group, labelled by the name, of the size that the
 * caller gives, and whose children draw its items. The page draws the height of the look; here the caller reads the same metric.
 */
function goRow(component) {
  const look = component.look;
  const params = [["c", "*ui.Context"]];
  for (const param of component.params) {
    if (["element", "text", "item"].includes(param.kind)) params.push([param.name, "string"]);
    else if (param.kind === "size") params.push(["width", "float32"], ["height", "float32"]);
    else if (param.kind === "length") params.push([param.name, "float32"]);
    else if (param.kind === "item") params.push([param.name, "string"]);
    // The children of a row of a group draw with the hover of the row, which a row of reveal of the group reads (F1987-34.21).
    else if (param.kind === "children") params.push([param.name, component.look.group !== undefined ? "func(hovered bool)" : component.look.wrap?.basis === undefined ? "func()" : "...func()"]);
    else if (param.kind === "text") params.push([param.name, "string"]);
    else if (param.kind === "scroll") params.push([param.name, "*ui.ScrollState"]);
    // A color of the caller, which the row draws per instance, as a swatch draws the colors of its theme (F1987-40.01).
    else if (param.kind === "color" && param.default === undefined) params.push([param.name, "ui.Color"]);
  }
  // The flags of a row follow its children, and a row of reveal takes the hover of its group last (F1987-6.67).
  for (const param of paramsOf(component, "flag")) params.push([param.name, "bool"]);
  // The choices that a modifier reads follow its flags.
  for (const param of rowChoices(component)) params.push([param.name, "string"]);
  // The depth of a row of an indent follows its flags.
  const depth = paramsOf(component, "depth")[0]?.name;
  if (depth !== undefined) params.push([depth, "int"]);
  const { reveal } = look;
  if (reveal?.hover !== undefined) params.push(["hovered", "bool"]);
  const bare = component.element === null;
  // A row of the frame reads each length at the frame factor of the shell.
  const length = (value) => goLength(value, look.frame === true);
  // A column of scroll is a ui.Scroll, which lays its items in a column that scrolls.
  const kindOf = look.columns !== undefined ? "Grid" : look.scroll === true ? "Scroll" : look.direction === "column" ? "Column" : "Row";
  // A named row of an item binds its element with the item (F1987-6.45).
  const item = paramsOf(component, "item")[0];
  // A row of an optional element name is an element only when its caller names it, as the box of a page field (F1987-30.17).
  const optional = !bare && component.params.find((param) => param.name === component.element)?.optional === true;
  const prelude = optional ? `at := c\n\tif ${component.element} != "" {\n\t\tat = s.binder.Name(c, ${component.element}, ${item === undefined ? '""' : item.name})\n\t}\n\t` : "";
  let chain = `ui.${kindOf}(${bare ? "c" : optional ? "at" : `s.binder.Name(c, ${component.element}, ${item === undefined ? '""' : item.name})`})`;
  // A layer is an overlay root, whose presses the binder gives to the pointer sequence of the window, over the whole window (F1987-8.64).
  if (look.layer !== undefined) chain = `s.binder.Watched(${chain}).Absolute().Left(0).Top(0).Right(0).Bottom(0)`;
  const track = (value) => (isShrinkTrack(value) ? `ui.Fixed(${length(value.shrink)}).Shrink()` : isFillTrack(value) ? `ui.Fr(1).Min(${length(value.fill)}).AutoFill()`
    : value === "fr" ? "ui.Fr(1)" : value === "auto" ? "ui.FitContent()" : `ui.Fixed(${length(value)})`);
  if (look.columns !== undefined) chain += `.ColumnTracks(${look.columns.map(track).join(", ")})`;
  if (look.rows !== undefined) chain += `.RowTracks(${look.rows.map(track).join(", ")})`;
  // A column of scroll keeps its position in its scroll parameter across frames.
  for (const param of paramsOf(component, "scroll")) chain += `.TrackScroll(${param.name})`;
  if (paramsOf(component, "size").length > 0) chain += ".Size(width, height)";
  // A row of no size parameter takes the height of its chrome metric, as the page does and as the line of a toast is toast-line-h
  // high (F1987-6.50, F1987-7.50).
  else if (typeof look.height === "string") chain += `.Height(${paramsOf(component, "length").some((param) => param.name === look.height) ? look.height : length(look.height)})`;
  if (look.minHeight !== undefined) chain += `.MinHeight(${length(look.minHeight)})`;
  // A dialog card is at most its chrome share vh of the window high, the viewport of the web page.
  if (look.maxHeight !== undefined && windowShare(look.maxHeight)) chain += `.MaxHeight(s.windowShare(c, ${JSON.stringify(look.maxHeight)}))`;
  // A maxHeight of a chrome length is read from the declarations, at the frame factor of a row of the frame (F1987-8.66).
  else if (look.maxHeight !== undefined) {
    const declared = `float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.maxHeight)}, "px"))`;
    chain += `.MaxHeight(${look.frame === true ? `s.frameLength(${declared})` : declared})`;
  }
  // A fixed row does not shrink (flex:0 0 auto of the page); a ui.Row shrinks by 1 unless it is told otherwise.
  if (look.fixed === true) chain += ".Shrink(0)";
  if (look.span === "all") chain += ".ColumnSpan(-1)";
  // A row that grows takes the room that its container leaves, from no least size or from its basis (flex:1 1 0 of the page).
  if (look.grow === true) chain += look.basis === undefined ? ".Grow(1).Basis(0).MinWidth(0).MinHeight(0)" : `.Grow(1).Shrink(1).MinWidth(0).Basis(${length(look.basis)}).MinHeight(0)`;
  // A row pushed to the end takes the free room of its line before it (margin-inline-start:auto of the page).
  if (look.push === "end") chain += ".Margin(0, 0, 0, ui.Auto)";
  if (look.fillHeight === true) chain += ".FillHeight()";
  if (look.cursor === "pointer") chain += ".Cursor(ui.CursorPointer)";
  // mygo stretches the lines of a row of wrap to its height, as WebKit does (align-content: normal), so its items stand in the middle.
  if (look.reverse === true) chain += ".Reverse()";
  if (look.wrap !== undefined) chain += look.reverse === true ? ".Wrap().AlignContent(ui.Start)" : ".Wrap().AlignContent(ui.Stretch)";
  if (look.sticky === true) chain += ".Sticky().Top(0)";
  // A height of the line of a text step and twice a space step; a size parameter or the padding gives it instead (F1987-7.81).
  if (paramsOf(component, "size").length === 0 && look.height !== undefined && typeof look.height !== "string" && look.height.space !== "padding") {
    chain += `.Height(${length(`line-${look.height.text}`)}${look.height.space === "u-0" ? "" : `${GO_PLUS}2*${length(look.height.space)}`})`;
  }
  if (look.padX !== undefined) chain += `.Padding(0, ${length(look.padX)}, 0, ${length(look.padX)})`;
  // A row draws its border on itself, so its padding and its widths are its own and no box of a text is around it (F1987-6.98).
  chain += goStructure(look, look.frame === true, depth, false) + goSelf(look);
  // A row of the height of its padding has the height that its method gives a layout (F1987-6.46).
  const padded = paddedHeight(look);
  if (padded !== undefined) chain += `.Height(s.${component.name}Height())`;
  if (look.align === "center") chain += ".AlignItems(ui.Center)";
  // An overlay row is out of the layout of its holder, from the inset of both sides, at its edge or beyond it (100% of the holder) with the
  // inset as its padding toward the edge, and lets the pointer through (F1987-6.90).
  if (look.overlay !== undefined) {
    const place = overlayPlace(look.overlay);
    const inset = length(look.overlay.inset);
    const edge = place.edge === "top" ? "Top" : "Bottom";
    const padding = place.edge === "top" ? `0, 0, ${inset}, 0` : `${inset}, 0, 0, 0`;
    chain += `.Absolute().Left(${inset}).Right(${inset})${place.outside ? `.${edge === "Top" ? "Bottom" : "Top"}Percent(100).Padding(${padding})` : `.${edge}(${inset})`}`
      + `.Justify(ui.${{ start: "Start", center: "Center", end: "End" }[place.along]}).PassThrough()`;
  }
  if (look.align === "start") chain += ".AlignItems(ui.Start)";
  if (look.align === "end") chain += ".AlignItems(ui.End)";
  // A ui.Row centers its items unless it is told otherwise; a div of gpuikit stretches them as the page does.
  if (look.align === "stretch") chain += ".AlignItems(ui.Stretch)";
  if (look.justify === "between") chain += ".Justify(ui.SpaceBetween)";
  if (look.justify === "center") chain += ".Justify(ui.Center)";
  if (look.gap !== undefined) chain += goGapChain(look, length);
  if (look.background !== undefined) chain += `.Background(${goColor(component, look.background)})`;
  // A layer dims what lies under it in black at its chrome alpha.
  if (look.dim !== undefined) chain += `.Background(ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.dim)}, ""))))`;
  // The texts of the row inherit its color, as they inherit the color of the page.
  if (look.color !== undefined) chain += `.TextColor(${goColor(component, look.color)})`;
  if (look.borderTop !== undefined) chain += `.BorderWidth(${look.borderTop.width}, 0, 0, 0).BorderColor(${goColor(component, look.borderTop.color)})`;
  if (look.border !== undefined) {
    const widths = BORDER_SIDES.map((side) => (look.border.sides.includes(side) ? (look.border.width === undefined ? "s.palette.BorderWidth" : length(look.border.width)) : "0"));
    chain += `.BorderWidth(${widths.join(", ")}).BorderColor(${goColor(component, look.border.color)})`;
    if (look.border.style === "dashed") chain += ".BorderStyle(ui.BorderDashed)";
  }
  // The radius of a ratio is the theme radius at the chrome ratio, rounded to the whole point.
  const radius = typeof look.radius === "object" ? `s.radiusRatio(${JSON.stringify(look.radius.ratio)})` : look.radius === undefined ? undefined
    : radiusShare(look) !== undefined ? `${length(look.width)} * ${radiusShare(look)} / 100` : length(look.radius);
  if (radius !== undefined) chain += `.Radius(${radius})`;
  // The declared shadow, black at its opacity, as the list of a select casts it.
  if (typeof look.shadow === "object") {
    chain += `.Shadow(0, ${length(look.shadow.y)}, ${length(look.shadow.blur)}, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.shadow.opacity)}, ""))))`;
  } else if (look.shadow !== undefined) {
    chain += `.Shadow(0, ${length(`${look.shadow}-y`)}, ${length(`${look.shadow}-blur`)}, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber(${JSON.stringify(`${look.shadow}-opacity`)}, ""))))`;
  }
  // A row that clips holds an absolute part inside its box, as the box of a toast holds its bar.
  if (look.clip === true) chain += ".Clip()";
  chain += goPlace(look, length) + goPlaceCalls(component);
  if (look.level !== undefined) chain += `.ZIndex(${LAYERS[look.level]})`;
  // mygo draws the line between two items in a gap as wide as the line, which the line covers.
  if (look.between !== undefined) chain += `.Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, ${goColor(component, look.between)})`;
  // The texts of a dialog card inherit its line height.
  if (look.line !== undefined) chain += `.LineHeight(float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.line)}, "")))`;
  // A layer keeps every word of its texts whole and is the modal focus scope of the window; mygo has no dialog of its own, so the card
  // takes the focus of the dialog without a ring, and a key presses no control before Tab or a press reaches one.
  if (look.layer !== undefined) chain += ".KeepAll().Modal()";
  if (component.role === "dialog") chain += ".Focusable().FocusRing(false)";
  // A named row has its role, and its label, or its element name when it has none, as its accessible name.
  const rowRole = { group: "Group", listbox: "ListBox", listitem: "ListItem", status: "Status", row: "Row", tablist: "TabList", dialog: "Dialog" }[component.role];
  if (!bare) chain += `.Role(ui.Role${rowRole}).Label(${component.parts.label ?? component.element})`;
  else if (component.parts.label !== undefined) chain += `.Role(${component.role === "list" ? "ui.RoleList" : "ui.RoleGroup"}).Label(${component.parts.label})`;
  // The optional title of a named row is its tooltip, which mygo shows for a text that is not empty (F1987-25.32).
  if (!bare && intoOf(component, "title") !== undefined) chain += `.Tooltip(${intoOf(component, "title").name})`;
  // A tab list of roving keys is a focus group: one stop of Tab, whose arrows, Home and End move the focus among its tabs.
  if (component.behaviors.includes("roving")) chain += ".FocusGroup(ui.Horizontal)";
  // A row of focusWithin draws the focus of a part while an item holds the keyboard focus.
  const focused = look.focusWithin !== undefined;
  // A state of a flag draws its background and its line of bw on the row while its flag is set.
  const framed = flagStates(component).filter((state) => Object.keys(state.look).length > 0);
  const breakpoints = look.breakpoints ?? [];
  // A modifier of a row draws over the look while its flag is set or its choice has its value; a row that scrolls on y is a scroll
  // container of the direction of the row.
  const modified = rowModifiers(component);
  const scrolls = modified.filter((each) => each.look.scroll === "y");
  // A column that flows wraps its items into lines: a row of wrap in place of the column.
  const flows = modified.filter((each) => each.look.flow === "wrap");
  if (modified.length > 0) {
    const goAlign = { start: "ui.Start", center: "ui.Center", end: "ui.End" };
    let opened = scrolls.length === 0 ? `row := ${chain}`
      : `row := ${chain}\n\tif ${scrolls.map((each) => each.go).join(" || ")} {\n\t\trow = ${chain.replace(/^ui\.(Row|Column)\(c\)/, (_, kind) => `ui.Scroll(c).${kind}()`)}\n\t}`;
    if (flows.length > 0) opened += `\n\tif ${flows.map((each) => each.go).join(" || ")} {\n\t\trow = ${chain.replace(/^ui\.Column\(c\)/, "ui.Row(c)")}.Wrap()\n\t}`;
    chain = opened;
    for (const each of modified.filter((one) => one.look.scroll === undefined && one.look.flow === undefined)) {
      const calls = [...(each.look.align === undefined ? [] : [`.AlignItems(${goAlign[each.look.align]})`]), ...(each.look.grow === true ? [".Grow(1).Shrink(1).MinWidth(0).MinHeight(0)"] : []),
        // Its colors draw over the background and the border of the look (F1987-6.98).
        ...(each.look.background === undefined ? [] : [`.Background(${goColor(component, each.look.background)})`]),
        ...(each.look.border === undefined ? [] : [`.BorderColor(${goColor(component, each.look.border)})`]), ...(each.look.dashed === true ? [".BorderStyle(ui.BorderDashed)"] : []),
        ...(each.look.sides === undefined ? [] : [`.BorderWidth(${BORDER_SIDES.map((side) => (each.look.sides.includes(side) ? "s.palette.BorderWidth" : "0")).join(", ")})`]),
        ...(each.look.opacity === undefined ? [] : [`.Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(each.look.opacity)}, "")))`]),
        ...(each.look.strike === undefined ? [] : [`.Strikethrough().DecorationColor(${goColor(component, each.look.strike)})`]),
        ...(each.look.padEnd === undefined ? [] : [`.PaddingEnd(${goLength(each.look.padEnd, look.frame === true)})`])];
      chain += `\n\tif ${each.go} {\n\t\trow${calls.join("")}\n\t}`;
    }
  }
  // The hover of a framed row draws its border while the row is not disabled, before the focus of a field, which draws over it (F1987-7.84).
  const rowHover = component.states.find((state) => state.state === "hover");
  // A flag modifier of a bound bounds the row while its flag is set; the window less a margin is the height of the window of c (F1987-8.67).
  const bounded = (component.modifiers ?? []).filter((modifier) => ROW_BOUND_KEYS.some((key) => modifier.look[key] !== undefined));
  const grouped = look.group !== undefined;
  if ((focused || framed.length > 0 || reveal !== undefined || breakpoints.length > 0 || rowHover !== undefined || bounded.length > 0 || grouped) && modified.length === 0) chain = `row := ${chain}`;
  const rowRadius = radius ?? "0";
  if (rowHover !== undefined) {
    const off = flagStates(component).some((state) => state.state === "disabled") ? ` && !${flagOf(component, "disabled").name}` : "";
    // A hover of a background draws while no modifier of a background is set, as the modifier draws over it (F1987-34.21).
    const filled = modified.filter((each) => each.look.background !== undefined).map((each) => ` && !(${each.go})`).join("");
    chain += rowHover.look.background !== undefined ? `\n\tif row.Hovered()${off}${filled} {\n\t\trow.Background(${goColor(component, rowHover.look.background)})\n\t}`
      : `\n\tif row.Hovered()${off} {\n\t\trow.BorderColor(${goColor(component, rowHover.look.border)})\n\t}`;
  }
  // The focus of a field draws the edge of the focus as the border of the row and its ring outside it (F1987-7.80).
  if (look.focusWithin === "field") {
    chain += `\n\tif row.FocusWithin() {\n\t\trow.BorderColor(${goColor(component, FOCUS.edge)})\n\t}`
      + `\n\ts.edgeFocus(row, row.FocusWithin(), ${rowRadius}, ${goColor(component, FOCUS.ring)})`;
  } else if (focused) chain += `\n\ts.partFocus(row, row.FocusWithin(), ${rowRadius})`;
  for (const state of framed) {
    const calls = [...(state.look.opacity === undefined ? [] : [`.Opacity(${goLength(state.look.opacity)})`]),
      ...(state.look.background === undefined ? [] : [`.Background(${goColor(component, state.look.background)})`]),
      ...(state.look.border === undefined ? [] : [`.Border(s.palette.BorderWidth, ${goColor(component, state.look.border)})`])];
    chain += `\n\tif ${flagOf(component, state.state).name} {\n\t\trow${calls.join("")}\n\t}`;
  }
  // Below each breakpoint the row stacks its items or changes its gap before it adds them; the width is the box of the row in the
  // previous frame, which is empty in the first frame, so a row draws wide until it has a width (F1987-6.88).
  if (breakpoints.length > 0) chain += "\n\twidth := row.LayoutBounds().W";
  for (const breakpoint of breakpoints) {
    const calls = [...(breakpoint.look.direction === "column" ? [".Column()"] : []), ...(breakpoint.look.gap === undefined ? [] : [`.Gap(${length(breakpoint.look.gap)})`])];
    chain += `\n\tif width > 0 && width < s.step(${JSON.stringify(breakpoint.below)}) {\n\t\trow${calls.join("")}\n\t}`;
  }
  // The box of the drawn frame tells whether the width crossed a breakpoint since the frame that the build read; a crossing asks the
  // context for one more frame, which builds the row on its new side, and a width on the same side asks nothing, so no frame follows
  // another by itself (F1987-6.89).
  if (breakpoints.length > 0) {
    chain += `\n\trow.Draw(func(_ *ui.Painter, box ui.Rect) {\n\t\tfor _, step := range []float32{${breakpoints.map((breakpoint) => `s.step(${JSON.stringify(breakpoint.below)})`).join(", ")}} {`
      + "\n\t\t\tif (width > 0 && width < step) != (box.W > 0 && box.W < step) {\n\t\t\t\tc.Invalidate()\n\t\t\t\treturn\n\t\t\t}\n\t\t}\n\t})";
  }
  for (const modifier of bounded) {
    const { maxWidth, maxHeight } = modifier.look;
    const bound = typeof maxHeight === "object" ? maxHeight : { length: maxHeight };
    const declared = (name) => (look.frame === true ? `s.frameLength(float32(s.options.Declared.ChromeNumber(${JSON.stringify(name)}, "px")))`
      : `float32(s.options.Declared.ChromeNumber(${JSON.stringify(name)}, "px"))`);
    const height = bound.margin === undefined ? declared(bound.length) : `min(${declared(bound.length)}, s.windowLess(c, ${length(bound.margin)}))`;
    const calls = [...(maxWidth === undefined ? [] : [`.MaxWidth(${length(maxWidth)})`]), ...(maxHeight === undefined ? [] : [`.MaxHeight(${height})`])];
    chain += `\n\tif ${modifier.modifier} {\n\t\trow${calls.join("")}\n\t}`;
  }
  // Each item of a row that wraps at a basis is a box that starts at the basis and grows into the rest of its line (F1987-7.15).
  const branchLine = look.branch === undefined ? undefined
    : `ui.Box(c).Absolute().Left(${goLength(look.branch.x)}).Top(-s.palette.BorderWidth).BottomPercent(50).Width(${goLength(look.branch.width)}).BorderWidth(0, 0, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(${goColor(component, look.branch.color)}).Radius(0, 0, 0, ${goLength(look.branch.radius)})`;
  const children = grouped ? `func() {\n\t\t${component.parts.children}(row.Hovered())\n\t}`
    : branchLine !== undefined ? `func() {\n\t\t${branchLine}\n\t\t${component.parts.children}()\n\t}` : look.wrap?.basis === undefined ? component.parts.children
    : `func() {\n\t\tbasis := ${length(look.wrap.basis)}\n\t\tfor _, item := range ${component.parts.children} {\n\t\t\tui.Box(c).Basis(basis).Grow(1).Shrink(1).MinWidth(0).Children(item)\n\t\t}\n\t}`;
  // A row that its caller places returns its element, which the caller sizes, reads the hover of and moves.
  const placed = component.parts.placed === true;
  const end = placed ? "return " : "";
  // A row of reveal is at no opacity until a flag of it or the hover of its group shows it; it keeps its place.
  if (reveal !== undefined) chain += `\n\tif !(${[...reveal.flags, ...(reveal.hover === undefined ? [] : ["hovered"])].join(" || ")}) {\n\t\trow.${reveal.leave === true ? "Hidden(true)" : "Opacity(0)"}\n\t}`;
  // A row of nested parts draws them in the order of the spec, each text and icon in the color fg, as a row has no color (F1987-18.00).
  const list = rowChildren(component);
  // A row that wraps at a basis puts each nested part and each part of the slot in a box of the basis (F1987-27).
  const basisBox = "ui.Box(c).Basis(basis).Grow(1).Shrink(1).MinWidth(0)";
  const items = list === undefined ? children
    : look.wrap?.basis !== undefined ? `func() {\n\t\tbasis := ${length(look.wrap.basis)}\n${list.flatMap((child) => (child.kind === "slot"
      ? [`\t\tfor _, item := range ${child.children} {`, `\t\t\t${basisBox}.Children(item)`, "\t\t}"]
      : [`\t\t${basisBox}.Children(func() {`, ...goChildLines(component, child, "\t\t\t", { colorValue: goColor(component, "fg"), weightValue: undefined, framed: look.frame === true, item }), "\t\t})"])).join("\n")}\n\t}`
    : `func() {\n${list.flatMap((child) => goChildLines(component, child, "\t\t", { colorValue: goColor(component, "fg"), weightValue: undefined, framed: look.frame === true, item })).join("\n")}\n\t}`;
  if (framed.length > 0 || reveal !== undefined || breakpoints.length > 0 || modified.length > 0 || bounded.length > 0 || grouped || (rowHover !== undefined && !focused)) chain += `\n\t${end}row.Children(${items})`;
  else if (placed && focused) chain += `\n\treturn row.Children(${items})`;
  else chain = `${end}${chain}.Children(${items})`;
  // A row over the window stands in an overlay of mygo, the top layer of the window, and returns its element (F1987-36.11).
  if (component.place?.over === "window") chain = `var row ui.Element\n\tui.Overlay(c, func() {\n\t\trow = ${chain.replace(/^return /, "")}\n\t})\n\treturn row`;
  const drawer = list === undefined ? component.parts.children : "each nested part";
  const comment = (bare ? `${component.name} draws ${component.summary}: a row of no element name, and ${drawer} draws its items.`
    : `${component.name} draws ${component.summary} as the element ${component.element}${component.parts.label === undefined ? ", which is also its label" : ` labelled by ${component.parts.label}`}${item === undefined ? "" : ` of the item ${item.name}`}: a row${paramsOf(component, "size").length > 0 ? " of the size width by height" : ""}${look.borderTop === undefined ? "" : ` whose top line has the width ${look.borderTop.width}`}, and ${drawer} draws its items.`)
    + (placed ? " It returns the row, which its caller places." : "");
  const height = padded === undefined ? [] : ["",
    ...commentLines("//", `${component.name}Height is the height of ${component.summary}: ${look.height.metric !== undefined ? `the chrome height ${look.height.metric}` : look.height.line === undefined ? `the line of the text step ${look.height.text}` : `the line ${look.height.line}`}${look.height.border === undefined ? "" : ` and the line ${look.height.border}`} between the top and the bottom side of its padding, which a layout reads.`),
    `func (s *Shell) ${component.name}Height() float32 {`,
    `	return ${padded.map((term) => (typeof term === "string" ? (term === "bw" ? "s.palette.BorderWidth" : length(term)) : `s.lineUp(${goScale(term.scale)}, s.metrics.${goName(term.line)})`)).join(" + ")}`,
    "}"];
  // The blur of a cover is drawn on the root of the window, which the cover does not reach, so the shell reads it (F1987-8.70).
  const blur = look.blur === undefined ? [] : ["",
    ...commentLines("//", `${component.name}Blur is the blur of what lies under ${component.summary}, which the root of the window takes.`),
    `func (s *Shell) ${component.name}Blur() float32 {`,
    `	return float32(s.options.Declared.ChromeNumber(${JSON.stringify(look.blur)}, "px"))`,
    "}"];
  return [
    ...commentLines("//", comment),
    `func (s *Shell) ${component.name}(${goParams(params)})${placed ? " ui.Element" : ""} {`,
    `	${prelude}${chain}`,
    "}",
    ...height,
    ...blur,
  ].join("\n") + goBars(component);
}

/** The context of a mygo child under its element name: c, or the binder name of a named child, bound apart by the item of its holder. */
const goChildAt = (child, item) => (child.name === undefined ? "c" : `s.binder.Name(c, ${JSON.stringify(child.name)}, ${item === undefined ? '""' : item.name})`);

/**
 * The mygo lines of a text, an icon, a nested row or a slot of a row, shared by a button and a row (F1987-18.00). The context gives the
 * color and the weight that a child without its own takes, whether the holder reads lengths at the frame factor, and the item that binds a
 * named child: a text is a ui.Text in its own look, an icon a ui.Icon of the declared icon at its named stroke and size, which turns by its
 * angle while its flag is set; a nested row is a ui.Row or a ui.Column of its look, of its element name and role, that draws its own
 * list, and a slot of a row draws the parts of the caller in the row.
 */
function goChildLines(component, child, indent, context) {
  const { colorValue, weightValue, framed, item } = context;
  const length = (value) => goLength(value, framed);
  const tint = (value) => (value === undefined ? colorValue : goColor(component, value));
  // An svg child is a box of its size, which holds the icon of its elements in its box at its named stroke while it has elements; a named
  // box is a group labelled by the label of the context, as the element tree records a box of a role.
  if (child.kind === "svg") {
    const size = length(child.look.size);
    return [`${indent}ui.Box(${goChildAt(child, item)}).Size(${context.svgWidth ?? size}, ${size})${child.name === undefined ? "" : `.Role(ui.RoleGroup).Label(${context.svgLabel ?? JSON.stringify(child.name)})`}.Center().Children(func() {`,
      `${indent}\tif svg := s.svgIcon(${child.svg}, ${child.box ?? '"0 0 16 16"'}, ${JSON.stringify(child.look.stroke)}); svg != nil {`,
      `${indent}\t\tui.Icon(c, svg).Size(${size}, ${size}).TextColor(${colorValue})`, `${indent}\t}`, `${indent}})`];
  }
  if (child.kind === "icon") {
    const drawn = `ui.Icon(c, s.declaredIcon(${child.icon}, ${JSON.stringify(child.look.stroke)})).Size(${length(child.look.size)}, ${length(child.look.size)}).TextColor(${tint(child.look.color)})`;
    const { turn } = child.look;
    if (turn === undefined) return [`${indent}${drawn}`];
    return [`${indent}${child.icon}Icon := ${drawn}\n${indent}if ${flagOf(component, turn.state).name} {\n${indent}\t${child.icon}Icon.Rotate(${turn.angle})\n${indent}}`];
  }
  if (child.kind === "slot") return [`${indent}${child.children}()`];
  if (child.kind === "row") {
    const look = child.look ?? {};
    const role = child.role === undefined ? "" : `.Role(ui.Role${{ group: "Group", list: "List", listitem: "ListItem", status: "Status" }[child.role]}).Label(${child.label ?? JSON.stringify(child.name)})`;
    const head = `${indent}ui.${look.direction === "column" ? "Column" : "Row"}(${goChildAt(child, item)})${goStructure(look, framed)}${look.fixed === true ? ".Shrink(0)" : ""}`
      + `${look.grow === true ? ".Grow(1).Basis(0).MinWidth(0).MinHeight(0)" : ""}${look.align === undefined ? "" : `.AlignItems(ui.${{ start: "Start", center: "Center", end: "End" }[look.align]})`}`
      + `${look.wrap === true ? ".Wrap().AlignContent(ui.Stretch)" : ""}${look.gap === undefined ? "" : goGapChain(look, length)}${role}.Children(func() {`;
    return [head, ...child.children.flatMap((each) => goChildLines(component, each, `${indent}\t`, context)), `${indent}})`];
  }
  return [`${indent}ui.Text(${goChildAt(child, item)}, ${child.text})`
    + `${goStructure(child.look, framed)}${child.place === "end" ? ".Margin(0, 0, 0, ui.Auto)" : ""}${goText(component, child.look, child.look.weight === undefined ? weightValue : undefined, context.sized, undefined, framed)}`
    + `.TextColor(${tint(child.look.color)})`];
}

/**
 * The calls that place a row of place in mygo (PLACE_ANCHORS): Absolute places it over the padding box of its parent, and a middle anchor
 * centers it by half of its own size, as the page does. A row of stage needs no call, as mygo places an absolute part over its parent.
 */
function goPlace(look, length) {
  const place = look.place;
  if (place === undefined) return "";
  const offset = (value) => (value === undefined || value === "u-0" ? "0" : length(value));
  const sides = anchorSides(place.anchor);
  if (place.anchor === "fill") return `.Absolute().Top(${offset(place.y)}).Right(${offset(place.x)}).Bottom(${offset(place.y)}).Left(${offset(place.x)})`;
  const call = (side) => side[0].toUpperCase() + side.slice(1);
  let chain = ".Absolute()";
  chain += sides.y === null ? ".TopPercent(50)" : `.${call(sides.y)}(${offset(place.y)})`;
  chain += sides.x === null ? ".LeftPercent(50)" : `.${call(sides.x)}(${offset(place.x)})`;
  if (sides.x === null || sides.y === null) chain += `.TranslatePercent(${sides.x === null ? -50 : 0}, ${sides.y === null ? -50 : 0})`;
  return chain;
}

/**
 * The draw method of a dot on the Shell of mygo: a box of its diameter with half of it as its radius, filled by its tone, a token or a
 * color parameter; it returns the box, so a caller places it (F1987-6.8).
 */
function goDot(component) {
  const tone = toneOf(component);
  // A ring is a border of the line width of the theme in its token over a transparent fill; the size of a mygo box counts its border, so
  // the ring takes no room, as the inset shadow of the page (F1987-6.82).
  const ring = ringed(tone);
  const paint = (token) => (isRing(token) ? `ui.Transparent, ${goColor(component, token.ring)}` : `${goColor(component, fillOf(token))}, ui.Transparent`);
  // The parameters in the order of the spec: an element name, a label, an item and a tone are strings.
  const params = goParams([["c", "*ui.Context"], ...component.params.map((param) => [param.name, param.kind === "color" ? "ui.Color" : "string"])]);
  const { label, item } = component.parts;
  const exposed = component.element === null ? "" : `${dotElementWords(component)} with the role image and the label ${label}`;
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}${toneWords(component)}${exposed}, and returns it.`),
    `func (s *Shell) ${component.name}(${params}) ui.Element {`,
  ];
  if (tone === undefined) lines.push(`\tfill := ${goColor(component, component.look.fill)}`);
  else if (ring) {
    lines.push(`\tfill, ring := ${paint(tone.default)}`, `\tswitch ${tone.name} {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\tfill, ring = ${paint(token)}`);
    lines.push("\t}");
  } else {
    lines.push(`\tfill := ${goColor(component, fillOf(tone.default))}`, `\tswitch ${tone.name} {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\tfill = ${goColor(component, fillOf(token))}`);
    lines.push("\t}");
  }
  // A dot of an element takes its element name and its item through the binder, as every named part of mygo.
  const at = component.element === null ? "c" : `s.binder.Name(c, ${component.element}, ${item ?? '""'})`;
  // The label of a dot of an element is also its tooltip, as the title of the page.
  const role = component.element === null ? "" : `.Role(ui.RoleImage).Label(${label}).Tooltip(${label})`;
  // gofmt writes the half of the diameter without spaces in the chain of a ring, which holds a later call of two arguments.
  lines.push(`\tdiameter := ${goLength(component.look.diameter)}`,
    `\treturn ui.Box(${at}).Size(diameter, diameter).Radius(${ring ? "diameter/2" : "diameter / 2"}).Shrink(0).Background(fill)${ring ? ".Border(s.palette.BorderWidth, ring)" : ""}${role}`, "}");
  return lines.join("\n");
}

/**
 * The draw method of an image in mygo (F1987-8.62): ui.Image of its source at most as wide as its container, with its edge and its corner,
 * the element of its name with the role image, named by its label.
 */
function goImage(component) {
  const { source, label } = component.parts;
  const { border, radius } = component.look;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}. It is the element ${component.element} with the role image, named ${label}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${component.element}, ${label} string, ${source} ui.ImageSource) {`,
    `\tui.Image(s.binder.Name(c, ${component.element}, ""), ${source}).MaxWidthPercent(100).Border(s.palette.BorderWidth, ${goColor(component, border)}).Radius(${goLength(radius)}).Role(ui.RoleImage).Label(${label})`,
    "}",
  ].join("\n");
}

/**
 * The draw method of a rule in mygo (F1987-7.01): a box one point wide and as high as its length, with its inset on both sides, that does
 * not shrink, in its fill; a rule of the frame reads each length at the frame factor.
 */
function goRule(component) {
  const { length, inset, fill, frame } = component.look;
  const framed = frame === true;
  const inside = goLength(inset, framed);
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}.`),
    `func (s *Shell) ${component.name}(c *ui.Context) {`,
    `\tui.Box(c).Size(${framed ? "s.frameLength(1)" : "1"}, ${goLength(length, framed)}).Margin(0, ${inside}, 0, ${inside}).Shrink(0).Background(${goColor(component, fill)})`,
    "}",
  ].join("\n");
}

/** The draw function of a space: a row that grows and draws nothing; it reads nothing of the shell, so it is a function. */
/**
 * The draw method of an icon part on the Shell of mygo (F1987-7.87): the declared icon of its look at its named stroke, of its size, which
 * keeps its size in a row, in its color; it returns the icon, so a caller places it.
 */
function goIconPart(component) {
  const { icon, stroke, size, color } = component.look;
  const choice = component.parts.icon;
  if (choice !== undefined) {
    // The table of the spec chooses the icon of the value, and each modifier of the choice colors it (F1987-12.18).
    const values = Object.entries(component.parts.icons);
    const [first] = values;
    return [
      ...commentLines("//", `${component.name} draws ${component.summary}: the icon of ${choice} of the table of the spec, and returns it.`),
      `func (s *Shell) ${component.name}(c *ui.Context, ${choice} string) ui.Element {`,
      `\ticon := ${JSON.stringify(first[1])}`,
      `\tswitch ${choice} {`,
      ...values.slice(1).flatMap(([value, name]) => [`\tcase ${JSON.stringify(value)}:`, `\t\ticon = ${JSON.stringify(name)}`]),
      "\t}",
      `\tcolor := ${goColor(component, color)}`,
      ...overLooks(component).flatMap((each) => [`\tif ${each.go} {`, `\t\tcolor = ${goColor(component, each.look.color)}`, "\t}"]),
      ...(component.parts.turn === undefined
        ? [`\treturn ui.Icon(c, s.declaredIcon(icon, ${JSON.stringify(stroke)})).Size(${goLength(size)}, ${goLength(size)}).Shrink(0).TextColor(color)`]
        // The icon of the value of the turn turns once in its period unless the motion is reduced (F1987-12.19).
        : [`\tdrawn := ui.Icon(c, s.declaredIcon(icon, ${JSON.stringify(stroke)})).Size(${goLength(size)}, ${goLength(size)}).Shrink(0).TextColor(color)`,
          `\tif ${choice} == ${JSON.stringify(component.parts.turn.value)} && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {`,
          `\t\tdrawn.Rotate(drawn.Loop(${JSON.stringify(component.name)}, s.metrics.${goName(component.parts.turn.period)}, ui.Linear) * 360)`,
          "\t}", "\treturn drawn"]),
      "}",
    ].join("\n");
  }
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}, and returns it.`),
    `func (s *Shell) ${component.name}(c *ui.Context) ui.Element {`,
    `\treturn ui.Icon(c, s.declaredIcon(${JSON.stringify(icon)}, ${JSON.stringify(stroke)})).Size(${goLength(size)}, ${goLength(size)}).Shrink(0).TextColor(${goColor(component, color)})`,
    "}",
  ].join("\n");
}

function goSpace(component) {
  return [
    `// ${component.name} draws ${component.summary}.`,
    `func ${component.name}(c *ui.Context) {`,
    "\tui.Row(c).Grow(1).Children(func() {})",
    "}",
  ].join("\n");
}

/** The draw method of a text or a button on the Shell of mygo: the element name, the command of a press, the texts, then the colors. */
function goTextMethod(component) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const press = component.behaviors.includes("press");
  // A link presses core.url.open with its address, the text into href, and a title is the tooltip of the element.
  const href = intoOf(component, "href");
  const title = intoOf(component, "title");
  // A title of the component is the result of its title function, which follows the flag of a state of its own title.
  const titled = titleOf(component);
  // mygo shows no tooltip for an empty text, so an optional title of a text of children is its tooltip as it is (F1987-30.06).
  const tip = title !== undefined ? (title.optional && childrenOf(component) === undefined ? "" : `.Tooltip(${title.name})`)
    : titled === undefined ? "" : `.Tooltip(${component.name}Title(${[...titled.texts, ...(titled.flag === undefined ? [] : [titled.flag])].join(", ")}))`;
  // A text of no element name takes no element name.
  const strings = [...(element === undefined ? [] : [element.name]), ...(press && href === undefined ? ["command"] : []),
    ...component.params.filter((param) => ["text", "tone", "icon", "item", "svg"].includes(param.kind)).map((param) => param.name)];
  // An item binds the pressed element apart from the other elements of its name.
  const item = paramsOf(component, "item")[0];
  const colors = paramsOf(component, "color").map((param) => param.name);
  // A button of the behavior focus hands its pressed element to focus of the caller, which gives it the focus and returns whether the keys
  // hold it, the flag highlighted of mygo (F1987-6.35).
  const focus = component.behaviors.includes("focus");
  const flags = paramsOf(component, "flag").map((param) => param.name).filter((name) => !(focus && name === flagOf(component, "highlighted")?.name));
  const choices = paramsOf(component, "choice").map((param) => param.name);
  const depths = paramsOf(component, "depth").map((param) => param.name);
  const look = lookOf(component, "mygo");
  // A selectable text returns its text, so its caller may reveal a part of it, as the tail view of a shown file reveals its end.
  const selectable = look.selectable === true;
  if (selectable && (press || look.fill !== undefined)) throw new Error(`${SPEC}: component ${component.name}: a selectable text is a plain text`);
  // A part of the frame reads each length and text size of its look and of its modifiers at the frame factor.
  const framed = look.frame === true;
  const length = (value) => goLength(value, framed);
  const scaled = (value) => (framed ? `s.frameLength(${value})` : value);
  const hover = component.states.find((state) => state.state === "hover");
  const flagged = flagStates(component);
  const overs = overLooks(component);
  // The states draw in the order of the spec: those before the hover, or before the highlighted state of the focus, set the variables
  // before the pressed element, and the hover and those after it once the pressed element is drawn (F1987-6.35).
  const lateAt = component.states.findIndex((state) => state.state === "hover" || (focus && state.state === "highlighted"));
  const late = lateAt < 0 ? [] : component.states.slice(lateAt);
  const early = overs.filter((each) => each.state === undefined || !late.includes(each.state));
  const exposed = element === undefined ? "It is no element."
    : element.optional ? `A nonempty ${element.name} exposes the item as the element of that name, whose text the commands read.`
      : href !== undefined ? `It opens ${href.name} with core.url.open under the element name ${element.name}.`
        : press ? `It presses the command command with params under the element name ${element.name}.` : `It is the element ${element.name}.`;
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}, showing ${text.name} in the color ${colorWords(look.color)}${toneWords(component)}. ${exposed}`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${[`${strings.join(", ")} string`, ...(press && href === undefined ? ["params any"] : []),
      ...(colors.length > 0 ? [`${colors.join(", ")} ui.Color`] : []),
      ...(flags.length > 0 ? [`${flags.join(", ")} bool`] : []), ...(choices.length > 0 ? [`${choices.join(", ")} string`] : []),
      ...depths.map((name) => `${name} int`), ...paramsOf(component, "children").map((param) => `${param.name} func()`),
      ...(focus ? ["focus func(ui.Element) bool"] : [])].join(", ")})${focus || (press && href === undefined) || selectable ? " ui.Element" : ""} {`,
  ];
  // A state of a flag draws its color and its weight while its flag is set: the label reads them from the variables color and weight,
  // which hold the look and take the look of each state whose flag is set, in the order of the spec.
  let colorValue = goColor(component, look.color);
  let weightValue;
  const colorParam = component.params.some((item) => item.name === look.color && item.kind === "color");
  const colorVariable = colorParam ? look.color : "color";
  const declared = [];
  const bases = [];
  if (drawsOver(component, "color")) {
    if (!colorParam) declared.push(colorVariable), bases.push(colorValue);
    colorValue = colorVariable;
  }
  if (overs.some((each) => each.look.weight !== undefined)) {
    declared.push("weight");
    bases.push(look.weight === undefined ? 's.weight("weight-regular")' : goWeight(look.weight));
    weightValue = "weight";
  }
  // The background and the border of the states start transparent, and the pressed element draws them after the hover sets its own.
  // A button of children may fill and frame its box at rest, which the variables then start with.
  const rest = childrenOf(component) === undefined ? {} : look;
  const filled = drawsOver(component, "background") || rest.background !== undefined;
  const edged = drawsOver(component, "border") || look.edge === true;
  if (filled) declared.push("background"), bases.push(rest.background === undefined ? "ui.Color{}" : goColor(component, rest.background));
  if (edged) declared.push("edge"), bases.push(rest.border === undefined ? "ui.Color{}" : goColor(component, rest.border));
  // The text size and the padding of a modifier replace those of the look, so the label reads them from the variables size and pad.
  const pads = (padding) => `[4]float32{${paddingSides(padding).map((side) => (side === "u-0" ? "0" : length(side))).join(", ")}}`;
  const sized = modifies(component, "size");
  // The text size is the variable size, or textSize when a parameter of the part is named size, as the size choice of controlsButton.
  const sizeName = component.params.some((param) => param.name === "size") ? "textSize" : "size";
  const padded = modifies(component, "padding");
  // The font of a modifier of mono replaces that of the look, so the label reads it from the variable font.
  const fonted = modifies(component, "mono") || modifies(component, "font");
  if (fonted) declared.push("font"), bases.push(look.mono === true ? 's.fontStack("mono-system")' : `s.options.Declared.ChromeValue(${JSON.stringify(look.font)})`);
  if (sized) declared.push(sizeName), bases.push(look.size !== undefined ? length(look.size) : look.scale !== undefined ? scaled(`s.text${goName(scaleStep(look.scale), true)}()`) : length((childrenOf(component) ?? []).find((child) => child.kind === "text")?.look.size));
  if (padded) declared.push("pad"), bases.push(pads(look.padding ?? ["u-0"]));
  if (declared.length > 0) lines.push(`\t${declared.join(", ")} := ${bases.join(", ")}`);
  // Each modifier, then each state of a flag before the hover, sets the variables while the caller chooses it.
  const assigned = (each) => {
    const names = [];
    const values = [];
    if (each.look.color !== undefined) names.push(colorVariable), values.push(goColor(component, each.look.color));
    if (each.look.weight !== undefined) names.push("weight"), values.push(goWeight(each.look.weight));
    if (each.look.background !== undefined) names.push("background"), values.push(goColor(component, each.look.background));
    if (each.look.border !== undefined) names.push("edge"), values.push(goColor(component, each.look.border));
    if (each.look.font !== undefined) names.push("font"), values.push(`s.options.Declared.ChromeValue(${JSON.stringify(each.look.font)})`);
    if (each.look.mono === true) names.push("font"), values.push('s.fontStack("mono-system")');
    if (each.look.size !== undefined) names.push(sizeName), values.push(length(each.look.size));
    if (each.look.padding !== undefined) names.push("pad"), values.push(pads(each.look.padding));
    return names.length === 0 ? [] : [`${names.join(", ")} = ${values.join(", ")}`];
  };
  for (const each of early) {
    const assignment = assigned(each);
    if (assignment.length > 0) lines.push(`\tif ${each.go} {`, `\t\t${assignment[0]}`, "\t}");
  }
  // The states from the hover on, in the order of the spec, at indent once the pressed element local is drawn: the hover by the pressed
  // element, the highlighted state of the focus while focus returns true or the element shows the focus of the keys, and a state of a
  // flag while its flag is set.
  const lateLines = (local, indent, hoverLines) => late.flatMap((state) => {
    if (state.state === "hover") return hoverLines;
    const each = overs.find((over) => over.state === state);
    const assignment = assigned(each);
    const condition = focus && state.state === "highlighted" ? `highlighted || ${local}.FocusVisible()` : each.go;
    return assignment.length === 0 ? [] : [`${indent}if ${condition} {`, `${indent}\t${assignment[0]}`, `${indent}}`];
  });
  // The slot of the svg child, which a flag modifier widens (F1987-6.35).
  const slotted = (component.modifiers ?? []).filter((modifier) => modifier.look.slot !== undefined);
  const svgChild = (childrenOf(component) ?? []).find((child) => child.kind === "svg");
  if (slotted.length > 0) {
    lines.push(`\tslot := ${length(svgChild.look.size)}`);
    for (const modifier of slotted) lines.push(`\tif ${modifier.modifier} {`, `\t\tslot = ${length(modifier.look.slot)}`, "\t}");
  }
  // A button that centers its label without a box holds the width itself, so the label is centered in it (F1987-7.82).
  const holdsWidth = press && look.align === "center" && look.fill === undefined && look.width !== undefined;
  const labelLook = { ...look, ...(padded ? { padding: undefined } : {}), ...(holdsWidth ? { width: undefined } : {}) };
  const padding = padded ? ".Padding(pad[0], pad[1], pad[2], pad[3])" : "";
  // The body of a press part: its label, or a ui.Text of each child of a button of children in its own look and the color of the button
  // when it names none; a child at the end takes the free space before it.
  // An icon child is a ui.Icon of the declared icon at its named stroke and size, in the color of the button.
  // An icon of a color of its own draws in it, and an icon that turns turns by its angle while its flag is set; mygo turns it at once.
  // The svg child of a button is as wide as the slot of a modifier, and a named one is labelled by the text of the button.
  const context = { colorValue, weightValue, framed, item, sized: sized ? sizeName : undefined, svgWidth: slotted.length > 0 ? "slot" : undefined, svgLabel: text.name };
  const iconLine = (child, indent = "\t\t") => goChildLines(component, child, indent, context)[0];
  // A named child is drawn under its element name, bound apart by the item of the button (F1987-6.35).
  const childAt = (child) => goChildAt(child, item);
  // An svg child is a box of its size, which holds the icon of its elements in its box at its named stroke while it has elements; a named
  // box is a group labelled by the text of the button, as the element tree records a box of a role.
  const svgLines = (child, indent) => goChildLines(component, child, indent, context);
  // A slot child is a row at the end that holds the parts of its children parameter; a text child takes the weight of a state of a flag.
  // A slot of a lead draws the lead first while it is not empty and its flag is not set, then the parts of the caller.
  const slotLine = (child, indent) => {
    // The slot of a column stands across the width of the button, a column of its parts (F1987-40.01).
    if (look.direction === "column") return `${indent}ui.Column(c).FillWidth().Children(${child.children})`;
    const row = `ui.Row(c).Margin(0, 0, 0, ui.Auto)${child.look?.fixed === true ? ".Shrink(0)" : ""}.AlignItems(ui.Center)${child.look?.gap === undefined ? "" : `.Gap(${length(child.look.gap)})`}`;
    const { lead } = child;
    if (lead === undefined) return `${indent}${row}.Children(${child.children})`;
    const text = `ui.Text(c, ${lead.text})${goStructure(lead.look ?? {}, framed)}${goText(component, lead.look ?? {}, lead.look?.weight === undefined ? weightValue : undefined, undefined, undefined, framed)}`
      + `.TextColor(${lead.look?.color === undefined ? colorValue : goColor(component, lead.look.color)})`;
    return [`${indent}${row}.Children(func() {`, `${indent}\tif !${flagOf(component, lead.unless).name} && ${lead.text} != "" {`, `${indent}\t\t${text}`, `${indent}\t}`,
      `${indent}\t${child.children}()`, `${indent}})`].join("\n");
  };
  // The lines of one child of a button of children.
  const childLines = (child, indent = "\t\t") => (child.kind === "icon" ? (optionalIcon(component, child) ? [`${indent}if ${child.icon} != "" {`, iconLine(child, `${indent}\t`), `${indent}}`] : [iconLine(child, indent)]) : child.kind === "slot" ? [slotLine(child, indent)]
    : child.kind === "svg" ? svgLines(child, indent) : goChildLines(component, child, indent, context));
  const bodyLinesPlain = (indent = "\t\t") => (childrenOf(component) === undefined ? [`${indent}${textLine("c")}`] : childrenOf(component).flatMap((child) => childLines(child, indent)));
  const bodyLines = (indent = "\t\t") => hiddenText(component, bodyLinesPlain(indent), indent);
  // A text that keeps its breaks is one paragraph, which holds no blank line (F1987-7.29).
  // A text of a path draws the zero-width space after each separator (F1987-8.18); the binder keeps the text.
  const shown = look.breaks === "keep" ? `keptLines(${text.name})` : look.breaks === "path" ? `pathBreaks(${text.name})` : text.name;
  const textLine = (at, textLook = look) => `ui.Text(${at}, ${shown})${goStructure(labelLook, framed, depths[0], isBox(labelLook))}${padding}${goText(component, textLook, weightValue, sized ? sizeName : undefined, fonted ? "font" : undefined, framed)}.TextColor(${colorValue})${component.role === "heading" ? `.Role(ui.RoleHeading).Level(${component.level})` : component.role === "paragraph" ? ".Role(ui.RoleParagraph)" : ""}`;
  if (press) {
    // A tone of a box of a button sets the variable fill, and a tone of objects the variable color too, by a switch on its value
    // (F1987-6.26).
    const tone = toneOf(component);
    if (tone !== undefined) {
      const toneFields = ["fill", ...(toneColored(component) ? ["color"] : []), ...(toneBordered(component) ? ["border"] : [])];
      const names = toneFields.join(", ");
      const values = (token) => toneFields.map((field) => goColor(component, toneToken(token, field))).join(", ");
      lines.push(`\t${names} := ${values(tone.default)}`, `\tswitch ${tone.name} {`);
      for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\t${names} = ${values(token)}`);
      lines.push("\t}");
    }
    // A clickable element of mygo without a cursor of its own shows the default cursor (ui/runtime.go:1638 and :1655 of the mygo fork),
    // so the pressed element sets the pointer, as the page draws cursor:pointer (F1987-6.16).
    // A text into label is the accessible name of the element while it is given, and the text of the part names it otherwise.
    const spoken = intoOf(component, "label");
    if (spoken !== undefined) lines.push(`\tspoken := ${text.name}`, `\tif ${spoken.name} != "" {`, `\t\tspoken = ${spoken.name}`, "\t}");
    // A button of no box that centers its label holds its width and centers the label in it (F1987-7.81).
    const middle = look.align === "center" && look.fill === undefined
      ? `${holdsWidth ? `.Width(${length(look.width)})` : ""}.AlignItems(ui.Center).Justify(ui.Center)` : "";
    const role = `.Role(ui.Role${{ radio: "Radio", link: "Link", tab: "Tab" }[component.role] ?? "Button"}).Label(${spoken === undefined ? text.name : "spoken"})${tip}.Cursor(ui.CursorPointer)${middle}`;
    const local = href === undefined ? "button" : "link";
    // The element tree folds the label into the pressed element and reads its size and weight there, so the element states them.
    let font = "";
    if (look.size !== undefined) font += `.FontSize(${sized ? "size" : length(look.size)})`;
    if (look.scale !== undefined) font += `.FontSize(${sized ? "size" : scaled(goScale(look.scale))})`;
    if (weightValue !== undefined) font += `.FontWeight(${weightValue})`;
    else if (look.weight !== undefined) font += `.FontWeight(${goWeight(look.weight)})`;
    const marked = flagged.map((state) => flagState(component, state.state).mygo(flagOf(component, state.state).name)).join("");
    // A part of a height, a width or a square box of a modifier centers its label in the box, as a button of the page does; a button of
    // children already centers its row across.
    const centered = !boxed(component) ? "" : childrenOf(component) === undefined ? ".AlignItems(ui.Center).Justify(ui.Center)" : ".Justify(ui.Center)";
    const pressing = href === undefined ? `command, ${item === undefined ? '""' : item.name}, params` : `"core.url.open", "", map[string]any{"url": ${href.name}}`;
    // A button of children draws their row on the pressed element: its center alignment, its gap and its structure fields; the padding of a
    // modifier is the variable pad there, as the label reads it.
    const children = childrenOf(component);
    // The parts of a slot child are elements of the button, which the element tree reports only when the button asks for its children.
    const row = children === undefined ? ""
      : `${children.some((child) => child.kind === "slot") ? ".ShowChildren()" : ""}${look.direction === "column" ? ".Column()" : ""}${look.fixed === true ? ".Shrink(0)" : ""}.AlignItems(ui.Center)${look.gap === undefined ? "" : `.Gap(${length(look.gap)})`}${goStructure(padded ? { ...look, padding: undefined } : look, framed, depths[0])}${padded ? ".Padding(pad[0], pad[1], pad[2], pad[3])" : ""}${look.after === undefined ? "" : `.Margin(0, 0, ${length(look.after)}, 0)`}`;
    // The corner of the look rounds the pressed element and its focus.
    const corner = look.radius === undefined ? "0" : length(look.radius);
    const rounded = look.radius === undefined ? "" : `.Radius(${corner})`;
    if (namedChildren(component)) {
      // The element tree holds no element inside a pressed element, so a button of named children is a row of the look under a pressed
      // element that covers it and comes after it; the hover reads the pressed element and the row draws the fill and the border
      // (docs/spec/host-parity.md#structure-fields).
      const fill = look.width === "fill" ? ".FillWidth()" : "";
      if (focus) lines.push(`\tvar ${local} ui.Element`);
      lines.push(`\tui.Box(c)${fill}.Children(func() {`,
        `\t\trow := ui.Row(c)${fill}.AlignItems(ui.Center)${look.gap === undefined ? "" : `.Gap(${length(look.gap)})`}${goStructure({ ...look, width: undefined }, framed, depths[0])}${rounded}`);
      const height = look.height;
      if (typeof height === "string") lines.push(`\t\trow.Height(${length(height)})`);
      else if (height !== undefined) lines.push(`\t\trow.Height(${scaled(`s.step("line-${height.text}")${height.space === "u-0" ? "" : ` + 2*s.step(${JSON.stringify(height.space)})`}`)})`);
      // A button of the behavior focus draws the highlighted state in place of the focus of a part and hands its pressed element to focus.
      lines.push(`\t\t${local} ${focus ? "=" : ":="} s.binder.Press(c, ${element.name}, ${pressing})${role}${font}${marked}`,
        `\t\t${local}.Absolute().Left(0).Top(0).Right(0).Bottom(0)${focus ? ".FocusRing(false)" : ""}`,
        focus ? `\t\thighlighted := focus(${local})` : `\t\ts.partFocus(${local}, ${local}.FocusVisible(), ${corner})`);
      const hoverLines = [];
      if (hover !== undefined) {
        hoverLines.push(...commentLines("\t\t//", `The hover draws ${hoverText(hover)}${hover.design === undefined ? "" : ` (${hover.design})`}.`));
        const names = [];
        const values = [];
        if (hover.look.color !== undefined) names.push(colorVariable), values.push(goColor(component, hover.look.color));
        if (hover.look.background !== undefined) names.push("background"), values.push(goColor(component, hover.look.background));
        if (hover.look.border !== undefined) names.push("edge"), values.push(goColor(component, hover.look.border));
        if (names.length > 0) hoverLines.push(`\t\tif ${local}.Hovered() {`, `\t\t\t${names.join(", ")} = ${values.join(", ")}`, "\t\t}");
      }
      lines.push(...lateLines(local, "\t\t", hoverLines));
      const box = [...(filled ? [".Background(background)"] : []), ...(edged ? [".Border(s.palette.BorderWidth, edge)"] : [])];
      if (box.length > 0) lines.push(`\t\trow${box.join("")}`);
      lines.push("\t\trow.Children(func() {", ...bodyLines("\t\t\t"), "\t\t})", "\t})", ...(focus ? [`\treturn ${local}`] : []), "}");
      return lines.join("\n");
    }
    lines.push(`\t${local} := s.binder.Press(c, ${element.name}, ${pressing})${role}${font}${marked}${centered}${row}${rounded}${goSelf(look)}`);
    // An optional title is the tooltip of the element while it is given.
    if (title?.optional) lines.push(`\tif ${title.name} != "" {`, `\t\t${local}.Tooltip(${title.name})`, "\t}");
    // The keys focus the pressed element, which draws the focus of a part in place of the ring of the system, at the corner of the part.
    // A button of the behavior focus draws the highlighted state in place of it and hands its pressed element to focus.
    lines.push(...(focus ? [`\t${local}.FocusRing(false)`, `\thighlighted := focus(${local})`] : [`\ts.partFocus(${local}, ${local}.FocusVisible(), ${corner})`]));
    // The height of a button of children, the line of a text step and twice a space step or a chrome metric, on the pressed element.
    // A text button of no box takes the height of its look with its label centered across (F1987-27.54).
    const height = children === undefined ? (isBox(look) ? undefined : look.height) : look.height;
    if (typeof height === "string") lines.push(`\t${local}.Height(${length(height)})${children === undefined ? ".AlignItems(ui.Center)" : ""}`);
    else if (height !== undefined) lines.push(`\t${local}.Height(${scaled(`s.step("line-${height.text}")${height.space === "u-0" ? "" : ` + 2*s.step(${JSON.stringify(height.space)})`}`)})`);
    // A state of a flag draws its opacity and its cursor on the pressed element while its flag is set.
    for (const each of overs.filter((item) => item.state !== undefined)) {
      const calls = `${each.look.opacity === undefined ? "" : `.Opacity(${goLength(each.look.opacity)})`}${each.look.cursor === undefined ? "" : `.Cursor(${goCursor(each.look.cursor)})`}`;
      if (calls !== "") lines.push(`\tif ${each.go} {`, `\t\t${local}${calls}`, "\t}");
    }
    // The box of each modifier: its height, its width and a square box, which takes its height as its width.
    for (const each of overs.filter((item) => item.state === undefined)) {
      const calls = [];
      const height = each.look.height;
      // A height of a chrome metric is the metric of the shell, and the width fill fills the width of the container.
      if (typeof height === "string") calls.push(`.Height(${length(height)})`);
      else if (height !== undefined) calls.push(`.Height(${scaled(`s.step("line-${height.text}")${height.space === "u-0" ? "" : ` + 2*s.step(${JSON.stringify(height.space)})`}`)})`);
      if (each.look.width === "fill") calls.push(".FillWidth()");
      else if (each.look.width !== undefined) calls.push(`.Width(${length(each.look.width)})`);
      if (each.look.square === true) calls.push(".AspectRatio(1)");
      calls.push(goSelf(each.look));
      if (calls.join("") !== "") lines.push(`\tif ${each.go} {`, `\t\t${local}${calls.join("")}`, "\t}");
    }
    // The box of a button: the padding of its look and its fill on the pressed element, which its radius rounds (F1987-6.26).
    const fillBox = look.fill === undefined ? [] : [`.Padding(${paddingSides(look.padding).map((side) => (side === "u-0" ? "0" : length(side))).join(", ")})`,
      `.Background(${tone === undefined ? goColor(component, look.fill) : "fill"})`];
    const box = [...fillBox, ...(filled ? [".Background(background)"] : []), ...(edged ? [".Border(s.palette.BorderWidth, edge)"] : [])];
    const boxLine = box.length > 0 ? [`\t${local}${box.join("")}`] : [];
    const hovers = modifierHovers(component);
    if (hover === undefined && hovers.length === 0) {
      lines.push(...lateLines(local, "\t", []), ...boxLine, `\t${local}.Children(func() {`, ...bodyLines(), "\t})");
    } else {
      const hoverBlock = [];
      if (hover !== undefined) hoverBlock.push(...commentLines("\t//", `The hover draws ${hoverText(hover)}${hover.design === undefined ? "" : ` (${hover.design})`}.`));
      // A part of a quiet flag draws no hover while its flag is set, as a selected item of the menu (F1987-7.38).
      const quiet = quietStates(component).filter((state) => state.state !== "disabled").map((state) => ` && !${flagOf(component, state.state).name}`).join("");
      hoverBlock.push(`\thovered := ${local}.Hovered()${quiet}`);
      // The hover of the part sets the variables, and then the hover of each chosen modifier.
      const assign = (over, indent) => {
        const names = [];
        const values = [];
        if (over.color !== undefined) names.push(colorVariable), values.push(goColor(component, over.color));
        if (over.background !== undefined) names.push("background"), values.push(goColor(component, over.background));
        if (over.border !== undefined) names.push("edge"), values.push(goColor(component, over.border));
        return names.length === 0 ? [] : [`${indent}${names.join(", ")} = ${values.join(", ")}`];
      };
      // The hover of a button of children may set a chrome opacity on its pressed element (F1987-20.00).
      const inside = [...(hover?.look.opacity === undefined ? [] : [`\t\t${local}.Opacity(float32(s.options.Declared.ChromeNumber(${JSON.stringify(hover.look.opacity)}, "")))`]), ...(hover === undefined ? [] : assign(hover.look, "\t\t")),
        ...hovers.flatMap((each) => [`\t\tif ${each.go} {`, ...assign(each.hover, "\t\t\t"), "\t\t}"])];
      if (inside.length > 0) hoverBlock.push("\tif hovered {", ...inside, "\t}");
      // The states after the hover in the spec set the variables again after it.
      lines.push(...(hover === undefined ? [...hoverBlock, ...lateLines(local, "\t", [])] : lateLines(local, "\t", hoverBlock)));
      lines.push(...boxLine, `\t${local}.Children(func() {`);
      if (hover?.look.underline === true && childrenOf(component) === undefined) lines.push(`\t\ttext := ${textLine("c")}`, "\t\tif hovered {", "\t\t\ttext = text.Underline()", "\t\t}");
      else if (hover?.look.underline === true) {
        // The hover underlines each text child of a button of children, which mygo draws as a text of its own.
        for (const child of childrenOf(component)) {
          if (child.kind !== "text") lines.push(...childLines(child));
          else lines.push(childLines(child)[0].replace("\t\tui.Text(", `\t\t${child.text}Text := ui.Text(`), "\t\tif hovered {", `\t\t\t${child.text}Text.Underline()`, "\t\t}");
        }
      } else lines.push(...bodyLines());
      lines.push("\t})");
    }
    if (focus) lines.push(`\treturn ${local}`);
  } else {
    // A named text of an item binds its element with the item, as a pressed element does (F1987-6.45).
    let at = element === undefined ? "c" : `s.binder.Name(c, ${element.name}, ${item === undefined ? '""' : item.name})`;
    if (element?.optional) {
      lines.push("\tat := c", `\tif ${element.name} != "" {`, `\t\tat = s.binder.Name(c, ${element.name}, ${item === undefined ? '""' : item.name})`, "\t}");
      at = "at";
    }
    // A modifier of a self alignment aligns the element while the caller chooses it (F1987-6.84).
    const aligned = overs.filter((each) => each.state === undefined && each.look.alignSelf !== undefined);
    const alignLines = (local) => aligned.flatMap((each) => [`\tif ${each.go} {`, `\t\t${local}${goSelf(each.look)}`, "\t}"]);
    // A modifier of a wrap cuts the text while the caller chooses it, and the text wraps by its look otherwise (F1987-9.25).
    const wraps = overs.filter((each) => each.state === undefined && each.look.wrap !== undefined);
    const wrapLines = (local) => {
      if (wraps.length === 0) return [];
      const out = wraps.flatMap((each, at) => [`\t${at === 0 ? "" : "} else "}if ${each.go} {`, `\t\t${local}${goWrap(each.look.wrap)}`]);
      return goWrap(look.wrap) === "" ? [...out, "\t}"] : [...out, "\t} else {", `\t\t${local}${goWrap(look.wrap)}`, "\t}"];
    };
    // A selectable text is a container of mygo whose accessible name is its text, as the page names the pre by its text (F1987-8.61).
    const named = selectable ? `.Label(${text.name})` : "";
    // A followed text shows its end while its flag is set, which the framework resolves against the layout of this frame.
    const follow = component.follow === undefined ? [] : [`\tif ${component.follow} {`, "\t\tline.ScrollIntoView(ui.ScrollIntoViewOptions{Block: ui.ScrollEnd})", "\t}"];
    if (!isBox(look) && aligned.length === 0 && wraps.length === 0 && follow.length > 0) lines.push(`\tline := ${textLine(at)}${tip}${goSelf(look)}${named}`, ...follow, "\treturn line");
    else if (!isBox(look) && aligned.length === 0 && wraps.length === 0) lines.push(`\t${selectable ? "return " : ""}${textLine(at)}${tip}${goSelf(look)}${named}`);
    else if (!isBox(look)) {
      lines.push(`\tline := ${textLine(at, wraps.length === 0 ? look : { ...look, wrap: undefined })}${tip}${goSelf(look)}${named}`, ...alignLines("line"), ...wrapLines("line"),
        ...follow, ...(selectable ? ["\treturn line"] : []));
    }
    else {
      // The box of the text: a ui.Box with the padding, the radius and the fill, which is the element and holds the text; a tone fills it
      // with the token of its value. A box of the frame reads each length at the frame factor, and its height is the line of its text, and
      // a box of align center centers its text (F1987-6.23).
      const frame = look.frame === true;
      const tone = toneOf(component);
      if (tone !== undefined) {
        lines.push(`\tfill := ${goColor(component, fillOf(tone.default))}`, `\tswitch ${tone.name} {`);
        for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\tfill = ${goColor(component, fillOf(token))}`);
        lines.push("\t}");
        // A tone that also names the color of the text gives the text the color of its value (F1987-28.13).
        if (toneColored(component)) {
          lines.push(`\tcolor := ${goColor(component, toneToken(tone.default, "color"))}`, `\tswitch ${tone.name} {`);
          for (const [value, token] of Object.entries(tone.tones)) lines.push(`\tcase ${JSON.stringify(value)}:`, `\t\tcolor = ${goColor(component, toneToken(token, "color"))}`);
          lines.push("\t}");
        }
      }
      if (look.height !== undefined) lines.push(`\theight := ${goLength(look.height, frame)}`);
      // A text of children takes the height of a modifier while the caller chooses it, as its padding and its text size (F1987-30.06).
      if (look.height !== undefined && childrenOf(component) !== undefined) {
        for (const each of overs.filter((over) => over.state === undefined && over.look.height !== undefined)) lines.push(`\tif ${each.go} {`, `\t\theight = ${goLength(each.look.height, frame)}`, "\t}");
      }
      if (!padded) lines.push(`\tpad := [4]float32{${paddingSides(look.padding).map((side) => (side === "u-0" ? "0" : goLength(side, frame))).join(", ")}}`);
      const shrink = look.wrap === "none" || look.fixed === true ? ".Shrink(0)" : "";
      const sized = [...(look.height === undefined ? [] : [".Height(height)"]),
        ...WIDTH_KEYS.filter((key) => look[key] !== undefined).map((key) => goWidth(look, key, frame)),
        ...(look.align === "center" ? [".Center()"] : [])].join("");
      // A border draws the line of the theme width on every side, in place of the fill or with it (F1987-6.66).
      const fill = look.fill === undefined ? "" : `.Background(${tone === undefined ? goColor(component, look.fill) : "fill"})`;
      const edge = look.border === undefined ? "" : `.Border(s.palette.BorderWidth, ${goColor(component, look.border)})`;
      // A box of the role group is a group named by its text, as the badge of a settings row (F1987-30.19).
      const grouped = component.role === "group" ? `.Role(ui.RoleGroup).Label(${text.name})` : "";
      const box = `ui.Box(${at})${shrink}.Padding(pad[0], pad[1], pad[2], pad[3]).Radius(${goLength(look.radius, frame)})${fill}${edge}${sized}${tip}${goSelf(look)}${grouped}`;
      // A text of children lays them in a row of the box at the center across, with the gap of the look, as a button of children does
      // (F1987-30.06).
      if (childrenOf(component) !== undefined) lines.push(`\t${box}.Row().AlignItems(ui.Center)${look.gap === undefined ? "" : `.Gap(${length(look.gap)})`}.Children(func() {`, ...bodyLinesPlain(), "\t})");
      else if (aligned.length === 0) lines.push(`\t${box}.Children(func() {`, `\t\t${textLine("c")}`, "\t})");
      else lines.push(`\tbox := ${box}`, ...alignLines("box"), "\tbox.Children(func() {", `\t\t${textLine("c")}`, "\t})");
    }
  }
  // The draw method of a press part returns the pressed element, which a caller may anchor a layer to.
  if (press && href === undefined) lines.push("\treturn button");
  lines.push("}");
  return lines.join("\n");
}

/**
 * The draw method of a button of an icon on the Shell of mygo (F1987-6.9): it presses the command with params under the element name, its
 * text is its label and its tooltip, a flag state marks it, its box and its icon follow the frame factor of a look of the frame, and the
 * hover draws the icon color and the background over the look.
 */
function goIconMethod(component) {
  if (component.look.icon.scale !== undefined) return goImageIconMethod(component);
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const { icon, radius, color, frame } = component.look;
  const length = (value) => goLength(value, frame === true);
  // An item binds the pressed element apart from the other elements of its name (F1987-6.33).
  const item = paramsOf(component, "item")[0];
  const strings = [element.name, "command", ...component.params.filter((param) => ["text", "icon", "item"].includes(param.kind)).map((param) => param.name)];
  const flags = paramsOf(component, "flag").map((param) => param.name);
  // The radius of a part of the frame follows the frame factor, as its box does.
  const radiusValue = radius === undefined ? "0" : length(radius);
  const marked = flagStates(component).map((state) => flagState(component, state.state).mygo(flagOf(component, state.state).name)).join("");
  const hover = component.states.find((state) => state.state === "hover");
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}: the declared icon ${component.parts.icon} at the named stroke ${icon.stroke} in the color ${colorWords(color)}, and ${text.name} is its name and its tooltip. It presses the command command with params under the element name ${element.name}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${[`${strings.join(", ")} string`, "params any", ...(flags.length > 0 ? [`${flags.join(", ")} bool`] : []),
      ...(component.parts.badge === undefined ? [] : [`${component.parts.badge} func()`])].join(", ")}) ui.Element {`,
    // A press part shows the pointer, as the page draws cursor:pointer (F1987-6.17).
    `\tbutton := s.binder.Press(c, ${element.name}, command, ${item === undefined ? '""' : item.name}, params).Role(ui.RoleButton).Label(${text.name}).Tooltip(${text.name}).Cursor(ui.CursorPointer)${marked}`,
    `\ts.partFocus(button, button.FocusVisible(), ${radiusValue})`,
    ...(component.look.start === undefined ? [] : [`\tbutton.MarginStart(${length(component.look.start)})`]),
    `\tbutton${icon.square !== undefined ? `.Size(${goSquare(icon.square, frame === true)}, ${goSquare(icon.square, frame === true)})` : icon.width === undefined ? "" : `.Size(${length(icon.width)}, ${length(icon.height)})`}.Shrink(0).Center()${radius === undefined ? "" : `.Radius(${radiusValue})`}`,
    `\tcolor := ${goColor(component, color ?? "fg")}`,
  ];
  // A state of a flag draws its color and its background over the look while its flag is set, and the hover over them.
  const overs = [...flagStates(component).map((state) => [flagOf(component, state.state).name, state.look]), ...(hover === undefined ? [] : [["button.Hovered()", hover.look, hover]])];
  for (const [condition, look, state] of overs) {
    const inside = [...(look.color === undefined ? [] : [`\t\tcolor = ${goColor(component, look.color)}`]),
      ...(look.background === undefined ? [] : [`\t\tbutton.Background(${goColor(component, look.background)})`])];
    if (inside.length === 0) continue;
    if (state !== undefined) lines.push(...commentLines("\t//", `The hover draws ${[...(look.color === undefined ? [] : [`the icon in the token ${look.color}`]), ...(look.background === undefined ? [] : [`the background in ${colorWords(look.background)}`])].join(" and ")}${state.design === undefined ? "" : ` (${state.design})`}.`));
    lines.push(`\tif ${condition} {`, ...inside, "\t}");
  }
  lines.push("\tbutton.Children(func() {", `\t\tsize := ${length(icon.size)}`,
    `\t\tui.Icon(c, s.declaredIcon(${component.parts.icon}, ${JSON.stringify(icon.stroke)})).Size(size, size).TextColor(color)`,
    // The badge draws inside a box at the top end corner of the button.
    ...(component.parts.badge === undefined ? [] : [`\t\tif ${component.parts.badge} != nil {`,
      ...(component.look.badge === undefined ? [`\t\t\tui.Box(c).Absolute().Top(0).Right(0).Children(${component.parts.badge})`]
        : [`\t\t\toffset := ${length(component.look.badge.offset)}`, `\t\t\tui.Box(c).Absolute().Top(offset).Right(offset).Children(${component.parts.badge})`]), "\t\t}"]),
    "\t})",
    // The draw method of a press part returns the pressed element, which a caller may anchor a layer to.
    "\treturn button", "}");
  return lines.join("\n");
}

/**
 * The mygo method of a button of an icon of a scale: the press of the button around drawImageIcon of the shell, which draws the declared
 * icon in the proportions of its box at the text size of the metric, in the mode value of the color (F1987-6.24).
 */
function goImageIconMethod(component) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const { icon, color, frame } = component.look;
  const strings = [element.name, "command", ...component.params.filter((param) => param.kind === "text" || param.kind === "icon").map((param) => param.name)];
  const size = `s.textAt(${goLength(icon.scale)})`;
  return [
    ...commentLines("//", `${component.name} draws ${component.summary}: the declared icon ${component.parts.icon}, an image of its own colors, at the text size ${icon.scale} in the mode color ${color.mode}, and ${text.name} is its name and its tooltip. It presses the command command with params under the element name ${element.name}.`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${strings.join(", ")} string, params any) ui.Element {`,
    `\tbutton := s.binder.Press(c, ${element.name}, command, "", params).Role(ui.RoleButton).Label(${text.name}).Tooltip(${text.name})`,
    "\ts.partFocus(button, button.FocusVisible(), 0)",
    "\tbutton.Shrink(0).Center()",
    "\tbutton.Children(func() {",
    `\t\ts.drawImageIcon(c, ${component.parts.icon}, s.modeValue(${JSON.stringify(color.mode)}), ${frame === true ? `s.frameLength(${size})` : size})`,
    "\t})",
    "\treturn button",
    "}",
  ].join("\n");
}

/**
 * The side of a square icon box in mygo: the size of the text step and twice the space step on the whole point, a half up, at the frame
 * factor for a part of the frame.
 */
function goSquare(square, frame) {
  // gofmt writes a sum among the two arguments of Size without spaces.
  const side = `whole(s.step("size-${square.text}")${square.space === "u-0" ? "" : `+2*s.step(${JSON.stringify(square.space)})`})`;
  return frame ? `s.frameLength(${side})` : side;
}

/** The side of a square icon box in gpuikit: the size of the text step and twice the space step of the frame look on the whole pixel, a half up. */
const rustSquare = (square) => `(self.look.step("size-${square.text}")${square.space === "u-0" ? "" : ` + self.look.step(${JSON.stringify(square.space)}) * 2.`}).round()`;

/** What the hover of a component draws, in words. */
function hoverText(hover) {
  const parts = [];
  if (hover.look.color !== undefined) parts.push(`the label in the token ${hover.look.color}`);
  if (hover.look.underline === true) parts.push("underlines it");
  if (hover.look.background !== undefined) parts.push(`the background in ${colorWords(hover.look.background)}`);
  if (hover.look.border !== undefined) parts.push(`the border in ${colorWords(hover.look.border)}`);
  return parts.join(" and ");
}

// ---- gpuikit -------------------------------------------------------------------------------------------------------------------------

/** The Rust names of a declared name: statusText is StatusText as a type, and acc-soft is acc_soft as a field. */
const rustType = (name) => name[0].toUpperCase() + name.slice(1);
const rustField = (name) => name.replace(/-/g, "_");
const rustSnake = (name) => name.replace(/[A-Z]/g, (ch) => `_${ch.toLowerCase()}`);

/** The Rust value of a color of a look: a color parameter by its field, a theme token from the palette of the frame look. */
function rustColor(component, value, palette = "self.look.palette") {
  if (typeof value === "object") {
    if (value.chrome !== undefined) return `crate::components::chrome_color(${JSON.stringify(value.chrome)})`;
    if (value.hue !== undefined) return `crate::components::hue_color(&self.${value.hue}, declarations().share(${JSON.stringify(value.saturation)}), declarations().share(${JSON.stringify(value.lightness)}))`;
    // A mix of a chrome share mixes at the share of the metric (F1987-6.20).
    if (value.mix !== undefined && !isStep(value.mix)) {
      return `crate::components::mix(${rustColor(component, value.of, palette)}, declarations().share(${JSON.stringify(value.mix)}), ${rustColor(component, value.with, palette)})`;
    }
    return value.mix !== undefined ? `self.look.mix(${rustColor(component, value.of, palette)}, ${JSON.stringify(value.mix)}, ${rustColor(component, value.with, palette)})`
      : isStep(value.alpha) ? `self.look.alpha(${rustColor(component, value.of, palette)}, ${JSON.stringify(value.alpha)})`
        : `crate::components::mix(${rustColor(component, value.of, palette)}, declarations().share(${JSON.stringify(value.alpha)}), crate::components::transparent())`;
  }
  if (component.params.some((param) => param.name === value && param.kind === "color")) return `self.${value}`;
  // A color of a tone is the local color, which the match on the tone sets (F1987-6.26).
  if (component.params.some((param) => param.name === value && param.kind === "tone")) return "color";
  if (value === "none") return "crate::components::transparent()";
  if (value === "inset") return `crate::components::mix(${palette}.fg, declarations().share("inset-mix"), crate::components::transparent())`;
  return `${palette}.${rustField(value)}`;
}

/**
 * The Rust value of a length of a look: a step of the frame look, a chrome metric by metricOf, or a named ratio of one, which the frame
 * look reads without the frame factor because the length has it already.
 */
function rustLength(value, metricOf) {
  if (value !== null && typeof value === "object") return `${rustLength(value.of, metricOf)} * self.look.ratio(${JSON.stringify(value.ratio)})`;
  return isStep(value) ? `self.look.step(${JSON.stringify(value)})` : metricOf(value);
}

/**
 * The lines of the signature of new with args, in the form of rustfmt: on one line when it fits in the 100 columns of a line, else one
 * argument a line with a trailing comma.
 */
function rustSignature(args) {
  const line = `    pub fn new(${args.join(", ")}) -> Self {`;
  // Clippy warns of a function of more than seven arguments; a component takes each parameter of its spec in order, so new allows it.
  const allow = args.length > 7 ? ["    #[allow(clippy::too_many_arguments)]"] : [];
  return [...allow, ...(line.length <= 100 ? [line] : ["    pub fn new(", ...args.map((arg) => `        ${arg},`), "    ) -> Self {"])];
}

/**
 * The lines of one call of a chain at indent, as the formatter writes it: one line within 100 columns, and else a call of a mix or an
 * alpha of the frame look with one argument a line.
 */
function rustCallLines(call, indent) {
  const line = `${indent}${call}`;
  const mixed = /^\.(\w+)\(self\.look\.(mix|alpha)\((.*)\)\)$/.exec(call);
  // The formatter breaks a chain of an argument that is wider than the 60 columns of a chain before each of its calls.
  if (line.length <= 100 && mixed !== null && `self.look.${mixed[2]}(${mixed[3]})`.length > 60) {
    return [`${indent}.${mixed[1]}(self`, `${indent}    .look`, `${indent}    .${mixed[2]}(${mixed[3]}))`];
  }
  // A call of a path whose arguments are too wide for a line breaks them one a line, as the formatter does (F1987-7.106).
  const path = /^\.(\w+)\(([\w:]+)\((.*)\)\)$/.exec(call);
  if (line.length > 100 && path !== null && path[2].includes("::")) return [`${indent}.${path[1]}(${path[2]}(`, ...rustArgs(path[3]).map((arg) => `${indent}    ${arg},`), `${indent}))`];
  // A product wider than its line breaks after the opening of the call, its second factor under the first (F1987).
  const product = /^\.(\w+)\(([^,]*?) \* ([^,]*)\)$/.exec(call);
  if (line.length > 100 && mixed === null && product !== null) return [`${indent}.${product[1]}(`, `${indent}    ${product[2]}`, `${indent}        * ${product[3]},`, `${indent})`];
  if (line.length <= 100 || mixed === null) return [line];
  return [`${indent}.${mixed[1]}(self.look.${mixed[2]}(`, ...mixed[3].split(", ").map((arg) => `${indent}    ${arg},`), `${indent}))`];
}

/**
 * The lines of the chain of receiver and calls at indent inside a closure, as the formatter writes them: one line while one call fits in
 * 100 columns or the chain fits in the 60 columns of a chain, and else one call a line.
 */
function rustChainLines(receiver, calls, indent) {
  const one = `${indent}${receiver}${calls.join("")}`;
  if (one.length <= 100 && (calls.length <= 1 || `${receiver}${calls.join("")}`.length <= 60)) return [one];
  // One call wider than its line whose argument is a call of a path breaks the arguments of that call, one a line (F1987-7.74).
  const nested = calls.length === 1 ? /^\.(\w+)\(([\w:]+)\((.*)\)\)$/.exec(calls[0]) : null;
  if (nested !== null) return [`${indent}${receiver}.${nested[1]}(${nested[2]}(`, ...rustArgs(nested[3]).map((arg) => `${indent}    ${arg},`), `${indent}))`];
  // A receiver no wider than the indent of a chain keeps the first call on its line.
  if (receiver.length <= 4) return [`${indent}${receiver}${calls[0]}`, ...calls.slice(1).flatMap((call) => rustCallLines(call, `${indent}    `))];
  return [`${indent}${receiver}`, ...calls.flatMap((call) => rustCallLines(call, `${indent}    `))];
}

/** The arguments of a call, split at its commas outside every parenthesis and quote. */
function rustArgs(text) {
  const out = [];
  let depth = 0;
  let quoted = false;
  let start = 0;
  for (let at = 0; at < text.length; at += 1) {
    const ch = text[at];
    if (ch === "\"" && text[at - 1] !== "\\") quoted = !quoted;
    else if (!quoted && ch === "(") depth += 1;
    else if (!quoted && ch === ")") depth -= 1;
    else if (!quoted && depth === 0 && ch === ",") {
      out.push(text.slice(start, at).trim());
      start = at + 1;
    }
  }
  out.push(text.slice(start).trim());
  return out;
}

/** The lines of the statement name = value; at indent, whose value is a call that breaks its arguments, one a line, when it is wider than its line. */
function rustAssign(name, value, indent) {
  const one = `${indent}${name} = ${value};`;
  const call = /^([\w:]+)\((.*)\)$/.exec(value);
  if (one.length <= 100 || call === null) return [one];
  return [`${indent}${name} = ${call[1]}(`, ...rustArgs(call[2]).map((arg) => `${indent}    ${arg},`), `${indent});`];
}

/**
 * The lines of a call of when on a chain of a render, as the formatter writes it: the arguments on the line of the call while they fit in
 * 60 columns, and else a closure of a block whose chain stays on one line within 100 columns and else takes one call per line.
 */
function rustWhen(condition, local, calls) {
  const args = `${condition}, |${local}| ${local}${calls.join("")}`;
  if (args.length <= 60) return [`            .when(${args})`];
  // The formatter keeps the closure of a block on the line of the call while the arguments before its body fit in 60 columns.
  if (`${condition}, |${local}| {`.length <= 60) return [`            .when(${condition}, |${local}| {`, ...rustChainLines(local, calls, "                "), "            })"];
  // Else the condition takes a line of its own, broken before each && when it is wider than its line, and so does the closure.
  const closure = `                |${local}| ${local}${calls.join("")},`;
  const terms = condition.split(" && ");
  const conditionLines = `                ${condition},`.length <= 100 ? [`                ${condition},`]
    : terms.map((term, at) => (at === 0 ? `                ${term}` : `                    && ${term}${at === terms.length - 1 ? "," : ""}`));
  return ["            .when(", ...conditionLines,
    ...(closure.length <= 100 ? [closure] : [`                |${local}| {`, ...rustChainLines(local, calls, "                    "), "                },"]), "            )"];
}

/** The declared font stack of a look or a modifier in gpuikit: the stack of a chrome font metric or of mono-system, or undefined. */
function rustStack(look) {
  if (look.font !== undefined) return `declarations().token(${JSON.stringify(look.font)})`;
  return look.mono === true ? 'declarations().font_stack("mono-system")' : undefined;
}

/** The style chain of a look in gpuikit, one call per line at indent. */
function rustLook(component, look, indent) {
  const calls = [];
  // A chrome font is the declared stack of its metric, as mono_font draws ui-mono-font.
  if (look.font !== undefined) calls.push(`.stack_font(&FontStack::declared(declarations().token(${JSON.stringify(look.font)})))`);
  if (look.grow === 1) calls.push(".flex_1()");
  if (look.wrap === "none") calls.push(".flex_none()", ".whitespace_nowrap()");
  // A text anywhere wraps, as every text of GPUI, and shrinks to any width, where its lines break a word that no line holds.
  if (look.wrap === "anywhere") calls.push(".min_w_0()");
  // A text pre keeps its lines, as every text of GPUI does, and wraps each as anywhere. A selectable text is the SelectableText of
  // gpui-base (rustComponent), whose selection the text selection layer of the window holds (WindowRoot, F1987-8.61).
  if (look.wrap === "pre") calls.push(".min_w_0()");
  if (look.underline === true) calls.push(".underline()");
  if (look.wrap === "ellipsis") calls.push(".min_w_0()", ".overflow_hidden()", ".whitespace_nowrap()", ".text_ellipsis()");
  if (look.wrap === "elide-start") calls.push(".min_w_0()", ".overflow_hidden()", ".whitespace_nowrap()", ".text_ellipsis_start()");
  // A look of the frame reads a chrome metric from the frame look, which gives it at the frame factor, as it gives a step (F1987-6.23).
  const metric = (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`);
  // The line of a scale multiplies the text of the frame look at that scale.
  const size = look.scale !== undefined ? `self.look.text(${JSON.stringify(look.scale)})` : rustLength(look.size, metric);
  if (look.size !== undefined) calls.push(`.text_size(${size})`);
  if (look.scale !== undefined) calls.push(`.text_size(${size})`);
  // The tracking is its em share of the text size; Styled::letter_spacing is of the gpui-pre fork of F2115.
  // rustfmt keeps the call on its line within 100 columns, else puts the product on a line of its own, else breaks it before the *.
  if (look.tracking !== undefined) {
    const share = `declarations().unit(${JSON.stringify(look.tracking)}, "em")`;
    const one = `.letter_spacing(${size} * ${share})`;
    const inner = `    ${size} * ${share},`;
    calls.push(indent.length + one.length <= 100 ? one
      : indent.length + inner.length <= 100 ? `.letter_spacing(\n${inner}\n)` : `.letter_spacing(\n    ${size}\n        * ${share},\n)`);
  }
  if (look.line !== undefined && isStep(look.line)) calls.push(`.line_height(self.look.step(${JSON.stringify(look.line)}))`);
  else if (look.line !== undefined) {
    // A chrome number of the line is that number times the size (line_of); the line-height of the page is line(), the tight line its number.
    calls.push(look.line === "line-height" ? `.line_height(self.look.line(${size}))` : look.line === "line-height-tight" ? `.line_height(${size} * declarations().number("line-height-tight"))` : `.line_height(self.look.line_up(${size}, ${JSON.stringify(look.line)}))`);
  }
  if (look.weight !== undefined) {
    calls.push(`.font_weight(${rustWeight(look.weight)})`);
  }
  // The formatter breaks the font stack call over three lines, as it is wider than a chain item may be.
  if (look.mono === true) calls.push('.stack_font(&FontStack::declared(\n    declarations().font_stack("mono-system"),\n))');
  if (look.color !== undefined) calls.push(`.text_color(${rustColor(component, look.color)})`);
  calls.push(...rustStructure(look, metric, paramsOf(component, "depth")[0]?.name), ...rustSelf(look));
  // The box of the text: its height, which is the line of its text too, the center of a box of align center, the radius and the fill on
  // the div of the text, whose padding the structure calls draw; a tone fills it with fill. A button part takes the radius of its look
  // without a fill.
  const length = (value) => (isStep(value) ? `self.look.step(${JSON.stringify(value)})` : metric(value));
  if (isBox(look)) {
    if (look.height !== undefined) calls.push(`.h(${length(look.height)})`, `.line_height(${length(look.height)})`);
    if (look.align === "center") calls.push(".flex()", ".justify_center()");
  } else if (look.align === "center") calls.push(".flex()", ".items_center()", ".justify_center()");
  // The height of a text button of no box, with its label centered across (F1987-27.54).
  if (textButtonHeight(component, look)) calls.push(`.h(${length(look.height)})`, ...(look.align === "center" ? [] : [".flex()", ".items_center()"]));
  if (look.radius !== undefined) calls.push(`.rounded(${length(look.radius)})`);
  if (look.fill !== undefined) calls.push(`.bg(${toneOf(component) === undefined ? rustColor(component, look.fill) : "fill"})`);
  // A border draws the line of the theme width on every side (F1987-6.66).
  if (isBox(look) && look.border !== undefined) calls.push(".border(self.look.palette.bw)", `.border_color(${toneBordered(component) ? "border" : rustColor(component, look.border)})`);
  return calls.flatMap((call) => call.split("\n").map((line) => `${indent}${line}`));
}

/**
 * The style calls of the structure fields of a look in gpuikit: each step of the frame look, and each chrome metric by metric; a side of
 * u-0 draws no call. An indent grows the left side by its step for each level of the field depth: gpuikit has no writing direction, so
 * the start side is the left.
 */
/**
 * The lines of the block of a closure of when on a row, as rustfmt writes them in a chain at the indent 12: the calls on the line of row
 * while they fit in 100 columns, else row with its first call and each other call on a line of its own, and a call of one call of
 * several arguments, which is wider than its line, with each argument on a line of its own.
 */
function rustRowBlock(over) {
  if (16 + `row${over.join("")}`.length <= 100) return [`    row${over.join("")}`];
  return [`    row${over[0]}`, ...over.slice(1).flatMap((call) => {
    const nested = call.match(/^\.(\w+)\(([\w:.]+)\((.*)\)\)$/);
    if (20 + call.length <= 100 || nested === null) return [`        ${call}`];
    return [`        .${nested[1]}(${nested[2]}(`, ...nested[3].split(/, (?![^(]*\))/).map((arg) => `            ${arg},`), "        ))"];
  })];
}

/** The opacity of a look: a step of the scale reads the scale, and a chrome number such as set-disabled-opacity reads its number (F1987-29.05). */
const rustOpacity = (name) => (isStep(name) ? `self.look.opacity(${JSON.stringify(name)})` : `declarations().number(${JSON.stringify(name)})`);

function rustStructure(look, metric = (name) => `declarations().length(${JSON.stringify(name)})`, depth = "depth") {
  const calls = [];
  const step = (value) => (isStep(value) ? `self.look.step(${JSON.stringify(value)})` : metric(value));
  if (look.padding !== undefined) {
    paddingSides(look.padding).forEach((side, at) => {
      const indent = at === 3 && look.indent !== undefined ? `${step(look.indent)} * self.${rustSnake(depth)} as f32` : null;
      if (indent !== null) calls.push(`.pl(${side === "u-0" ? "" : `${step(side)} + `}${indent})`);
      else if (side !== "u-0") calls.push(`.${["pt", "pr", "pb", "pl"][at]}(${step(side)})`);
    });
  }
  // A ratio width is the relative length of the ratio, which reads no frame factor (F1987-6.85).
  const width = (value) => (typeof value === "object" ? `gpui_kit::relative(self.look.ratio(${JSON.stringify(value.ratio)}))` : step(value));
  if (look.margin !== undefined) {
    paddingSides(look.margin).forEach((side, at) => {
      if (side !== "u-0") calls.push(`.${["mt", "mr", "mb", "ml"][at]}(${step(side)})`);
    });
  }
  // The width fill is w_full, as wide as the holder (F1987-6.68).
  for (const [key, call] of [["width", "w"], ["minWidth", "min_w"], ["maxWidth", "max_w"]]) {
    if (look[key] === "fill") calls.push(".w_full()");
    else if (look[key] !== undefined) calls.push(`.${call}(${width(look[key])})`);
  }
  // A part that shrinks has the least size zero in that axis, as min-width:0 and min-height:0 give on the page.
  if (look.shrink === "width" || look.shrink === "both") calls.push(".min_w_0()");
  if (look.shrink === "height" || look.shrink === "both") calls.push(".min_h_0()");
  // The opacity of a button of children is a chrome ratio of its look (F1987-20.00).
  if (look.opacity !== undefined) calls.push(`.opacity(declarations().number(${JSON.stringify(look.opacity)}))`);
  return calls;
}

/** The call of the self alignment of a look in gpuikit, on the div of a text or a row (F1987-6.83). */
const rustSelf = (look) => (look.alignSelf === undefined ? [] : [`.${SELF_ALIGNS[look.alignSelf].gpuikit}()`]);

/**
 * The value of the field look in new: the look that the caller passes for a part of the frame, and that look at the frame factor 1 for
 * another part, which draws each step at no frame factor whatever look its caller passes (docs/spec/cases/part-frame.json).
 */
const rustLookValue = (look) => (look.frame === true ? "look" : "look: look.unframed()");

/** Lines of a Rust documentation comment of at most 140 columns at indent. */
const rustDoc = (indent, text) => commentLines(`${indent}///`, text);

/**
 * The lines of a tab list of roving keys on the page: the arrows move the focus to the previous or the next tab that is not disabled,
 * round at the ends, and Home and End to the first and the last; the moved focus chooses no tab, and the focused tab is the one stop of
 * Tab.
 */
function pageRovingLines() {
  return [
    '  root.addEventListener("keydown", (event) => {',
    "    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;",
    '    const live = [...root.querySelectorAll("[role=tab]")].filter((tab) => !tab.disabled);',
    "    const at = live.indexOf(event.target);",
    "    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];",
    "    if (at < 0 || to === undefined) return;",
    "    event.preventDefault();",
    "    const next = live[(to + live.length) % live.length];",
    "    for (const tab of live) tab.tabIndex = tab === next ? 0 : -1;",
    "    next.focus();",
    "  });",
  ];
}

/** The role that Bound records for a role of the spec: img for image, as the page names it. */
const boundRole = (role) => (role === "image" ? "img" : role);

/**
 * The lines that start the div of a part of an element name and a role in gpuikit, local = accessible of components.rs over the div of the
 * id id, with the role that Bound records and the accessible name label, and the facts that Bound records as states of the accessibility
 * tree; GPUI reads the accessibility tree from the div and not from Bound, as a Button of gpui-base sets them on its div (docs/spec/
 * host-parity.md#components-from-one-spec). calls are the further calls of the chain at 12 columns, which the lines give at the indent of
 * the chain: 12 after a head of one line, and 8 after a head whose arguments the formatter puts one a line.
 */
function rustAccessibleLines(component, local, label, calls) {
  const facts = [...flagStates(component).filter((state) => state.state === "pressed" || state.state === "checked")
    .map((state) => `.aria_toggled(crate::components::toggled(self.${flagOf(component, state.state).name}))`),
  ...flagStates(component).filter((state) => state.state === "expanded").map((state) => `.aria_expanded(self.${flagOf(component, state.state).name})`),
  // A disabled part is disabled in the accessibility tree, as the page's disabled and mygo's Disabled tell it (F1987-25.19).
  ...flagStates(component).filter((state) => state.state === "disabled").map((state) => `.aria_disabled(self.${flagOf(component, state.state).name})`),
  ...(component.role === "tab" ? flagStates(component).filter((state) => state.state === "selected").map((state) => `.aria_selected(self.${flagOf(component, state.state).name})`) : []),
  ...(component.role === "heading" ? [`.aria_level(${component.level})`] : [])];
  const role = JSON.stringify(boundRole(component.role));
  // A tab list of roving keys is the Tabs of gpui-base, which states the role tablist and moves the focus among its tabs.
  if (component.behaviors.includes("roving")) return [`        let ${local} = gpui_kit::base::Tabs::new(id)`, ...calls];
  const head = `        let ${local} = crate::components::accessible(div().id(id), ${role}, ${label})`;
  // The formatter keeps the arguments of a call on its line while they fit in 60 columns and the line in 100.
  if (head.length <= 100 && `div().id(id), ${role}, ${label}`.length <= 60) return [head, ...facts.map((call) => `            ${call}`), ...calls];
  return [`        let ${local} = crate::components::accessible(`, "            div().id(id),", `            ${role},`, `            ${label},`, "        )",
    ...facts.map((call) => `        ${call}`), ...calls.map((line) => line.slice(4))];
}

/**
 * The component of a field: the input of the state that the caller keeps, which holds the typed text and the placeholder, in the frame of
 * the look. The color of the text is the style of the editor of the state; the hover draws while no focus, no modifier and no state of a
 * flag holds, each modifier and each state of a flag draws over the look, and the frame draws the focus of a part while the input holds
 * the focus.
 */
// A length of a field in gpuikit: a step of the scale at the frame look, or a chrome metric of the declaration, as the text size of a
// modifier reads it (F1987-7.70).
const fieldLength = (value) => (isStep(value) ? `self.look.step(${JSON.stringify(value)})` : `declarations().length(${JSON.stringify(value)})`);

function rustFieldComponent(component) {
  const type = rustType(component.name);
  const element = component.params.find((param) => param.name === component.element);
  const colors = paramsOf(component, "color").map((param) => param.name);
  const flags = paramsOf(component, "flag").map((param) => rustSnake(param.name));
  const choices = paramsOf(component, "choice").map((param) => rustSnake(param.name));
  const look = lookOf(component, "gpuikit");
  const hover = component.states.find((state) => state.state === "hover");
  const overs = overLooks(component);
  const disabled = flagStates(component).find((state) => state.state === "disabled");
  const bare = look.border === undefined;
  const input = "gpui_kit::Entity<gpui_kit::base::input::InputState>";
  // A mix or an alpha reads the palette as p, so a chain of the formatter keeps it on one line.
  const paint = (value) => rustColor(component, value, typeof value === "object" ? "p" : "self.look.palette");
  const mixed = [look.color, look.background, look.border, look.placeholder, ...component.states.flatMap((state) => Object.values(state.look)),
    ...(component.modifiers ?? []).flatMap((modifier) => Object.values(modifier.look))].some((value) => value !== null && typeof value === "object");
  // A spin button keeps the hook of its steps, which the keys Up and Down run (F1987-7.83).
  const spin = component.role === "spinbutton";
  // The label of a field is its accessible name: the input takes it through accessibility_label of gpui-base (controlsTextInput).
  const labelled = component.parts.label !== undefined;
  const fields = ["binder: Rc<Binder>", `${element.name}: SharedString`, `state: ${input}`, ...colors.map((name) => `${name}: Rgba`),
    ...flags.map((name) => `${name}: bool`), ...choices.map((name) => `${name}: SharedString`), "look: FrameLook", "key: SharedString", "value: Option<crate::binder::Value>",
    ...(spin ? ["step: Option<crate::components::Step>"] : []), ...(labelled ? ["label: Option<SharedString>"] : [])];
  const args = ["binder: &Rc<Binder>", `${element.name}: impl Into<SharedString>`, `state: &${input}`, ...colors.map((name) => `${name}: Rgba`),
    ...flags.map((name) => `${name}: bool`), ...choices.map((name) => `${name}: impl Into<SharedString>`), "look: FrameLook"];
  const values = ["binder: binder.clone()", `${element.name}: ${element.name}.into()`, "state: state.clone()", ...colors, ...flags,
    ...choices.map((name) => `${name}: ${name}.into()`), "look", "key: SharedString::default()", "value: None", ...(spin ? ["step: None"] : []), ...(labelled ? ["label: None"] : [])];
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}, a text input of the state that the caller keeps, which holds the typed text and the placeholder, in the color ${colorWords(look.color)}. It is the element of its ${element.name} with the role ${component.role}${spin ? ", whose steps the keys Up and Down run" : ""}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map((field) => `    ${field},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(args),
    "        Self {",
    ...values.map((value) => `            ${value},`),
    "        }",
    "    }",
    "",
    // The key of the item names the hover, the mask and the frame of a field among the fields of one element name (F1987-7.76).
    ...rustDoc("    ", "key sets the key of the item, which names the field among the fields of its element name."),
    "    pub fn key(mut self, key: impl Into<SharedString>) -> Self {", "        self.key = key.into();", "        self", "    }",
    "",
    ...rustDoc("    ", "on_value sets the hook that the binder runs when a command sets the value of the element, while the field is not disabled."),
    "    pub fn on_value(mut self, value: crate::binder::Value) -> Self {", "        self.value = Some(value);", "        self", "    }",
    ...(labelled ? ["", ...rustDoc("    ", "label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox)."),
      "    pub fn label(mut self, label: impl Into<SharedString>) -> Self {", "        self.label = Some(label.into());", "        self", "    }"] : []),
    ...(spin ? ["", ...rustDoc("    ", "on_step sets the hook that the keys Up and Down run with the direction of the step, while the field is not disabled."),
      "    pub fn on_step(mut self, step: crate::components::Step) -> Self {", "        self.step = Some(step);", "        self", "    }"] : []),
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    // A bare field of no hover reads nothing of the window.
    `    fn render(self, ${bare && hover === undefined && component.parts.secret === undefined ? "_window" : "window"}: &mut Window, cx: &mut App) -> impl IntoElement {`,
    "        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);",
    // A secret field masks its line, which the state takes once, when the window first draws the field, as a set draws it again (F1987-6.39).
    ...(component.parts.secret === undefined ? [] : [`        if self.${component.parts.secret} {`, "            let state = self.state.clone();",
      "            window.use_keyed_state(", `                gpui_kit::ElementId::Name(format!("{}/{}/masked", self.${element.name}, self.key).into()),`, "                cx,",
      "                move |window, cx| state.update(cx, |state, cx| state.set_masked(true, window, cx)),", "            );", "        }"]),
    // A field of no border is bare in the row that holds it, which draws its focus (F1987-6.12); its hover still reads the focus.
    ...(bare && hover === undefined ? [] : ["        let focused = focus.is_focused(window);"]),
    ...(mixed ? ["        let p = self.look.palette;"] : []),
  ];
  // A field of a border draws the ring of its focus outside its border, in the color of the focus or of a modifier (F1987-6.38).
  if (!bare) {
    const ringed = overs.filter((each) => each.look.ring !== undefined);
    lines.push(`        let ${ringed.length > 0 ? "mut " : ""}ring = ${paint(FOCUS.ring)};`);
    for (const each of ringed) lines.push(`        if ${each.rust} {`, ...rustAssign("ring", paint(each.look.ring), "            "), "        }");
    lines.push(`        let ring = crate::components::edge_ring(ring, declarations().length(${JSON.stringify(FOCUS.width)}));`);
  }
  // The color of the text: the look, and the color of each modifier and each state of a flag that the caller chooses.
  // The frame keeps whether the pointer is over it, and the hover draws while no focus, no modifier and no state of a flag holds.
  if (hover !== undefined) {
    lines.push("        let (hovered, on_hover) = crate::components::hovered(", `            gpui_kit::ElementId::Name(format!("{}/{}/hover", self.${element.name}, self.key).into()),`,
      "            window,", "            cx,", "        );");
    const terms = ["hovered", "!focused", ...hoverHolds(component, hover).map((each) => (each.rust.includes(" == ") ? each.rust.replace(" == ", " != ") : `!${each.rust}`))];
    const one = `        let hover = ${terms.join(" && ")};`;
    lines.push(...(one.length <= 100 ? [one] : ["        let hover = hovered", ...terms.slice(1).map((term, at) => `            && ${term}${at === terms.length - 2 ? ";" : ""}`)]));
  }
  const colored = [...(hover?.look.color !== undefined ? [{ rust: "hover", look: hover.look }] : []), ...overs.filter((each) => each.look.color !== undefined)];
  const color = look.color === undefined ? "self.look.palette.fg" : paint(look.color);
  lines.push(`        let ${colored.length > 0 ? "mut " : ""}color = ${color};`);
  for (const each of colored) lines.push(`        if ${each.rust} {`, `            color = ${paint(each.look.color)};`, "        }");
  lines.push("        let editor = gpui_kit::base::input::InputEditorStyle {", "            foreground: color.into(),",
    ...(look.placeholder === undefined ? [] : [`            muted_foreground: ${paint(look.placeholder)}.into(),`]),
    "            caret: color.into(),", "            ..Default::default()", "        };");
  // The state keeps the text of a field of the align end at the end of its line.
  const aligned = look.align === "end" ? ["            state.set_text_align(gpui_kit::TextAlign::Right, cx);"] : [];
  if (disabled !== undefined) {
    lines.push(`        let disabled = self.${flagOf(component, "disabled").name};`, "        self.state.update(cx, |state, cx| {",
      "            state.set_editor_style(editor);", "            state.set_disabled(disabled, cx);",
      // The input draws its text, its placeholder and its background at half their alpha while it is disabled unless its caller switches
      // the dim off (gpui-base of the fork, InputBaseState::set_disabled_dim): the frame of the field, or the row of a bare field, dims it
      // once at the opacity of the design (F1987-7.86).
      "            state.set_disabled_dim(false, cx);", ...aligned, "        });");
  } else lines.push(`        self.state.update(cx, |state, ${aligned.length > 0 ? "cx" : "_"}| {`, "            state.set_editor_style(editor);", ...aligned, "        });");
  // The stack of the font of a modifier, which its when draws, as a value that fits a call of the chain.
  for (const each of overs.filter((item) => item.state === undefined)) {
    const stack = rustStack(each.look);
    if (stack !== undefined) lines.push(`        let ${each.id}_stack = FontStack::declared(${stack});`);
  }
  lines.push("        let field = div()", ...(hover === undefined ? [] : ["            .id(gpui_kit::ElementId::Name(", `                format!("{}/{}", self.${element.name}, self.key).into(),`, "            ))"]),
    "            .flex()", "            .items_center()");
  if (typeof look.height === "string") lines.push(`            .h(${fieldLength(look.height)})`);
  else if (look.height !== undefined) {
    const step = (value) => `self.look.step(${JSON.stringify(value)})`;
    lines.push(`            .h(${step(`line-${look.height.text}`)}${look.height.space === "u-0" ? "" : ` + ${step(look.height.space)} * 2.`})`);
  }
  // The frame of the field draws its height, background, border and radius below, and its text look the rest.
  const { color: _color, height: _height, background: _background, border: _border, radius: _radius, ...text } = look;
  lines.push(...rustLook(component, text, "            "));
  // A field that fills its container keeps a minimum width of 0, as the page rule does, so a long text does not widen its row (F1987-7.78).
  if (look.width === "fill") lines.push("            .min_w_0()");
  if (look.background !== undefined) lines.push(`            .bg(${paint(look.background)})`);
  if (look.border !== undefined) lines.push("            .border(self.look.palette.bw)", `            .border_color(${paint(look.border)})`);
  if (look.radius !== undefined) lines.push(`            .rounded(${fieldLength(look.radius)})`);
  // The focus draws its line as the border, under the border of a modifier (F1987-6.38).
  if (!bare) lines.push(...rustWhen("focused", "field", [`.border_color(${paint(FOCUS.edge)})`]));
  // The hover, then each modifier and each state of a flag, draws its background, its border and its weight over the look.
  for (const each of [...(hover === undefined ? [] : [{ rust: "hover", look: hover.look }]), ...overs]) {
    const calls = [];
    if (each.look.background !== undefined) calls.push(`.bg(${paint(each.look.background)})`);
    if (each.look.border !== undefined) calls.push(`.border_color(${paint(each.look.border)})`);
    if (each.look.weight !== undefined) {
      calls.push(isStep(each.look.weight) ? `.font_weight(self.look.weight(${JSON.stringify(each.look.weight)}))` : `.font_weight(FontWeight(${each.look.weight}.))`);
    }
    // The input reads the font and the text size from the text style of the frame (gpui-base 0.12.0 src/input/base/element.rs:3757-3759).
    if (each.id !== undefined && rustStack(each.look) !== undefined) calls.push(`.stack_font(&${each.id}_stack)`);
    if (each.look.size !== undefined) calls.push(`.text_size(${isStep(each.look.size) ? `self.look.step(${JSON.stringify(each.look.size)})` : `declarations().length(${JSON.stringify(each.look.size)})`})`);
    if (each.look.opacity !== undefined) calls.push(`.opacity(${rustOpacity(each.look.opacity)})`);
    // The input sets no cursor while it is disabled (gpui-base 0.12.0 src/input/base/state.rs:5762), so the cursor of the frame shows.
    if (each.look.cursor !== undefined) calls.push(rustCursor(each.look.cursor));
    if (calls.length > 0) lines.push(...rustWhen(each.rust, "field", calls));
  }
  lines.push(...(bare ? [] : rustWhen("focused", "field", [".shadow(ring)"])), ...(hover === undefined ? [] : ["            .on_hover(on_hover)"]),
    ...(spin ? [
      // The NumberInput of gpui-base binds Up and Down in its key context around the input and draws no step buttons of its own.
      "            .child(",
      "                gpui_kit::base::NumberInput::new(&self.state)",
      "                    .stepper(false)",
      ...(disabled === undefined ? [] : ["                    .disabled(disabled)"]),
      "                    .size_full()",
      "                    .when_some(self.step, |number, step| {",
      "                        number.on_step(move |action, window, cx| step.run(action, window, cx))",
      "                    })",
      "                    .input(gpui_kit::base::input::Input::new(&self.state)),",
      "            );",
    ] : (labelled ? [
      // The accessible name of the input is its label when the caller gives one (gpui-base Input::accessibility_label).
      "            .child(",
      "                gpui_kit::base::input::Input::new(&self.state)",
      "                    .when_some(self.label.clone(), |input, label| {",
      "                        input.accessibility_label(label)",
      "                    }),",
      "            );",
    ] : ["            .child(gpui_kit::base::input::Input::new(&self.state));"])),
    `        let bound = Bound::new(self.binder, self.${element.name}, field)`, `            .role(${JSON.stringify(component.role)})`, `            .focus(&focus)${disabled === undefined ? ";" : ""}`,
    ...(disabled === undefined ? [] : [`            .disabled(self.${flagOf(component, "disabled").name});`]),
    "        match self.value {", `            Some(value)${disabled === undefined ? "" : " if !disabled"} => bound.on_value(value),`, "            _ => bound,", "        }", "    }", "}");
  return lines.join("\n");
}

/**
 * The component of a range: the Slider of gpui-base of the state that the caller keeps, which holds the bounds, the step and the value,
 * with a track, a div of the fill and a thumb in an indicator, as the Slider of the settings draws them; the slider draws the focus of a
 * part while the keys focus it (F1987-6.10).
 */
function rustRange(component) {
  const type = rustType(component.name);
  const element = component.params.find((param) => param.name === component.element);
  const { label } = component.parts;
  const { height, radius, minWidth, cursor, track, fill, thumb } = component.look;
  const flag = flagOf(component, "disabled");
  const disabled = flagStates(component).find((state) => state.state === "disabled");
  const slider = "gpui_kit::base::slider";
  const off = flag === undefined ? null : `self.${flag.name}`;
  const { change } = component.parts;
  const changeField = change === undefined ? undefined : rustSnake(change);
  const fields = ["binder: Rc<Binder>", `${element.name}: SharedString`, `state: gpui_kit::Entity<${slider}::SliderState>`, `${label}: SharedString`,
    ...(flag === undefined ? [] : [`${flag.name}: bool`]), "look: FrameLook", ...(change === undefined ? [] : [`${changeField}: Option<crate::components::RangeChange>`])];
  const args = ["binder: &Rc<Binder>", `${element.name}: impl Into<SharedString>`, `state: &gpui_kit::Entity<${slider}::SliderState>`, `${label}: impl Into<SharedString>`,
    ...(flag === undefined ? [] : [`${flag.name}: bool`]), "look: FrameLook"];
  const values = ["binder: binder.clone()", `${element.name}: ${element.name}.into()`, "state: state.clone()", `${label}: ${label}.into()`,
    ...(flag === undefined ? [] : [flag.name]), "look", ...(change === undefined ? [] : [`${changeField}: None`])];
  const color = (value) => rustColor(component, value);
  // A length is a step of the frame look or a chrome metric by length of the frame look, at the frame factor as a step (F1987-6.13).
  const length = (value) => rustLength(value, (metric) => `self.look.length(${JSON.stringify(metric)})`);
  // The calls of a chain at indent, each as the formatter writes it.
  const at = (indent, calls) => calls.flatMap((call) => rustCallLines(call, indent));
  // The last line of an argument takes its comma.
  const argument = (chain) => [...chain.slice(0, -1), `${chain.at(-1)},`];
  const edge = thumb.edge === undefined ? [] : (() => {
    const call = `.shadow(crate::components::edge_ring(${color(thumb.edge)}, self.look.palette.bw))`;
    const indent = " ".repeat(36);
    return `${indent}${call}`.length <= 100 ? [`${indent}${call}`]
      : [`${indent}.shadow(crate::components::edge_ring(`, `${indent}    ${color(thumb.edge)},`, `${indent}    self.look.palette.bw,`, `${indent}))`];
  })();
  const over = [...(disabled?.look.opacity === undefined ? [] : [`.opacity(${rustOpacity(disabled.look.opacity)})`]),
    ...(disabled?.look.cursor === undefined ? [] : [rustCursor(disabled.look.cursor)])];
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}, a range of the state that the caller keeps, which holds the bounds, the step and the value, on a track in ${colorWords(track)} filled in ${colorWords(fill)} up to the value, with a thumb in ${colorWords(thumb.color)}. It is the element of its ${element.name} with the role slider.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map((field) => `    ${field},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(args),
    "        Self {",
    ...values.map((value) => `            ${value},`),
    "        }",
    "    }",
    // The change of the range runs with the value at each move and with done at the release (F1987-30.12).
    ...(change === undefined ? [] : ["", `    /// on_${changeField} runs ${changeField} with the value at each move of the range and with done at its release.`,
      `    pub fn on_${changeField}(mut self, ${changeField}: crate::components::RangeChange) -> Self {`, `        self.${changeField} = Some(${changeField});`, "        self", "    }"]),
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    ...(change === undefined ? [] : [`        if let Some(${changeField}) = self.${changeField}.clone() {`,
      `            crate::components::range_change(&self.state, ${changeField}, window, cx);`, "        }"]),
    `        let id = gpui_kit::ElementId::Name(self.${element.name}.clone());`,
    `        let focus = crate::components::part_focus_handle(id, ${off === null ? "true" : `!${off}`}, window, cx);`,
    "        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();",
    "        let ring = crate::components::part_focus(&self.look);",
    "        let share = self.state.read(cx).percentage().end;",
    `        let height = ${length(height)};`,
    `        let radius = ${length(radius)};`,
    `        let thumb = ${length(thumb.diameter)};`,
    "        // The thumb moves inside the track: its center runs from half its diameter after the start to half its diameter before the end.",
    `        let range = ${slider}::Slider::new(&self.state)`,
    ...(off === null ? ["            .track_focus(&focus)"] : [`            .disabled(${off})`, ...rustWhen(`!${off}`, "range", [".track_focus(&focus)"])]),
    `            .accessibility_label(self.${label}.clone())`,
    "            .flex_1()",
    ...(minWidth === undefined ? [] : [`            .min_w(${length(minWidth)})`]),
    "            .h(height)",
    "            .rounded(radius)",
    ...(cursor === "pointer" ? ["            .cursor_pointer()"] : []),
    // The state disabled draws its opacity and its cursor while its flag is set.
    ...(over.length === 0 ? [] : rustWhen(off, "range", over)),
    ...rustWhen("ringed", "range", [".shadow(ring)"]),
    "            .child(",
    `                ${slider}::SliderTrack::new(&self.state)`,
    ...(off === null ? [] : [`                    .disabled(${off})`]),
    ...at("                    ", [".relative()", ".size_full()", ".px(thumb / 2.)", ".rounded(radius)", `.bg(${color(track)})`]),
    "                    .child(",
    "                        div()",
    ...argument(at("                            ", [".absolute()", ".left_0()", ".top_0()", ".h_full()", ".w(gpui_kit::relative(share))", ".rounded(radius)", `.bg(${color(fill)})`])),
    "                    )",
    "                    .child(",
    `                        ${slider}::SliderIndicator::new(&self.state)`,
    "                            .relative()",
    "                            .size_full()",
    "                            .child(",
    `                                ${slider}::SliderThumb::new(&self.state)`,
    ...(off === null ? [] : [`                                    .disabled(${off})`]),
    ...argument([...at("                                    ", [".absolute()", ".left(gpui_kit::relative(share))", ".ml(-thumb / 2.)", ".top((height - thumb) / 2.)",
      ".size(thumb)", ".rounded_full()", `.border(${length(thumb.ring)})`, `.border_color(${color(thumb.ringColor)})`, `.bg(${color(thumb.color)})`]), ...edge]),
    "                            ),",
    "                    ),",
    "            );",
    ...(change === undefined ? [`        Bound::new(self.binder, self.${element.name}, range)`] : [`        let bound = Bound::new(self.binder, self.${element.name}, range)`]),
    '            .role("slider")',
    "            .focus(&focus)",
    ...(off === null ? [] : [`            .disabled(${off})${change === undefined ? "" : ";"}`]),
    // A value that the commands set runs the change done with its number (F1987-30.12).
    ...(change === undefined ? [] : [`        match self.${changeField} {`, `            Some(${changeField}) => bound.on_value(Rc::new(`,
      "                move |text: &str, window: &mut Window, cx: &mut App| {", "                    if let Ok(value) = text.parse::<f32>() {",
      `                        ${changeField}(value, true, window, cx);`, "                    }", "                },", "            )),",
      "            None => bound,", "        }"]),
    "    }",
    "}",
  ];
  return lines.join("\n");
}

/** The arguments of a call text at its top level: f(a, g(b, c)) gives a and g(b, c). */
function rustCallArgs(call) {
  const inner = call.slice(call.indexOf("(") + 1, -1);
  const args = [];
  let depth = 0;
  let start = 0;
  for (let at = 0; at < inner.length; at += 1) {
    if ("([{".includes(inner[at])) depth += 1;
    else if (")]}".includes(inner[at])) depth -= 1;
    else if (inner[at] === "," && depth === 0) {
      args.push(inner.slice(start, at).trim());
      start = at + 1;
    }
  }
  args.push(inner.slice(start).trim());
  return args;
}

/** The lines of an expression at indent in the form of rustfmt: one line when it fits in the 100 columns, else a call with an argument a line. */
function rustExprLines(expr, indent) {
  const pad = " ".repeat(indent);
  if (indent + expr.length <= 100 || !/^[\w:.]+\(.*\)$/.test(expr)) return [`${pad}${expr}`];
  return [`${pad}${expr.slice(0, expr.indexOf("(") + 1)}`, ...rustCallArgs(expr).flatMap((arg) => rustExprLines(arg, indent + 4).map((line, at, all) => (at === all.length - 1 ? `${line},` : line))), `${pad})`];
}

/** The lines of let name = if on { yes } else { no }; at indent in the form of rustfmt. */
function rustChoiceLines(name, yes, no, indent) {
  const pad = " ".repeat(indent);
  const line = `${pad}let ${name} = if on { ${yes} } else { ${no} };`;
  if (line.length <= 100) return [line];
  return [`${pad}let ${name} = if on {`, ...rustExprLines(yes, indent + 4), `${pad}} else {`, ...rustExprLines(no, indent + 4), `${pad}};`];
}

/** The lines of radio.hover(move |style| style<calls>) at indent in the form of rustfmt (F1987-17.01). */
function rustHoverLines(calls, indent) {
  const pad = " ".repeat(indent);
  const line = `${pad}radio.hover(move |style| style${calls.join("")})`;
  if (line.length <= 100) return [line];
  const inner = indent + 4;
  const chain = `style${calls.join("")}`;
  if (inner + chain.length <= 100) return [`${pad}radio.hover(move |style| {`, `${" ".repeat(inner)}${chain}`, `${pad}})`];
  // The last call overflows: its argument, a call, takes an argument a line, as rustfmt breaks the last argument of a chain.
  const last = calls[calls.length - 1];
  const head = `style${calls.slice(0, -1).join("")}${last.slice(0, last.indexOf("(") + 1)}`;
  const arg = last.slice(last.indexOf("(") + 1, -1);
  return [`${pad}radio.hover(move |style| {`, `${" ".repeat(inner)}${head}${arg.slice(0, arg.indexOf("(") + 1)}`,
    ...rustCallArgs(arg).map((each) => `${" ".repeat(inner + 4)}${each},`), `${" ".repeat(inner)}))`, `${pad}})`];
}

/**
 * The component of radios in gpuikit: the RadioGroup of gpui-base, whose arrows move the focus and choose (its on_change), and Home and
 * End, which the group takes here, as the box of the role radiogroup under the element name, and a Radio of the role radio per choice
 * under the element name of the item, checked when its value is now. A radio keeps a focus handle of its own, so Home and End reach
 * it. A now that is no value and an empty list are reported once through Binder::fail, and the group is then disabled with no radio
 * checked (docs/spec/host-parity.md).
 */
function rustRadios(component) {
  const type = rustType(component.name);
  const { options, now, item } = component.parts;
  const look = component.look;
  const itemLook = item.look;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const state = (name) => (item.states ?? []).find((each) => each.state === name)?.look ?? {};
  const [hover, checked, dim] = [state("hover"), state("checked"), state("disabled")];
  const length = (value) => rustLength(value, (name) => `d.length(${JSON.stringify(name)})`);
  const color = (value) => rustColor(component, value, "p");
  const side = (value) => (value === "u-0" ? "px(0.)" : length(value));
  const [top, right, bottom, left] = paddingSides(itemLook.padding ?? ["u-0"]).map(side);
  const box = look.padding === undefined ? undefined : paddingSides(look.padding).map(side);
  const boxPadding = box === undefined ? [] : box.every((each) => each === box[0]) ? [`.p(${box[0]})`] : [`.pt(${box[0]})`, `.pr(${box[1]})`, `.pb(${box[2]})`, `.pl(${box[3]})`];
  const count = item.count;
  const countChecked = (count?.states ?? []).find((each) => each.state === "checked")?.look;
  const itemPadding = top === bottom && left === right
    ? [...(top === "px(0.)" ? [] : [`.py(${top})`]), ...(left === "px(0.)" ? [] : [`.px(${left})`])]
    : [`.pt(${top})`, `.pr(${right})`, `.pb(${bottom})`, `.pl(${left})`];
  const radioCalls = [
    ".checked(on)", ".disabled(dead)", ".set_position(index + 1, count)", ".accessibility_label(option.text.clone())", ".track_focus(&handles[index])",
    // The Radio of gpui-base sets no cursor, so each radio shows the pointer, as the page draws cursor:pointer (F1987-6.17).
    ".cursor_pointer()",
    ".flex()", ".items_center()", ...(itemLook.gap === undefined ? [] : [`.gap(${length(itemLook.gap)})`]), ...itemPadding,
    ...(itemLook.radius === undefined ? [] : [`.rounded(${length(itemLook.radius)})`]),
    ...(itemLook.font === undefined ? [] : [`.stack_font(&FontStack::declared(d.token(${JSON.stringify(itemLook.font)})))`]),
    `.text_size(${length(itemLook.size)})`, ".text_color(ink)", ...(itemLook.wrap === "none" ? [".whitespace_nowrap()"] : []),
    // An item may be a pill of its own height, edge and background (F1987-17.01).
    ...(itemLook.height === undefined ? [] : [`.h(${length(itemLook.height)})`]),
    ...(itemLook.border === undefined ? [] : [".border(p.bw)", ".border_color(line)"]),
    ...(itemLook.background === undefined ? [] : [`.bg(${color(itemLook.background)})`]),
  ];
  const lines = [
    ...rustDoc("", `${type} draws ${component.summary}: the box of the role radiogroup under the element name ${component.element} and a radio under the element name ${item.element} per choice of ${options}, the one of ${now} checked; item tells the radios of one group apart, and on_choose gives the press of a radio by its value. The arrows move the focus and choose (the RadioGroup of gpui-base), and Home and End move it to the first and the last radio and choose. A ${now} that is no value and an empty list are reported once through Binder::fail, and the group is then disabled with no radio checked.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    `    ${component.element}: SharedString,`,
    `    ${item.element}: SharedString,`,
    ...(label === undefined ? [] : [`    ${label.name}: Option<SharedString>,`]),
    "    item: SharedString,",
    `    ${options}: Vec<Choice>,`,
    `    ${now}: Option<SharedString>,`,
    ...(disabled === undefined ? [] : [`    ${disabled.name}: bool,`]),
    "    look: FrameLook,",
    "    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,",
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(["binder: &Rc<Binder>", `${component.element}: impl Into<SharedString>`, `${item.element}: impl Into<SharedString>`, `${options}: Vec<Choice>`, "look: FrameLook"]),
    "        Self {",
    "            binder: binder.clone(),",
    `            ${component.element}: ${component.element}.into(),`,
    `            ${item.element}: ${item.element}.into(),`,
    ...(label === undefined ? [] : [`            ${label.name}: None,`]),
    "            item: SharedString::default(),",
    `            ${options},`,
    `            ${now}: None,`,
    ...(disabled === undefined ? [] : [`            ${disabled.name}: false,`]),
    "            look,",
    "            choose: None,",
    "        }",
    "    }",
  ];
  const setter = (field, type, value = `${field}.into()`) => ["", `    pub fn ${field}(mut self, ${field}: ${type}) -> Self {`, `        self.${field} = ${value};`, "        self", "    }"];
  if (label !== undefined) lines.push(...setter(label.name, "impl Into<SharedString>", `Some(${label.name}.into())`));
  lines.push(...setter("item", "impl Into<SharedString>"));
  lines.push(...setter(now, "impl Into<SharedString>", `Some(${now}.into())`));
  if (disabled !== undefined) lines.push(...setter(disabled.name, "bool", disabled.name));
  lines.push("", "    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {", "        self.choose = Some(Rc::new(choose));", "        self", "    }", "}", "");
  lines.push(
    `impl RenderOnce for ${type} {`,
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let d = declarations();",
    "        let p = self.look.palette;",
    "        let known = self",
    `            .${now}`,
    "            .as_ref()",
    `            .is_some_and(|${now}| self.${options}.iter().any(|option| option.value == *${now}));`,
    `        let error = if self.${options}.is_empty() {`,
    `            Some(${JSON.stringify(RADIOS_EMPTY(component))}.to_string())`,
    "        } else {",
    `            self.${now}`,
    "                .as_ref()",
    "                .filter(|_| !known)",
    `                .map(|${now}| format!(${JSON.stringify(`${RADIOS_NOW(component)}{${now}}${RADIOS_NOW_END}`)}))`,
    "        };",
    "        let failed = error.is_some();",
    "        if let Some(error) = error {",
    '            self.binder.fail("workbench", error);',
    "        }",
    `        let off = ${disabled === undefined ? "" : `self.${disabled.name} || `}failed;`,
    `        let id = ElementId::Name(format!("{}/{}", self.${component.element}, self.item).into());`,
    `        let count = self.${options}.len();`,
    "        let handles: Vec<FocusHandle> = (0..count)",
    "            .map(|index| {",
    "                window",
    "                    .use_keyed_state(",
    '                        ElementId::Name(format!("{id}/{index}").into()),',
    "                        cx,",
    "                        |_, cx| cx.focus_handle(),",
    "                    )",
    "                    .read(cx)",
    "                    .clone()",
    "            })",
    "            .collect();",
    "        let checks: Vec<bool> = self",
    `            .${options}`,
    "            .iter()",
    `            .map(|option| !failed && self.${now}.as_ref() == Some(&option.value))`,
    "            .collect();",
    "        let presses: Vec<Option<Press>> = self",
    `            .${options}`,
    "            .iter()",
    "            .map(|option| {",
    "                self.choose",
    "                    .as_ref()",
    "                    .filter(|_| !off && !option.disabled)",
    "                    .map(|choose| choose(&option.value))",
    "            })",
    "            .collect();",
    "        // A choice of its own field disabled takes no focus of Home and End (F1987-17.01).",
    "        let lives: Vec<usize> = self",
    `            .${options}`,
    "            .iter()",
    "            .enumerate()",
    "            .filter(|(_, option)| !option.disabled)",
    "            .map(|(index, _)| index)",
    "            .collect();",
    "        // Home and End move the focus to the first and the last radio and choose it, as the arrows of the group do.",
    "        let (keys, chosen, pressed) = (handles.clone(), checks.clone(), presses.clone());",
    "        let mut group = RadioGroup::new(id.clone())",
    "            .axis(Axis::Horizontal)",
    "            .flex()",
    // A box that wraps lays its radios in lines and draws no box of its own unless its look names one (F1987-17.01).
    look.wrap === true ? "            .flex_wrap()" : "            .flex_none()",
    `            .gap(${length(look.gap)})`,
    ...(look.height === undefined ? [] : [`            .h(${length(look.height)})`]),
    ...boxPadding.map((call) => `            ${call}`),
    ...(look.border === undefined ? [] : ["            .border(p.bw)", `            .border_color(${color(look.border.color)})`]),
    ...(look.radius === undefined ? [] : [`            .rounded(${length(look.radius)})`]),
    ...(look.background === undefined ? [] : [`            .bg(${color(look.background)})`]),
    "            .on_key_down(move |event: &KeyDownEvent, window, cx| {",
    "                if event.keystroke.modifiers.modified() || keys.is_empty() {",
    "                    return;",
    "                }",
    "                let to = match event.keystroke.key.as_str() {",
    '                    "home" => lives.first(),',
    '                    "end" => lives.last(),',
    "                    _ => return,",
    "                };",
    "                let Some(&to) = to else {",
    "                    return;",
    "                };",
    "                cx.stop_propagation();",
    "                window.focus(&keys[to], cx);",
    "                if let Some(press) = pressed[to].as_ref().filter(|_| !chosen[to]) {",
    "                    press(window, cx);",
    "                }",
    "            })",
  );
  if (label !== undefined) lines.push(`            .when_some(self.${label.name}.clone(), |group, ${label.name}| group.aria_label(${label.name}));`);
  else lines[lines.length - 1] += ";";
  lines.push(
    `        for (index, option) in self.${options}.into_iter().enumerate() {`,
    "            let on = checks[index];",
    "            let dead = off || option.disabled;",
    "            let press = presses[index].clone();",
    `            let ink = if on { ${color(checked.color ?? itemLook.color)} } else { ${color(itemLook.color)} };`,
    ...(itemLook.border === undefined ? [] : rustChoiceLines("line", color(checked.border ?? itemLook.border), color(itemLook.border), 12)),
    ...(count === undefined ? [] : rustChoiceLines("count_ink", color(countChecked?.color ?? count.look?.color ?? itemLook.color), color(count.look?.color ?? itemLook.color), 12)),
    "            let radio = Radio::new(ElementId::Name(format!(\"{id}/{index}/radio\").into()))",
    ...radioCalls.map((call) => `                ${call}`),
  );
  if (dim.opacity !== undefined) lines.push("                .when(dead, |radio| {", `                    radio.opacity(d.number(${JSON.stringify(dim.opacity)}))`, "                })");
  const hoverCalls = [...(hover.color === undefined ? [] : [`.text_color(${color(hover.color)})`]),
    ...(hover.border === undefined || itemLook.border === undefined ? [] : [`.border_color(${color(hover.border)})`])];
  if (hoverCalls.length > 0) lines.push("                .when(!dead, |radio| {", ...rustHoverLines(hoverCalls, 20), "                })");
  const checkedCalls = [
    ...(checked.background === undefined ? [] : [`.bg(${color(checked.background)})`]),
    ...(checked.weight === undefined ? [] : [`.font_weight(${rustWeight(checked.weight)})`]),
  ];
  // The ring is an inset shadow of the width bw, which takes no room, as the box-shadow of the page.
  const ring = checked.ring === undefined ? [] : [
    ".shadow(vec![BoxShadow {",
    ...(typeof checked.ring === "object" && !isStep(checked.ring.alpha) && checked.ring.mix === undefined
      ? ["    color: crate::components::mix(", `        ${color(checked.ring.of)},`, `        declarations().share(${JSON.stringify(checked.ring.alpha)}),`,
        "        crate::components::transparent(),", "    )", "    .into(),"]
      : [`    color: ${color(checked.ring)}.into(),`]),
    "    offset: point(px(0.), px(0.)),", "    blur_radius: px(0.),", "    spread_radius: p.bw,", "    inset: true,", "}])"];
  if (checkedCalls.length + ring.length > 0) {
    lines.push("                .when(on, |radio| {", "                    radio", ...checkedCalls.map((call) => `                        ${call}`),
      ...ring.map((line, at) => `                        ${line}`), "                })");
  }
  lines.push(
    "                .when_some(option.icon, |radio, icon| {",
    '                    radio.child(Icon::new(icon, d.length("set-menu-icon"), ink))',
    "                })",
    "                .child(",
    "                    div()",
    "                        .child(option.text.clone())",
    "                        .test_text(option.text.clone()),",
    "                )",
    // The count of the choice follows its text in its own look (F1987-17.01).
    ...(count === undefined ? [] : [
      "                .when_some(option.count, |radio, count| {",
      "                    radio.child(",
      "                        div()",
      ...(count.look?.font === undefined ? [] : [`                            .stack_font(&FontStack::declared(d.token(${JSON.stringify(count.look.font)})))`]),
      ...(count.look?.size === undefined ? [] : [`                            .text_size(${length(count.look.size)})`]),
      "                            .text_color(count_ink)",
      "                            .child(count.to_string()),",
      "                    )",
      "                })",
    ]),
    "                .when_some(press.clone(), |radio, press| {",
    "                    radio.on_change(move |_, _, window, cx| press(window, cx))",
    "                });",
    "            group = group.child(",
    // A radio is keyed by the item of its group and its value, as mygo keys it and the page sets data-key (F2117).
    `                Bound::new(self.binder.clone(), self.${item.element}.clone(), radio)`,
    '                    .item(format!("{}:{}", self.item, option.value))',
    '                    .role("radio")',
    "                    .text(option.text)",
    "                    .map_press(press),",
    "            );",
    "        }",
    `        Bound::new(self.binder, self.${component.element}, group)`,
    "            .item(self.item.clone())",
    '            .role("radiogroup")',
    "    }",
    "}",
  );
  return lines.join("\n");
}

/**
 * The component of a select in gpuikit (F1987-6.28) on the Select of gpui-base (src/select.rs of gpui-base 0.12.0), which takes the open
 * state from the caller, gives the box the role combobox, opens a closed list on Down and Up and passes them on, chooses by on_confirm on
 * Enter and Space while the list is open, and closes it on Escape; the caller draws the list and keeps the highlight. The component keeps
 * the open state, the highlight and the bounds of the box in a SelectState of the element, moves the highlight round at the ends on
 * SelectUp and SelectDown while the list is open, closes the list on Tab and on a press outside the box and the list, and places the list
 * by Positioner::side under the box with the gap as its offset and the edge as its margin. The box draws the focus of a part while it
 * holds the focus by the keyboard, read as the focus_visible of GPUI reads it, as the box of gpui-base is no interactive element. A now
 * that is no value, an empty list and a value of the value handler that no option holds are reported through Binder::fail.
 */
function rustSelect(component) {
  const type = rustType(component.name);
  const { options, now, item, chevron, list } = component.parts;
  const current = component.parts.value?.element;
  const look = component.look;
  const itemLook = item.look;
  const listLook = list.look;
  const label = component.params.find((param) => param.kind === "text");
  const disabled = flagOf(component, "disabled");
  const state = (name) => component.states.find((each) => each.state === name)?.look;
  const [hover, expanded, dim] = ["hover", "expanded", "disabled"].map(state);
  const highlighted = (item.states ?? []).find((each) => each.state === "highlighted")?.look;
  const length = (value) => rustLength(value, (name) => `d.length(${JSON.stringify(name)})`);
  const color = (value) => rustColor(component, value, "p");
  const sideCalls = (padding) => paddingSides(padding ?? ["u-0"]).flatMap((side, at) => (side === "u-0" ? [] : [`.${["pt", "pr", "pb", "pl"][at]}(${length(side)})`]));
  const listPadding = paddingSides(listLook.padding ?? ["u-0"]);
  const listSides = listPadding.every((side) => side === listPadding[0]) ? (listPadding[0] === "u-0" ? [] : [`.p(${length(listPadding[0])})`]) : sideCalls(listLook.padding);
  const icon = (part, ink) => `Icon::new(${JSON.stringify(part.icon)}, ${length(part.size)}, ${ink}).drawn(${JSON.stringify(part.stroke)})`;
  const font = (value) => (value === undefined ? [] : [`.stack_font(&FontStack::declared(d.token(${JSON.stringify(value)})))`]);
  const { gap: hintGap, ...hintText } = item.hint ?? {};
  const shadow = listLook.shadow;
  const at = (indent, calls) => calls.map((call) => `${indent}${call}`);
  const lines = [
    ...rustDoc("", `${type} draws ${component.summary}: the box of the role combobox under the element name ${component.element} that shows the chosen choice of ${options} and its chevron, and the list of an option per choice under the element name ${item.element}, the one of ${now} checked; item tells the selects of one name apart, and on_choose gives the press of a choice of a new value. The Select of gpui-base opens the list on Down and Up, chooses on Enter and Space and closes it on Escape; Down and Up move the highlight round at the ends while it is open, and Tab and a press outside close it. A ${now} that is no value, an empty list and a value of no option are reported through Binder::fail, and the box is then disabled and shows no text.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    `    ${component.element}: SharedString,`,
    `    ${item.element}: SharedString,`,
    ...(current === undefined ? [] : [`    ${current}: SharedString,`]),
    ...(label === undefined ? [] : [`    ${label.name}: Option<SharedString>,`]),
    "    item: SharedString,",
    `    ${options}: Vec<SelectOption>,`,
    `    ${now}: Option<SharedString>,`,
    ...(disabled === undefined ? [] : [`    ${disabled.name}: bool,`]),
    "    look: FrameLook,",
    "    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,",
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(["binder: &Rc<Binder>", `${component.element}: impl Into<SharedString>`, `${item.element}: impl Into<SharedString>`,
      ...(current === undefined ? [] : [`${current}: impl Into<SharedString>`]), `${options}: Vec<SelectOption>`, "look: FrameLook"]),
    "        Self {",
    "            binder: binder.clone(),",
    `            ${component.element}: ${component.element}.into(),`,
    `            ${item.element}: ${item.element}.into(),`,
    ...(current === undefined ? [] : [`            ${current}: ${current}.into(),`]),
    ...(label === undefined ? [] : [`            ${label.name}: None,`]),
    "            item: SharedString::default(),",
    `            ${options},`,
    `            ${now}: None,`,
    ...(disabled === undefined ? [] : [`            ${disabled.name}: false,`]),
    "            look,",
    "            choose: None,",
    "        }",
    "    }",
  ];
  const setter = (field, kind, value = `${field}.into()`) => ["", `    pub fn ${field}(mut self, ${field}: ${kind}) -> Self {`, `        self.${field} = ${value};`, "        self", "    }"];
  if (label !== undefined) lines.push(...setter(label.name, "impl Into<SharedString>", `Some(${label.name}.into())`));
  lines.push(...setter("item", "impl Into<SharedString>"));
  lines.push(...setter(now, "impl Into<SharedString>", `Some(${now}.into())`));
  if (disabled !== undefined) lines.push(...setter(disabled.name, "bool", disabled.name));
  lines.push("", "    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {", "        self.choose = Some(Rc::new(choose));", "        self", "    }", "}", "");
  const hoverColor = hover?.border === undefined ? null : color(hover.border);
  const ring = expanded?.ring;
  lines.push(
    `impl RenderOnce for ${type} {`,
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let d = declarations();",
    "        let p = self.look.palette;",
    "        let known = self",
    `            .${now}`,
    "            .as_ref()",
    `            .is_some_and(|${now}| self.${options}.iter().any(|option| option.value == *${now}));`,
    `        let error = if self.${options}.is_empty() {`,
    `            Some(${JSON.stringify(RADIOS_EMPTY(component))}.to_string())`,
    "        } else {",
    `            self.${now}`,
    "                .as_ref()",
    "                .filter(|_| !known)",
    `                .map(|${now}| format!(${JSON.stringify(`${RADIOS_NOW(component)}{${now}}${RADIOS_NOW_END}`)}))`,
    "        };",
    "        let failed = error.is_some();",
    "        if let Some(error) = error {",
    '            self.binder.fail("workbench", error);',
    "        }",
    `        let off = ${disabled === undefined ? "" : `self.${disabled.name} || `}failed;`,
    `        // The checked option is the one of ${now}; an absent ${now} shows the text of the first choice and checks no option.`,
    "        let checked = self",
    `            .${now}`,
    "            .as_ref()",
    "            .filter(|_| !failed)",
    `            .and_then(|${now}| self.${options}.iter().position(|option| option.value == *${now}));`,
    "        let shown: SharedString = if failed {",
    "            SharedString::default()",
    "        } else {",
    "            // default: an absent value shows the text of the first choice, as the comment above states.",
    `            self.${options}[checked.unwrap_or_default()].text.clone()`,
    "        };",
    `        let id = format!("{}/{}", self.${component.element}, self.item);`,
    "        let state = window.use_keyed_state(ElementId::Name(id.clone().into()), cx, |_, cx| {",
    "            crate::components::SelectState {",
    "                open: false,",
    "                at: 0,",
    "                trigger: None,",
    "                focus: cx.focus_handle(),",
    "            }",
    "        });",
    "        if off && state.read(cx).open {",
    "            state.update(cx, |state, _| state.open = false);",
    "        }",
    "        let (open, at, trigger, focus) = {",
    "            let state = state.read(cx);",
    "            (state.open, state.at, state.trigger, state.focus.clone())",
    "        };",
    `        let count = self.${options}.len();`,
    "        // The list opens with the checked option highlighted, else the first.",
    "        let set_open: Change<bool> = Rc::new({",
    "            let state = state.clone();",
    "            move |open, _, cx| {",
    "                state.update(cx, |state, cx| {",
    "                    state.open = open;",
    "                    // default: the list opens on the first option when no option is checked.",
    "                    state.at = checked.unwrap_or_default();",
    "                    cx.notify();",
    "                })",
    "            }",
    "        });",
    `        // A choice of ${now} presses nothing.`,
    "        let presses: Vec<Option<Press>> = self",
    `            .${options}`,
    "            .iter()",
    "            .enumerate()",
    "            .map(|(index, option)| {",
    "                self.choose",
    "                    .as_ref()",
    "                    .filter(|_| !off && checked != Some(index))",
    "                    .map(|choose| choose(&option.value))",
    "            })",
    "            .collect();",
    "        // A choice closes the list, gives the focus back to the box and runs its press.",
    "        let choose: Change<usize> = Rc::new({",
    "            let (state, focus) = (state.clone(), focus.clone());",
    "            move |index, window, cx| {",
    "                state.update(cx, |state, cx| {",
    "                    state.open = false;",
    "                    cx.notify();",
    "                });",
    "                focus.focus(window, cx);",
    "                if let Some(press) = presses.get(index).cloned().flatten() {",
    "                    press(window, cx);",
    "                }",
    "            }",
    "        });",
    "        let highlight = {",
    "            let state = state.clone();",
    "            move |index: usize, cx: &mut App| {",
    "                state.update(cx, |state, cx| {",
    "                    if state.at != index {",
    "                        state.at = index;",
    "                        cx.notify();",
    "                    }",
    "                })",
    "            }",
    "        };",
    `        let edge = if open { ${color(expanded?.border ?? look.border)} } else { ${color(look.border)} };`,
    "        // The box draws the focus of a part while it holds the focus by the keyboard, as the focus_visible of GPUI.",
    "        let visible = !open && focus.is_focused(window) && window.last_input_was_keyboard();",
    `        let select = SelectBase::new(ElementId::Name(format!("{id}/box").into()))`,
    "            .open(open)",
    "            .disabled(off)",
    "            .focus_handle(&focus)",
    ...(label === undefined ? [] : [`            .when_some(self.${label.name}.clone(), |select, ${label.name}| {`, `                select.accessibility_label(${label.name})`, "            })"]),
    "            .accessibility_value(shown.clone())",
    "            .on_open_change({",
    "                let set_open = set_open.clone();",
    "                move |open, window, cx| set_open(open, window, cx)",
    "            })",
    "            .on_confirm({",
    "                let choose = choose.clone();",
    "                move |window, cx| choose(at, window, cx)",
    "            })",
    "            .flex()",
    "            .items_center()",
    `            .gap(${length(look.gap)})`,
    "            .size_full()",
    ...at("            ", sideCalls(look.padding)),
    "            .child(",
    // The text of the chosen choice is the element of the value of the select, when the select names one.
    ...(current === undefined ? ["                div()", "                    .flex_1()", "                    .min_w_0()", "                    .overflow_hidden()",
      "                    .text_ellipsis()", "                    .whitespace_nowrap()", "                    .child(shown.clone()),"]
      : ["                Bound::new(", "                    self.binder.clone(),", `                    self.${current}.clone(),`, "                    div()",
        "                        .flex_1()", "                        .min_w_0()", "                        .overflow_hidden()", "                        .text_ellipsis()",
        "                        .whitespace_nowrap()", "                        .child(shown.clone()),", "                )", "                .item(self.item.clone())", "                .text(shown.clone()),"]),
    "            )",
    `            .child(${icon(chevron, color(chevron.color))});`,
    "        let press: Press = Rc::new({",
    "            let (set_open, focus) = (set_open.clone(), focus.clone());",
    "            move |window, cx| {",
    "                focus.focus(window, cx);",
    "                set_open(!open, window, cx);",
    "            }",
    "        });",
    `        let face = div()`,
    `            .id(ElementId::Name(format!("{id}/face").into()))`,
    "            .w_full()",
    `            .h(${length(look.height)})`,
    "            .border(p.bw)",
    "            .border_color(edge)",
    `            .rounded(${length(look.radius)})`,
    `            .bg(${color(look.background)})`,
    `            .text_color(${color(look.color ?? "fg")})`,
    ...at("            ", font(look.font)),
    `            .text_size(${length(look.size)})`,
  );
  if (ring !== undefined) {
    lines.push(
      "            .when(open, |face| {",
      "                face.shadow(vec![BoxShadow {",
      `                    color: ${color(ring.color)}.into(),`,
      "                    offset: point(px(0.), px(0.)),",
      "                    blur_radius: px(0.),",
      `                    spread_radius: ${length(ring.width)},`,
      "                    inset: false,",
      "                }])",
      "            })",
    );
  }
  lines.push("            .when(visible, |face| {", "                face.shadow(crate::components::part_focus(&self.look))", "            })");
  const dimCalls = [...(dim?.opacity === undefined ? [] : [`.opacity(d.number(${JSON.stringify(dim.opacity)}))`]), ...(dim?.cursor === undefined ? [] : [rustCursor(dim.cursor)])];
  if (dimCalls.length > 0) {
    lines.push("            .when(off, |face| {", `                face${dimCalls[0]}`, ...dimCalls.slice(1).map((call) => `                    ${call}`), "            })");
  }
  lines.push("            .when(!off, |face| face.cursor_pointer())");
  if (hoverColor !== null) {
    // A mix of a chrome share takes its arguments one a line, as the formatter writes it.
    const mixed = /^crate::components::mix\((.*)\)$/.exec(hoverColor);
    lines.push("            .when(!off && !open, |face| {", "                face.hover(move |style| {",
      ...(mixed === null ? [`                    style.border_color(${hoverColor})`]
        : ["                    style.border_color(crate::components::mix(", ...mixed[1].split(", ").map((arg) => `                        ${arg},`), "                    ))"]),
      "                })", "            })");
  }
  lines.push(
    "            .when(!off, |face| {",
    "                let press = press.clone();",
    "                face.on_click(move |_, window, cx| press(window, cx))",
    "            })",
    "            // Tab closes the list as the focus leaves the box.",
    "            .on_key_down({",
    "                let set_open = set_open.clone();",
    "                move |event: &KeyDownEvent, window, cx| {",
    '                    if open && event.keystroke.key == "tab" {',
    "                        set_open(false, window, cx);",
    "                    }",
    "                }",
    "            })",
    "            .child(select)",
    "            .on_prepaint({",
    "                let state = state.clone();",
    "                move |bounds, _, cx| {",
    "                    if state.read(cx).trigger != Some(bounds) {",
    "                        state.update(cx, |state, _| state.trigger = Some(bounds));",
    "                    }",
    "                }",
    "            });",
    // GPUI reads the role and the states of the accessibility tree from the div itself, so the box takes the role and the expanded state
    // that Bound records (F1987-7.25, 7.28).
    "        let face =",
    `            crate::components::accessible(face, "combobox", shown.clone()).aria_expanded(open);`,
    `        let face = Bound::new(self.binder.clone(), self.${component.element}.clone(), face)`,
    // The box and its shown value are keyed by the item of the select, as mygo keys them and the page sets data-key (F2117).
    "            .item(self.item.clone())",
    '            .role("combobox")',
    "            .focus(&focus)",
    "            .expanded(open)",
    "            .text(shown.clone())",
    "            .disabled(off);",
    "        let face = if off {",
    "            face",
    "        } else {",
    "            let (choose, binder) = (choose.clone(), self.binder.clone());",
    "            let values: Vec<SharedString> = self",
    `                .${options}`,
    "                .iter()",
    "                .map(|option| option.value.clone())",
    "                .collect();",
    "            face.on_press(press).on_value(Rc::new(",
    "                move |value: &str, window: &mut Window, cx: &mut App| match values",
    "                    .iter()",
    "                    .position(|option| option.as_ref() == value)",
    "                {",
    "                    Some(index) => choose(index, window, cx),",
    "                    None => binder.fail(",
    '                        "workbench",',
    `                        format!(${JSON.stringify(`${component.name}: value {value}${RADIOS_NOW_END}`)}),`,
    "                    ),",
    "                },",
    "            ))",
    "        };",
    "        let list = (open && !off).then_some(trigger).flatten().map(|trigger| {",
    `            let rows = self.${options}.iter().enumerate().map(|(index, option)| {`,
    "                let on = checked == Some(index);",
    "                let row = div()",
    `                    .id(ElementId::Name(format!("{id}/option/{index}").into()))`,
    "                    .flex()",
    "                    .items_center()",
    ...(itemLook.gap === undefined ? [] : [`                    .gap(${length(itemLook.gap)})`]),
    `                    .h(${length(itemLook.height)})`,
    ...at("                    ", sideCalls(itemLook.padding)),
    ...(itemLook.radius === undefined ? [] : [`                    .rounded(${length(itemLook.radius)})`]),
    `                    .text_color(${color(itemLook.color ?? "fg")})`,
    "                    .whitespace_nowrap()",
    "                    .cursor_pointer()",
    ...(highlighted?.background === undefined ? [] : [`                    .when(index == at, |row| row.bg(${color(highlighted.background)}))`]),
    "                    .on_mouse_move({",
    "                        let highlight = highlight.clone();",
    "                        move |_, _, cx| highlight(index, cx)",
    "                    })",
    "                    .on_click({",
    "                        let choose = choose.clone();",
    "                        move |_, window, cx| choose(index, window, cx)",
    "                    })",
    "                    .child(",
    "                        div()",
    "                            .flex()",
    "                            .flex_none()",
    "                            .justify_center()",
    `                            .w(${length(item.check.size)})`,
    "                            .when(on, |mark| {",
    "                                mark.child(",
    `                                    Icon::new(${JSON.stringify(item.check.icon)}, ${length(item.check.size)}, ${color(item.check.color)})`,
    `                                        .drawn(${JSON.stringify(item.check.stroke)}),`,
    "                                )",
    "                            }),",
    "                    )",
    "                    .child(option.text.clone())",
  );
  if (item.hint !== undefined) {
    lines.push(
      "                    .when_some(option.hint.clone(), |row, hint| {",
      "                        row.child(",
      "                            div()",
      "                                .ml_auto()",
      ...(hintGap === undefined ? [] : [`                                .pl(${length(hintGap)})`]),
      ...(hintText.color === undefined ? [] : [`                                .text_color(${color(hintText.color)})`]),
      ...at("                                ", font(hintText.font)),
      ...(hintText.size === undefined ? [] : [`                                .text_size(${length(hintText.size)})`]),
      "                                .child(hint),",
      "                        )",
      "                    })",
    );
  }
  lines[lines.length - 1] += ";";
  lines.push(
    "                let choose = choose.clone();",
    // An option is keyed by its value, as the page sets data-key (F2117).
    `                Bound::new(self.binder.clone(), self.${item.element}.clone(), row)`,
    "                    .item(option.value.clone())",
    '                    .role("option")',
    "                    .checked(on)",
    "                    .text(option.text.clone())",
    "                    .on_press(Rc::new(move |window, cx| choose(index, window, cx)))",
    "            });",
    "            let pop = div()",
    `                .id(ElementId::Name(format!("{id}/list").into()))`,
    "                .min_w(trigger.size.width)",
    `                .max_h(${length(listLook.maxHeight)})`,
    "                .overflow_y_scroll()",
    ...at("                ", listSides),
    "                .border(p.bw)",
    `                .border_color(${color(listLook.border)})`,
    `                .rounded(${length(listLook.radius)})`,
    `                .bg(${color(listLook.background)})`,
    "                // The declared shadow: black at its opacity, its y below the list and blurred by its blur.",
    "                .shadow(vec![BoxShadow {",
    `                    color: gpui_kit::black().opacity(d.number(${JSON.stringify(`${shadow}-opacity`)})),`,
    `                    offset: point(px(0.), d.length(${JSON.stringify(`${shadow}-y`)})),`,
    `                    blur_radius: d.length(${JSON.stringify(`${shadow}-blur`)}),`,
    "                    spread_radius: px(0.),",
    "                    inset: false,",
    "                }])",
    ...at("                ", font(look.font)),
    `                .text_size(${length(look.size)})`,
    "                .on_mouse_down_out({",
    "                    let set_open = set_open.clone();",
    "                    move |event: &MouseDownEvent, window, cx| {",
    "                        if !trigger.contains(&event.position) {",
    "                            set_open(false, window, cx);",
    "                        }",
    "                    }",
    "                })",
    "                .children(rows);",
    "            deferred(",
    "                Positioner::side(trigger)",
    "                    .placement(Placement::Bottom)",
    "                    .align(Align::Start)",
    `                    .offset(${length(listLook.gap)})`,
    `                    .margin(${length(listLook.edge)})`,
    "                    .occlude()",
    "                    .child(pop),",
    "            )",
    "        });",
    "        div()",
    "            .relative()",
    "            .w_full()",
    "            .on_action({",
    "                let highlight = highlight.clone();",
    "                move |_: &SelectUp, _, cx| {",
    "                    if open && count > 0 {",
    "                        highlight((at + count - 1) % count, cx);",
    "                    }",
    "                }",
    "            })",
    "            .on_action(move |_: &SelectDown, _, cx| {",
    "                if open && count > 0 {",
    "                    highlight((at + 1) % count, cx);",
    "                }",
    "            })",
    "            .child(face)",
    "            .children(list)",
    "    }",
    "}",
  );
  return lines.join("\n");
}

/**
 * The component of a suggestion list of gpuikit: deferred above the bounds of its anchor, the text area, and below them where above has no
 * room (the Positioner flips), at no distance from the window edge, a row per {key, content}, the row of the mark highlighted.
 */
function rustSuggest(component) {
  const type = rustType(component.name);
  const { list, item } = component.parts;
  const listLook = list.look;
  const itemLook = item.look;
  const highlighted = item.states.find((each) => each.state === "highlighted").look;
  const length = (value) => rustLength(value, (name) => `d.length(${JSON.stringify(name)})`);
  const color = (value) => rustColor(component, value, "p");
  const sideCalls = (padding) => paddingSides(padding).flatMap((side, at) => (side === "u-0" ? [] : [`.${["pt", "pr", "pb", "pl"][at]}(${length(side)})`]));
  const listPadding = paddingSides(listLook.padding);
  const listSides = listPadding.every((side) => side === listPadding[0]) ? (listPadding[0] === "u-0" ? [] : [`.p(${length(listPadding[0])})`]) : sideCalls(listLook.padding);
  const shadow = listLook.shadow;
  const at = (indent, calls) => calls.map((call) => `${indent}${call}`);
  return [
    ...rustDoc("", `${type} draws ${component.summary}: deferred above the bounds anchor of the text area, or below them where above has no room, at no distance from the window edge, a row of the content of each (key, content) of rows, the row of mark highlighted. A press of a row runs on_pick with its key, and the pointer over another row on_hover.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    id: SharedString,",
    "    anchor: Bounds<Pixels>,",
    "    rows: Vec<(SharedString, AnyElement)>,",
    "    mark: Option<SharedString>,",
    "    look: FrameLook,",
    "    pick: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,",
    "    hover: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,",
    "    named: Option<(Rc<Binder>, SharedString)>,",
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(["id: impl Into<SharedString>", "anchor: Bounds<Pixels>", "rows: Vec<(SharedString, AnyElement)>", "look: FrameLook"]),
    "        Self {",
    "            id: id.into(),",
    "            anchor,",
    "            rows,",
    "            mark: None,",
    "            look,",
    "            pick: None,",
    "            hover: None,",
    "            named: None,",
    "        }",
    "    }",
    "",
    "    pub fn mark(mut self, mark: Option<SharedString>) -> Self {",
    "        self.mark = mark;",
    "        self",
    "    }",
    "",
    "    pub fn on_pick(", "        mut self,", "        pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static,", "    ) -> Self {",
    "        self.pick = Some(Rc::new(pick));",
    "        self",
    "    }",
    "",
    "    pub fn on_hover(", "        mut self,", "        hover: impl Fn(&SharedString, &mut Window, &mut App) + 'static,", "    ) -> Self {",
    "        self.hover = Some(Rc::new(hover));",
    "        self",
    "    }",
    "",
    "    /// named names each row the element name, the item of its row key, which a press of the element picks; an empty name names none.",
    "    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {",
    "        self.named = Some((binder.clone(), name.into()));",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {",
    "        let d = declarations();",
    "        let p = self.look.palette;",
    "        let (id, mark, pick, hover, named) = (",
    "            self.id.clone(),",
    "            self.mark.clone(),",
    "            self.pick.clone(),",
    "            self.hover.clone(),",
    "            self.named.clone(),",
    "        );",
    "        let rows = self.rows.into_iter().map(move |(key, content)| {",
    "            let marked = mark.as_ref() == Some(&key);",
    "            let (pick, hover, hovered) = (pick.clone(), hover.clone(), key.clone());",
    "            let (pressed, picked) = (pick.clone(), key.clone());",
    "            let row = div()",
    '                .id(ElementId::Name(format!("{id}/row/{key}").into()))',
    "                .flex()",
    "                .items_center()",
    ...(itemLook.gap === undefined ? [] : [`                .gap(${length(itemLook.gap)})`]),
    ...at("                ", sideCalls(itemLook.padding)),
    ...(itemLook.radius === undefined ? [] : [`                .rounded(${length(itemLook.radius)})`]),
    ...(itemLook.color === undefined ? [] : [`                .text_color(${color(itemLook.color)})`]),
    "                .whitespace_nowrap()",
    "                .cursor_pointer()",
    `                .when(marked, |row| row.bg(${color(highlighted.background)}))`,
    "                .on_mouse_move(move |_, window, cx| {",
    "                    if let Some(hover) = hover.as_ref().filter(|_| !marked) {",
    "                        hover(&hovered, window, cx);",
    "                    }",
    "                })",
    "                .on_click(move |_, window, cx| {",
    "                    if let Some(pick) = pick.as_ref() {",
    "                        pick(&key, window, cx);",
    "                    }",
    "                })",
    "                .child(content);",
    "            // Each row is the element name of the list, the item of its row key, which a press of the element picks; the row key, not its",
    "            // index, identifies the row, so a changed list keeps each row its own element (F2117).",
    "            match &named {",
    "                Some((binder, name)) if !name.is_empty() => {",
    "                    Bound::new(binder.clone(), name.clone(), row)",
    "                        .item(picked.clone())",
    '                        .role("option")',
    "                        .on_press(Rc::new(move |window: &mut Window, cx: &mut App| {",
    "                            if let Some(pick) = pressed.as_ref() {",
    "                                pick(&picked, window, cx);",
    "                            }",
    "                        }))",
    "                        .into_any_element()",
    "                }",
    "                _ => row.into_any_element(),",
    "            }",
    "        });",
    "        let pop = div()",
    '            .id(ElementId::Name(format!("{}/list", self.id).into()))',
    "            .min_w(self.anchor.size.width)",
    `            .max_h(${length(listLook.maxHeight)})`,
    "            .overflow_y_scroll()",
    ...at("            ", listSides),
    "            .border(p.bw)",
    `            .border_color(${color(listLook.border)})`,
    `            .rounded(${length(listLook.radius)})`,
    `            .bg(${color(listLook.background)})`,
    "            // The declared shadow: black at its opacity, its y below the list and blurred by its blur.",
    "            .shadow(vec![BoxShadow {",
    `                color: gpui_kit::black().opacity(d.number(${JSON.stringify(`${shadow}-opacity`)})),`,
    `                offset: point(px(0.), d.length(${JSON.stringify(`${shadow}-y`)})),`,
    `                blur_radius: d.length(${JSON.stringify(`${shadow}-blur`)}),`,
    "                spread_radius: px(0.),",
    "                inset: false,",
    "            }])",
    `            .stack_font(&FontStack::declared(d.token(${JSON.stringify(component.look.font)})))`,
    `            .text_size(${length(component.look.size)})`,
    "            .children(rows);",
    "        deferred(",
    "            Positioner::side(self.anchor)",
    "                .placement(Placement::Top)",
    "                .align(Align::Start)",
    `                .offset(${length(listLook.gap)})`,
    `                .margin(${listLook.edge === "u-0" ? "px(0.)" : length(listLook.edge)})`,
    "                .occlude()",
    "                .child(pop),",
    "        )",
    "    }",
    "}",
  ].join("\n");
}

/** The component of gpuikit, by its part, with its placement and its mark of the top layer when its look has them. */
function rustComponent(component) {
  return rustNamedUses(rustPlacedTop(component, rustComponentOf(component)));
}

/**
 * The body of a Rust block without the `use <path> as _;` lines of traits that the header of its file already imports by name: an
 * import the header holds makes the block's own import redundant, and rustc reports it as an unused import.
 */
function withoutRepeatedTraits(body, seen) {
  return body.split("\n").filter((line) => {
    if (!/^use .+ as _;$/.test(line)) return true;
    const trait = /([A-Za-z_]\w*) as _;$/.exec(line)[1];
    if (seen.has(trait)) return false;
    seen.add(trait);
    return true;
  }).join("\n");
}

/** The traits that a Rust block imports as `_`, which the module of its file imports once. */
const BLOCK_TRAITS = ["StackFont", "TestTextExt", "MapPress", "ElementExt"];

/** The parts of text split at each top-level occurrence of sep, outside every parenthesis, bracket and quote. */
function rustTopSplit(text, sep) {
  const out = [];
  let depth = 0;
  let quoted = false;
  let start = 0;
  for (let at = 0; at < text.length; at += 1) {
    const ch = text[at];
    if (ch === "\"" && text[at - 1] !== "\\") quoted = !quoted;
    else if (!quoted && "([{".includes(ch)) depth += 1;
    else if (!quoted && ")]}".includes(ch)) depth -= 1;
    else if (!quoted && depth === 0 && text.startsWith(sep, at)) {
      out.push(text.slice(start, at));
      start = at + sep.length;
      at += sep.length - 1;
    }
  }
  out.push(text.slice(start));
  return out;
}

/**
 * The lines of an expression at indent as the formatter writes it when it is wider than its line: a sum or a product breaks before each
 * operator, a call breaks its arguments one a line, a tuple its members one a line; an expression that fits stays on its line.
 */
function rustWideExpr(expr, indent, tail) {
  if (`${indent}${expr}${tail}`.length <= 100) return [`${indent}${expr}${tail}`];
  for (const op of [" + ", " * "]) {
    const terms = rustTopSplit(expr, op);
    if (terms.length > 1) return [`${indent}${terms[0]}`, ...terms.slice(1).map((term, at) => `${indent}    ${op.trim()} ${term}${at === terms.length - 2 ? tail : ""}`)];
  }
  if (expr.startsWith("(") && expr.endsWith(")")) {
    const members = rustTopSplit(expr.slice(1, -1), ", ");
    return [`${indent}(`, ...members.flatMap((member) => rustWideExpr(member, `${indent}    `, ",")), `${indent})${tail}`];
  }
  const call = /^([\w:.&]+(?:\(\))?(?:\.[\w:]+)*)\((.*)\)$/.exec(expr);
  if (call !== null) {
    const args = rustTopSplit(call[2], ", ");
    return [`${indent}${call[1]}(`, ...args.flatMap((arg) => rustWideExpr(arg, `${indent}    `, ",")), `${indent})${tail}`];
  }
  return [`${indent}${expr}${tail}`];
}

/**
 * The text of a gpuikit block with each line wider than 100 columns written as the formatter writes it (F1987): a method call of a chain
 * whose argument is a product breaks after its opening, one whose argument is a call breaks the arguments of that call, an arm of a match
 * that returns a tuple breaks its tuple, and an expression of a body that is a sum breaks before each term.
 */
function rustWideLines(text) {
  return text.split("\n").flatMap((line) => {
    if (line.length <= 100 || /^\s*\/\//.test(line)) return [line];
    const indent = /^\s*/.exec(line)[0];
    const body = line.slice(indent.length);
    const method = /^\.(\w+)\((.*)\)$/.exec(body);
    if (method !== null && rustTopSplit(method[2], ", ").length === 1) {
      const arg = method[2];
      if (rustTopSplit(arg, " * ").length > 1 || rustTopSplit(arg, " + ").length > 1) return [`${indent}.${method[1]}(`, ...rustWideExpr(arg, `${indent}    `, ","), `${indent})`];
      const inner = /^([\w:.&]+(?:\(\))?(?:\.[\w:]+)*)\((.*)\)$/.exec(arg);
      if (inner !== null) return [`${indent}.${method[1]}(${inner[1]}(`, ...rustTopSplit(inner[2], ", ").flatMap((each) => rustWideExpr(each, `${indent}    `, ",")), `${indent}))`];
    }
    const arm = /^("[^"]*"|_) => (\(.*\)),$/.exec(body);
    if (arm !== null) {
      const members = rustTopSplit(arm[2].slice(1, -1), ", ");
      return [`${indent}${arm[1]} => (`, ...members.flatMap((member) => rustWideExpr(member, `${indent}    `, ",")), `${indent}),`];
    }
    if (!body.endsWith(";") && !body.endsWith(",") && !body.endsWith("{") && rustTopSplit(body, " + ").length > 1) return rustWideExpr(body, indent, "");
    return [line];
  }).join("\n");
}

/**
 * The text of a gpuikit component with the names it uses made reachable inside its own block: the
 * traits of its methods (StackFont, TestTextExt, MapPress, ElementExt) are imported as `_` at the head of the block, so a file that
 * holds several blocks needs no import of its own for them (the same as the `use` of AnimationExt in a block).
 */
function rustNamedUses(written) {
  const text = rustWideLines(written);
  // Only the code of a block names a trait: a line of a comment that mentions a method does not need its import.
  const code = text.split("\n").filter((line) => !/^\s*\/\//.test(line)).join("\n");
  const uses = [
    [/\.stack_font\(/, "use crate::components::StackFont as _;"],
    [/\.test_text\(/, "use gpui_kit::base::TestTextExt as _;"],
    [/\.map_press\(/, "use crate::components_controls::MapPress as _;"],
    [/\.on_prepaint\(/, "use gpui_kit::base::ElementExt as _;"],
  ].filter(([pattern]) => pattern.test(code)).map(([, line]) => line).sort();
  // FontStack keeps its short name, which the import of each file names, so the lines keep the widths that the writer measured.
  return uses.length === 0 ? text : `${uses.join("\n")}\n${text}`;
}

/**
 * The component of gpuikit of block, the component of its part, placed and marked (F1987-14.12, F1987-8.64): one pass over the block
 * of every part. A placed text or button takes its own calls on the div it draws, a middle anchor its cell and a window level its
 * deferred element around the value of its render, and LEVEL names its order among its siblings; a row draws its placement itself.
 * An object of the top layer (topItem) then keeps the slots of the window and its item id, which top sets, and its render draws the
 * block inside crate::components_top::TopShape, which records the bounds of the box with the radius of its look as the item of the top layer
 * while it has slots ([top layer](docs/spec/native-surfaces.md#top-layer)). Without top it records nothing, as a part that stays in
 * the base layer.
 */
function rustPlacedTop(component, part) {
  const type = rustType(component.name);
  const look = component.look;
  let block = part;
  if (placedPart(component)) {
    // A row draws its placement itself (rustRow), so only a text or a button is placed here.
    const { own, outer } = rustPlace(look, (value) => rustLength(value, (name) => `declarations().length(${JSON.stringify(name)})`));
    let lines = block.split("\n");
    const div = lines.findIndex((line) => /^ {8}(let \w+ = )?(div\(\)|crate::components::accessible\(div\(\)\.id\(id\), .*\))$/.test(line));
    if (own.length > 0) {
      if (div < 0) throw new Error(`${component.name}: gpuikit finds no div to place`);
      lines.splice(div + 1, 0, ...own.map((call) => `            ${call}`));
    }
    const impl = lines.indexOf(`impl ${rustType(component.name)} {`);
    if (impl >= 0) lines.splice(impl + 1, 0, ...rustLayerConst(look));
    const render = lines.findIndex((line) => line.startsWith("    fn render("));
    const close = lines.findIndex((line, at) => at > render && line === "    }");
    lines = [...lines.slice(0, render + 1), ...rustLayer(look, rustOuter(outer, lines.slice(render + 1, close))), ...lines.slice(close)];
    block = lines.join("\n");
  }
  if (component.topItem !== true) return component.hold === true ? rustHeldBase(component, block) : block;
  const fail = (what) => refuse(component.name, `the gpuikit block of the top item has no ${what}`);
  const struct = `pub struct ${type} {\n`;
  const structAt = block.indexOf(struct);
  if (structAt < 0) fail("struct");
  const structEnd = block.indexOf("\n}\n", structAt);
  const held = component.hold === true;
  let out = `${block.slice(0, structEnd)}\n    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,${held ? "\n    hold: Option<crate::components::Hold>," : ""}${block.slice(structEnd)}`;
  const literalAt = out.indexOf("        Self {\n", out.indexOf(`impl ${type} {\n`));
  if (literalAt < 0) fail("literal of new on its lines");
  const literalEnd = out.indexOf("\n        }\n", literalAt);
  out = `${out.slice(0, literalEnd)}\n            top: None,${held ? "\n            hold: None," : ""}${out.slice(literalEnd)}`;
  const render = `impl RenderOnce for ${type} {\n    fn render(self, `;
  if (!out.includes(render)) fail("render");
  // The radius of the box as the row and the button read it: a step of the frame look, a chrome metric of the declarations, or none.
  const radius = look.radius === undefined ? "Pixels::ZERO"
    : rustLength(look.radius, (name) => `self.look.length(${JSON.stringify(name)})`);
  out = out.replace(render, `impl ${type} {\n    fn object(self, `);
  // A held object gives its div to the Hold, so its object is the div itself.
  if (held) out = out.replace(/(    fn object\(self, [^)]*\) -> )impl IntoElement \{/, "$1gpui_kit::Div {");
  return [
    out,
    "",
    `impl ${type} {`,
    "    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius",
    "    /// of its look as the item id of the layer. Without slots it records nothing.",
    "    pub fn top(",
    "        mut self,",
    "        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,",
    "        id: impl Into<SharedString>,",
    "    ) -> Self {",
    "        self.top = top.map(|slots| (slots.clone(), id.into()));",
    "        self",
    "    }",
    ...(held ? ["", "    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.",
      "    pub fn hold(mut self, hold: crate::components::Hold) -> Self {", "        self.hold = Some(hold);", "        self", "    }"] : []),
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let top = self.top.take();",
    ...(held ? ["        let hold = self.hold.take();"] : []),
    `        let radius = ${radius};`,
    ...(held ? ["        let object = self.object(window, cx);", "        crate::components_top::TopShape::of(top, radius, crate::components::Hold::on(hold, object))"]
      : ["        crate::components_top::TopShape::of(top, radius, self.object(window, cx))"]),
    "    }",
    "}",
  ].join("\n");
}

/**
 * The gpuikit block of a held row of the base layer (F1987-37.02): it keeps the Hold that hold sets and its render gives the Hold the div
 * of the row, which reports the pointer on it and keeps the focus handle of its holder, as a held object of the top layer does without
 * TopShape.
 */
function rustHeldBase(component, block) {
  const type = rustType(component.name);
  const fail = (what) => refuse(component.name, `the gpuikit block of the held row has no ${what}`);
  const struct = `pub struct ${type} {\n`;
  const structAt = block.indexOf(struct);
  if (structAt < 0) fail("struct");
  const structEnd = block.indexOf("\n}\n", structAt);
  let out = `${block.slice(0, structEnd)}\n    hold: Option<crate::components::Hold>,${block.slice(structEnd)}`;
  const literalAt = out.indexOf("        Self {\n", out.indexOf(`impl ${type} {\n`));
  if (literalAt < 0) fail("literal of new on its lines");
  const literalEnd = out.indexOf("\n        }\n", literalAt);
  out = `${out.slice(0, literalEnd)}\n            hold: None,${out.slice(literalEnd)}`;
  const render = `impl RenderOnce for ${type} {\n    fn render(self, `;
  if (!out.includes(render)) fail("render");
  out = out.replace(render, `impl ${type} {\n    fn object(self, `);
  out = out.replace(/(    fn object\(self, [^)]*\) -> )impl IntoElement \{/, "$1gpui_kit::Div {");
  return [
    out,
    "",
    `impl ${type} {`,
    "    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.",
    "    pub fn hold(mut self, hold: crate::components::Hold) -> Self {",
    "        self.hold = Some(hold);",
    "        self",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let hold = self.hold.take();",
    "        let object = self.object(window, cx);",
    "        crate::components::Hold::on(hold, object)",
    "    }",
    "}",
  ].join("\n");
}

function rustComponentOf(component) {
  unwritten(component, "gpuikit");
  if (component.parts.kind === "select") return rustSelect(component);
  if (component.parts.kind === "radios") return rustRadios(component);
  if (component.parts.kind === "row") return rustRow(component);
  if (component.parts.kind === "space") return rustSpace(component);
  if (component.parts.kind === "toggle") return rustToggle(component);
  if (component.parts.kind === "dot") return rustDot(component);
  if (component.parts.kind === "rule") return rustRule(component);
  if (component.parts.kind === "icon") return rustIconPart(component);
  if (component.parts.kind === "image") return rustImage(component);
  if (component.parts.kind === "progress") return rustProgress(component);
  if (component.parts.kind === "field") return rustFieldComponent(component);
  if (component.parts.kind === "range") return rustRange(component);
  if (component.parts.kind === "mark") return rustMark(component);
  if (component.parts.kind === "rich") return rustRich(component);
  if (component.parts.kind === "divider") return rustDivider(component);
  if (component.parts.kind === "countdown") return rustCountdown(component);
  if (component.parts.kind === "stack") return rustStackComponent(component);
  if (component.parts.kind === "suggest") return rustSuggest(component);
  if (component.parts.kind === "corners") return rustCorners(component);
  if (component.parts.kind === "border") return rustBorder(component);
  if (component.parts.kind === "plate") return rustPlate(component);
  if (component.parts.kind === "seam") return rustSeam(component);
  if (component.parts.kind === "handle") return rustHandle(component);
  if (component.parts.icon !== undefined) return rustIconComponent(component);
  return [rustTextComponent(component), ...(component.title === undefined ? [] : ["", rustTitleFunction(component)])].join("\n");
}

/** The function <name>_title of gpuikit that gives the title of the element, which a menu of a folded head also shows. */
function rustTitleFunction(component) {
  const title = titleOf(component);
  const value = (template) => `format!(${JSON.stringify(titlePieces(template).map(({ name, piece }) => (name ? `{${piece}}` : piece.replace(/[{}]/g, "$&$&"))).join(""))})`;
  const args = [...title.texts.map((text) => `${rustSnake(text)}: &str`), ...(title.flag === undefined ? [] : [`${rustSnake(title.flag)}: bool`])];
  return [...rustDoc("", `The title of ${component.summary}, its tooltip.`), `pub fn ${rustSnake(component.name)}_title(${args.join(", ")}) -> String {`,
    ...(title.state === undefined ? [`    ${value(title.base)}`]
      : [`    if ${rustSnake(title.flag)} {`, `        ${value(title.state)}`, "    } else {", `        ${value(title.base)}`, "    }"]), "}"].join("\n");
}

/**
 * The lines of let name = value in a render, as the formatter writes them: one line while it fits in 100 columns, and else the arguments
 * of its outer call one a line with a trailing comma.
 */
function rustLetLines(name, value) {
  const line = `        let ${name} = ${value};`;
  const call = /^([\w:.]+)\((.*)\)$/.exec(value);
  if (line.length <= 100 || call === null) return [line];
  const args = [];
  let depth = 0;
  let start = 0;
  for (let at = 0; at < call[2].length; at += 1) {
    const ch = call[2][at];
    if (ch === "(") depth += 1;
    else if (ch === ")") depth -= 1;
    else if (ch === "," && depth === 0) args.push(call[2].slice(start, at).trim()), (start = at + 1);
  }
  args.push(call[2].slice(start).trim());
  return [`        let ${name} = ${call[1]}(`, ...args.map((arg) => `            ${arg},`), "        );"];
}

/**
 * The component of a button of an icon in gpuikit (F1987-6.9): a div of the box of its look that draws the Icon of the declared icon at
 * the named stroke and the size of its look, both at the frame factor of the frame look; the hover is read with hovered, since the icon
 * takes its color as a value, and the element records its text as its name, its tooltip and a flag state as checked.
 */
/**
 * The lines of a press part of gpuikit that holds the command that it runs as data, as a MenuItem holds it (F2083): the builder command,
 * and controls, the control that the part shows for the status walk of the settings tab ([status](docs/spec/settings.md#status)): its
 * element name, its label, its command and whether it is disabled, disabled too while it has neither a press nor a command. An item of
 * an optional element name and no name lists no control. disabled is the flag that disables the part, or undefined.
 */
function rustCommandMethods({ name, label, disabled, named, behaviors = ["press"] }) {
  const words = { press: "press", doublePress: "double press", drag: "drag" };
  return [...GESTURES.filter(([gesture]) => behaviors.includes(gesture)).flatMap(([gesture, method, variant]) => ["",
    gesture === "press" ? "    /// command makes the part run command, whose press the part makes from the command when it draws."
      : `    /// ${method} makes a ${words[gesture]} of the part run command.`,
    `    pub fn ${method}(mut self, command: crate::settings_controls::Command) -> Self {`,
    // The formatter breaks a chain wider than 60 columns before each of its calls.
    ...(`self.commands.on(crate::settings_controls::Gesture::${variant}, command)`.length <= 60
      ? [`        self.commands = self.commands.on(crate::settings_controls::Gesture::${variant}, command);`]
      : ["        self.commands = self", "            .commands", `            .on(crate::settings_controls::Gesture::${variant}, command);`]),
    "        self", "    }"]),
    ...rustControlLines({ name, label, disabled, named, press: true })];
}

/**
 * The lines of controls of a named part of gpuikit (F2083): the control that it shows for the status walk of the settings tab, its element
 * name and its label, and for a press part its command, disabled while it has neither a press nor a command; a part of a disabled flag is
 * disabled while the flag is set. An item of an optional element name and no name lists no control.
 */
function rustControlLines({ name, label, disabled, named, press = false }) {
  const changed = press || disabled !== undefined;
  const local = changed ? "mut control" : "control";
  const value = `crate::settings_controls::Control::new(${named ? "name" : `self.${name}`}.clone(), self.${label}.clone())`;
  // The formatter keeps the let on one line while it fits, else breaks it after the equals sign, else after the open parenthesis.
  const lets = `        let ${local} = ${value};`.length <= 100 ? [`        let ${local} = ${value};`]
    : `            ${value};`.length <= 100 ? [`        let ${local} =`, `            ${value};`] : rustLetLines(local, value);
  const off = `self.press.is_none() && self.commands.press().is_none()`;
  const disabling = `${disabled === undefined ? off : `self.${disabled} || (${off})`};`;
  // The formatter moves a value that does not fit after the equals sign to a line of its own.
  const disables = `        control.disabled = ${disabling}`.length <= 100 ? [`        control.disabled = ${disabling}`] : ["        control.disabled =", `            ${disabling}`];
  const states = press ? ["        control.command = self.commands.press().cloned();", ...disables]
    : disabled === undefined ? [] : [`        control.disabled = self.${disabled};`];
  return ["", "    /// controls returns the control that the part shows for the status walk of the settings tab.",
    "    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {",
    ...(named ? ["        let Some((_, name)) = &self.named else {", "            return Vec::new();", "        };"] : []),
    ...lets, ...states, "        vec![control]", "    }"];
}

/**
 * The lines that begin the draw of a press part that holds a command (F2083): a part without a press of its caller makes the press of its
 * command through its binder, which keeps the command and the params of the press.
 */
function rustCommandPress(named) {
  return ["        if self.press.is_none() {",
    // The formatter breaks each chain one call a line, as it is wider than a chain of one line.
    ...(named ? ["            let binder = self.named.as_ref().map(|(binder, _)| binder.clone());", "            let command = self.commands.press();",
      "            self.press = binder", "                .zip(command)", "                .and_then(|(binder, command)| binder.press(command));"]
      : ["            self.press = self", "                .commands", "                .press()", "                .and_then(|command| self.binder.press(command));"]),
    "        }"];
}

function rustIconComponent(component) {
  const type = rustType(component.name);
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const { icon, radius, color } = component.look;
  // An item is a string of the caller, which keys the element apart from the other elements of its name (F1987-6.33).
  const item = paramsOf(component, "item")[0];
  const texts = component.params.filter((param) => ["text", "icon", "item"].includes(param.kind)).map((param) => param.name);
  const flags = paramsOf(component, "flag").map((param) => param.name);
  const hover = component.states.find((state) => state.state === "hover");
  // The badge of the button is an element that the caller sets, drawn over the top end corner of the button (F1987-7.12).
  const badge = component.parts.badge;
  const length = (value) => rustLength(value, (name) => `self.look.length(${JSON.stringify(name)})`);
  // The key of the element: its name, and the item after it when it has one.
  const key = item === undefined ? `self.${element.name}.clone()` : `format!("{}/{}", self.${element.name}, self.${item.name}).into()`;
  // An icon of a scale is an image of its own colors in a mode color, which has no hover (F1987-6.24).
  const scaled = icon.scale !== undefined;
  const base = scaled ? null : rustColor(component, color ?? "fg");
  const off = flagStates(component).some((state) => state.state === "disabled") ? flagOf(component, "disabled") : undefined;
  const drawn = scaled ? `, an image of its own colors, at the text size ${icon.scale} in the mode color ${color.mode}`
    : ` at the named stroke ${icon.stroke} in the color ${colorWords(color)}${hover === undefined ? "" : `, which the hover draws ${hoverText(hover).replace("the label in the token ", "in ")}`}`;
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}: the declared icon ${component.parts.icon}${drawn}. It is the element of its ${element.name} with the role button, and ${text.name} is its name and its tooltip.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    `    ${element.name}: SharedString,`,
    ...texts.map((name) => `    ${name}: SharedString,`),
    ...flags.map((name) => `    ${name}: bool,`),
    "    look: FrameLook,",
    "    press: Option<Press>,",
    ...(badge === undefined ? [] : [`    ${badge}: Option<gpui_kit::AnyElement>,`]),
    "    commands: crate::settings_controls::Gestures,",
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(["binder: &Rc<Binder>", `${element.name}: impl Into<SharedString>`, ...texts.map((name) => `${name}: impl Into<SharedString>`),
      ...flags.map((name) => `${name}: bool`), "look: FrameLook"]),
    "        Self {",
    ...["binder: binder.clone()", `${element.name}: ${element.name}.into()`, ...texts.map((name) => `${name}: ${name}.into()`), ...flags, "look", "press: None", "commands: crate::settings_controls::Gestures::default()", ...(badge === undefined ? [] : [`${badge}: None`])]
      .map((value) => `            ${value},`),
    "        }",
    "    }",
    "",
    "    pub fn on_press(mut self, press: Press) -> Self {",
    "        self.press = Some(press);",
    "        self",
    "    }",
    ...(badge === undefined ? [] : ["", `    pub fn ${badge}(mut self, ${badge}: impl IntoElement) -> Self {`, `        self.${badge} = Some(${badge}.into_any_element());`, "        self", "    }"]),
    ...rustCommandMethods({ name: element.name, label: text.name, disabled: off?.name, named: false, behaviors: component.behaviors }),
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    ...rustCommandPress(false),
    `        let id = ElementId::Name(${key});`,
    // A disabled button is no stop of the keys and takes no press, as every disabled press part (F1987-6.18).
    `        let focus = crate::components::part_focus_handle(id.clone(), ${off === undefined ? "true" : `!self.${off.name}`}, window, cx);`,
    "        let ring = crate::components::part_focus(&self.look);",
  ];
  if (scaled) {
    // ImageIcon refuses an icon that it cannot draw by a result, which the binder reports, and the button stays without an icon.
    lines.push(`        let icon = match crate::components::ImageIcon::new(`, `            self.${component.parts.icon},`,
      `            format!("${color.mode}-{}", self.look.palette.mode),`, `            self.look.text(${JSON.stringify(icon.scale)}),`, "        ) {",
      "            Ok(icon) => Some(icon),", "            Err(error) => {", '                self.binder.fail("workbench", error);', "                None",
      "            }", "        };");
  }
  // A state of a flag draws its icon color under the hover, the first set flag in the order of the states (F1987-6.73).
  const flagColors = scaled ? [] : flagStates(component).filter((state) => state.look.color !== undefined)
    .map((state) => [`self.${flagOf(component, state.state).name}`, rustColor(component, state.look.color)]);
  const colorLines = (arms) => (arms.length === 0 ? [`        let color = ${base};`]
    : [`        let color = if ${arms[0][0]} {`, `            ${arms[0][1]}`, ...arms.slice(1).flatMap(([condition, value]) => [`        } else if ${condition} {`, `            ${value}`]),
      "        } else {", `            ${base}`, "        };"]);
  // An image icon has no color of its own and no hover.
  if (!scaled && hover === undefined) lines.push(...colorLines(flagColors));
  else if (!scaled) {
    // A disabled button draws no hover, as the design draws a hover by :hover:not(:disabled) (F1987-6.17).
    lines.push(`        let (${off === undefined ? "hover" : "hovered"}, on_hover) = crate::components::hovered(`,
      `            ElementId::Name(format!(${item === undefined ? '"{}/hover", self.' + element.name : '"{}/{}/hover", self.' + element.name + ', self.' + item.name}).into()),`, "            window,", "            cx,", "        );");
    if (off !== undefined) lines.push(`        let hover = hovered && !self.${off.name};`);
    lines.push(...colorLines([...(hover.look.color === undefined ? [] : [["hover", rustColor(component, hover.look.color)]]), ...flagColors]));
    if (hover.look.background !== undefined) lines.push(...rustLetLines("background", rustColor(component, hover.look.background)));
  }
  if (!scaled) lines.push(`        let size = ${length(icon.size)};`,
    `        let icon = crate::components::Icon::new(self.${component.parts.icon}, size, color).drawn(${JSON.stringify(icon.stroke)});`);
  lines.push(
    // A press part shows the pointer, as the page draws cursor:pointer (F1987-6.17).
    ...rustAccessibleLines(component, "button", `self.${text.name}.clone()`, ["            .track_focus(&focus)", "            .cursor_pointer()",
      "            .flex()", "            .flex_none()", "            .items_center()", "            .justify_center()"]),
    ...(icon.square !== undefined ? [`            .w(${rustSquare(icon.square)})`, `            .h(${rustSquare(icon.square)})`]
      : icon.width === undefined ? [] : [`            .w(${length(icon.width)})`, `            .h(${length(icon.height)})`]),
    ...(radius === undefined ? [] : [`            .rounded(${length(radius)})`]),
    ...(component.look.start === undefined ? [] : [`            .ml(${length(component.look.start)})`]),
    `            .tipped(self.${text.name}.clone(), self.look.look())`,
    ...flagStates(component).filter((state) => state.look.background !== undefined)
      .map((state) => `            .when(self.${flagOf(component, state.state).name}, |button| button.bg(${rustColor(component, state.look.background)}))`),
    ...(hover?.look.background === undefined ? [] : ["            .when(hover, |button| button.bg(background))"]),
    ...(hover === undefined ? [] : ["            .on_hover(on_hover)"]),
    "            .focus_visible(move |style| style.shadow(ring))",
    ...(off === undefined ? ["            .when_some(self.press.clone(), |button, press| {", "                button.on_click(move |_, window, cx| {", "                    cx.stop_propagation();", "                    press(window, cx)", "                })", "            })"]
      : ["            .when_some(", `                self.press.clone().filter(|_| !self.${off.name}),`,
        "                |button, press| {", "                    button.on_click(move |_, window, cx| {", "                        cx.stop_propagation();", "                        press(window, cx)", "                    })", "                },", "            )"]),
    ...(badge !== undefined ? ["            .child(icon)", `            .when_some(self.${badge}, |button, ${badge}| {`,
      ...(component.look.badge === undefined ? [`                button.child(div().absolute().top_0().right_0().child(${badge}))`]
        : [`                let offset = ${length(component.look.badge.offset)};`, `                button.child(div().absolute().top(offset).right(offset).child(${badge}))`]), "            });"]
      : [scaled ? "            .children(icon);" : "            .child(icon);"]),
    `        let bound = Bound::new(self.binder, self.${element.name}, button)`,
    // The element records its item, so a row of a keyed list has the same item on every host (F2117).
    ...(item === undefined ? [] : [`            .item(self.${rustSnake(item.name)}.clone())`]),
    "            .focus(&focus)",
    '            .role("button")',
    ...flagStates(component).filter((state) => state.state === "pressed").map((state) => `            .checked(self.${flagOf(component, state.state).name})`),
    `            .text(${iconOnlyText(component, text.name)})`,
    ...(component.parts.command === undefined ? [] : [`            .command(${JSON.stringify(component.parts.command)})`]),
    ...(off === undefined ? ["            .disabled(self.press.is_none());", "        match self.press {", "            Some(press) => bound.on_press(press),", "            None => bound,", "        }"]
      : [`            .disabled(self.${off.name} || self.press.is_none());`, "        match self.press {", `            Some(press) if !self.${off.name} => bound.on_press(press),`,
        "            _ => bound,", "        }"]),
    "    }",
    "}");
  return lines.join("\n");
}

/** The lines of the binding of the widths of the breakpoints of a row of gpuikit, in the form of the formatter. */
function rustSteps(items) {
  const inline = `[${items.join(", ")}]`;
  return inline.length > 60 ? ["        let steps = [", ...items.map((item) => `            ${item},`), "        ];"] : [`        let steps = ${inline};`];
}

/**
 * The lines that record a named row through Bound: its element name and its role, and its label as its text when it has one; the formatter
 * breaks the chain one call a line when it is wider than a line.
 */
/** The text of a bound part: its label, which an icon-only part (a flag iconOnly) keeps out of the text it draws (F1987-29.06). */
const iconOnlyText = (component, label) => (component.params.some((param) => param.name === "iconOnly" && param.kind === "flag")
  ? `if self.${rustSnake("iconOnly")} { SharedString::default() } else { self.${rustSnake(label)}.clone() }` : `self.${rustSnake(label)}`);

function rustBoundRow(component, element, label) {
  const head = `Bound::new(self.binder, self.${element}, row)`;
  // A row of an item records it, so a row of a keyed list has the same item on every host (F2117).
  const item = paramsOf(component, "item")[0];
  const iconOnly = component.params.some((param) => param.name === "iconOnly" && param.kind === "flag");
  const text = label === undefined ? "" : iconOnly ? `if self.${rustSnake("iconOnly")} { SharedString::default() } else { self.${rustSnake(label)}.clone() }` : `self.${rustSnake(label)}`;
  const calls = [...(item === undefined ? [] : [`.item(self.${rustSnake(item.name)}.clone())`]), `.role(${JSON.stringify(component.role)})`, ...(label === undefined ? [] : [`.text(${text})`])];
  const one = `        ${head}${calls.join("")}`;
  // rustfmt keeps a chain of two calls or more on one line while it is at most 60 columns wide (chain_width), and any line at most 100.
  // A row of an optional element name is its accessible div while its caller names none, and no Bound records it (F1987-30.17).
  if (component.params.find((param) => param.name === element)?.optional === true) {
    return [`        if self.${element}.is_empty() {`, "            return row.into_any_element();", "        }",
      `        ${head}`, ...calls.map((call) => `            ${call}`), "            .into_any_element()"];
  }
  const fits = one.length <= 100 && (calls.length < 2 || `${head}${calls.join("")}`.length <= 60);
  return fits ? [one] : [`        ${head}`, ...calls.map((call) => `            ${call}`)];
}

/**
 * The lines of a chain of calls on a head in gpuikit, as rustfmt lays it out: on one line while the chain is at most 60 columns and its
 * line at most 100 at the indent, and else the head on its line and each call on a line of its own, four columns in.
 */
function rustChain(head, calls, indent) {
  const one = `${head}${calls.join("")}`;
  if (!calls.some((call) => call.includes("\n")) && (calls.length < 2 || one.length <= 60) && indent + one.length <= 100) return [one];
  return [head, ...calls.flatMap((call) => call.split("\n").map((line) => `    ${line}`))];
}

/**
 * The calls of a text child in gpuikit, shared by a button and a row (F1987-18.00): its place at the end, its own look and its text; a
 * text of a row takes fg when it names no color, as a row has none.
 */
const rustTextCalls = (component, child, fill) => [...(child.place === "end" ? [".ml_auto()"] : []), ...rustLook(component, child.look, ""),
  ...(fill !== undefined && child.look.color === undefined ? [`.text_color(${fill})`] : []), `.child(self.${child.text}.clone())`];

/**
 * The expression of a nested part of a row in gpuikit as lines of an indent of its own, ended by the calls of tail (F1987-18.00): a text is
 * a div of its look, an icon the Icon of the declared icon, an svg a box of its size that draws the asset of its elements while it has one,
 * a nested row a div of its look that holds its own list and the parts of its slot; each draws in fg when it names no color. A named part
 * is bound by its name through the binder of the row; a nested row of a role is accessible of an id of its own, its name or its key under
 * the id of the row, with its role and its label, as a named row is (F1987-18.04).
 */
function rustRowChild(component, child, indent, rowLength, tail = [], ids = []) {
  const fill = rustColor(component, "fg");
  const bound = (expr, calls) => {
    if (child.name === undefined) return [...expr, ...calls];
    const head = ["Bound::new(", "    self.binder.clone(),", `    ${JSON.stringify(child.name)},`, ...expr.map((line, at) => `    ${line}${at === expr.length - 1 ? "," : ""}`), ")"];
    return [...head, ...calls];
  };
  if (child.kind === "icon") {
    const size = rustLength(child.look.size, (name) => `declarations().length(${JSON.stringify(name)})`);
    const tint = child.look.color === undefined ? fill : rustColor(component, child.look.color);
    const args = [`self.${child.icon}.clone()`, size, tint];
    const icon = `crate::components::Icon::new(${args.join(", ")})`;
    const calls = [`.drawn(${JSON.stringify(child.look.stroke)})`, ...tail];
    if (indent + `${icon}${calls.join("")}`.length <= 100 && (calls.length < 2 || `${icon}${calls.join("")}`.length <= 60)) return [`${icon}${calls.join("")}`];
    if (indent + icon.length <= 100) return [icon, ...calls.map((call) => `    ${call}`)];
    return ["crate::components::Icon::new(", ...args.map((arg) => `    ${arg},`), ")", ...calls];
  }
  if (child.kind === "svg") {
    const size = rustLength(child.look.size, (name) => `declarations().length(${JSON.stringify(name)})`);
    const draw = ["svg()", ".path(path)", `.w(${size})`, `.h(${size})`, `.text_color(${fill})`];
    const inner = indent + 8;
    const drawn = draw.join("").length <= 60 && inner + `slot.child(${draw.join("")})`.length <= 100 ? [`slot.child(${draw.join("")})`]
      : ["slot.child(", `    ${draw[0]}`, ...draw.slice(1).map((call, at) => `        ${call}${at === draw.length - 2 ? "," : ""}`), ")"];
    const expr = ["div()", ...[`.w(${size})`, `.h(${size})`, ".flex_shrink_0()", ".flex()", ".items_center()", ".justify_center()"].map((call) => `    ${call}`),
      `    .when_some(self.${rustSnake(child.svg)}.clone(), |slot, path| {`, ...drawn.map((line) => `        ${line}`), "    })"];
    return child.name === undefined ? [...expr, ...tail.map((call) => `    ${call}`)] : bound(expr, tail);
  }
  if (child.kind === "row") {
    const look = child.look ?? {};
    const calls = [".flex()", ...rustStructure(look, (metric) => rowLength(metric)), ...(look.direction === "column" ? [".flex_col()"] : []), ...(look.fixed === true ? [".flex_none()"] : []),
      ...(look.grow === true ? [".flex_grow(1.)", ".flex_basis(gpui_kit::px(0.))", ".min_w_0()", ".min_h_0()"] : []),
      ...(look.align === undefined ? [] : [`.items_${look.align}()`]), ...(look.wrap === true ? [".flex_wrap()"] : []),
      ...(look.gap === undefined ? [] : rustGapCalls(look, rowLength))];
    const named = child.name !== undefined;
    const inner = indent + (named ? 4 : 0);
    const items = child.children.flatMap((each) => rustRowChildCall(component, each, inner + 4, rowLength, ids));
    const body = [...calls, ...items].flatMap((call) => call.split("\n"));
    let expr;
    let lead = "    ";
    if (child.role === undefined) expr = ["div()", ...body.map((line) => `    ${line}`)];
    else {
      // The id of the nested row is the id of the row, its element name with its item or its name, and its key after a slash, one in its
      // row; the render binds it before the row, as a statement of its own, as the row reads its own id.
      const item = paramsOf(component, "item")[0]?.name;
      const base = component.element === null ? JSON.stringify(component.name) : `self.${component.element}`;
      const made = item === undefined ? `format!("{}/{}", ${base}, ${JSON.stringify(child.key)})` : `format!("{}/{}/{}", ${base}, self.${rustSnake(item)}, ${JSON.stringify(child.key)})`;
      ids.push(`        let ${rustSnake(child.key)}_id = ElementId::Name(${made}.into());`);
      const id = [`div().id(${rustSnake(child.key)}_id)`];
      const label = child.label === undefined ? JSON.stringify(child.name) : `self.${rustSnake(child.label)}.clone()`;
      const args = [id, [JSON.stringify(boundRole(child.role))], [label]];
      const one = `crate::components::accessible(${args.map((arg) => arg.join("")).join(", ")})`;
      const head = id.length === 1 && inner + one.length <= 100 && args.map((arg) => arg.join("")).join(", ").length <= 60 ? [one]
        : ["crate::components::accessible(", ...args.flatMap((arg) => arg.map((line, index) => `    ${line}${index === arg.length - 1 ? "," : ""}`)), ")"];
      // rustfmt lays the calls after a call of broken arguments at its indent, and after a call of one line four columns in.
      lead = head.length === 1 ? "    " : "";
      expr = [...head, ...body.map((line) => `${lead}${line}`)];
    }
    if (!named) return [...expr, ...tail.map((call) => `${lead}${call}`)];
    const role = child.role === undefined ? [] : [`.role(${JSON.stringify(boundRole(child.role))})`, ...(child.label === undefined ? [] : [`.text(self.${rustSnake(child.label)}.clone())`])];
    return bound(expr, [...role, ...tail]);
  }
  const calls = rustTextCalls(component, child, fill);
  if (child.name !== undefined) return bound(["div()", ...calls.map((call) => `    ${call}`)], [`.text(self.${child.text}.clone())`, ...tail]);
  return rustChain("div()", [...calls, ...tail], indent + 7);
}

/** The call that adds a nested part to its row in gpuikit: .children of the parts of a slot, else .child of its expression. */
function rustRowChildCall(component, child, indent, rowLength, ids = []) {
  if (child.kind === "slot") return [`.children(self.${rustSnake(child.children)})`];
  const expr = rustRowChild(component, child, indent + 4, rowLength, [], ids);
  if (expr.length === 1 && indent + `.child(${expr[0]})`.length <= 100) return [`.child(${expr[0]})`];
  return [".child(", ...expr.map((line, at) => `    ${line}${at === expr.length - 1 ? "," : ""}`), ")"];
}

/**
 * The component of a row: a struct with the binder, the element name, the size that the caller gives, the length parameters, the frame
 * look and its children, which a page adds through part, as a page names no trait that adds a child to an element.
 */
function rustRow(component) {
  const type = rustType(component.name);
  const look = component.look;
  const element = component.element;
  const lengths = paramsOf(component, "length").map((param) => rustSnake(param.name));
  const flags = paramsOf(component, "flag").map((param) => rustSnake(param.name));
  // The depth of a row of an indent follows its flags.
  const depths = paramsOf(component, "depth").map((param) => rustSnake(param.name));
  // A column of scroll keeps its position in the scroll handle of its scroll parameter, which its caller holds across frames.
  const scrolls = paramsOf(component, "scroll").map((param) => rustSnake(param.name));
  const hasSize = paramsOf(component, "size").length > 0;
  // The colors of the caller, which the row draws per instance, come before its look (F1987-40.01).
  const colors = rowColors(component).map((param) => rustSnake(param.name));
  // The choices that a modifier reads follow the depths.
  const choices = rowChoices(component).map((param) => rustSnake(param.name));
  // The label of a listbox is its accessible name, which the element records (F1987-6.61).
  // A row of no element name keeps no binder and no name, and Bound records nothing of it.
  const bare = element === null;
  const named = (items) => (bare ? [] : items);
  // A named row keeps its label and its item, texts of the caller in the order of the spec (F1987-6.45); a row of a label and no element
  // name keeps its label too, as a group of that name in the accessibility tree, of the id of its name.
  const label = component.parts.label;
  const bareLabel = bare && label !== undefined ? rustSnake(label) : null;
  const labelled = (items) => (bareLabel === null ? [] : items);
  const item = paramsOf(component, "item")[0]?.name;
  // A row of nested parts keeps their texts and icons, and a list of the parts of each slot of the caller but children, which its children
  // field keeps (F1987-18.00).
  const list = rowChildren(component);
  // The view box of an svg child is the asset path of the shell, which gpuikit does not read, as a button of an svg child does not.
  const boxes = eachChild(list).filter((child) => child.kind === "svg" && child.box !== undefined).map((child) => child.box);
  // An optional text into title of a named row is its tooltip (F1987-25.32).
  const strings = component.params.filter((param) => (param.kind === "text" && (param.name === label || (list !== undefined && !boxes.includes(param.name))
    || (component.element !== null && param.into?.includes("title")))) || param.kind === "item"
    || (param.kind === "icon" && list !== undefined)).map((param) => rustSnake(param.name));
  const svgs = list === undefined ? [] : paramsOf(component, "svg").map((param) => rustSnake(param.name));
  const slots = list === undefined ? [] : paramsOf(component, "children").map((param) => rustSnake(param.name)).filter((name) => name !== "children");
  const fields = [...named(["binder: Rc<Binder>", `${element}: SharedString`]), ...strings.map((name) => `${name}: SharedString`), ...svgs.map((name) => `${name}: Option<SharedString>`),
    ...(hasSize ? ["size: (Pixels, Pixels)"] : []), ...lengths.map((name) => `${name}: Pixels`), ...flags.map((name) => `${name}: bool`), ...depths.map((name) => `${name}: u32`),
    ...choices.map((name) => `${name}: SharedString`), ...scrolls.map((name) => `${name}: gpui_kit::ScrollHandle`), ...colors.map((name) => `${name}: gpui_kit::Rgba`), "look: FrameLook",
    "children: Vec<gpui_kit::AnyElement>", ...slots.map((name) => `${name}: Vec<gpui_kit::AnyElement>`),
    // GPUI keys an element of a role by its id, so a row of a label keeps a key that tells two rows of one label apart, as two boxes of
    // sections without a title are (F1987-7.39).
    ...labelled(["key: Option<SharedString>"])];
  const args = [...named(["binder: &Rc<Binder>", `${element}: impl Into<SharedString>`]), ...strings.map((name) => `${name}: impl Into<SharedString>`), ...svgs.map((name) => `${name}: Option<SharedString>`),
    ...(hasSize ? ["size: (Pixels, Pixels)"] : []), ...lengths.map((name) => `${name}: Pixels`), ...flags.map((name) => `${name}: bool`), ...depths.map((name) => `${name}: u32`),
    ...choices.map((name) => `${name}: impl Into<SharedString>`), ...scrolls.map((name) => `${name}: &gpui_kit::ScrollHandle`), ...colors.map((name) => `${name}: gpui_kit::Rgba`), "look: FrameLook"];
  const values = [...named(["binder: binder.clone()", `${element}: ${element}.into()`]), ...strings.map((name) => `${name}: ${name}.into()`), ...svgs,
    ...(hasSize ? ["size"] : []), ...lengths, ...flags, ...depths, ...choices.map((name) => `${name}: ${name}.into()`), ...scrolls.map((name) => `${name}: ${name}.clone()`), ...colors, rustLookValue(look),
    "children: Vec::new()", ...slots.map((name) => `${name}: Vec::new()`), ...labelled(["key: None"])];
  // A row of the frame reads a chrome metric from the frame look, which gives it at the frame factor, as it gives a step of the scale.
  // A row reads each chrome length through its look, so a look that a modifier scales, as a toast behind the front one of the deck, scales
  // the row; a look at the frame factor 1 reads the declared length.
  const rowLength = (value) => rustLength(value, (name) => `self.look.length(${JSON.stringify(name)})`);
  // The id of a named row: its element name, and its item after a slash when it has one.
  const rowId = item === undefined ? `ElementId::Name(self.${element}.clone())` : `ElementId::Name(format!("{}/{}", self.${element}, self.${rustSnake(item)}).into())`;
  // A row of focusWithin keeps a focus handle of the window under its element name, which holds the focus of its items.
  const focused = look.focusWithin !== undefined;
  // A row of an element name is accessible of its id, which gives the div its id; a row of no element name and a focus is no case.
  // A row that a modifier scrolls on y is stateful by an id, which the scroll of gpui needs: its element name, else its kind.
  const modified = rowModifiers(component);
  const scrolled = modified.some((each) => each.look.scroll === "y") && !focused;
  // One rule lays the columns of a row: a list of explicit tracks is a grid of the track lists of gpui-pre (rustGridTracks), and a fill
  // track, which repeats, is an AutoFillGrid in a flex row, which takes its count of columns from its width (F1987-14.18, F1987-8.10).
  const grid = look.columns !== undefined && fillTrackOf(look) === undefined;
  const calls = [...(focused ? [...(bare ? [".id(id)"] : []), ".track_focus(&focus)"] : []),
    ...(scrolled ? [bare ? `.id(${JSON.stringify(component.name)})` : `.id(${rowId})`] : []), grid ? ".grid()" : ".flex()"];
  // A layer fills its holder, which the Dialog of gpui_base places over the window and in which it keeps the focus and Escape; gpui
  // orders it by the priority of the Dialog, so it writes no z-index (F1987-8.64).
  // A cover writes no blur: gpui-pre draws no filter of an element (its scene has no blur primitive), so the gpuikit host blurs the
  // drawing of the window natively while the dialog state is open (setDialogBackground, docs/spec/host-contract.md) (F1987-8.70).
  // A cover has no Dialog: it places itself over the window and occludes what lies under it, so it takes every pointer (F1987-8.69).
  if (look.layer !== undefined) calls.push(...(look.cover === true ? [".absolute()", ".top_0()", ".left_0()", ".size_full()", ".occlude()"] : [".size_full()"]));
  if (look.direction === "column") calls.push(look.reverse === true ? ".flex_col_reverse()" : ".flex_col()");
  if (look.align === "center") calls.push(".items_center()");
  if (look.align === "start") calls.push(".items_start()");
  if (look.align === "end") calls.push(".items_end()");
  if (look.justify === "between") calls.push(".justify_between()");
  if (look.justify === "center") calls.push(".justify_center()");
  // The box of a row: a row of grow takes the room of its container from no least size or from its basis. A column of a scroll parameter
  // draws its box around the div that scrolls, so the bar of gpui_base stands over its items.
  const grown = look.basis === undefined ? [".flex_grow(1.)", ".flex_basis(gpui_kit::px(0.))", ".min_w_0()", ".min_h_0()"]
    : [".flex_1()", ".min_w_0()", `.flex_basis(${rowLength(look.basis)})`, ".min_h_0()"];
  const box = [...(look.grow === true ? grown : []),
    ...(look.fixed === true ? [".flex_none()"] : []), ...(look.span === "all" ? [".col_span_full()"] : []), ...(look.fillHeight === true ? [".h_full()"] : [])];
  if (scrolls.length === 0) calls.push(...box);
  if (look.push === "end") calls.push(".ml_auto()");
  // A row that clips holds an absolute part in its box.
  if (look.clip === true) calls.push(".relative()", ".overflow_hidden()");
  if (look.cursor === "pointer") calls.push(".cursor_pointer()");
  // A row of a group is the group of its name, whose hover shows the rows of reveal of that group inside it (F1987-34.21).
  if (look.group !== undefined) calls.push(`.group(${JSON.stringify(look.group)})`);
  if (look.wrap !== undefined) calls.push(".flex_wrap()");
  // A column of scroll scrolls its items, which takes an id of its div, its name, when it has no element name.
  if (look.scroll === true && scrolls.length === 0) {
    calls.unshift(...(bare && label === undefined ? [`.id(${JSON.stringify(component.name)})`] : [])), calls.push(".overflow_y_scroll()");
  }
  if (scrolls.length > 0) calls.unshift(`.id(${JSON.stringify(component.name)})`, ".size_full()", ".overflow_y_scroll()", `.track_scroll(&self.${scrolls[0]})`);
  // A modifier of a row draws over the look while its flag is set or its choice has its value.
  const rustAlign = { start: "items_start", center: "items_center", end: "items_end" };
  for (const each of modified.filter((one) => one.look.align !== undefined || one.look.grow !== undefined || one.look.scroll !== undefined
    || one.look.flow !== undefined)) {
    const over = [...(each.look.align === undefined ? [] : [`.${rustAlign[each.look.align]}()`]), ...(each.look.grow === true ? [".flex_1()", ".min_w_0()", ".min_h_0()"] : []),
      ...(each.look.scroll === "y" ? [".overflow_y_scroll()"] : []), ...(each.look.flow === "wrap" ? [".flex_row()", ".flex_wrap()"] : [])];
    calls.push(`.when(${each.rust}, |row| row${over.join("")})`);
  }
  if (hasSize) calls.push(".w(self.size.0)", ".h(self.size.1)");
  // A row of no size parameter takes the height of its chrome metric, as the line of a toast is toast-line-h high (F1987-7.50).
  else if (typeof look.height === "string") calls.push(`.h(${paramsOf(component, "length").some((param) => param.name === look.height) ? `self.${rustSnake(look.height)}` : rowLength(look.height)})`);
  // A height of the line of a text step and twice a space step; the padding gives it instead (F1987-7.81).
  else if (look.height !== undefined && look.height.space !== "padding") {
    calls.push(`.h(${rowLength(`line-${look.height.text}`)}${look.height.space === "u-0" ? "" : ` + ${rowLength(look.height.space)} * 2.`})`);
  }
  if (look.minHeight !== undefined) calls.push(`.min_h(${rowLength(look.minHeight)})`);
  // A dialog card is at most its chrome share vh of the window high.
  if (look.maxHeight !== undefined && windowShare(look.maxHeight)) calls.push(`.max_h(window.viewport_size().height * (d.unit(${JSON.stringify(look.maxHeight)}, "vh") / 100.))`);
  // A maxHeight of a chrome length is a length of the look, at the frame factor of a row of the frame (F1987-8.66).
  else if (look.maxHeight !== undefined) calls.push(`.max_h(${rowLength(look.maxHeight)})`);
  if (look.padX !== undefined) calls.push(`.px(${rowLength(look.padX)})`);
  // The gap of a row of an auto-fill track is the gap of its AutoFillGrid.
  if (look.gap !== undefined && fillTrackOf(look) === undefined) calls.push(...rustGapCalls(look, rowLength));
  // An overlay row is placed absolutely in its holder, from the inset of both sides, at its edge or beyond it (the whole height of the
  // holder) with the inset as its padding toward the edge; a div of no handler lets the pointer through (F1987-6.90).
  if (look.overlay !== undefined) {
    const place = overlayPlace(look.overlay);
    const inset = rowLength(look.overlay.inset);
    const other = place.edge === "top" ? "bottom" : "top";
    calls.push(".absolute()", `.left(${inset})`, `.right(${inset})`,
      ...(place.outside ? [`.${other}(gpui_kit::relative(1.))`, `.p${other[0]}(${inset})`] : [`.${place.edge}(${inset})`]), `.justify_${place.along}()`);
  }
  calls.push(...rustPlaceCalls(component));
  // gpui has no sticky position: the pane of a sticky row holds it above its scrolling body, so the row writes no call (F1987-7.16).
  calls.push(...rustStructure(look, (name) => `self.look.length(${JSON.stringify(name)})`, depths[0]), ...rustSelf(look));
  const tracks = grid ? rustGridTracks(look, rowLength) : [];
  if (grid) calls.push(".grid_template_cols(cols)", ...(look.rows === undefined ? [] : [".grid_template_rows(rows)"]));
  // A row of the height of its padding has the height that its function gives a layout (F1987-6.46).
  const padded = paddedHeight(look);
  const heightFn = `${rustSnake(component.name)}_height`;
  if (padded !== undefined) calls.push(`.h(${heightFn}(&self.look))`);
  if (look.background !== undefined) calls.push(`.bg(${rustColor(component, look.background, "p")})`);
  // A layer dims what lies under it in black at its chrome alpha.
  if (look.dim !== undefined) calls.push(`.bg(gpui_kit::black().opacity(d.number(${JSON.stringify(look.dim)})))`);
  // GPUI gives the text style of a div to the texts inside it, so the items of the row take its color.
  if (look.color !== undefined) calls.push(`.text_color(${rustColor(component, look.color, "p")})`);
  if (look.borderTop !== undefined) calls.push(`.border_t(self.${rustSnake(look.borderTop.width)})`, `.border_color(${rustColor(component, look.borderTop.color, "p")})`);
  if (look.border !== undefined) {
    // The line of each named side has the width bw of the palette of the frame look.
    BORDER_SIDES.forEach((side, at) => {
      if (look.border.sides.includes(side)) calls.push(`.${["border_t", "border_r", "border_b", "border_l"][at]}(${look.border.width === undefined ? "p.bw" : rowLength(look.border.width)})`);
    });
    calls.push(`.border_color(${rustColor(component, look.border.color, "p")})`);
    if (look.border.style === "dashed") calls.push(".border_dashed()");
  }
  // The radius of a ratio is the theme radius at the chrome ratio, rounded to the whole point.
  if (typeof look.radius === "object") calls.push(`.rounded(self.look.radius_ratio(${JSON.stringify(look.radius.ratio)}))`);
  else if (radiusShare(look) !== undefined) calls.push(`.rounded(${rowLength(look.width)} * ${Number(radiusShare(look)) / 100})`);
  else if (look.radius !== undefined) calls.push(`.rounded(${isStep(look.radius) ? `self.look.step(${JSON.stringify(look.radius)})` : rowLength(look.radius)})`);
  // A placed row stands over its parent: a corner or fill places the div itself, and a middle anchor stands in a cell over the whole
  // parent that centers it on its middle axis, as GPUI has no translation by a share of the own size (PLACE_ANCHORS).
  const { own: placing, outer } = rustPlace(look, rowLength);
  calls.push(...placing);
  // The texts of a dialog card inherit its line height.
  if (look.line !== undefined) calls.push(`.line_height(gpui_kit::relative(d.number(${JSON.stringify(look.line)})))`);
  // The declared shadow: black at its opacity, its y below the row and blurred by its blur, as the list of a select casts it.
  // A shadow of steps reads its steps from the look, at the frame factor of a row of the frame (F1987-8.65).
  if (typeof look.shadow === "object") {
    calls.push(".shadow(vec![gpui_kit::BoxShadow {", `    color: gpui_kit::black().opacity(d.number(${JSON.stringify(look.shadow.opacity)})),`,
      `    offset: gpui_kit::point(gpui_kit::px(0.), ${rowLength(look.shadow.y)}),`,
      `    blur_radius: ${rowLength(look.shadow.blur)},`, "    spread_radius: gpui_kit::px(0.),", "    inset: false,", "}])");
  } else if (look.shadow !== undefined) {
    calls.push(".shadow(vec![gpui_kit::BoxShadow {", `    color: gpui_kit::black().opacity(d.number(${JSON.stringify(`${look.shadow}-opacity`)})),`,
      `    offset: gpui_kit::point(gpui_kit::px(0.), self.look.length(${JSON.stringify(`${look.shadow}-y`)})),`,
      `    blur_radius: self.look.length(${JSON.stringify(`${look.shadow}-blur`)}),`, "    spread_radius: gpui_kit::px(0.),", "    inset: false,", "}])");
  }
  // The colors of a modifier draw over the background and the border of the look, so they follow them; the formatter keeps the arguments
  // of when on its line while they fit in 60 columns, and else gives the closure a block (F1987-6.98).
  for (const each of modified) {
    const over = [...(each.look.background === undefined ? [] : [`.bg(${rustColor(component, each.look.background, "p")})`]),
      ...(each.look.border === undefined ? [] : [`.border_color(${rustColor(component, each.look.border, "p")})`]), ...(each.look.dashed === true ? [".border_dashed()"] : []),
      ...(each.look.sides === undefined ? [] : BORDER_SIDES.map((side, at) => `.${["border_t", "border_r", "border_b", "border_l"][at]}(${each.look.sides.includes(side) ? "p.bw" : "gpui_kit::px(0.)"})`)),
      ...(each.look.opacity === undefined ? [] : [`.opacity(d.number(${JSON.stringify(each.look.opacity)}))`]),
      ...(each.look.strike === undefined ? [] : [".line_through()", `.text_decoration_color(${rustColor(component, each.look.strike, "p")})`]),
      ...(each.look.padEnd === undefined ? [] : [`.pr(${rowLength(each.look.padEnd)})`])];
    if (over.length === 0) continue;
    const args = `${each.rust}, |row| row${over.join("")}`;
    if (args.length <= 60) calls.push(`.when(${args})`);
    else calls.push(`.when(${each.rust}, |row| {`, ...rustRowBlock(over), "})");
  }
  // A state of a flag draws its background and its line of bw on the row while its flag is set; the formatter keeps the arguments of when
  // on its line while they fit in 60 columns, and else gives the closure a block.
  for (const state of flagStates(component).filter((each) => Object.keys(each.look).length > 0)) {
    const framing = [...(state.look.opacity === undefined ? [] : [`.opacity(${rustOpacity(state.look.opacity)})`]),
      ...(state.look.background === undefined ? [] : [`.bg(${rustColor(component, state.look.background, "p")})`]),
      ...(state.look.border === undefined ? [] : [".border(p.bw)", `.border_color(${rustColor(component, state.look.border, "p")})`])];
    const flag = `self.${rustSnake(flagOf(component, state.state).name)}`;
    const args = `${flag}, |row| row${framing.join("")}`;
    if (args.length <= 60) calls.push(`.when(${args})`);
    else calls.push(`.when(${flag}, |row| {`, `    row${framing.join("")}`, "})");
  }
  // The hover of a framed row draws its border while the row is not disabled, before the focus of a field, which draws over it (F1987-7.84).
  const hoverState = component.states.find((state) => state.state === "hover");
  // A hover of a background is a hover style of the div, which draws while no modifier of a background is set (F1987-34.21).
  if (hoverState?.look.background !== undefined) {
    const filled = modified.filter((each) => each.look.background !== undefined).map((each) => `!(${each.rust})`);
    const fill = `row.hover(move |style| style.bg(${rustColor(component, hoverState.look.background, "p")}))`;
    calls.push(filled.length === 0 ? `.${fill.slice(4)}` : `.when(${filled.join(" && ")}, |row| {`, ...(filled.length === 0 ? [] : [`    ${fill}`, "})"]));
  }
  const rowHover = hoverState?.look.background !== undefined ? undefined : hoverState;
  const hoverOff = flagStates(component).some((state) => state.state === "disabled") ? flagOf(component, "disabled").name : undefined;
  if (rowHover !== undefined) {
    // The formatter breaks the arguments of a mixed color, as the call is wider than a line of the closure.
    const color = rustColor(component, rowHover.look.border, "p");
    const call = color.match(/^([\w:.]+)\((.*)\)$/);
    const border = `row.border_color(${color})`;
    calls.push(".on_hover(on_hover)", ...(`.when(hover, |row| ${border})`.length <= 64 ? [`.when(hover, |row| ${border})`]
      : border.length + 16 <= 100 || call === null ? [".when(hover, |row| {", `    ${border}`, "})"]
        : [".when(hover, |row| {", `    row.border_color(${call[1]}(`, ...call[2].split(/, (?![^(]*\))/).map((arg) => `        ${arg},`), "    ))", "})"]));
  }
  // A flag modifier bounds the row while its flag is set: its width and its height, at most the window less a margin (F1987-8.67).
  for (const modifier of (component.modifiers ?? []).filter((each) => ROW_BOUND_KEYS.some((key) => each.look[key] !== undefined))) {
    const { maxWidth, maxHeight } = modifier.look;
    const bound = typeof maxHeight === "object" ? maxHeight : { length: maxHeight };
    const width = maxWidth === undefined ? "" : `.max_w(${rowLength(maxWidth)})`;
    const lines = maxHeight === undefined ? [`    row${width}`]
      : bound.margin === undefined ? [`    row${width}.max_h(${rowLength(bound.length)})`]
        : [`    row${width}.max_h(`, `        ${rowLength(bound.length).replace(/\.length\(/, "\n            .length(")}`,
          `            .min(window.viewport_size().height - ${rowLength(bound.margin)}),`, "    )"];
    calls.push(`.when(self.${rustSnake(modifier.modifier)}, |row| {`, ...lines.flatMap((line) => line.split("\n")), "})");
  }
  // The row draws the focus of a part while an item holds the focus, and not while it holds it itself, as a press on the row gives the
  // focus to the row in gpuikit and to no element on the page.
  // The formatter puts the closure body on its own line, as the call is wider than a chain item may be.
  if (look.focusWithin === "field") {
    calls.push(".when(within, |row| {", `    row.border_color(${rustColor(component, FOCUS.edge, "p")})`,
      // The formatter breaks the arguments of the ring, as the call is wider than a line of the closure.
      "        .shadow(crate::components::edge_ring(", `            ${rustColor(component, FOCUS.ring, "p")},`, `            self.look.length(${JSON.stringify(FOCUS.width)}),`, "        ))", "})");
  } else if (focused) calls.push(".when(within, |row| {", "    row.shadow(crate::components::part_focus(&self.look))", "})");
  // A row of reveal is at no opacity until a flag of it or the hover of its group shows it (F1987-6.67).
  if (look.reveal !== undefined) {
    // rustfmt breaks a chain wider than 60 characters, the hover on its own line.
    // A row that leaves takes no place, display none, until the hover of its group shows it as a flex row (F1987-25.12).
    const leave = look.reveal.leave === true;
    const hover = look.reveal.hover === undefined ? "" : `.group_hover(${JSON.stringify(look.reveal.hover)}, |style| style.${leave ? "flex()" : "opacity(1.)"})`;
    const rest = leave ? "row.hidden()" : "row.opacity(0.)";
    const shown = `${rest}${hover}`.length <= 60 ? [`    ${rest}${hover}`] : [`    ${rest}`, `        ${hover}`];
    calls.push(`.when(!(${look.reveal.flags.map((flag) => `self.${rustSnake(flag)}`).join(" || ")}), |row| {`, ...shown, "})");
  }
  // Below each breakpoint the row stacks its items or changes its gap; a canvas over the row measures its width and keeps, in a state of
  // the window keyed by its element name, how many breakpoints the width is below. It stores and notifies only when that count changes,
  // so a crossing renders the view again on the event and a width on the same side renders nothing; the first frame counts none, so a
  // row draws wide until it has a width (F1987-6.88, F1987-6.89).
  const breakpoints = look.breakpoints ?? [];
  breakpoints.forEach((breakpoint, at) => {
    const over = [...(breakpoint.look.direction === "column" ? [".flex_col()"] : []), ...(breakpoint.look.gap === undefined ? [] : [`.gap(${rowLength(breakpoint.look.gap)})`])];
    calls.push(`.when(below > ${at}, |row| row${over.join("")})`);
  });
  if (breakpoints.length > 0) {
    calls.push(".relative()", ".child(", "    gpui_kit::canvas(", "        move |bounds, _, cx| {", "            let width = bounds.size.width;",
      "            let next = steps", "                .iter()", "                .filter(|step| width > gpui_kit::px(0.) && width < **step)", "                .count();",
      "            measured.update(cx, |below, cx| {", "                if *below != next {", "                    *below = next;", "                    cx.notify();", "                }",
      "            });", "        },", "        |_, _, _, _| {},", "    )", "    .absolute()", "    .size_full(),", ")");
  }
  // The optional title of a named row is its tooltip while it is given (F1987-25.32).
  const rowTip = component.element === null ? undefined : intoOf(component, "title");
  if (rowTip !== undefined) {
    calls.push(`.when(!self.${rustSnake(rowTip.name)}.is_empty(), |row| {`, `    row.tipped(self.${rustSnake(rowTip.name)}.clone(), self.look.look())`, "})");
  }
  // gpuikit lays a grid of one auto-fill track with AutoFillGrid, which takes its count of columns from its width.
  const fill = fillTrackOf(look);
  // A grid or a row of lines between its items that holds nested parts gathers them and the parts of its caller in a list of items, which
  // the grid or the cells take in the order of the spec (F1987-18.04).
  const gathered = list !== undefined && (look.between !== undefined || look.columns !== undefined || look.wrap?.basis !== undefined);
  // The ids of the nested rows of a role, which the render binds first (F1987-18.04).
  const ids = [];
  const source = gathered ? "items" : "self.children";
  const prelude = !gathered ? [] : ["        let mut items: Vec<gpui_kit::AnyElement> = Vec::new();", ...list.flatMap((child) => {
    if (child.kind === "slot") return [`        items.extend(self.${rustSnake(child.children)});`];
    const expr = rustRowChild(component, child, 19, rowLength, [".into_any_element()"], ids);
    if (expr.length === 1 && `        items.push(${expr[0]});`.length <= 100) return [`        items.push(${expr[0]});`];
    return ["        items.push(", ...expr.map((line, at) => `            ${line}${at === expr.length - 1 ? "," : ""}`), "        );"];
  })];
  // Each item of a row that wraps at a basis is a div that starts at the basis and grows into the rest of its line (F1987-7.15).
  if (look.wrap?.basis !== undefined) {
    calls.push(`.children(${source}.into_iter().map(|child| {`, "    div()", "        .flex_basis(basis)", "        .flex_grow(1.)", "        .flex_shrink(1.)",
      "        .min_w_0()", "        .child(child)", "}));");
  } else if (fill !== undefined) {
    const args = [source, rowLength(fill), look.gap === undefined ? "px(0.)" : rowLength(look.gap)];
    const one = `.child(crate::components::AutoFillGrid::new(${args.join(", ")}));`;
    calls.push(...(`            ${one}`.length <= 100 ? [one] : [".child(crate::components::AutoFillGrid::new(", ...args.map((arg) => `    ${arg},`), "));"]));
  } else if (look.between !== undefined) {
    // gpuikit draws the line between two items on the top of a cell around each item after the first, a column that stretches its item.
    calls.push(`.children(${source}.into_iter().enumerate().map(|(at, child)| {`, "    div()", "        .flex()", "        .flex_col()",
      `        .when(at > 0, |cell| cell.border_t(p.bw).border_color(${rustColor(component, look.between, "p")}))`, "        .child(child)", "}));");
  } else if (list !== undefined && look.columns === undefined) {
    // A row of nested parts adds each in the order of the spec; the slot of the caller adds its parts (F1987-18.00).
    calls.push(...list.flatMap((child) => rustRowChildCall(component, child, 12, rowLength, ids)));
    calls.push(`${calls.pop()};`);
  } else {
    // A row of a branch draws its line before its items, placed in the row (F1987-25.21).
    if (look.branch !== undefined) {
      calls.push(".relative()", `.child(div().absolute().left(${rowLength(look.branch.x)}).top(-self.look.palette.bw).bottom(gpui_kit::relative(0.5)).w(${rowLength(look.branch.width)}).border_l(self.look.palette.bw).border_b(self.look.palette.bw).border_color(${rustColor(component, look.branch.color, "p")}).rounded_bl(${rowLength(look.branch.radius)}))`);
    }
    calls.push(`.children(${source});`);
  }
  // A row of no element name returns its div, so its chain ends without the statement end.
  if (bare && bareLabel === null) calls.push(calls.pop().replace(/;$/, ""));
  const doc = bare ? `${type} is ${component.summary}: a row of no element name. Its children are its items.`
    : `${type} is ${component.summary}: a row${hasSize ? " of its size" : ""}${look.background === undefined ? "" : ` in ${colorWords(look.background)}`}${look.borderTop === undefined ? "" : ` whose top line has the width ${rustSnake(look.borderTop.width)}`}, recorded as the element of its name${item === undefined ? "" : " keyed by its item"} with the role ${component.role}${label === undefined ? "" : ` and the label ${label}`}. Its children are its items.`;
  // The lines of a bare row whose chain is short but for the AutoFillGrid that ends it on lines of its own, as rustfmt writes them.
  const fillAt = calls.indexOf(".child(crate::components::AutoFillGrid::new(");
  const overflowHead = `div()${calls.slice(0, fillAt).join("")}.child(crate::components::AutoFillGrid::new(`;
  const overflowLast = bare && fillAt >= 0 && overflowHead.length <= 60 && calls.slice(0, fillAt).every((call) => !call.includes("\n"))
    ? [`        ${overflowHead}`, ...calls.slice(fillAt + 1, -1).map((call) => `        ${call}`), `        ${calls.at(-1)}`] : null;
  // The render of the row; a row whose render reads nothing of its look keeps no look, as rustc warns of a field that is never read,
  // and its new takes the look of the callers by the name _look, so every row is made alike and each caller passes its look
  // (F1987-8.64). The basis of a row that wraps at a basis reads the look in the render too (F1987-7.15).
  const render = [
      `impl RenderOnce for ${type} {`,
      focused || breakpoints.length > 0 || rowHover !== undefined ? "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {"
        // A dialog card reads the height of the window (F1987-8.66).
        : (look.maxHeight !== undefined && windowShare(look.maxHeight)) || (component.modifiers ?? []).some((modifier) => modifier.look.maxHeight?.margin !== undefined)
          ? "    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {"
          : "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
      // The formatter breaks an array onto one line for each element when it is wider than 60 columns.
      ...(breakpoints.length > 0 ? [...rustSteps(breakpoints.map((breakpoint) => `self.look.step(${JSON.stringify(breakpoint.below)})`)),
        "        let measured = window.use_keyed_state(", `            ElementId::Name(format!("{}.below", self.${element}).into()),`, "            cx,",
        "            |_, _| 0,", "        );", "        let below = *measured.read(cx);"] : []),
      // A block names a helper of the crate by its path, as it names gpui_kit::AnyElement, so a family file needs no import of it.
      ...(focused ? [`        let id = ${rowId};`, "        let focus = crate::components::part_focus_handle(id.clone(), false, window, cx);",
        "        let within = focus.contains_focused(window, cx) && !focus.is_focused(window);"] : []),
      // The row keeps whether the pointer is over it under its element name and its item.
      ...(rowHover === undefined ? [] : ["        let (hovered, on_hover) = crate::components::hovered(",
        `            ElementId::Name(format!("${item === undefined ? "{}" : "{}/{}"}/hover", self.${element}${item === undefined ? "" : `, self.${rustSnake(item)}`}).into()),`,
        "            window,", "            cx,", "        );", hoverOff === undefined ? "        let hover = hovered;" : `        let hover = hovered && !self.${rustSnake(hoverOff)};`]),
      // The row binds the declarations and the palette only when a call reads them, as clippy refuses an unused variable.
      ...([...calls, ...outer, ...tracks, ...prelude].some((call) => /\bd\./.test(call)) ? ["        let d = declarations();"] : []),
      ...([...calls, ...prelude].some((call) => /\bp\./.test(call)) ? ["        let p = self.look.palette;"] : []),
      ...(look.wrap?.basis === undefined ? [] : [`        let basis = ${rowLength(look.wrap.basis)};`]),
      ...tracks,
      ...ids,
      ...prelude,
      // A row of no element name is its div, which the render returns as it is; a row of a label is that div as a group of its name.
      ...rustLayer(look, rustOuter(outer, bareLabel !== null ? ["        // default: a row without its own key is keyed by its label, unique in its group.",
        `        let id = ElementId::Name(self.key.unwrap_or_else(|| self.${bareLabel}.clone()));`,
        ...rustAccessibleLines(component, "row", `self.${bareLabel}.clone()`, calls.map((call) => `            ${call}`))
          .map((line, at) => (at === 0 ? line.replace("let row = ", "") : line)).map((line, at, all) => (at === all.length - 1 ? line.replace(/;$/, "") : line))]
        : bare && scrolls.length > 0 ? ["        div()", "            .relative()", ...box.map((call) => `            ${call}`), "            .child(", "                div()",
          ...calls.map((call, at) => `                    ${at === calls.length - 1 ? `${call},` : call}`), "            )",
          `            .child(gpui_kit::base::Scrollbar::vertical(&self.${scrolls[0]}))`]
        : bare ? (`div()${calls.join("")}`.length <= 60 && calls.every((call) => !call.includes("\n")) ? [`        div()${calls.join("")}`]
          // rustfmt keeps a short chain on the line of its last call when only that call breaks, as the AutoFillGrid of a bare row.
          : overflowLast !== null ? overflowLast
          : ["        div()", ...calls.map((call) => `            ${call}`)])
        : [...(focused ? [] : [`        let id = ${rowId};`]),
          ...rustAccessibleLines(component, "row", `self.${label === undefined ? element : rustSnake(label)}.clone()`, calls.map((call) => `            ${call}`)),
          ...rustBoundRow(component, element, label)])),
  ];
  const keepsLook = render.some((line) => line.includes("self.look")) || padded !== undefined;
  const kept = (list) => (keepsLook ? list : list.filter((entry) => !entry.startsWith("look:") && entry !== rustLookValue(look)));
  const lookArgs = keepsLook ? args : args.map((arg) => (arg === "look: FrameLook" ? "_look: FrameLook" : arg));
  return [
    ...rustDoc("", doc),
    // A row of no argument is its default too, as clippy asks of a new that takes nothing.
    lookArgs.length === 0 ? "#[derive(Default, IntoElement)]" : "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...kept(fields).map((field) => `    ${field},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustLayerConst(look),
    bare ? `    /// new returns ${component.summary}.` : `    /// new returns ${component.summary} of the element name ${element}.`,
    ...rustSignature(lookArgs),
    "        Self {",
    ...kept(values).map((value) => `            ${value},`),
    "        }",
    "    }",
    "",
    "    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a",
    "    /// child to an element.",
    "    pub fn part(mut self, part: impl IntoElement) -> Self {",
    "        self.children.push(part.into_any_element());",
    "        self",
    "    }",
    ...slots.flatMap((slot) => ["", `    /// ${slot} adds part as the next part of the ${slot} of the row.`, `    pub fn ${slot}(mut self, part: impl IntoElement) -> Self {`,
      `        self.${slot}.push(part.into_any_element());`, "        self", "    }"]),
    ...labelled(["", `    /// keyed keys the row by key in place of its ${bareLabel}, so two rows of one ${bareLabel} are two elements.`,
      "    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {", "        self.key = Some(key.into());", "        self", "    }"]),
    "}",
    "",
    `impl ParentElement for ${type} {`,
    "    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {",
    "        self.children.extend(elements);",
    "    }",
    "}",
    "",
    ...render,
    "    }",
    "}",
    // The height of a row of the height of its padding at the look of the row: the look of the frame, or that look at the frame factor 1.
    ...(padded === undefined ? [] : ["",
      ...rustDoc("", `${heightFn} is the height of ${component.summary}: ${look.height.metric !== undefined ? `the chrome height ${look.height.metric}` : look.height.line === undefined ? `the line of the text step ${look.height.text}` : `the line ${look.height.line}`}${look.height.border === undefined ? "" : ` and the line ${look.height.border}`} between the top and the bottom side of its padding, which a layout reads.`),
      `pub fn ${heightFn}(look: &FrameLook) -> Pixels {`,
      ...(look.frame === true ? [] : ["    let look = look.unframed();"]),
      `    ${padded.map((term) => (typeof term === "string" ? (term === "bw" ? "look.palette.bw" : isStep(term) ? `look.step(${JSON.stringify(term)})` : `look.length(${JSON.stringify(term)})`) : `look.line_up(look.text(${JSON.stringify(term.scale)}), ${JSON.stringify(term.line)})`)).join(" + ")}`,
      "}"]),
  ].join("\n") + rustBars(component);
}

/** A call of head on args in the form of rustfmt at indent: on one line while its arguments take at most 60 columns and the line fits. */
function rustCall(head, args, indent, end, broken = false) {
  const pad = " ".repeat(indent);
  const line = `${head}(${args.join(", ")})`;
  if (!broken && args.join(", ").length <= 60 && indent + line.length + end.length <= 100) return [`${pad}${line}${end}`];
  return [`${pad}${head}(`, ...args.map((arg) => `${pad}    ${arg},`), `${pad})${end}`];
}

/**
 * The lines that bind the track lists of a grid row in gpuikit, cols and rows, which the row gives to grid_template_cols and
 * grid_template_rows of gpui-pre (fork min-0-max/gpui-pre, integrate: GridTrack, TrackSize, TrackSizing of style.rs) (F1987-14.18). Each
 * track is sized as the page sizes it: fr is minmax(0, 1fr), {shrink: m} minmax(0, m), auto auto, and a metric or a width of the scale
 * its length; so the grid shares a short room as the page and mygo do. A fill track repeats and is drawn by AutoFillGrid, never here
 * (rustRow). A track that takes a value is bound to a name first, so each line keeps the form of rustfmt.
 */
function rustGridTracks(look, length) {
  const size = (value) => `gpui_kit::TrackSize::Length(${length(value)}.into())`;
  const all = [...look.columns, ...(look.rows ?? [])];
  const lines = [];
  if (all.some((value) => value === "fr" || isShrinkTrack(value))) lines.push("        let zero = gpui_kit::TrackSize::Length(gpui_kit::px(0.).into());");
  const track = (value, indent, end, broken) => (isShrinkTrack(value) ? rustCall("gpui_kit::GridTrack::minmax", ["zero", size(value.shrink)], indent, end, broken)
    : value === "fr" ? rustCall("gpui_kit::GridTrack::minmax", ["zero", "gpui_kit::TrackSize::Fr(1.)"], indent, end, broken)
    : value === "auto" ? [`${" ".repeat(indent)}gpui_kit::GridTrack::auto()${end}`]
    : rustCall("gpui_kit::GridTrack::length", [length(value)], indent, end, broken));
  // rustfmt keeps an array on one line while its items take at most 60 columns and the line fits, and else gives each item its lines.
  const list = (name, values) => {
    const items = values.map((value) => track(value, 0, ""));
    const flat = items.every((item) => item.length === 1) ? items.map(([item]) => item).join(", ") : null;
    if (flat !== null && flat.length <= 60 && `        let ${name} = [${flat}];`.length <= 100) return [`        let ${name} = [${flat}];`];
    // rustfmt lays the lines of the one item of a list that does not fit from the bracket, as it does the last argument of a call.
    if (values.length === 1 && track(values[0], 8, "", true).length > 1) {
      const lines = track(values[0], 8, "", true);
      return [`        let ${name} = [${lines[0].trim()}`, ...lines.slice(1, -1), `${lines.at(-1)}];`];
    }
    return [`        let ${name} = [`, ...values.flatMap((value) => track(value, 12, ",")), "        ];"];
  };
  return [...lines, ...list("cols", look.columns), ...(look.rows === undefined ? [] : list("rows", look.rows))];
}

/**
 * The calls of a placed row in gpuikit (PLACE_ANCHORS): own goes on the div of the row, and outer on a cell over the whole parent that
 * holds a row of a middle anchor, as GPUI places by insets and does not translate by a share of the own size.
 */
function rustPlace(look, length) {
  const place = look.place;
  if (place === undefined) return { own: [], outer: [] };
  const sides = anchorSides(place.anchor);
  const zero = (value) => value === undefined || value === "u-0";
  const inset = (side, value) => (zero(value) ? `.${side}_0()` : `.${side}(${length(value)})`);
  if (place.anchor === "fill") {
    if (zero(place.x) && zero(place.y)) return { own: [".absolute()", ".inset_0()"], outer: [] };
    return { own: [".absolute()", inset("top", place.y), inset("right", place.x), inset("bottom", place.y), inset("left", place.x)], outer: [] };
  }
  if (sides.x !== null && sides.y !== null) return { own: [".absolute()", inset(sides.y, place.y), inset(sides.x, place.x)], outer: [] };
  // The cell lays the row in a flex row: its main axis is x, its cross axis y, and the padding of the cell is the offset of the side.
  const axis = (side, start, end) => (side === null ? "center" : side === start ? "start" : "end");
  const pad = { top: "pt", bottom: "pb", left: "pl", right: "pr" };
  const outer = [".absolute()", ".inset_0()", ".flex()", `.justify_${axis(sides.x, "left", "right")}()`, `.items_${axis(sides.y, "top", "bottom")}()`];
  if (sides.y !== null && !zero(place.y)) outer.push(`.${pad[sides.y]}(${length(place.y)})`);
  if (sides.x !== null && !zero(place.x)) outer.push(`.${pad[sides.x]}(${length(place.x)})`);
  return { own: [], outer };
}

/**
 * The lines of the render of a row whose value, the expression after its last statement, is bound to name by a let, as the formatter
 * writes it: the first line of the value after the let, its further lines as they are, and the statement end on its last line.
 */
function rustBind(name, lines) {
  const last = lines.findLastIndex((line) => line.endsWith(";"));
  const value = lines.slice(last + 1);
  // The formatter joins a chain of at most 60 columns on the line of the let while the line fits in 100.
  const joined = value.map((line) => line.trim()).join("");
  if (value.slice(1).every((line) => /^ {12}\./.test(line)) && joined.length <= 60 && `        let ${name} = ${joined};`.length <= 100) {
    return [...lines.slice(0, last + 1), `        let ${name} = ${joined};`];
  }
  return [...lines.slice(0, last + 1), `        let ${name} = ${value[0].trim()}`, ...value.slice(1)].map((line, at, all) => (at === all.length - 1 ? `${line};` : line));
}

/**
 * The lines of the render of a row whose value stands in a div of the calls outer: the value is bound to placed, which the div holds as
 * its child, so the formatter keeps each chain as it is. No outer call leaves the lines as they are.
 */
function rustOuter(outer, lines) {
  if (outer.length === 0) return lines;
  const calls = [...outer, ".child(placed)"];
  // The formatter keeps a chain of 60 columns on one line, and else puts each call on a line of its own.
  const chain = calls.join("").length <= 60 ? [`        div()${calls.join("")}`] : ["        div()", ...calls.map((call) => `            ${call}`)];
  return [...rustBind("placed", lines), ...chain];
}

/**
 * The lines of the constant LEVEL of a part of a level of LAYERS: GPUI paints the children of a div in their order, so the holder adds
 * the siblings in the order of their LEVEL, as the page and mygo order them by their z-index inside the parent (F1987-14.10).
 */
function rustLayerConst(look) {
  if (look.level === undefined) return [];
  return ["    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.",
    `    pub const LEVEL: u8 = ${LAYERS[look.level]};`, ""];
}

/**
 * The lines of the render of a row of a layer above base, whose value is bound to layered and stands in a deferred element of the
 * priority of its level (LAYERS).
 */
function rustLayer(look, lines) {
  const level = look.level === undefined ? 0 : LAYERS[look.level];
  // A level inside the parent stays in the parent, under its clip, as mygo keeps a ZIndex among the siblings inside their parent; only a
  // level over the window floats (F1987-14.10).
  if (level < LAYERS.drop) return lines;
  return [...rustBind("layered", lines), `        gpui_kit::deferred(layered).with_priority(${level})`];
}

/**
 * The component of a dot in gpuikit: a struct that keeps the value of its tone and the frame look, and renders a div of its diameter,
 * rounded in full, that a match on the tone fills, or its token or color parameter (F1987-6.8).
 */
function rustDot(component) {
  const type = rustType(component.name);
  const tone = toneOf(component);
  // A ring is a border of bw in its token over a transparent fill; a gpuikit box counts its border in its size, so the ring takes no room,
  // as the inset shadow of the page (F1987-6.82).
  const ring = ringed(tone);
  const none = "crate::components::transparent()";
  const paint = (token) => (isRing(token) ? `(${none}, ${rustColor(component, token.ring)})` : `(${rustColor(component, fillOf(token))}, ${none})`);
  const edge = ring ? ["            .border(self.look.palette.bw)", "            .border_color(ring)"] : [];
  const { label, item } = component.parts;
  // A dot of an element keeps the binder, its element name and its label, in the order of the spec; Bound tells the elements of one name
  // apart by their order and takes no item, so the struct keeps none.
  const text = (name) => [name, "SharedString", "impl Into<SharedString>", `${name}: ${name}.into()`];
  const fields = [...(component.element === null ? [] : [["binder", "Rc<Binder>", "&Rc<Binder>", "binder: binder.clone()"]]),
    ...component.params.filter((param) => param.name !== item).map((param) => (param.kind === "color" ? [param.name, "Rgba", "Rgba", param.name] : text(param.name))),
    ["look", "FrameLook", "FrameLook", rustLookValue(component.look)]];
  const values = fields.map(([, , , value]) => value);
  // rustfmt keeps a struct literal of at most 18 columns on one line.
  const literal = `Self { ${values.join(", ")} }`;
  const body = literal.length <= 18 ? [`        ${literal}`] : ["        Self {", ...values.map((value) => `            ${value},`), "        }"];
  const exposed = component.element === null ? "" : ", recorded as the element of its name with the role img and its label";
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}${toneWords(component)}${exposed}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map(([name, kind]) => `    ${name}: ${kind},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(fields.map(([name, , arg]) => `${name}: ${arg}`)),
    ...body,
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
  ];
  if (tone === undefined) lines.push(`        let fill = ${rustColor(component, component.look.fill)};`);
  else if (ring) {
    lines.push(`        let (fill, ring) = match self.${tone.name}.as_ref() {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`            ${JSON.stringify(value)} => ${paint(token)},`);
    lines.push(`            _ => ${paint(tone.default)},`, "        };");
  } else {
    lines.push(`        let fill = match self.${tone.name}.as_ref() {`);
    for (const [value, token] of Object.entries(tone.tones)) lines.push(`            ${JSON.stringify(value)} => ${rustColor(component, fillOf(token))},`);
    lines.push(`            _ => ${rustColor(component, fillOf(tone.default))},`, "        };");
  }
  lines.push(`        let diameter = ${rustLength(component.look.diameter, (name) => `self.look.length(${JSON.stringify(name)})`)};`);
  // rustfmt keeps the chain of a dot without a ring on one line and breaks the longer chain of a ring into a call a line.
  if (component.element === null && !ring) lines.push("        div().flex_none().size(diameter).rounded_full().bg(fill)");
  else if (component.element === null) {
    lines.push("        div()", "            .flex_none()", "            .size(diameter)", "            .rounded_full()", "            .bg(fill)", ...edge);
  }
  else {
    // The label is also the tooltip of the dot, as the title of the page; a tooltip needs an element id.
    lines.push(`        let id = ElementId::Name(self.${component.element}.clone());`,
      ...rustAccessibleLines(component, "dot", `self.${label}.clone()`, ["            .flex_none()", "            .size(diameter)", "            .rounded_full()",
        "            .bg(fill)", ...edge, `            .tipped(self.${label}.clone(), self.look.look());`]),
      `        Bound::new(self.binder, self.${component.element}, dot)`, '            .role("img")', `            .text(self.${label})`);
  }
  lines.push("    }", "}");
  return lines.join("\n");
}

/**
 * The component of an image in gpuikit (F1987-8.62): a struct of the binder, its name, its label, the image of GPUI that it shows and the
 * look, which renders an img at most as wide as its container, with its edge and its corner, bound to its name with the role img.
 */
function rustImage(component) {
  const type = rustType(component.name);
  const { source, label } = component.parts;
  const element = component.element;
  const { border, radius } = component.look;
  return [
    ...rustDoc("", `${type} is ${component.summary}. It is the element of its ${element} with the role img, and ${label} is its name.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    binder: Rc<Binder>,",
    `    ${element}: SharedString,`,
    `    ${label}: SharedString,`,
    `    ${source}: Arc<Image>,`,
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    "    pub fn new(",
    "        binder: &Rc<Binder>,",
    `        ${element}: impl Into<SharedString>,`,
    `        ${label}: impl Into<SharedString>,`,
    `        ${source}: Arc<Image>,`,
    "        look: FrameLook,",
    "    ) -> Self {",
    "        Self {",
    "            binder: binder.clone(),",
    `            ${element}: ${element}.into(),`,
    `            ${label}: ${label}.into(),`,
    `            ${source},`,
    "            look: look.unframed(),",
    "        }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    // GPUI reads the accessibility tree from a div of an id, so a div of the role img holds the picture (rustAccessibleLines).
    `        let id = ElementId::Name(self.${element}.clone());`,
    `        let image = crate::components::accessible(div().id(id), "img", self.${label}.clone())`,
    "            .max_w_full()",
    "            .child(",
    `                img(ImageSource::Image(self.${source}))`,
    "                    .max_w_full()",
    "                    .border(self.look.palette.bw)",
    `                    .border_color(${rustColor(component, border)})`,
    `                    .rounded(${rustLength(radius, () => null)}),`,
    "            );",
    `        Bound::new(self.binder, self.${element}, image)`,
    '            .role("img")',
    `            .text(self.${label})`,
    "    }",
    "}",
  ].join("\n");
}

/**
 * The component of a rule in gpuikit (F1987-7.01): a struct of the frame look that renders a div one point wide at the factor of its look
 * and as high as its length, with its inset on both sides, that does not shrink, in its fill.
 */
function rustRule(component) {
  const type = rustType(component.name);
  const { length, inset, fill } = component.look;
  const metric = (name) => `self.look.length(${JSON.stringify(name)})`;
  return [
    ...rustDoc("", `${type} is ${component.summary}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    "    pub fn new(look: FrameLook) -> Self {",
    `        Self { ${component.look.frame === true ? "look" : "look: look.unframed()"} }`,
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        div()",
    "            .flex_none()",
    "            .w(px(self.look.frame))",
    `            .h(${rustLength(length, metric)})`,
    `            .mx(${rustLength(inset, metric)})`,
    `            .bg(${rustColor(component, fill)})`,
    "    }",
    "}",
  ].join("\n");
}

/** The component of a space: a unit struct that renders a div that grows. */
/**
 * The component of an icon part in gpuikit (F1987-7.87): a struct that keeps the frame look and renders the Icon of the declared icon of
 * its look at its named stroke, of its size, in its color, in a box that keeps its size in a row.
 */
function rustIconPart(component) {
  const type = rustType(component.name);
  const { icon, stroke, size, color } = component.look;
  // A chrome metric is the length of the declaration, as the chevron of a select is.
  const length = rustLength(size, (name) => `declarations().length(${JSON.stringify(name)})`);
  const choice = component.parts.icon;
  if (choice !== undefined) {
    // The table of the spec chooses the icon of the value, and each modifier of the choice colors it (F1987-12.18).
    const values = Object.entries(component.parts.icons);
    const field = rustSnake(choice);
    const turn = component.parts.turn;
    // A turn takes the reduced motion of the application and the id of its animation, which tells the turns of two marks apart.
    const args = ["look: FrameLook", `${field}: impl Into<SharedString>`, ...(turn === undefined ? [] : ["reduce_motion: bool", "id: impl Into<SharedString>"])];
    const head = `    pub fn new(${args.join(", ")}) -> Self {`;
    return [
      ...rustDoc("", `${type} is ${component.summary}: the icon of ${choice} of the table of the spec`
        + (turn === undefined ? "." : `, which turns once in each ${turn.period} while ${choice} is ${turn.value} and the motion is not reduced.`)),
      "#[derive(IntoElement)]",
      `pub struct ${type} {`,
      "    look: FrameLook,",
      `    ${field}: SharedString,`,
      ...(turn === undefined ? [] : ["    reduce_motion: bool,", "    id: SharedString,"]),
      "}",
      "",
      `impl ${type} {`,
      ...(head.length <= 100 ? [head] : ["    pub fn new(", ...args.map((arg) => `        ${arg},`), "    ) -> Self {"]),
      "        Self {",
      "            look,",
      `            ${field}: ${field}.into(),`,
      ...(turn === undefined ? [] : ["            reduce_motion,", "            id: id.into(),"]),
      "        }",
      "    }",
      "}",
      "",
      `impl RenderOnce for ${type} {`,
      "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
      `        let size = ${length};`,
      `        let icon = match &*self.${field} {`,
      ...values.slice(1).map(([value, name]) => `            ${JSON.stringify(value)} => ${JSON.stringify(name)},`),
      `            _ => ${JSON.stringify(values[0][1])},`,
      "        };",
      `        let ${overLooks(component).length > 0 ? "mut " : ""}color = ${rustColor(component, color)};`,
      ...overLooks(component).flatMap((each) => [`        if ${each.rust} {`, `            color = ${rustColor(component, each.look.color)};`, "        }"]),
      "        let icon = crate::components::Icon::new(icon, size, color);",
      ...(turn === undefined ? [] : [
        `        if &*self.${field} == ${JSON.stringify(turn.value)} && !self.reduce_motion {`,
        "            use gpui_kit::AnimationExt as _;",
        `            let turn = std::time::Duration::from_secs_f32(declarations().unit(${JSON.stringify(turn.period)}, "s"));`,
        `            let path = icon.drawn(${JSON.stringify(stroke)}).path();`,
        "            let drawn = gpui_kit::svg()",
        "                .path(path)",
        "                .flex_none()",
        "                .size(size)",
        "                .text_color(color);",
        "            return div()",
        "                .flex_none()",
        "                .size(size)",
        "                .child(drawn.with_animation(",
        `                    gpui_kit::ElementId::Name(format!(${JSON.stringify(`${component.name}:{}`)}, self.id).into()),`,
        "                    gpui_kit::Animation::new(turn).repeat(),",
        "                    |drawn, delta| {",
        "                        drawn.with_transformation(gpui_kit::Transformation::rotate(",
        "                            gpui_kit::percentage(delta),",
        "                        ))",
        "                    },",
        "                ))",
        "                .into_any_element();",
        "        }"]),
      ...(turn === undefined ? [`        div().flex_none().size(size).child(icon.drawn(${JSON.stringify(stroke)}))`]
        : ["        div()", "            .flex_none()", "            .size(size)", `            .child(icon.drawn(${JSON.stringify(stroke)}))`, "            .into_any_element()"]),
      "    }",
      "}",
    ].join("\n");
  }
  const made = `crate::components::Icon::new(${JSON.stringify(icon)}, size, color)`;
  return [
    ...rustDoc("", `${type} is ${component.summary}.`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    "    look: FrameLook,",
    "}",
    "",
    `impl ${type} {`,
    "    pub fn new(look: FrameLook) -> Self {",
    "        Self { look }",
    "    }",
    "}",
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    `        let size = ${length};`,
    `        let color = ${rustColor(component, color)};`,
    // rustfmt breaks the arguments of the Icon over their own lines while the call reaches the 100 columns of a line.
    ...(`        let icon = ${made};`.length <= 100 ? [`        let icon = ${made};`]
      : ["        let icon = crate::components::Icon::new(", `            ${JSON.stringify(icon)},`, "            size,", "            color,", "        );"]),
    `        div().flex_none().size(size).child(icon.drawn(${JSON.stringify(stroke)}))`,
    "    }",
    "}",
  ].join("\n");
}

function rustSpace(component) {
  const type = rustType(component.name);
  return [
    `/// ${type} is ${component.summary}.`,
    "#[derive(IntoElement)]",
    `pub struct ${type};`,
    "",
    `impl RenderOnce for ${type} {`,
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        div().flex_1()",
    "    }",
    "}",
  ].join("\n");
}

/**
 * The component of a text or a button in gpuikit: a struct that keeps the binder and the element name (or a named builder for an
 * optional one), the texts, the colors, the frame look and the press of a press behavior, and that renders its look as a div recorded
 * by Bound.
 */
function rustTextComponent(component) {
  const type = rustType(component.name);
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const press = component.behaviors.includes("press");
  // A tone is a string of the caller, as a text is, and an icon of an icon child is a name, kept as a text is, in the order of the spec.
  // An item is a string of the caller too, which keys the element apart from the other elements of its name.
  // The view box of an svg child is no text of gpuikit, as the asset that its shell writes of the elements holds the box (F1987-6.35).
  const boxes = (childrenOf(component) ?? []).filter((child) => child.kind === "svg" && child.box !== undefined).map((child) => child.box);
  // A text of no role has no id, and the binder tells the elements of one name apart by their order, so it keeps no item, as a dot
  // keeps none (F1987-6.45).
  const keyed = press || component.role !== null;
  // Every element of an item records it in its Bound, and its named parts too, so a row of a keyed list has the same item on every host
  // whatever its index (F2117); only a keyed text keys its id by it.
  const texts = component.params.filter((param) => ["text", "tone", "icon", "item"].includes(param.kind) && !boxes.includes(param.name)).map((param) => param.name);
  const item = keyed ? paramsOf(component, "item")[0] : undefined;
  const kept = paramsOf(component, "item")[0];
  const itemCall = kept === undefined ? [] : [`.item(self.${rustSnake(kept.name)}.clone())`];
  const colors = paramsOf(component, "color").map((param) => param.name);
  const flags = paramsOf(component, "flag").map((param) => rustSnake(param.name));
  const choices = paramsOf(component, "choice").map((param) => rustSnake(param.name));
  const depths = paramsOf(component, "depth").map((param) => rustSnake(param.name));
  // An svg is the asset path of the SVG elements, which the shell writes, or none for an empty slot (F1987-6.35).
  const svgs = paramsOf(component, "svg").map((param) => param.name);
  const focus = component.behaviors.includes("focus");
  const slots = paramsOf(component, "children").map((param) => rustSnake(param.name));
  const look = lookOf(component, "gpuikit");
  const hover = component.states.find((state) => state.state === "hover");
  const flagged = flagStates(component);
  const disabled = flagged.some((state) => state.state === "disabled");
  // The field of the flag that sets a state, by the name of the flag.
  const flagName = (state) => rustSnake(flagOf(component, state).name);
  // A text of no element name keeps no binder and no name, and Bound records nothing of it.
  const bare = element === undefined;
  const named = element?.optional === true;
  // A press part of an element name holds the command that it runs (F2083).
  const commanded = press && !bare;
  // An optional icon is an Option of its text, as an svg is (F1987-7.102).
  const optionalTexts = component.params.filter((param) => param.kind === "icon" && param.optional === true).map((param) => param.name);
  const plainTexts = texts.filter((name) => !optionalTexts.includes(name));
  const binding = (items) => (bare ? [] : items);
  const fields = [
    ...(named ? [`named: Option<(Rc<Binder>, SharedString)>`] : binding(["binder: Rc<Binder>", `${element?.name}: SharedString`])),
    ...plainTexts.map((name) => `${name}: SharedString`),
    ...optionalTexts.map((name) => `${name}: Option<SharedString>`),
    ...svgs.map((name) => `${name}: Option<SharedString>`),
    ...colors.map((name) => `${name}: Rgba`),
    ...flags.map((name) => `${rustSnake(name)}: bool`),
    // A followed text keeps the scroll handle of its scroller, which it scrolls to the end while its flag is set (F1987-36.12).
    ...(component.follow === undefined ? [] : ["scroll: Option<gpui_kit::ScrollHandle>"]),
    ...choices.map((name) => `${name}: SharedString`),
    ...depths.map((name) => `${name}: u32`),
    "look: FrameLook",
    ...(press ? ["press: Option<Press>"] : []),
    ...(commanded ? ["commands: crate::settings_controls::Gestures"] : []),
    // A button of the behavior focus tracks the focus handle that its caller gives, which moves the focus of the keys (F1987-6.35).
    ...(focus ? ["focus: Option<FocusHandle>"] : []),
    // The parts of a slot child, which the caller adds one by one (F1987-7.38).
    ...slots.map((name) => `${name}: Vec<gpui_kit::AnyElement>`),
  ];
  const args = [
    ...(named ? [] : binding(["binder: &Rc<Binder>", `${element?.name}: impl Into<SharedString>`])),
    ...plainTexts.map((name) => `${name}: impl Into<SharedString>`),
    ...optionalTexts.map((name) => `${name}: Option<SharedString>`),
    ...svgs.map((name) => `${name}: Option<SharedString>`),
    ...colors.map((name) => `${name}: Rgba`),
    ...flags.map((name) => `${rustSnake(name)}: bool`),
    ...choices.map((name) => `${name}: impl Into<SharedString>`),
    ...depths.map((name) => `${name}: u32`),
    "look: FrameLook",
  ];
  const values = [
    ...(named ? ["named: None"] : binding(["binder: binder.clone()", `${element?.name}: ${element?.name}.into()`])),
    // A text that keeps its breaks is one paragraph, which holds no blank line (F1987-7.29).
    ...plainTexts.map((name) => (name === text?.name && look.breaks === "keep" ? `${name}: crate::components::kept_lines(${name}.into())` : `${name}: ${name}.into()`)),
    ...optionalTexts,
    ...svgs,
    ...colors,
    ...flags.map(rustSnake),
    ...(component.follow === undefined ? [] : ["scroll: None"]),
    ...choices.map((name) => `${name}: ${name}.into()`),
    ...depths,
    rustLookValue(look),
    ...(press ? ["press: None"] : []),
    ...(commanded ? ["commands: crate::settings_controls::Gestures::default()"] : []),
    ...(focus ? ["focus: None"] : []),
    ...slots.map((name) => `${name}: Vec::new()`),
  ];
  const exposed = bare ? "It is no element." : named ? `A named item is the element of its name, whose text the commands read; an item without a name is no element.`
    : `It is the element of its ${element.name}${component.role === null ? "" : ` with the role ${component.role}`}.`;
  const hoverWords = hover === undefined ? "" : `, which the hover draws ${hoverText(hover).replace("the label in the token ", "in ").replace(" underlines it", " underlines")}`;
  const lines = [
    ...rustDoc("", `${type} is ${component.summary}, showing ${text.name} in the color ${colorWords(look.color)}${toneWords(component)}${hoverWords}. ${exposed}`),
    "#[derive(IntoElement)]",
    `pub struct ${type} {`,
    ...fields.map((field) => `    ${field},`),
    "}",
    "",
    `impl ${type} {`,
    ...rustSignature(args),
    "        Self {",
    ...values.map((value) => `            ${value},`),
    "        }",
    "    }",
  ];
  if (named) {
    lines.push("", `    /// named records the item as the element name ${element.name}.`,
      `    pub fn named(mut self, binder: &Rc<Binder>, ${element.name}: impl Into<SharedString>) -> Self {`,
      `        self.named = Some((binder.clone(), ${element.name}.into()));`, "        self", "    }");
  }
  if (press) {
    lines.push("", "    pub fn on_press(mut self, press: Press) -> Self {", "        self.press = Some(press);", "        self", "    }");
  }
  if (commanded) lines.push(...rustCommandMethods({ name: element.name, label: text.name, disabled: disabled ? flagName("disabled") : undefined, named, behaviors: component.behaviors }));
  else if (!bare) lines.push(...rustControlLines({ name: element.name, label: text.name, disabled: disabled ? flagName("disabled") : undefined, named }));
  // gpui scrolls through the scroll handle of the scroller that holds the text, which the caller gives the followed text; the text scrolls
  // it to the end while its flag is set (F1987-36.02, F1987-36.12).
  if (component.follow !== undefined) {
    lines.push("", "    /// scrolled_by gives the text the scroll handle of the scroller that holds it, which it scrolls to its end while it follows.",
      "    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {", "        self.scroll = Some(scroll.clone());", "        self", "    }");
  }
  if (focus) lines.push("", "    pub fn focus(mut self, focus: FocusHandle) -> Self {", "        self.focus = Some(focus);", "        self", "    }");
  for (const slot of slots) {
    lines.push("", `    /// ${slot} adds part as the next part of the ${slot} of the item, after its text.`,
      `    pub fn ${slot}(mut self, part: impl IntoElement) -> Self {`, `        self.${slot}.push(part.into_any_element());`, "        self", "    }");
  }
  lines.push("}", "", `impl RenderOnce for ${type} {`,
    commanded ? "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {"
      : press ? "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {" : "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {");
  if (commanded) lines.push(...rustCommandPress(named));
  // A press part keeps a focus handle of the window under its id, so the keys stop at it, and draws the focus of a part while they focus
  // it; a disabled part is no stop of the keys, as the page and mygo pass over a disabled button.
  // The press of a link is the press of core.url.open with its address, which the binder keeps for the press (Binder::command_press), as
  // mygo presses it and the page binds it; a press of anything else is a fault of the caller.
  const href = intoOf(component, "href");
  const title = intoOf(component, "title");
  if (href !== undefined) {
    lines.push("        if let Some(press) = &self.press {", "            let opens = self.binder.pressed_command(press);", "            assert!(",
      "                opens.is_some_and(|(command, params)| {",
      `                    command.as_ref() == "core.url.open" && params["url"] == *self.${href.name}`, "                }),",
      `                "the press of the link {} opens no address {} with core.url.open",`, `                self.${element.name},`, `                self.${href.name}`,
      "            );", "        }");
  }
  if (press) {
    // An optional element name lives in named, so the id takes the name from there, or none for an item of no name.
    if (element.optional) lines.push('        let name = self.named.as_ref().map_or("", |(_, name)| name.as_ref());');
    const key = (item ?? text).name;
    const id = element.optional ? `format!("{name}/{}", self.${key}).into()` : `format!("{}/{}", self.${element.name}, self.${key}).into()`;
    const one = `        let id = ElementId::Name(${id});`;
    const own = `crate::components::part_focus_handle(id.clone(), ${disabled ? `!self.${flagName("disabled")}` : "true"}, window, cx)`;
    lines.push(...(one.length <= 100 ? [one] : ["        let id = ElementId::Name(", `            ${id},`, "        );"]),
      // A button of the behavior focus tracks the handle of its caller, else a handle of its own, and draws the highlighted state in
      // place of the focus of a part.
      ...(focus ? ["        let focus = self", "            .focus", "            .clone()", "            // default: a button that its caller gives no focus handle tracks a handle of its own.",
        `            .unwrap_or_else(|| ${own});`]
        : [`        let focus = ${own};`, "        let ring = crate::components::part_focus(&self.look);"]));
  }
  const hoverColor = hover?.look.color;
  if (hoverColor !== undefined) lines.push(`        let ${rustField(hoverColor)} = ${rustColor(component, hoverColor)};`);
  // The hover takes its background and its border into its closure as values.
  // The hover takes its colors into its closure as values, those of each modifier named by the modifier. A mix or an alpha reads the
  // palette as p, so it stays within a chain of the formatter.
  const hovers = modifierHovers(component);
  const lets = [...(hover?.look.background !== undefined ? [["hover_background", hover.look.background]] : []),
    ...(hover?.look.border !== undefined ? [["hover_border", hover.look.border]] : []),
    ...hovers.flatMap((each) => HOVER_KEYS.filter((key) => each.hover[key] !== undefined).map((key) => [`${each.id}_hover_${key}`, each.hover[key]]))]
    .flatMap(([name, value]) => rustLet(name, rustColor(component, value, typeof value === "object" ? "p" : "self.look.palette")));
  // A state of a flag after the hover in the spec draws over the hover, so the part takes under its flag one hover of the colors of the
  // hover and then of the state, its colors taken as values (F1987-6.35).
  const hoverAt = component.states.findIndex((state) => state.state === "hover");
  // A quiet state draws no hover while its flag is set, so it draws none over the hover either (F1987-7.38).
  const overHover = hoverAt < 0 ? [] : component.states.slice(hoverAt + 1).filter((state) => HOVER_KEYS.some((key) => state.look[key] !== undefined)
    && !quietStates(component).includes(state))
    .map((state) => ({ state, id: rustSnake(flagOf(component, state.state).name) }));
  const stateLets = overHover.flatMap(({ state, id }) => HOVER_KEYS.filter((key) => state.look[key] !== undefined)
    .map((key) => `        let ${id}_hover_${key} = ${rustColor(component, state.look[key], typeof state.look[key] === "object" ? "p" : "self.look.palette")};`));
  if ([...lets, ...stateLets].some((line) => line.includes(" p.") || line.includes("(p."))) lines.push("        let p = self.look.palette;");
  // gpui takes one hover style a part (F1987-7.72), so the hover of a state or a modifier is a layer of that one style, drawn while its
  // condition, taken as a value before the chain, holds, in the order of the rules of the page.
  const overs = [...overHover.map(({ id }) => [`${id}_over`, `self.${id}`]), ...hovers.map((each) => [`${each.id}_over`, each.rust])];
  lines.push(...lets, ...stateLets, ...overs.map(([name, condition]) => `        let ${name} = ${condition};`));
  // The slot of the svg child, which a flag modifier widens (F1987-6.35).
  const slotted = (component.modifiers ?? []).filter((modifier) => modifier.look.slot !== undefined);
  const svgChild = (childrenOf(component) ?? []).find((child) => child.kind === "svg");
  if (slotted.length > 0) {
    const sized = (value) => rustLength(value, (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`));
    lines.push(...slotted.flatMap((modifier, at) => [`${at === 0 ? "        let slot = if" : "        } else if"} self.${rustSnake(modifier.modifier)} {`, `            ${sized(modifier.look.slot)}`]),
      "        } else {", `            ${sized(svgChild.look.size)}`, "        };");
  }
  const local = href !== undefined ? "link" : press ? "button" : "text";
  // A tone fills the box with the token of its value (F1987-6.23), and a tone of objects sets the color of the text too (F1987-6.26).
  const tone = toneOf(component);
  if (tone !== undefined) {
    const colored = toneColored(component);
    const toneFields = ["fill", ...(colored ? ["color"] : []), ...(toneBordered(component) ? ["border"] : [])];
    const value = (token) => (toneFields.length > 1 ? `(${toneFields.map((field) => rustColor(component, toneToken(token, field))).join(", ")})` : rustColor(component, toneToken(token, "fill")));
    lines.push(`        let ${toneFields.length > 1 ? `(${toneFields.join(", ")})` : "fill"} = match self.${tone.name}.as_ref() {`);
    for (const [name, token] of Object.entries(tone.tones)) lines.push(`            ${JSON.stringify(name)} => ${value(token)},`);
    lines.push(`            _ => ${value(tone.default)},`, "        };");
  }
  // A text of no element name is its div, which the render returns as it is.
  // The stack of the mono font of a modifier, which its when draws, as a value that fits a call of the chain.
  for (const each of overLooks(component).filter((item) => item.state === undefined)) {
    const stack = rustStack(each.look);
    if (stack !== undefined) lines.push(`        let ${each.id}_stack = FontStack::declared(${stack});`);
  }
  // An icon child takes its color when the part renders: the color of the look, and that of each modifier and state of a flag that the
  // caller chooses, in the order of the spec.
  // A size modifier of a button of children sets the text size that its text children read, as the text of a part reads its size (F1987-7.100).
  const sizedText = overLooks(component).filter((each) => each.state === undefined && each.look.size !== undefined);
  const textChild = (childrenOf(component) ?? []).find((child) => child.kind === "text");
  const sizeVariable = sizedText.length > 0 && textChild !== undefined;
  if (sizeVariable) {
    const metric = (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`);
    lines.push(`        let mut text_size = ${rustLength(textChild.look.size, metric)};`);
    for (const each of sizedText) lines.push(`        if ${each.rust} {`, `            text_size = ${isStep(each.look.size) ? `self.look.step(${JSON.stringify(each.look.size)})` : `declarations().length(${JSON.stringify(each.look.size)})`};`, "        }");
  }
  // An icon of a color of its own reads none of them.
  if ((childrenOf(component) ?? []).some((child) => child.kind === "svg" || (child.kind === "icon" && child.look.color === undefined))) {
    const colored = overLooks(component).filter((each) => each.look.color !== undefined);
    // A pressed part with a hover color reads its pointer with hovered, the hover of the part (F1987-7.92), so its icon takes the hover color.
    const iconHover = press && hoverColor !== undefined;
    if (iconHover) lines.push("        let (hovered, on_hover) = crate::components::hovered(", `            ElementId::Name(format!("{}/hover", self.${element.name}).into()),`, "            window,", "            cx,", "        );");
    // The hover of the icon holds while no focus and no state of a flag holds, as the hover of a text does (hoverHolds, F1987-7.98).
    if (iconHover) lines.push(`        let hover = ${["hovered", ...hoverHolds(component, hover).map((each) => (each.rust.includes(" == ") ? each.rust.replace(" == ", " != ") : `!${each.rust}`))].join(" && ")};`);
    if (colored.length === 0 && !iconHover) lines.push(`        let color = ${rustColor(component, look.color ?? "fg")};`);
    else {
      lines.push(`        let mut color = ${rustColor(component, look.color ?? "fg")};`);
      for (const each of colored) lines.push(`        if ${each.rust} {`, `            color = ${rustColor(component, each.look.color)};`, "        }");
      if (iconHover) lines.push("        if hover {", `            color = ${rustColor(component, hoverColor)};`, "        }");
    }
  }
  // The hover color of an icon child, none while a quiet flag of the part is set (F1987-7.38).
  if (hoverColor !== undefined && (childrenOf(component) ?? []).some((child) => child.kind === "icon")) {
    const quiet = quietStates(component).map((state) => `self.${flagOf(component, state.state).name}`);
    lines.push(quiet.length === 0 ? `        let icon_hover = Some(${rustField(hoverColor)});` : `        let icon_hover = (!${quiet.length === 1 ? quiet[0] : `(${quiet.join(" || ")})`}).then_some(${rustField(hoverColor)});`);
  }
  // A part of a role is accessible of its id, as GPUI gives a role only to an element of an id: a press part of its press id, whether it
  // has a name or not, and a text of a fixed element name of the id of its name; a text of an optional name gives its role in the arm of its
  // name, and a text of no element name has no id and no role.
  const accessible = component.role !== null && (press || (!bare && !named));
  // A text of an item keys its id by the item, as a press part does (F1987-6.45).
  if (accessible && !press) {
    lines.push(item === undefined ? `        let id = ElementId::Name(self.${element.name}.clone());`
      : `        let id = ElementId::Name(format!("{}/{}", self.${element.name}, self.${item.name}).into());`);
  }
  // A text into label is the accessible name of the element while it is given, and the text of the part names it otherwise.
  const spoken = intoOf(component, "label");
  if (spoken !== undefined) {
    lines.push(`        let spoken = if self.${spoken.name}.is_empty() {`, `            self.${text.name}.clone()`, "        } else {",
      `            self.${spoken.name}.clone()`, "        };");
  }
  const head = accessible ? rustAccessibleLines(component, local, spoken === undefined ? `self.${text.name}.clone()` : "spoken", [])
    : [bare ? "        div()" : `        let ${local} = div()`];
  // A head whose arguments the formatter puts one a line sets the chain at the indent of the let.
  const broken = head[0].endsWith("accessible(");
  lines.push(...head);
  const chainStart = lines.length;
  // A press part shows the pointer, as the page draws cursor:pointer, and the cursor of a state draws over it (F1987-6.16).
  if (press) lines.push(...(accessible ? [] : ["            .id(id)"]), "            .track_focus(&focus)", "            .cursor_pointer()");
  // A title is the tooltip of the element in the look of the frame; a tooltip needs an id, which a text takes from its element name.
  // A text of an optional element name takes the id of its name while it has one, and of its text otherwise (F1987-30.06).
  else if (title !== undefined && !accessible && element.optional) lines.push(`            .id(ElementId::Name(self.named.as_ref().map_or_else(|| self.${text.name}.clone(), |(_, name)| ${kept === undefined ? "name.clone()" : `format!("{name}/{}", self.${rustSnake(kept.name)}).into()`})))`);
  else if (title !== undefined && !accessible) lines.push(`            .id(ElementId::Name(self.${element.name}.clone()))`);
  if (title !== undefined && !title.optional) lines.push(`            .tipped(self.${title.name}.clone(), self.look.look())`);
  // An optional title is the tooltip of the element while it is given, as the page sets no title for an absent one.
  if (title?.optional) {
    const set = `${local}.tipped(self.${title.name}.clone(), self.look.look())`;
    const one = `            .when(!self.${title.name}.is_empty(), |${local}| {`;
    lines.push(one, `                ${set}`, "            })");
  }
  // A title of the component is the result of its title function, which follows the flag of a state of its own title.
  const titled = titleOf(component);
  if (titled !== undefined) {
    const args = [...titled.texts.map((text) => `&self.${rustSnake(text)}`), ...(titled.flag === undefined ? [] : [`self.${rustSnake(titled.flag)}`])];
    const tip = `${rustSnake(component.name)}_title(${args.join(", ")})`;
    const one = `            .tipped(${tip}, self.look.look())`;
    // The formatter puts the arguments of a call one a line when they are wider than the 60 columns of the arguments of a call.
    lines.push(...(one.length <= 100 && `${tip}, self.look.look()`.length <= 60 ? [one] : ["            .tipped(", `                ${tip},`, "                self.look.look(),", "            )"]));
  }
  if (press && hoverColor !== undefined && (childrenOf(component) ?? []).some((child) => child.kind === "icon" || child.kind === "svg")) lines.push("            .on_hover(on_hover)");
  // A button of children lays them in a row at its center, its gap apart.
  if (childrenOf(component) !== undefined) {
    lines.push("            .flex()", ...(look.direction === "column" ? ["            .flex_col()"] : []), "            .items_center()", ...(look.fixed === true ? ["            .flex_none()"] : []),
      ...(look.gap === undefined ? [] : [`            .gap(${isStep(look.gap) ? `self.look.step(${JSON.stringify(look.gap)})` : `self.look.length(${JSON.stringify(look.gap)})`})`]));
    // A part whose hover colors an icon child is the group of that hover.
    if (hoverColor !== undefined && childrenOf(component).some((child) => child.kind === "icon")) lines.push(`            .group(${JSON.stringify(component.name)})`);
  }
  lines.push(...rustLook(component, look, "            "));
  // A part with a state of a border keeps a transparent line as wide as bw, so the state does not move what is around it.
  // A part of a height, a width or a square box of a modifier centers its label in the box, as a button of the page does; a button of
  // children is already a flex row centered across.
  if (boxed(component)) lines.push(...(childrenOf(component) === undefined ? ["            .flex()", "            .items_center()"] : []), "            .justify_center()");
  // The height of a button of children, the line of a text step and twice a space step or a chrome metric of the frame look.
  const height = childrenOf(component) === undefined ? undefined : look.height;
  if (typeof height === "string") lines.push(`            .h(${look.frame === true ? `self.look.length(${JSON.stringify(height)})` : `declarations().length(${JSON.stringify(height)})`})`);
  else if (height !== undefined) {
    lines.push(`            .h(self.look.step(${JSON.stringify(`line-${height.text}`)})${height.space === "u-0" ? "" : ` + self.look.step(${JSON.stringify(height.space)}) * 2.`})`);
  }
  // A button of children may fill and frame its box at rest, as the toggle of a tab overlay does.
  const rest = childrenOf(component) === undefined ? {} : look;
  if (drawsOver(component, "border") || look.edge === true) {
    lines.push("            .border(self.look.palette.bw)", `            .border_color(${rest.border === undefined ? "crate::components::transparent()" : rustColor(component, rest.border)})`);
  }
  if (rest.background !== undefined) lines.push(`            .bg(${rustColor(component, rest.background)})`);
  // The space below a button of children in its column.
  if (rest.after !== undefined) lines.push(`            .mb(${look.frame === true ? `self.look.length(${JSON.stringify(rest.after)})` : `declarations().length(${JSON.stringify(rest.after)})`})`);
  // The calls of the hover of the part, which the layers of its states and its modifiers draw over (F1987-7.72).
  const baseHover = hover === undefined ? [] : [...(hoverColor !== undefined ? [`.text_color(${rustField(hoverColor)})`] : []),
    ...(hover.look.underline === true ? [".underline()"] : []), ...(hover.look.background !== undefined ? [".bg(hover_background)"] : []),
    ...(hover.look.border !== undefined ? [".border_color(hover_border)"] : []),
    // The hover of a button of children may set a chrome opacity on its element, as the page draws it (F1987-20.00).
    ...(hover.look.opacity !== undefined ? [`.opacity(declarations().number(${JSON.stringify(hover.look.opacity)}))`] : [])];
  const HOVER_CALLS = Object.freeze({ color: "text_color", background: "bg", border: "border_color" });
  // A disabled part draws no hover, as the design draws its hover by :hover:not(:disabled), so it takes its hover while its flag is not
  // set (F1987-6.15).
  // A part of a quiet flag draws no hover while its flag is set either, as a selected item of the menu (F1987-7.38).
  const quiet = quietStates(component).map((state) => `self.${rustSnake(flagOf(component, state.state).name)}`);
  const off = quiet.length === 0 ? undefined : quiet.length === 1 ? quiet[0] : `(${quiet.join(" || ")})`;
  // The hover of calls in a when of condition, or alone with no condition.
  const hoverOf = (condition, calls) => {
    // The formatter keeps the closure on the line of the hover while the line fits in 100 columns and the style chain in 60, and else
    // gives the closure a block with the chain in it.
    if (condition === undefined) {
      const one = `            .hover(move |style| style${calls.join("")})`;
      if (one.length <= 100 && (calls.length <= 1 || `style${calls.join("")}`.length <= 60)) return [one];
      return ["            .hover(move |style| {", ...rustChainLines("style", calls, "                "), "            })"];
    }
    // The formatter keeps a style chain of 60 columns in the closure without a block, and else gives it a block.
    const style = `style${calls.join("")}`;
    const short = `                ${local}.hover(move |style| ${style})`;
    // rustfmt breaks the call off its receiver when the hover fits on a line of its own, and else gives the closure a block.
    const broken = `                    .hover(move |style| ${style})`;
    const inner = style.length <= 60 && short.length <= 100 ? [short] : style.length <= 60 && broken.length <= 100 ? [`                ${local}`, broken]
      : [`                ${local}.hover(move |style| {`, ...rustChainLines("style", calls, "                    "), "                })"];
    const args = `${condition}, |${local}| ${inner[0].trim()}`;
    return inner.length === 1 && args.length <= 60 ? [`            .when(${args})`] : [`            .when(${condition}, |${local}| {`, ...inner, "            })"];
  };
  // The layers of the one hover: the hover of the part, then each state and each modifier of hover keys while it is chosen, one
  // assignment of the style each.
  const layers = [...overHover.map(({ state, id }) => [`${id}_over`, Object.keys(HOVER_CALLS).filter((key) => state.look[key] !== undefined)
    .map((key) => `.${HOVER_CALLS[key]}(${id}_hover_${key})`)]),
  ...hovers.map((each) => [`${each.id}_over`, Object.keys(HOVER_CALLS).filter((key) => each.hover[key] !== undefined)
    .map((key) => `.${HOVER_CALLS[key]}(${each.id}_hover_${key})`)])];
  if (layers.length === 0) {
    if (hover !== undefined) lines.push(...hoverOf(off === undefined ? undefined : `!${off}`, baseHover));
  } else {
    // The assignment of calls to the style at indent, as the formatter writes it: on one line while it fits in 100 columns and its chain
    // in 60, and else one call a line under the style.
    const assign = (calls, indent) => {
      const one = `${indent}style = style${calls.join("")};`;
      if (one.length <= 100 && (calls.length <= 1 || `style${calls.join("")}`.length <= 60)) return [one];
      const each = [`${indent}style = style`, ...calls.flatMap((call) => rustCallLines(call, `${indent}    `))];
      each[each.length - 1] += ";";
      return each;
    };
    const body = (indent) => [...(baseHover.length === 0 ? [] : assign(baseHover, indent)),
      ...layers.flatMap(([condition, calls]) => [`${indent}if ${condition} {`, ...assign(calls, `${indent}    `), `${indent}}`]), `${indent}style`];
    if (off === undefined) lines.push("            .hover(move |mut style| {", ...body("                "), "            })");
    else {
      lines.push(`            .when(!${off}, |${local}| {`, `                ${local}.hover(move |mut style| {`, ...body("                    "), "                })",
        "            })");
    }
  }
  // Each modifier, then each state of a flag, draws over the look while the caller chooses it.
  for (const each of overLooks(component)) {
    const calls = [];
    if (each.look.color !== undefined) calls.push(`.text_color(${rustColor(component, each.look.color)})`);
    if (each.look.background !== undefined) calls.push(`.bg(${rustColor(component, each.look.background)})`);
    if (each.look.border !== undefined) calls.push(`.border_color(${rustColor(component, each.look.border)})`);
    if (each.look.weight !== undefined) {
      calls.push(`.font_weight(${rustWeight(each.look.weight)})`);
    }
    // A wrap of a modifier cuts the text to one line at its end or at its start (F1987-9.25).
    if (ELIDES.includes(each.look.wrap)) {
      calls.push(".min_w_0()", ".overflow_hidden()", ".whitespace_nowrap()", each.look.wrap === "elide-start" ? ".text_ellipsis_start()" : ".text_ellipsis()");
    }
    // The sizes of a modifier, each a step of the frame look: the text size and the line that follows it, the height, every side of the
    // padding, u-0 as no length, the width and a square box.
    const step = (value) => `self.look.step(${JSON.stringify(value)})`;
    if (rustStack(each.look) !== undefined) calls.push(`.stack_font(&${each.id}_stack)`);
    if (each.look.size !== undefined) {
      // A text size of a modifier is a step of the frame look or a declared chrome length, as the size of the look.
      const size = isStep(each.look.size) ? step(each.look.size) : `declarations().length(${JSON.stringify(each.look.size)})`;
      calls.push(`.text_size(${size})`);
      if (look.line !== undefined) calls.push(`.line_height(self.look.line(${size}))`);
    }
    const height = each.look.height;
    // A height of a chrome metric reads the metric of the shell, at the frame factor for a part of the frame, and fill takes the width of
    // the container.
    const metric = (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`);
    if (typeof height === "string") calls.push(`.h(${metric(height)})`);
    else if (height !== undefined) calls.push(`.h(${step(`line-${height.text}`)}${height.space === "u-0" ? "" : ` + ${step(height.space)} * 2.`})`);
    if (each.look.padding !== undefined) {
      // A side is a step of the frame look or a declared chrome length, as the padding of the look (set-btn-sm-pad of controlsButton).
      paddingSides(each.look.padding).forEach((side, at) => calls.push(`.${["pt", "pr", "pb", "pl"][at]}(${side === "u-0" ? "gpui_kit::px(0.)" : isStep(side) ? step(side) : metric(side)})`));
    }
    if (each.look.width === "fill") calls.push(".w_full()");
    else if (each.look.width !== undefined) calls.push(`.w(${isStep(each.look.width) ? step(each.look.width) : metric(each.look.width)})`);
    if (each.look.square === true) calls.push(".aspect_square()");
    if (each.look.opacity !== undefined) calls.push(`.opacity(${rustOpacity(each.look.opacity)})`);
    if (each.look.cursor !== undefined) calls.push(rustCursor(each.look.cursor));
    calls.push(...rustSelf(each.look));
    // The formatter keeps the arguments of when on the line of the call while they fit in 60 columns, and else gives the closure a
    // block whose chain stays on one line within 100 columns and else takes one call per line.
    // A modifier of the slot alone draws on the slot of its svg child, not on the part (F1987-6.35), and a state that draws nothing, as the
    // state expanded that only turns an icon, takes no when.
    if (calls.length > 0) lines.push(...rustWhen(each.rust, local, calls));
  }
  if (press && !focus) lines.push("            .focus_visible(move |style| style.shadow(ring))");
  // A disabled button takes no press, as the page and mygo give a disabled button none.
  if (press && disabled) {
    // The formatter puts the two arguments on their own lines, as the call is wider than a chain item may be.
    lines.push("            .when_some(", `                self.press.clone().filter(|_| !self.${flagName("disabled")}),`,
      "                |button, press| {", "                    button.on_click(move |_, window, cx| {", "                        cx.stop_propagation();", "                        press(window, cx)", "                    })", "                },", "            )");
  } else if (press) {
    lines.push("            .when_some(self.press.clone(), |button, press| {", "                button.on_click(move |_, window, cx| {", "                    cx.stop_propagation();", "                    press(window, cx)", "                })", "            })");
  }
  if (childrenOf(component) !== undefined) {
    // Each child is a div of its own look that takes the text color of the button when it names none, and a child at the end takes the
    // free space before it; the formatter keeps a child on one line while it fits, and else breaks its chain one call a line.
    childrenOf(component).forEach((child, at) => {
      const end = at === childrenOf(component).length - 1 ? ";" : "";
      if (child.kind === "icon" && optionalIcon(component, child)) {
        const size = rustLength(child.look.size, (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`));
        const icon = `crate::components::Icon::new(${child.icon}, ${size}, color).drawn(${JSON.stringify(child.look.stroke)})`;
        const one = `                button.child(${icon})`;
        // The child is one line while it fits; else the chain breaks its Icon over the lines of its arguments, as the formatter does.
        const drawn = one.length <= 100 ? [one] : ["                button.child(", "                    crate::components::Icon::new(", ...[child.icon, size, "color"].map((arg) => `                        ${arg},`), "                    )", `                    .drawn(${JSON.stringify(child.look.stroke)}),`, "                )"];
        lines.push(`            .when_some(self.${child.icon}.clone(), |button, ${child.icon}| {`, ...drawn, `            })${end}`);
        return;
      }
      if (child.kind === "icon") {
        // An icon child is the Icon of the declared icon at its size and named stroke in the color of the part; the formatter breaks it
        // over the lines of the child while it is wider than a line.
        const size = rustLength(child.look.size, (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`));
        // An icon of a color of its own draws in it, and an icon that turns turns by its angle while its flag is set (F1987-8.84).
        const tint = child.look.color === undefined ? "color" : rustColor(component, child.look.color);
        const icon = `crate::components::Icon::new(self.${child.icon}.clone(), ${size}, ${tint})`;
        // The hover color of the part colors the icon by the hover of the group of the part (F1987-7.38).
        const grouped = hoverColor === undefined ? [] : [`.group_hover(${JSON.stringify(component.name)}, icon_hover)`];
        const turned = child.look.turn === undefined ? [] : [`.turned(self.${flagOf(component, child.look.turn.state).name}, ${child.look.turn.angle}.)`];
        const drawn = [`.drawn(${JSON.stringify(child.look.stroke)})`, ...grouped, ...turned].join("");
        // rustfmt breaks the arguments of the Icon over their own lines while the call reaches the 100 columns of a line.
        const args = [`self.${child.icon}.clone()`, size, tint];
        if (`            .child(${icon}${drawn})${end}`.length <= 100) lines.push(`            .child(${icon}${drawn})${end}`);
        else if (`                ${icon}${drawn},`.length <= 100) lines.push("            .child(", `                ${icon}${drawn},`, `            )${end}`);
        else if (`                ${icon}`.length < 100) lines.push("            .child(", `                ${icon}`, `                    ${drawn},`, `            )${end}`);
        else {
          const calls = [`.drawn(${JSON.stringify(child.look.stroke)})`, ...grouped, ...turned];
          lines.push("            .child(", "                crate::components::Icon::new(", ...args.map((arg) => `                    ${arg},`), "                )",
            ...calls.map((call, index) => `                ${call}${index === calls.length - 1 ? "," : ""}`), `            )${end}`);
        }
        return;
      }
      if (child.kind === "svg") {
        // An svg child is a box of its size that draws the asset of its elements in the color of the part while it has one; a named box is
        // bound by its name.
        const size = rustLength(child.look.size, (name) => (look.frame === true ? `self.look.length(${JSON.stringify(name)})` : `declarations().length(${JSON.stringify(name)})`));
        const slot = [`.w(${slotted.length > 0 ? "slot" : "SIZE"})`, ".h(SIZE)", ".flex_shrink_0()", ".flex()", ".items_center()", ".justify_center()"].map((call) => call.replace("SIZE", size));
        // rustfmt keeps the chain of the svg on one line while it is at most 60 columns and its line at most 100, and else one call a line.
        const chain = ["svg()", ".path(path)", `.w(${size})`, `.h(${size})`, ".text_color(color)"];
        const draw = (indent) => (chain.join("").length <= 60 && `${indent}slot.child(${chain.join("")})`.length <= 100 ? [`${indent}slot.child(${chain.join("")})`]
          : [`${indent}slot.child(`, `${indent}    ${chain[0]}`, ...chain.slice(1).map((call, at) => `${indent}        ${call}${at === chain.length - 2 ? "," : ""}`), `${indent})`]);
        const body = (indent, last) => [`${indent}div()`, ...slot.map((call) => `${indent}    ${call}`),
          `${indent}    .when_some(self.${child.svg}.clone(), |slot, path| {`, ...draw(`${indent}        `), `${indent}    })${last}`];
        // A named box is the last argument of Bound::new, which rustfmt lays out after the open parenthesis of the child.
        if (child.name === undefined) lines.push("            .child(", ...body("                ", ","), `            )${end}`);
        else if (kept === undefined) lines.push("            .child(Bound::new(", "                self.binder.clone(),", `                ${JSON.stringify(child.name)},`,
          ...body("                ", ","), `            ))${end}`);
        // A named box of an item records the item after Bound::new, which rustfmt lays out over the lines of the child.
        else lines.push("            .child(", "                Bound::new(", "                    self.binder.clone(),", `                    ${JSON.stringify(child.name)},`,
          ...body("                    ", ","), "                )", `                ${itemCall[0]},`, `            )${end}`);
        return;
      }
      // A slot child is a row at the end of the part that holds the parts the caller added.
      if (child.kind === "slot") {
        // The formatter keeps the chain on the line of the child while it fits in 60 columns.
        // A slot of a lead draws the lead first while it is not empty and its flag is not set (F1987-8.84).
        const gap = child.look?.gap === undefined ? [] : [`.gap(${rustLength(child.look.gap, (name) => `declarations().length(${JSON.stringify(name)})`)})`];
        // The slot of a column stands across the width of the button, a column of its parts (F1987-40.01).
        const head = look.direction === "column" ? [".w_full()", ".flex()", ".flex_col()"] : [".ml_auto()", ...(child.look?.fixed === true ? [".flex_none()"] : []), ".flex()", ".items_center()", ...gap];
        const { lead } = child;
        if (lead !== undefined) {
          const text = [...rustLook(component, lead.look ?? {}, ""), `.child(self.${rustSnake(lead.text)}.clone())`];
          const condition = `!self.${flagOf(component, lead.unless).name} && !self.${rustSnake(lead.text)}.is_empty()`;
          lines.push("            .child(", "                div()", ...head.map((call) => `                    ${call}`),
            `                    .when(${condition}, |row| {`, "                        row.child(", "                            div()",
            ...text.map((call, index) => `                                ${call}${index === text.length - 1 ? "," : ""}`), "                        )", "                    })",
            `                    .children(self.${rustSnake(child.children)}),`, `            )${end}`);
          return;
        }
        const calls = [...head, `.children(self.${rustSnake(child.children)})`];
        const one = `            .child(div()${calls.join("")})${end}`;
        if (one.length <= 100 && `div()${calls.join("")}`.length <= 60) lines.push(one);
        else lines.push("            .child(", "                div()", ...calls.map((call, index) => `                    ${call}${index === calls.length - 1 ? "," : ""}`), `            )${end}`);
        return;
      }
      const calls = rustTextCalls(component, child, undefined).map((call) => (sizeVariable && call.startsWith(".text_size(") ? ".text_size(text_size)" : call));
      const textAs = textAsFlag(component);
      if (textAs !== undefined && child.kind === "text" && child.name === undefined) {
        const inner = `div()${calls.join("")}`;
        const oneWhen = `            .when(!self.${rustSnake(textAs)}, |button| button.child(${inner}))${end}`;
        if (oneWhen.length <= 100 && inner.length <= 60) lines.push(oneWhen);
        else if (inner.length <= 60) lines.push(`            .when(!self.${rustSnake(textAs)}, |button| {`, "                button.child(", `                    ${inner},`, "                )", `            })${end}`);
        else lines.push(`            .when(!self.${rustSnake(textAs)}, |button| {`, "                button.child(", "                    div()", ...calls.map((call, index) => `                        ${call}${index === calls.length - 1 ? "," : ""}`), "                )", `            })${end}`);
        return;
      }
      if (child.name !== undefined) {
        // A named text child is bound by its name with its text.
        lines.push("            .child(", "                Bound::new(", "                    self.binder.clone(),", `                    ${JSON.stringify(child.name)},`,
          "                    div()", ...calls.map((call, index) => `                        ${call}${index === calls.length - 1 ? "," : ""}`), "                )",
          ...itemCall.map((call) => `                ${call}`), `                .text(self.${child.text}.clone()),`, `            )${end}`);
        return;
      }
      const one = `            .child(div()${calls.join("")})${end}`;
      if (one.length <= 100 && `div()${calls.join("")}`.length <= 60) lines.push(one);
      else lines.push("            .child(", "                div()", ...calls.map((call, index) => `                    ${call}${index === calls.length - 1 ? "," : ""}`), `            )${end}`);
    });
  } else if (component.look.breaks === "path") {
    // A text of a path draws a zero-width space after each separator, and its binder keeps the text as it is (F1987-8.18).
    lines.push(bare ? `            .child(crate::components::path_breaks(self.${text.name}.clone()))` : `            .child(crate::components::path_breaks(self.${text.name}.clone()));`);
  } else if (component.look.selectable === true) {
    if (bare || component.element === null) throw new Error(`${SPEC}: component ${component.name}: a selectable text is a named text`);
    const [focus, share, bg] = [rustColor(component, SELECTION.of), `declarations().share(${JSON.stringify(SELECTION.mix)})`, rustColor(component, SELECTION.with)];
    lines.push("            .child(", "                gpui_kit::base::SelectableText::new(", `                    ElementId::Name(self.${component.element}.clone()),`,
      `                    self.${text.name}.clone(),`, "                )", "                .selection_color(", "                    crate::components::mix(",
      `                        ${focus},`, `                        ${share},`, `                        ${bg},`, "                    )", "                    .into(),", "                ),", "            );");
  } else lines.push(bare ? `            .child(self.${text.name})` : `            .child(self.${text.name}.clone());`);
  if (broken) lines.splice(chainStart, lines.length - chainStart, ...lines.slice(chainStart).map((line) => line.slice(4)));
  if (named && !press && component.role !== null) {
    // A named item of a role is accessible of the id of its name in the arm of its name, as GPUI gives a role only to an element of an id.
    // An item of a keyed list takes an id of its name and its item, so the badges of one name keep ids of their own (F1987-30.19).
    const idOf = kept === undefined ? "name.clone()" : `format!("{name}/{}", self.${rustSnake(kept.name)}).into()`;
    // A text of a title already has the id of its tooltip, so the arm takes it as it is (F1987-30.19).
    const stateful = title !== undefined && !accessible;
    const args = [stateful ? local : `${local}.id(ElementId::Name(${idOf}))`, JSON.stringify(boundRole(component.role)), `self.${text.name}.clone()`];
    const one = `                let ${local} = crate::components::accessible(${args.join(", ")});`;
    lines.push("        match self.named {", "            Some((binder, name)) => {",
      ...(one.length <= 100 && args.join(", ").length <= 60 ? [one]
        : [`                let ${local} = crate::components::accessible(`, ...args.map((arg) => `                    ${arg},`), "                );"]),
      ...(component.role === "heading" ? [`                let ${local} = ${local}.aria_level(${component.level});`] : []),
      `                Bound::new(binder, name, ${local})`, ...itemCall.map((call) => `                    ${call}`), ...(press ? ["                    .focus(&focus)"] : []),
      // A named group records its role, as a badge of the settings is a group of its text (F1987-30.19).
      ...(component.role === "group" ? ['                    .role("group")'] : []),
      ...(component.role === "heading" ? ['                    .role("heading")', `                    .level(${component.level})`] : []),
      ...(component.role === "paragraph" ? ['                    .role("paragraph")'] : []), `                    .text(self.${text.name})`,
      "                    .into_any_element()", "            }", `            None => ${local}.into_any_element(),`, "        }");
  } else if (named) {
    lines.push("        match self.named {", `            Some((binder, name)) => Bound::new(binder, name, ${local})`, ...itemCall.map((call) => `                ${call}`), ...(press ? ["                .focus(&focus)"] : []),
      `                .text(self.${text.name})`, "                .into_any_element(),", `            None => ${local}.into_any_element(),`, "        }");
  } else if (!bare) {
    const bound = `Bound::new(self.binder, self.${element.name}, ${local})`;
    const calls = [...itemCall, ...(press ? [".focus(&focus)"] : []), ...(component.role !== null ? [`.role(${JSON.stringify(component.role)})`] : []),
      ...(component.parts.command === undefined ? [] : [`.command(${JSON.stringify(component.parts.command)})`]),
      ...(component.role === "heading" ? [`.level(${component.level})`] : []), ...(component.role === "radio" ? [`.checked(self.${flagName("checked")})`] : []),
      ...(component.states.some((state) => state.state === "expanded") ? [`.expanded(self.${flagName("expanded")})`] : []), `.text(${iconOnlyText(component, text.name)})`];
    // A text returns its Bound, whose chain the formatter keeps on one line while it fits in 60 columns; a press part keeps it to give it
    // the press.
    if (!press) lines.push(...rustChainLines(bound, calls, "        "));
    else lines.push(`        let bound = ${bound}`, ...calls.map((call) => `            ${call}`));
    if (press) {
      if (disabled) {
        lines.push(`            .disabled(self.${flagName("disabled")} || self.press.is_none());`, "        match self.press {", `            Some(press) if !self.${flagName("disabled")} => bound.on_press(press),`,
          "            _ => bound,", "        }");
      } else {
        lines.push("            .disabled(self.press.is_none());", "        match self.press {", "            Some(press) => bound.on_press(press),", "            None => bound,", "        }");
      }
    }
  }
  lines.push("    }", "}");
  // Every text part records its text for the text queries of the tests (gpui-base TestTextExt, which a build without test-support
  // leaves out): render draws the part through drawn and records the text of the part, the same way for every generated text part.
  const renderAt = lines.indexOf(`impl RenderOnce for ${type} {`);
  lines[renderAt] = `impl ${type} {`;
  lines[renderAt + 1] = lines[renderAt + 1].replace("    fn render(", "    fn drawn(");
  const follow = component.follow === undefined ? [] : [`        if self.${rustSnake(component.follow)}`, "            && let Some(scroll) = &self.scroll", "        {",
    "            scroll.scroll_to_bottom();", "        }"];
  lines.push("", `impl RenderOnce for ${type} {`, "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {", ...follow,
    `        let shown = self.${text.name}.clone();`, "        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)", "    }", "}");
  return lines.join("\n");
}

// ---- plugin --------------------------------------------------------------------------------------------------------------------------

// The families that a plugin draws, each with the module of packages/plugin-api/ui-elements.js that holds its page factories: ui-shapes.js
// copies components-form.js and ui-room.js copies components-room.js (scripts/generate-view-ui.mjs).
const PLUGIN_SHAPES = Object.freeze({ controls: "shapes", room: "room" });
/** The file of the plugin binding of a family, or null for a family that only core draws. */
const pluginFile = (name) => (family) => (Object.hasOwn(PLUGIN_SHAPES, family) ? `packages/plugin-api/${name}` : null);
const kebab = (name) => name.replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`);
/** The name of the custom element of a component: sok- and the kebab name of the component. */
const elementTag = (component) => `sok-${kebab(component.name)}`;
const elementType = (component) => `Sok${rustType(component.name)}`;
// A button and a link press.
const pressed = (component) => component.behaviors.includes("press");

/** The tsc of the dependencies of packages/soksak under root, the TypeScript that the repository builds with. */
export function typescriptCompiler(root = ROOT) {
  const tscPackage = createRequire(join(root, "packages/soksak/package.json")).resolve("typescript/package.json");
  return join(tscPackage, "..", JSON.parse(readFileSync(tscPackage, "utf8")).bin.tsc);
}

/**
 * The properties of the type HTMLElement with every property that it inherits (from Element, Node, EventTarget and their mixins), as the
 * checker of the TypeScript of the repository gives them: the API of the tsc of packages/soksak opens a project of the library DOM and
 * asks its checker, so every member that lib.dom.d.ts declares is one, whatever the form of its declaration. typescript 7 names this API
 * unstable/sync and may change its form in any version, so a change of the version of typescript in packages/soksak checks this
 * function first (scripts/test/generate-binding.test.mjs holds its size and its names).
 */
export function elementMembers(root = ROOT) {
  const { API, SymbolFlags } = createRequire(join(root, "packages/soksak/package.json"))("typescript/unstable/sync");
  const folder = mkdtempSync(join(tmpdir(), "soksak-dom-members-"));
  const api = new API({ cwd: folder });
  try {
    writeFileSync(join(folder, "tsconfig.json"), JSON.stringify({ compilerOptions: { lib: ["DOM"], noEmit: true, types: [] }, files: ["empty.ts"] }));
    writeFileSync(join(folder, "empty.ts"), "export {};\n");
    const [project] = api.updateSnapshot({ openProjects: [join(folder, "tsconfig.json")] }).getProjects();
    const element = project.checker.resolveName("HTMLElement", SymbolFlags.Type, undefined, false);
    if (element === undefined) throw new Error("the library DOM of the tsc of packages/soksak declares no HTMLElement");
    return new Set(project.checker.getPropertiesOfType(project.checker.getDeclaredTypeOfSymbol(element)).map((member) => member.name));
  } finally {
    api.close();
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * The members that every custom element of the binding has: the properties of HTMLElement (elementMembers) and the members of the base
 * class that ui-elements.js gives each element. A parameter of such a name would change how the element acts, so the writers refuse it.
 * Read once, when a writer first needs it.
 */
const ELEMENT_RUNTIME = Object.freeze(["connectedCallback", "attributeChangedCallback", "render", "pressOn", "chooseOn", "chooseValue", "chosenValue", "iconOf",
  "metricOf", "reportError", "draw"]);
let everyMember = null;
function everyElementHas(name) {
  everyMember ??= new Set([...elementMembers(ROOT), ...ELEMENT_RUNTIME]);
  return everyMember.has(name);
}

/**
 * The parameters of a component that its element takes as attributes, each by its kebab name: the element name, the texts, the numbers,
 * the flags, the tones and the choices.
 * A size or a length is no attribute, since the element takes the size of its box. A color parameter is refused until the binding names
 * how its attribute names a theme token.
 */
function pluginParams(component) {
  const color = component.params.find((param) => param.kind === "color");
  if (color !== undefined) throw new Error(`${SPEC}: component ${component.name}: the plugin binding takes no color parameter ${color.name} yet`);
  // The children of a row are the children of its element, which no attribute holds (F1987-7.81).
  const params = component.params.filter((param) => ["element", "text", "flag", "tone", "choice", "options", "value", "number"].includes(param.kind));
  const taken = params.find((param) => everyElementHas(param.name));
  if (taken !== undefined) {
    throw new Error(`${SPEC}: component ${component.name}: the plugin binding takes no parameter ${taken.name}: every element has a member of that name`);
  }
  return params;
}

/** The property of a parameter on the element: its getter and setter over the attribute of the same name. */
function pluginProperty(param) {
  const attr = JSON.stringify(kebab(param.name));
  // The options are a JSON list of {value, text, icon?} in their attribute, an empty list without it.
  if (param.kind === "options") {
    return `  // default: an element without its options attribute has no options, the empty list.\n  get ${param.name}() { return JSON.parse(this.getAttribute(${attr}) ?? "[]"); }\n`
      + `  set ${param.name}(value) { this.setAttribute(${attr}, JSON.stringify(value)); }`;
  }
  if (param.kind === "flag") {
    return `  get ${param.name}() { return this.hasAttribute(${attr}); }\n  set ${param.name}(value) { this.toggleAttribute(${attr}, Boolean(value)); }`;
  }
  // A number is the number of its attribute, and its default, or 0, without one.
  if (param.kind === "number") {
    // An optional number of a field is null without its attribute (F1987-6.39).
    if (param.optional) {
      return `  get ${param.name}() { const value = this.getAttribute(${attr}); return value === null ? null : Number(value); }\n`
        + `  set ${param.name}(value) { if (value === null) this.removeAttribute(${attr}); else this.setAttribute(${attr}, String(value)); }`;
    }
    return `  get ${param.name}() { const value = this.getAttribute(${attr}); return value === null ? ${param.default ?? 0} : Number(value); }\n`
      + `  set ${param.name}(value) { this.setAttribute(${attr}, String(value)); }`;
  }
  // An element name, a tone and an optional text are null without their attribute; a dot without its tone keeps its default fill.
  if (param.kind === "element" || param.kind === "tone" || param.kind === "value" || param.optional) {
    return `  get ${param.name}() { return this.getAttribute(${attr}); }\n`
      + `  set ${param.name}(value) { if (value === null) this.removeAttribute(${attr}); else this.setAttribute(${attr}, value); }`;
  }
  return `  // default: an element without its ${kebab(param.name)} attribute takes the declared default of the parameter.\n  get ${param.name}() { return this.getAttribute(${attr}) ?? ${JSON.stringify(param.default ?? "")}; }\n`
    + `  set ${param.name}(value) { this.setAttribute(${attr}, value); }`;
}

/** The statements of the draw method of a field element: the page factory of the field. */
function pluginFieldDraw(component) {
  const kit = component.targets.page.kit;
  // The kit factory of a field draws no element name, so the element sets the one of its attribute, as a kit text does (F1987-7.74).
  if (component.parts.kind === "field" && kit !== undefined) {
    const options = pageOptions(component).filter((param) => param.name !== component.element).map((param) => `${param.name}: this.${param.name}`);
    return [`    const el = ${PLUGIN_SHAPES[component.family]}.${kit}(doc, { ${options.join(", ")} });`,
      `    if (this.${component.element} !== null) el.dataset.expose = this.${component.element};`, "    return el;"];
  }
  const options = pageOptions(component).map((param) => `${param.name}: this.${param.name}`);
  return [`    return ${PLUGIN_SHAPES[component.family]}.${component.name}Element(doc, { ${options.join(", ")} });`];
}

/** The statements of the draw method of an element: the part of the page factory, with the press of a button. */
function pluginDraw(component) {
  unwritten(component, "plugin");
  const factory = `${PLUGIN_SHAPES[component.family]}.${component.name}Element`;
  if (component.parts.kind === "space") return [`    return ${factory}(doc);`];
  // An icon passes the markup of its declared icon at its stroke, which the runtime reads (F1987-7.87).
  if (component.parts.kind === "icon" && component.parts.icon !== undefined) {
    return [`    return ${factory}(doc, { ${component.parts.icon}: this.${component.parts.icon}, iconOf: (name, stroke) => this.iconOf(name, stroke) });`];
  }
  if (component.parts.kind === "icon") return [`    return ${factory}(doc, { icon: this.iconOf(${JSON.stringify(component.look.icon)}, ${JSON.stringify(component.look.stroke)}) });`];
  // A dot passes every parameter by its name in one object, as its page factory takes them: a tone, or an element name, a label and an
  // item.
  if (component.parts.kind === "dot") {
    return [`    return ${factory}(${["doc", ...(component.params.length === 0 ? [] : [`{ ${component.params.map((param) => `${param.name}: this.${param.name}`).join(", ")} }`])].join(", ")});`];
  }
  // A range draws the page factory of its options, as a field does.
  if (component.parts.kind === "field" || component.parts.kind === "range") return pluginFieldDraw(component);
  if (component.parts.kind === "row" && rowChildren(component) !== undefined) throw new Error(`${SPEC}: component ${component.name}: the plugin binding takes no row of nested parts yet`);
  if (component.parts.kind === "row") {
    // A row holds the children of the element in its slot; its flags and its label are the options of the page factory, a row of a
    // label and no element name names its group by the attribute of the label, and a row of an element is named by its element (F1987-7.83).
    const options = [...paramsOf(component, "flag"), ...(component.parts.label === undefined ? [] : [{ name: component.parts.label }])].map((param) => `${param.name}: this.${param.name}`);
    return [`    const root = ${factory}(doc${options.length === 0 ? "" : `, { ${options.join(", ")} }`});`, `    root.append(doc.createElement("slot"));`, "    return root;"];
  }
  const element = component.params.find((param) => param.name === component.element);
  const kit = component.targets.page.kit;
  if (component.parts.kind === "radios") {
    // The radios report an error as the event part-error and a press as the event choose with the value of the radio.
    const { options, now, item } = component.parts;
    const args = component.params.filter((param) => ["text", "flag"].includes(param.kind)).map((param) => `${param.name}: this.${param.name}`);
    return [
      `    const { box, segments } = ${PLUGIN_SHAPES[component.family]}.${kit}(doc, { ${[...args, `${options}: this.${options}`, `${now}: this.chosenValue(this.${options}, this.${now})`, "report: (text) => this.reportError(text)"].join(", ")} });`,
      `    if (this.${element.name} !== null) box.dataset.expose = this.${element.name};`,
      `    for (const { el } of segments) if (this.${item.element} !== null) el.dataset.expose = this.${item.element};`,
      "    this.chooseOn(segments);",
      "    return box;",
    ];
  }
  if (component.parts.kind === "select") return pluginSelectDraw(component);
  if (kit !== undefined) {
    // The kit factory draws no element name, so the element sets the one of its attribute (S1).
    const options = component.params.filter((param) => ["text", "flag", "choice"].includes(param.kind)).map((param) => `${param.name}: this.${param.name}`);
    const lines = [`    const el = ${PLUGIN_SHAPES[component.family]}.${kit}(doc, { ${options.join(", ")} });`];
    if (element !== undefined) lines.push(`    if (this.${element.name} !== null) el.dataset.expose = this.${element.name};`);
    lines.push(`    return ${pressed(component) ? "this.pressOn(el)" : "el"};`);
    return lines;
  }
  // The page factory of an import-free file takes the markup of an icon from the element, which draws it with iconOf (F1987-7.115).
  const iconStroke = (param) => component.parts.kind === "button" ? (childrenOf(component) ?? []).find((child) => child.kind === "icon" && child.icon === param.name)?.look.stroke ?? "design" : "design";
  const markupOf = (param) => (param.kind === "icon" && FAMILIES[component.family]?.page === "packages/workbench/components-form.js"
    ? `${param.name}: this.${param.name} === null ? null : this.iconOf(this.${param.name}, ${JSON.stringify(iconStroke(param))})`
    : `${param.name}: this.${param.name}`);
  const call = `${factory}(doc, { ${pageOptions(component).filter((param) => param.kind !== "depth").map(markupOf).join(", ")} })`;
  return [`    return ${pressed(component) ? `this.pressOn(${call})` : call};`];
}

/**
 * The statements of the draw method of the element of a select (F1987-6.29): the page factory with the declared design icons of the
 * chevron and the check at their strokes and the chrome metrics of the gap and the edge, which the runtime reads and reports when they are
 * undeclared; the box and each option carry their element names, a choice of a new value is the event choose with its value, a report the
 * event part-error, and now is the choice whose value reads as the attribute.
 */
function pluginSelectDraw(component) {
  const { options, now, chevron, item } = component.parts;
  const current = component.parts.value?.element;
  const { gap, edge } = component.parts.list.look;
  const kit = component.targets.page.kit;
  const value = (name) => `${name}: this.${name}`;
  const args = [
    ...(kit === undefined ? [value(component.element), value(item.element), ...(current === undefined ? [] : [value(current)])] : []),
    ...component.params.filter((param) => ["text", "flag"].includes(param.kind)).map((param) => value(param.name)),
    value(options),
    `${now}: this.chosenValue(this.${options}, this.${now})`,
    "report: (text) => this.reportError(text)",
    `chevron: this.iconOf(${JSON.stringify(chevron.icon)}, ${JSON.stringify(chevron.stroke)})`,
    `check: this.iconOf(${JSON.stringify(item.check.icon)}, ${JSON.stringify(item.check.stroke)})`,
    `gap: this.metricOf(${JSON.stringify(gap)})`,
    `edge: this.metricOf(${JSON.stringify(edge)})`,
    "choose: (value) => this.chooseValue(value)",
    // The kit factory draws no element name, so the element completes each option with the one of its attribute (S1).
    ...(kit === undefined ? [] : [`option: (each) => { if (this.${item.element} !== null) each.dataset.expose = this.${item.element}; }`]),
  ];
  return [
    `    const { ${kit === undefined ? "wrap" : `wrap, box${current === undefined ? "" : ", shown"}`} } = ${PLUGIN_SHAPES[component.family]}.${kit ?? `${component.name}Element`}(doc, {`,
    ...args.map((arg) => `      ${arg},`),
    "    });",
    ...(kit === undefined ? [] : [`    if (this.${component.element} !== null) box.dataset.expose = this.${component.element};`,
      ...(current === undefined ? [] : [`    if (this.${current} !== null) shown.dataset.expose = this.${current};`])]),
    "    return wrap;",
  ];
}

/**
 * The custom element of a component in ui-elements.js: a function of the base class of the file to the class of the element, which the
 * file defines under the element name. The element draws its part with the page factory, so the plugin draws the shape of the page.
 */
function pluginElement(component) {
  const params = pluginParams(component);
  const list = (names) => `[${names.map((name) => JSON.stringify(name)).join(", ")}]`;
  const required = params.filter((param) => param.kind === "element" && !param.optional);
  return [
    `/** <${elementTag(component)}>: ${component.summary}. */`,
    `ELEMENTS.set(${JSON.stringify(elementTag(component))}, (Base) => class extends Base {`,
    `  static observedAttributes = ${list(params.map((param) => kebab(param.name)))};`,
    `  static required = ${list(required.map((param) => kebab(param.name)))};`,
    ...params.map(pluginProperty),
    "  draw(doc) {",
    ...pluginDraw(component),
    "  }",
    "});",
  ].join("\n");
}

/** The TypeScript declarations of the element of a component: its properties, its events and its entry of the tag names. */
function pluginTypes(component) {
  const type = elementType(component);
  const tag = elementTag(component);
  const typeOf = (param) => {
    if (param.kind === "flag") return "boolean";
    if (param.kind === "number") return param.optional ? "number | null" : "number";
    if (param.kind === "tone") return `${Object.keys(param.tones).map((tone) => JSON.stringify(tone)).join(" | ")} | null`;
    if (param.kind === "choice") return param.values.map((value) => JSON.stringify(value)).join(" | ");
    if (param.kind === "options") return `{ value: string | number; text: string; ${component.parts.kind === "select" ? "hint" : "icon"}?: string }[]`;
    return param.kind === "element" || param.optional ? "string | null" : "string";
  };
  const lines = [`/** <${tag}>: ${component.summary}. */`, `export interface ${type}Element extends HTMLElement {`,
    ...pluginParams(component).map((param) => `  ${param.name}: ${typeOf(param)};`)];
  const events = pressed(component);
  if (events) {
    lines.push(
      `  addEventListener<K extends keyof ${type}EventMap>(type: K, listener: (this: ${type}Element, event: ${type}EventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;`,
      "  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;",
    );
  }
  lines.push("}");
  if (events && ["radios", "select"].includes(component.parts.kind)) {
    const one = component.parts.kind === "radios" ? "radio" : "option";
    lines.push(`/** The events of <${tag}>: choose, with the value of the ${one} that the person chooses, and part-error, with an error text. */`,
      `export interface ${type}EventMap extends HTMLElementEventMap {`, "  choose: CustomEvent<string | number>;", '  "part-error": CustomEvent<string>;', "}");
  } else if (events) {
    lines.push(`/** The events of <${tag}>: press, when the person presses it. */`, `export interface ${type}EventMap extends HTMLElementEventMap {`,
      "  press: CustomEvent<null>;", "}");
  }
  lines.push("declare global {", "  interface HTMLElementTagNameMap {", `    ${JSON.stringify(tag)}: ${type}Element;`, "  }", "}");
  return lines.join("\n");
}

// ---- targets -------------------------------------------------------------------------------------------------------------------------

/** A comment line in the syntax of a file. */
const commentLine = (style, text) => (style === "css" ? `/* ${text} */` : `// ${text}`);

/**
 * The targets that the writers fill: for each, the file of a family, its comment syntax and the text of a component in it. The order is
 * the order in which the findings name them.
 */
/**
 * The writer write with a comment line first that names each context flag of the part as the flag of its holder, in the comment style
 * of its file, so the line joins the doc comment of the factory, the method or the component (F1987-6.87).
 */
/**
 * text in the form of rustfmt of the toolchain of rust-toolchain.toml (edition 2024), so a written block keeps the form that
 * make check-rust-format wants whatever widths its writer measured: the writers lay most lines out themselves, and rustfmt settles a
 * line that they did not measure, as a long condition of when or a tuple of a match arm. A text that rustfmt cannot read is returned
 * as it is, so the compiler names its error.
 */
let rustfmtRun;
function rustFormatted(text) {
  if (rustfmtRun === undefined) {
    const channel = /channel = "([^"]+)"/.exec(readFileSync(join(ROOT, "rust-toolchain.toml"), "utf8"))[1];
    rustfmtRun = [["rustfmt", []], [join(process.env.HOME ?? "", ".cargo", "bin", "rustup"), ["run", channel, "rustfmt"]]]
      .find(([command, prefix]) => spawnSync(command, [...prefix, "--version"], { cwd: ROOT, encoding: "utf8" }).status === 0) ?? null;
    if (rustfmtRun === null) throw new Error(`no rustfmt of the toolchain ${channel}: install it with rustup component add rustfmt`);
  }
  const [command, prefix] = rustfmtRun;
  const done = spawnSync(command, [...prefix, "--edition", "2024", "--emit", "stdout"], { cwd: ROOT, input: `${text}\n`, encoding: "utf8" });
  return done.status === 0 ? done.stdout.replace(/\n$/, "") : text;
}

const contextNamed = (write, style) => (component) => {
  const text = write(component);
  const flags = component.params.filter((param) => param.kind === "flag" && param.context === true).map((param) => param.name);
  return flags.length === 0 ? text
    : `${style} ${flags.join(" and ")} ${flags.length === 1 ? "is the flag" : "are the flags"} of its holder, which the caller passes; nothing is inherited.\n${text}`;
};

/** A component, or a family name that stands for a component of that family without a files map. */
const asComponent = (component) => (typeof component === "string" ? { name: component, family: component } : component);

export const TARGETS = Object.freeze([
  { target: "page", file: (component) => componentFile(asComponent(component), "page"), comment: "js", write: contextNamed(pageFactory, "//") },
  { target: "page", file: (component) => componentFile(asComponent(component), "css"), comment: "css", write: pageRules },
  { target: "mygo", file: (component) => componentFile(asComponent(component), "mygo"), comment: "go", pad: true, write: contextNamed(goMethod, "//") },
  { target: "gpuikit", file: (component) => componentFile(asComponent(component), "gpuikit"), comment: "rust", pad: true, write: contextNamed((component) => rustFormatted(rustComponent(component)), "///") },
  { target: "plugin", file: (component) => pluginFile("ui-elements.js")(asComponent(component).family), comment: "js", write: pluginElement },
  { target: "plugin", file: (component) => pluginFile("ui-elements.d.ts")(asComponent(component).family), comment: "js", write: pluginTypes },
]);

const BEGIN = "generated:begin";
const END = "generated:end";
const beginLine = (style, component) =>
  commentLine(style, `${BEGIN} ${component.name} by scripts/generate-components.mjs from ${specFile(component.family)}; edit the spec, not this block`);
const endLine = (style, name) => commentLine(style, `${END} ${name}`);

/** The generated blocks of a text: name → {start, end}, the line indexes of its two marker lines. Refuses an unpaired marker. */
export function blocksOf(text, path) {
  const lines = text.split("\n");
  const blocks = new Map();
  let open = null;
  lines.forEach((line, index) => {
    const marker = /(?:\/\/|\/\*)\s*generated:(begin|end) (\w+)/.exec(line);
    if (marker === null) return;
    const [, kind, name] = marker;
    if (kind === "begin") {
      if (open !== null) throw new Error(`${path}:${index + 1}: the block ${name} begins inside the block ${open.name}`);
      if (blocks.has(name)) throw new Error(`${path}:${index + 1}: the block ${name} stands twice`);
      open = { name, start: index };
    } else {
      if (open?.name !== name) throw new Error(`${path}:${index + 1}: the block ${name} ends without its begin`);
      blocks.set(name, { start: open.start, end: index });
      open = null;
    }
  });
  if (open !== null) throw new Error(`${path}:${open.start + 1}: the block ${open.name} has no end`);
  return blocks;
}

/**
 * The spec of the family files: path → {family, components}. Refuses a file whose family is not its name and a component of another
 * family, and returns {components} in the order of the paths, which readSpec reads.
 */
export function readFamilies(files) {
  const components = [];
  for (const [path, spec] of Object.entries(files).sort(([a], [b]) => a.localeCompare(b))) {
    const family = /([^/]+)\.json$/.exec(path)?.[1];
    if (spec.family !== family) throw new Error(`${path}: the file names the family ${spec.family}; the file of a family is ${specFile("<family>")}`);
    for (const component of spec.components) {
      if (component.family !== family) throw new Error(`${path}: the component ${component.name} has the family ${component.family}`);
      components.push(component);
    }
  }
  return { components };
}

/** The spec as the repository holds it under root. */
export function repositorySpec(root = ROOT) {
  const read = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
  const names = readdirSync(join(root, SPEC_DIR)).filter((name) => name.endsWith(".json"));
  return readSpec(readFamilies(Object.fromEntries(names.map((name) => [`${SPEC_DIR}/${name}`, read(`${SPEC_DIR}/${name}`)]))), read(DECLARATION));
}

/**
 * Compares the generated blocks of every target file under root with what the writers give for components. Returns {files, findings}:
 * files maps each target file to its text with every block written, and findings names each block that differs, is missing, or stands
 * in a file without a component of that name.
 */
export function componentOutputs(components, root = ROOT) {
  const byFile = new Map();
  for (const target of TARGETS) {
    for (const component of components) {
      const path = target.file(component);
      // A family that a workbench does not draw has no file of that workbench.
      if (path === null) continue;
      if (!byFile.has(path)) byFile.set(path, { comment: target.comment, pad: target.pad === true, components: [] });
      byFile.get(path).components.push({ component, text: target.write(component) });
    }
  }
  const files = {};
  const findings = [];
  for (const [path, { comment, pad, components: wanted }] of byFile) {
    let text;
    try {
      text = readFileSync(join(root, path), "utf8");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      findings.push(`${path}: the file is missing; it holds the generated blocks of ${wanted.map(({ component }) => component.name).join(", ")}`);
      continue;
    }
    const lines = text.split("\n");
    const blocks = blocksOf(text, path);
    // The hand code above the first block is the header of the file: a trait that it imports needs no `as _` import in a block.
    const header = lines.slice(0, Math.min(...[...blocks.values()].map((block) => block.start), lines.length)).join("\n");
    // Replaces the blocks from the last to the first, so the line indexes of the earlier blocks stay.
    const replaced = [...lines];
    const order = [...wanted].map((entry) => ({ ...entry, block: blocks.get(entry.component.name) }));
    // A Rust module imports each trait once: a trait that the header names, or an earlier block of the file imports, is no `_` import
    // of a later block, and FontStack is named by the header when the header imports it.
    const keptBodies = new Map();
    if (comment === "rust") {
      const seen = new Set(BLOCK_TRAITS.filter((trait) => new RegExp(`\\b${trait}\\b`).test(header)));
      const headerFontStack = /use[^;]*\bFontStack\b[^;]*;/.test(header);
      for (const { component, text: body, block } of order.filter((entry) => entry.block !== undefined).sort((a, b) => a.block.start - b.block.start)) {
        const named = headerFontStack ? body.replaceAll("crate::components::FontStack::", "FontStack::") : body;
        keptBodies.set(component.name, withoutRepeatedTraits(named, seen));
      }
    }
    for (const { component, block } of order) {
      if (block === undefined) findings.push(`${path}: the generated block ${component.name} is missing; mark its place with ${BEGIN} and ${END} lines`);
    }
    for (const name of blocks.keys()) {
      if (!wanted.some(({ component }) => component.name === name)) findings.push(`${path}: the generated block ${name} names no component of ${SPEC}`);
    }
    for (const { component, text: body, block } of order.filter((entry) => entry.block !== undefined).sort((a, b) => b.block.start - a.block.start)) {
      // A block of Go or Rust keeps a blank line inside each marker, so the formatter keeps it and no marker joins a documentation comment.
      const kept = keptBodies.get(component.name) ?? body;
      const inner = pad ? ["", ...kept.split("\n"), ""] : kept.split("\n");
      const written = [beginLine(comment, component), ...inner, endLine(comment, component.name)];
      const tracked = replaced.slice(block.start, block.end + 1);
      if (tracked.join("\n") !== written.join("\n")) {
        findings.push(`${path}: the generated block ${component.name} differs from ${specFile(component.family)}; node scripts/generate-components.mjs writes it`);
      }
      replaced.splice(block.start, block.end - block.start + 1, ...written);
    }
    files[path] = replaced.join("\n");
  }
  for (const [path, text] of Object.entries(specKindFiles(components))) {
    let held = null;
    try {
      held = readFileSync(join(root, path), "utf8");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
    if (held !== text) findings.push(`${path}: the drawers of the spec kinds differ from ${SPEC}; node scripts/generate-components.mjs writes them`);
    files[path] = text;
  }
  findings.push(...specDrawerFindings(root));
  return { files, findings };
}

/** One finding per generated block under root that differs from the spec, is missing, or names no component. */
export function componentFindings(root = ROOT) {
  return componentOutputs(repositorySpec(root), root).findings;
}

/** The files of the drawers of the spec kinds (docs/spec/spec-renderer.md), which the generator writes whole. */
export const SPEC_KIND_FILES = Object.freeze({
  mygo: "packages/workbench-mygo/src/spec_kinds.go",
  gpuikit: "packages/workbench-gpuikit/src/components_spec_kinds.rs",
  page: "packages/workbench/spec-kinds.js",
  kit: "packages/plugin-api/ui-kinds.js",
});

// The generic kinds that the renderer resolves and that draw no element of their own: Each draws its item once per element of its array.
export const RESOLVED_KINDS = Object.freeze(["Each"]);

const SPEC_KIND_HEADER = "Code generated by scripts/generate-components.mjs from docs/spec/components; DO NOT EDIT.";

/** Splits a parameter list at its commas outside parentheses and brackets. */
function topLevelPieces(list) {
  const pieces = [];
  let depth = 0;
  let piece = "";
  for (const ch of list) {
    if ("([<".includes(ch)) depth += 1;
    if (")]>".includes(ch)) depth -= 1;
    if (ch === "," && depth === 0) {
      pieces.push(piece.trim());
      piece = "";
    } else piece += ch;
  }
  if (piece.trim() !== "") pieces.push(piece.trim());
  return pieces;
}

/** The element param that names the node itself: the first element param of the component. */
const ownElement = (component) => component.params.find((param) => param.kind === "element")?.name;

/** The event of the node that a component runs: select for a choice of radios, press otherwise. */
const specEvent = (component) => (component.parts.kind === "radios" ? "select" : "press");

/** The Go argument of the draw method of component for its parameter name of type type, read from the drawn node n. */
/** The param of component of name, or undefined. */
const specParam = (component, name) => component.params.find((param) => param.name === name);

/** The value of host of the length default of the param name of component, a theme length or a step, or undefined for a required one. */
function specLengthDefault(component, name, host) {
  const value = specParam(component, name)?.default;
  if (value === undefined) return undefined;
  if (value === "bw") return host === "mygo" ? "s.palette.BorderWidth" : "look.palette.bw";
  if (isStep(value)) return host === "mygo" ? `s.step(${JSON.stringify(value)})` : `look.step(${JSON.stringify(value)})`;
  throw new Error(`${component.name}: the length default ${value} of ${name} has no value in ${host}`);
}

/** The theme token that a missing color prop of the param name of component reads, or undefined for a required one. */
const specColorDefault = (component, name) => {
  const value = specParam(component, name)?.default;
  return value === undefined ? undefined : JSON.stringify(value);
};

/**
 * The props of component that a spec node of its kind must hold or that name a theme token: a param without a default is required,
 * except a flag (false), an element (a part name), an item (the key of the row), the item text of a row and an optional param; a tone and
 * a choice always have their default.
 */
export function specProps(component) {
  const free = ["element", "flag", "item", "children", "tone", "choice"];
  // The value of a field is the draft of its text widget, which no prop holds.
  return component.params.filter((param) => !(component.parts.kind === "field" && param.name === component.parts.value))
    .map((param) => ({ name: param.prop ?? param.name, kind: param.kind, required: param.default === undefined && param.optional !== true && !free.includes(param.kind) && param.name !== "item" }))
    .filter((prop) => prop.required || prop.kind === "color");
}

/** The text default of the param name of component, or undefined when it has none or an empty one. */
const specTextDefault = (component, name) => {
  const value = specParam(component, name)?.default;
  return typeof value === "string" && value !== "" ? JSON.stringify(value) : undefined;
};

/** The prop of a spec node that the param name of component reads: its prop, else its name. */
const specPropName = (component, name) => specParam(component, name)?.prop ?? name;

export function goSpecArg(component, name, type) {
  const prop = JSON.stringify(specPropName(component, name));
  const event = JSON.stringify(specEvent(component));
  if (name === "c" && type === "*ui.Context") return "c";
  // The value of a field of a spec node is the draft of its text widget, which the surface keeps (docs/spec/spec-renderer.md#local-input).
  if (type === "*string" && component.parts.kind === "field" && name === component.parts.value) return "s.specDraft(n)";
  // A number of a field, its rows, is a whole number, 0 while the prop is missing.
  if (type === "int" && specParam(component, name)?.kind === "number") return `specCount(n, ${prop})`;
  if (type === "string") {
    if (name === "command") return `specCommand(n, ${event})`;
    if (name === "item") return "n.Item";
    if (name === ownElement(component)) return "n.Expose";
    if (component.params.some((param) => param.name === name && param.kind === "element")) return `specName(n, ${prop})`;
    // A text of the clock is the label that the host draws from its frame clock, which wakes the host at its next change (F1987-6.98).
    if (specParam(component, name)?.clock === true) return "s.specClock(n)";
    const fallback = specTextDefault(component, name);
    return fallback === undefined ? `specText(n, ${prop})` : `specTextOr(n, ${prop}, ${fallback})`;
  }
  if (name === "params" && type === "any") return `specParams(n, ${event})`;
  // A context flag of a name is set by its prop or by a holder that provides that context (F1987-6.97).
  const context = specParam(component, name)?.context;
  if (type === "bool" && typeof context === "string") return `specFlag(n, ${prop}) || specContext(n, ${JSON.stringify(context)})`;
  if (type === "bool") return `specFlag(n, ${prop})`;
  // The blocks of a text of runs are read from the value of the prop by the reader generated with the component (F1987-6.96).
  if (type === `[]${component.name}Block`) return `${component.name}Blocks(n.Props[${prop}])`;
  // A row that wraps at a basis takes each item apart; a spec node gives its children as one item.
  if ((type === "func()" || type === "...func()") && specSlotless(component, name)) return "func() {}";
  if (type === "func()" || type === "...func()") return "children";
  // The children of a spec node draw alike under the hover of the row of a group (F1987-34.21).
  if (type === "func(hovered bool)") return "func(bool) { children() }";
  if (type === "[]RadioChoice") return `specChoices(n, ${prop})`;
  if (type === "*string") return `specNow(n, ${prop})`;
  if (type === "*float64") return `specFraction(n, ${prop})`;
  // A spec node runs no callback of a range; its press reads the range (F1987-30.12).
  if (type === "func(value float64, done bool)") return "nil";
  if (type === "float32" && (name === "width" || name === "height")) return `specAxis(n, "size", ${name === "width" ? 0 : 1})`;
  // A number of the spec (the time of a countdown) reads as a length does, 0 when the node gives none.
  if (type === "float64") return `float64(specLength(n, ${prop}))`;
  if (type === "float32") {
    const fallback = specLengthDefault(component, name, "mygo");
    return fallback === undefined ? `specLength(n, ${prop})` : `specLengthOr(n, ${prop}, ${fallback})`;
  }
  if (type === "ui.Color") {
    const fallback = specColorDefault(component, name);
    return fallback === undefined ? `specColor(s, n, ${prop})` : `specColorOr(s, n, ${prop}, ${fallback})`;
  }
  if (type === "func(value string) map[string]any") return "specSelect(n)";
  if (type === "int" && specParam(component, name)?.kind === "depth") return `specDepth(n, ${prop})`;
  // An optional number of mygo is 0 while it is absent, as the rows of a field of one line (F1987-7.74).
  if (type === "int" && specParam(component, name)?.kind === "number") return `specInt(n, ${prop})`;
  // The highlight of a spec node is its flag highlighted; a spec surface moves no keyboard highlight of its own.
  if (type === "func(ui.Element) bool" && specParam(component, "highlighted")?.kind === "flag") return 'specHighlight(n, "highlighted")';
  // A spec node holds no state across frames, so a column of scroll of a spec surface starts at its top in each frame (F1987-8.81).
  if (type === "*ui.ScrollState") return "&ui.ScrollState{}";
  // A flag that checks the value of a field is the flag of its prop on a spec node, whatever the value (F1987-7.79).
  if (type === "func(string) bool" && name.endsWith("Of") && specParam(component, name.slice(0, -2))?.kind === "flag") {
    return `func(string) bool { return specFlag(n, ${JSON.stringify(specPropName(component, name.slice(0, -2)))}) }`;
  }
  throw new Error(`${component.name}: the mygo parameter ${name} of type ${type} has no reading from a spec node`);
}

/** The Go statement that draws component for the drawn node n, from the signature that goMethod emits. */
function goSpecCall(component) {
  const text = goMethod(component);
  const signature = new RegExp(`^func (\\(s \\*Shell\\) )?${component.name}\\((.*?)\\)(?: ui\\.Element| \\(ui\\.Element, int\\))? \\{$`, "m").exec(text);
  if (signature === null) throw new Error(`${component.name}: the mygo writer emits no draw function of its name`);
  const args = [];
  let waiting = [];
  for (const piece of topLevelPieces(signature[2])) {
    const space = piece.indexOf(" ");
    if (space < 0) {
      waiting.push(piece);
      continue;
    }
    const type = piece.slice(space + 1);
    for (const name of [...waiting, piece.slice(0, space)]) args.push(goSpecArg(component, name, type));
    waiting = [];
  }
  const call = `${signature[1] === undefined ? "" : "s."}${component.name}(${args.join(", ")})`;
  // A List draws the rows of its window through the list of its host, each in its row box, in its box (docs/spec/spec-renderer.md#windowed-lists).
  if (component.parts.rows !== undefined) {
    return `s.specList(c, n, func(rows func()) { ${call.replace(/\bchildren\b/, "rows")} }, func(c *ui.Context, row func()) ui.Element { return s.${component.parts.rows}(c, row) })`;
  }
  // A field commits its draft by the keys and the blur of its text widget through the surface (docs/spec/spec-renderer.md#generic-kinds).
  // A field of a suggestion list shows the suggestions of its surface in it.
  if (component.parts.kind !== "field") return call;
  // A spin button also returns the step of its keys, which a spec node runs no command of, so the surface keeps its element only (F1987-7.83).
  // gofmt breaks the closure into its lines inside the drawer of the kind.
  if (component.role === "spinbutton") return `s.specField(c, n, func() ui.Element {\n\t\t\t// silent: a spec node runs no command of the step of the keys, so only the field is kept.\n\t\t\tfield, _ := ${call}\n\t\t\treturn field\n\t\t}(), ${component.parts.suggest === undefined ? "nil" : `s.${component.parts.suggest}`})`;
  return `s.specField(c, n, ${call}, ${component.parts.suggest === undefined ? "nil" : `s.${component.parts.suggest}`})`;
}

const rustCamel = (name) => name.replace(/_([a-z])/g, (_, ch) => ch.toUpperCase());

/** The Rust argument of the new function of component for its parameter name of type type, read from the drawn node n. */
export function rustSpecArg(component, name, type) {
  const prop = JSON.stringify(specPropName(component, rustCamel(name)));
  if (name === "binder" && type === "&Rc<Binder>") return "&binder";
  // A writer names a look it does not read _look; it still takes the look of the frame.
  if ((name === "look" || name === "_look") && type === "FrameLook") return "look";
  // A text of runs is keyed by the drawn path of its node (F1987-6.96).
  if (name === "id" && component.parts.kind === "rich") return "n.path.clone()";
  if (type === "impl Into<SharedString>" && component.parts.kind === "field" && rustCamel(name) === component.parts.value) return "n.draft.clone()";
  if (type === "impl Into<SharedString>") {
    if (name === "item") return "n.item.clone()";
    if (rustCamel(name) === ownElement(component)) return "n.expose.clone()";
    if (component.params.some((param) => param.name === rustCamel(name) && param.kind === "element")) return `spec_name(n, ${prop})`;
    // A text of the clock is the label that the host draws from its frame clock (F1987-6.98).
    if (specParam(component, rustCamel(name))?.clock === true) return "spec_clock(n, window, cx)";
    const fallback = specTextDefault(component, rustCamel(name));
    return fallback === undefined ? `spec_text(n, ${prop})` : `spec_text_or(n, ${prop}, ${fallback})`;
  }
  const context = specParam(component, rustCamel(name))?.context;
  if (type === "bool" && typeof context === "string") return `spec_flag(n, ${prop}) || spec_context(n, ${JSON.stringify(context)})`;
  if (type === "bool") return `spec_flag(n, ${prop})`;
  // The blocks of a text of runs are read by the reader generated with it (F1987-6.96).
  if (type === `Vec<${rustType(component.name)}Block>`) return `crate::${componentFile(component, "gpuikit").replace(/^.*\//, "").replace(/\.rs$/, "")}::${rustSnake(component.name)}_blocks(n.props.get(${prop}))`;
  // The input state of a field of a spec node, which the window keeps under the drawn path of the node.
  if (type === "&gpui_kit::Entity<gpui_kit::base::input::InputState>" || type === "&Entity<InputState>") {
    return `&spec_input(&press, n, ${JSON.stringify(specPropName(component, component.parts.placeholder ?? "hint"))}, window, cx)`;
  }
  // The slider state of a range of a spec node, which the window keeps under the drawn path of the node and which reports the release of
  // a drag to the press of the node with the value (F1987-6.10).
  if (type === "&gpui_kit::Entity<gpui_kit::base::slider::SliderState>" && component.parts.kind === "range") {
    const keys = [component.parts.min, component.parts.max, component.parts.step ?? null, component.parts.value].map((key) => (key === null ? '""' : JSON.stringify(specPropName(component, key))));
    return `&spec_slider(&press, n, ${keys.join(", ")}, window, cx)`;
  }
  if (type === "Option<u32>" && specParam(component, rustCamel(name))?.kind === "number") return `spec_count(n, ${prop})`;
  if (type === "Vec<Choice>") return `spec_choices(n, ${prop})`;
  if (type === "Vec<SelectOption>") return `spec_select_options(n, ${prop})`;
  if (type === "Option<SharedString>") return `spec_optional_text(n, ${prop})`;
  if (type === "u32" && specParam(component, rustCamel(name))?.kind === "depth") return `spec_depth(n, ${prop})`;
  if (type === "Option<f32>") return `spec_fraction(n, ${prop})`;
  if (type === "(Pixels, Pixels)") return `spec_size(n, ${prop})`;
  // A number of the spec (the time of a countdown) reads as a length does, 0 when the node gives none.
  if (type === "f32") return `f32::from(spec_length(n, ${prop}))`;
  if (type === "Pixels") {
    const fallback = specLengthDefault(component, rustCamel(name), "gpuikit");
    return fallback === undefined ? `spec_length(n, ${prop})` : `spec_length_or(n, ${prop}, ${fallback})`;
  }
  if (type === "Rgba") {
    const fallback = specColorDefault(component, rustCamel(name));
    return fallback === undefined ? `spec_color(&look, n, ${prop})` : `spec_color_or(&look, n, ${prop}, ${fallback})`;
  }
  // A spec node holds no state across frames, so a column of scroll of a spec surface starts at its top in each frame (F1987-8.81).
  if (type === "&gpui_kit::ScrollHandle") return "&gpui_kit::ScrollHandle::new()";
  throw new Error(`${component.name}: the gpuikit parameter ${name} of type ${type} has no reading from a spec node`);
}

/** The Rust builder call of component for its method method that takes the parameter name of type type, or null for one it skips. */
function rustSpecBuilder(component, method, name, type) {
  // A builder of an element (part, the count of a bell) takes a child that a spec node gives as its children, not as a prop.
  if (method === "part") return null;
  if (method === "named") return { call: ".named(&binder, n.expose.clone())" };
  if (method === "on_press") return { call: `.on_press(spec_press(&press, n, ${JSON.stringify(specEvent(component))}))` };
  // spec_choose returns the press of a value (spec_surface.rs), which on_choose takes.
  if (method === "on_choose") return { call: ".on_choose(spec_choose(&press, n))" };
  // A switch of a spec node presses its element at each change, as mygo presses it by its name; the surface reads the new state.
  if (method === "on_change" && type === "Change<bool>") {
    return { call: `.on_change({ let pressed = spec_press(&press, n, ${JSON.stringify(specEvent(component))}); Rc::new(move |_: bool, window: &mut Window, cx: &mut App| pressed(window, cx)) })` };
  }
  // A command is data that a host model gives (F2083); a spec node runs its press through on_press.
  if (method === "command") return null;
  // The hold of an object reports to the model of its host, as a toast to the shell; a spec node holds nothing (F1987-25.29).
  if (method === "hold") return null;
  // The focus handle of a part is the keyboard focus of a host list; a spec node shows its highlight by its flag.
  if (method === "focus" && type === "FocusHandle") return null;
  // A spec node commits the draft of its field through its surface (spec_input), so it takes no value hook of the caller (F1987-7.76).
  if (method === "on_value") return null;
  // spec_slider of a spec node subscribes to the events of its range itself, so its range takes no change (F1987-30.12).
  if (method === "on_change" && type === "crate::components::RangeChange") return null;
  // A spin button of a spec node runs no step of its keys: a spec node has no command for it (F1987-7.83).
  if (method === "on_step") return null;
  // A spec node holds no scroller of its own, so a followed text of a spec node takes no scroll handle (F1987-36.12).
  if (method === "scrolled_by") return null;
  // A slot child names its builder after its children parameter, which takes one part (F1987-7.38).
  const param = component.params.find((each) => each.name === rustCamel(name)) ?? component.params.find((each) => each.kind === "children" && rustSnake(each.name) === method);
  if (param?.kind === "children" && specSlotless(component, param.name)) return null;
  // A slot of children takes the children of the node in one box, as the count of the bell.
  if (param?.kind === "children") return { call: `.${method}(gpui_kit::div().children(children))` };
  // A value of a builder of a flag, as the disabled of a toggle, is the flag of the node.
  if (param?.kind === "value" && type !== "bool") return { optional: `spec_now(n, ${JSON.stringify(param.name)})` };
  if (type === "impl Into<SharedString>" || type === "bool") return { call: `.${method}(${rustSpecArg(component, name, type)})` };
  // A slot of a button of children takes the children of the node one by one (F1987-7.38).
  if (type === "impl IntoElement" && specParam(component, rustCamel(method))?.kind === "children") return { each: method };
  // Any other element builder, as the end of a menu item, takes a part that its caller draws.
  if (type === "impl IntoElement") return null;
  throw new Error(`${component.name}: the gpuikit builder ${method} has no reading from a spec node`);
}

/** The Rust expression that draws component for the drawn node n, from the component that rustComponent emits. */
function rustSpecCall(component) {
  const text = rustComponent(component);
  const type = rustType(component.name);
  // The path of the component in its module, so the generated file needs no import of its own per component.
  const path = `crate::${componentFile(component, "gpuikit").replace(/^.*\//, "").replace(/\.rs$/, "")}::${type}`;
  if (new RegExp(`^pub struct ${type};$`, "m").test(text)) return `${path}.into_any_element()`;
  const signature = /pub fn new\(([\s\S]*?)\) -> Self/.exec(text);
  if (signature === null) throw new Error(`${component.name}: the gpuikit writer emits no new function`);
  const args = topLevelPieces(signature[1].replace(/\s+/g, " ")).map((piece) => {
    const colon = piece.indexOf(": ");
    return rustSpecArg(component, piece.slice(0, colon), piece.slice(colon + 2));
  });
  const calls = [];
  const optional = [];
  const each = [];
  for (const [, method, name, kind] of text.matchAll(/^ {4}pub fn (\w+)\(mut self, (\w+): ([^)\n]*\)?[^)\n]*)\) -> Self/gm)) {
    const builder = rustSpecBuilder(component, method, name, kind.trim());
    if (builder === null) continue;
    if (builder.each !== undefined) each.push(builder.each);
    else if (builder.call !== undefined) calls.push(builder.call);
    else optional.push(`let part = match ${builder.optional} { Some(value) => part.${method}(value), None => part };`);
  }
  if (new RegExp(`^impl ParentElement for ${type} \\{`, "m").test(text)) calls.push(".children(children)");
  const created = `${path}::new(${args.join(", ")})`;
  const made = each.length === 0 ? created : `children.into_iter().fold(${created}, |part, child| part.${each[0]}(child))`;
  // A List draws the rows of its window through the list of its host, each in its row box, in its box (docs/spec/spec-renderer.md#windowed-lists).
  if (component.parts.rows !== undefined) {
    const rows = `crate::${componentFile(component, "gpuikit").replace(/^.*\//, "").replace(/\.rs$/, "")}::${rustType(component.parts.rows)}`;
    return `spec_list(n, children, window, cx, look, |rows| ${made}${calls.map((each) => (each === ".children(children)" ? ".children(rows)" : each)).join("")}.into_any_element(), |row| ${rows}::new(look).child(row).into_any_element())`;
  }
  const drawn = optional.length === 0 ? `${made}${calls.join("")}.into_any_element()` : `{ let part = ${made}; ${optional.join(" ")} part${calls.join("")}.into_any_element() }`;
  // A field of a suggestion list shows the suggestions of its surface, the drawn rows that are its children, in it.
  if (component.parts.kind === "field" && component.parts.suggest !== undefined) {
    return `spec_suggest_field(&press, n, look, children, ${drawn}, window, cx, |id, anchor, rows| crate::${componentFile(component, "gpuikit").replace(/\.rs$/, "").replace(/^.*\//, "")}::${rustType(component.parts.suggest)}::new(id, anchor, rows, look).named(&binder, spec_suggest_name(n)))`;
  }
  return drawn;
}

/** Splits the parameter list of a page factory at its commas outside braces, parentheses and brackets. */
function pagePieces(list) {
  const pieces = [];
  let depth = 0;
  let piece = "";
  for (const ch of list) {
    if ("({[".includes(ch)) depth += 1;
    if (")}]".includes(ch)) depth -= 1;
    if (ch === "," && depth === 0) {
      pieces.push(piece.trim());
      piece = "";
    } else piece += ch;
  }
  if (piece.trim() !== "") pieces.push(piece.trim());
  return pieces;
}

/** The spec kind that component draws: the kind of a generic component, else its name. */
export const specKindName = (component) => component.kind ?? component.name;

/** The name of the page factory of component: its kit factory, else <name>Element. */
const pageFactoryName = (component) => component.targets.page.kit ?? `${component.name}Element`;

/**
 * The JavaScript argument of the page factory of component for its parameter name, read from the drawn node n with the readers of
 * spec-surface.js; ctx is the context of the renderer, which reports and runs the select of the node.
 */
export function pageSpecArg(component, name) {
  const prop = JSON.stringify(specPropName(component, name));
  if (name === "doc") return "doc";
  // A part creates its own element from doc, so a kind passes no root (F1987-36.08).
  if (name === "root") throw new Error(`${SPEC}: component ${component.name}: a spec kind passes no root`);
  if (name === "report") return "ctx.report";
  if (name === "choose") return "(value) => ctx.select(n, value)";
  const markup = /^iconMarkup(\d*)$/.exec(name);
  if (markup !== null && component.files?.page !== undefined) {
    // The call names the icon by a parameter of the factory, which the drawn node reads as that parameter.
    const call = iconCalls(pageFactoryOfKind(component))[markup[1] === "" ? 0 : Number(markup[1]) - 1];
    return call.replace(/^designIcon\(([A-Za-z_$][\w$]*),/, (whole, icon) => (specParam(component, icon) === undefined ? whole : `designIcon(${pageSpecArg(component, icon)},`));
  }
  const { parts } = component;
  if (parts.kind === "select") {
    if (name === "chevron") return `designIcon(${JSON.stringify(parts.chevron.icon)}, ${JSON.stringify(parts.chevron.stroke)})`;
    if (name === "check") return `designIcon(${JSON.stringify(parts.item.check.icon)}, ${JSON.stringify(parts.item.check.stroke)})`;
    if (name === "gap" || name === "edge") return `parseFloat(CHROME[${JSON.stringify(parts.list.look[name])}])`;
    if (name === "option") return `specOption(n, ${JSON.stringify(parts.item.element)})`;
  }
  // An icon part draws the declared icon of its look, which the spec fixes (F1987-7.87).
  if (parts.kind === "icon" && name === "icon") return `designIcon(${JSON.stringify(component.look.icon)}, ${JSON.stringify(component.look.stroke)})`;
  // A spec node runs no callback of a range; its command reads the range (F1987-30.12).
  if (component.parts.kind === "range" && name === component.parts.change) return "null";
  if (name === "item") return "n.item";
  if (component.parts.kind === "field" && name === component.parts.value) return "n.draft";
  const param = specParam(component, name);
  if (param === undefined) throw new Error(`${component.name}: the page parameter ${name} has no param of the spec`);
  if (param.kind === "element") {
    if (name !== ownElement(component)) return `specName(n, ${prop})`;
    return param.optional ? "specOwn(n)" : "n.expose";
  }
  if (param.kind === "item") return "n.item";
  // A slot of children takes the children of the node together, as the count of the bell.
  // A row of nested parts appends the parts of its slots itself, the children of the node in its trailing slot (F1987-31.01).
  if (param.kind === "children" && rowChildren(component) !== undefined) return specSlotless(component, name) ? "[]" : "children";
  if (param.kind === "children") return "specSlot(doc, children)";
  if (param.kind === "flag" && typeof param.context === "string") return `(specFlag(n, ${prop}) || specContext(n, ${JSON.stringify(param.context)}))`;
  if (param.kind === "flag") return `specFlag(n, ${prop})`;
  if (param.kind === "blocks") return `specBlocks(n, ${prop})`;
  if (param.kind === "depth") return `specDepth(n, ${prop})`;
  if (param.kind === "tone") return `specNow(n, ${prop})`;
  if (param.kind === "options") return `specChoices(n, ${prop})`;
  if (param.kind === "value") return `specChosen(n, ${prop})`;
  if (param.kind === "fraction") return `specFraction(n, ${prop})`;
  if (param.kind === "number") return `specCount(n, ${prop})`;
  if (param.kind === "choice") return param.default === undefined ? `specText(n, ${prop})` : `specTextOr(n, ${prop}, ${JSON.stringify(param.default)})`;
  // A text of the clock is the label that the renderer draws from its frame clock (F1987-6.98).
  if (param.clock === true) return "ctx.clock(n)";
  // A markup icon is the designIcon markup of its declared icon, drawn at the stroke of the icon child that names it (F1987-8.100).
  if (param.markup === true) {
    const child = childrenOf(component).find((each) => each.kind === "icon" && each.icon === name);
    const read = param.default === undefined ? `specText(n, ${prop})` : `specTextOr(n, ${prop}, ${JSON.stringify(param.default)})`;
    return `designIcon(${read}, ${JSON.stringify(child?.look.stroke ?? "icon")})`;
  }
  if (["text", "icon", "svg"].includes(param.kind)) {
    if (param.optional) return `specNow(n, ${prop})`;
    return specTextDefault(component, name) === undefined ? `specText(n, ${prop})` : `specTextOr(n, ${prop}, ${specTextDefault(component, name)})`;
  }
  throw new Error(`${component.name}: the page parameter ${name} of the kind ${param.kind} has no reading from a spec node`);
}

/** The JavaScript expression that draws component for the drawn node n, from the signature of the factory that pageFactory emits. */
function pageSpecCall(component) {
  const factory = pageFactoryName(component);
  const signature = new RegExp(`^export function ${factory}\\((.*)\\) \\{$`, "m").exec(pageFactory(component));
  if (signature === null) throw new Error(`${component.name}: the page writer emits no factory ${factory}`);
  const args = pagePieces(signature[1]).map((piece) => {
    if (!piece.startsWith("{")) return pageSpecArg(component, piece);
    const names = pagePieces(piece.replace(/\s*=\s*\{\}$/, "").replace(/^\{\s*|\s*\}$/g, "")).map((each) => each.replace(/\s*=.*$/, ""));
    return `{ ${names.map((name) => `${name}: ${pageSpecArg(component, name)}`).join(", ")} }`;
  });
  const call = `${factory}(${args.join(", ")})`;
  if (component.parts.kind === "radios") return `specRadios(ctx, n, ${JSON.stringify(component.parts.item.element)}, ${call})`;
  if (component.parts.kind === "select") return `specSelectBox(n, ${JSON.stringify(component.parts.value.element)}, ${call})`;
  // A List draws the rows of its window through the list of its host, each in its row box, in its box (docs/spec/spec-renderer.md#windowed-lists).
  if (component.parts.kind === "row" && component.parts.rows !== undefined) {
    return `specList(ctx, n, ${call}, children, () => ${component.parts.rows}Element(doc))`;
  }
  if (component.parts.kind === "row" && rowChildren(component) === undefined) return `specParent(${call}, children)`;
  if (component.parts.kind === "row") return call;
  // A field of a suggestion list shows the suggestions of its surface in it (docs/spec/spec-renderer.md#generic-kinds).
  if (component.parts.kind === "field" && component.parts.suggest !== undefined) {
    return `specSuggest(ctx, n, ${call}, (rows, mark, pick, hover) => ${component.parts.suggest}Element(doc, { name: specSuggestName(n), rows, mark, pick, hover }))`;
  }
  return call;
}

/** The text of spec-kinds.js: the import of each factory from the page file of its family and one drawer per component. */
function pageSpecKinds(components) {
  const calls = components.map((component) => [component, pageSpecCall(component)]);
  const provides = specProvides(components);
  const provideLines = ["",
    "/**",
    " * Gives each node of tree the contexts of its holders, held, and the nodes under it the contexts that it provides too: a node of a kind",
    " * provides a context while a prop has a value (docs/spec/spec-renderer.md#contexts).",
    " */",
    "export function provideSpecContexts(tree, held = []) {",
    "  for (const n of tree) {",
    "    n.context = held;",
    ...(provides.length === 0 ? ["    provideSpecContexts(n.children, held);"] : ["    const own = [...held];",
      ...provides.map((each) => `    if (n.kind === ${JSON.stringify(each.kind)} && specText(n, ${JSON.stringify(each.prop)}) === ${JSON.stringify(each.value)}) own.push(${JSON.stringify(each.context)});`),
      "    provideSpecContexts(n.children, own);"]),
    "  }",
    "}"];
  const imports = new Map();
  const add = (file, name) => {
    if (!imports.has(file)) imports.set(file, new Set());
    imports.get(file).add(name);
  };
  for (const [component, call] of calls) {
    add(`./${componentFile(component, "page").replace(/^.*\//, "")}`, pageFactoryName(component));
    if (component.parts.kind === "field" && component.parts.suggest !== undefined) add(`./${componentFile(component, "page").replace(/^.*\//, "")}`, `${component.parts.suggest}Element`);
    if (component.parts.rows !== undefined) add(`./${componentFile(component, "page").replace(/^.*\//, "")}`, `${component.parts.rows}Element`);
    for (const [, reader] of call.matchAll(/\b(spec[A-Z]\w*)\(/g)) add("./spec-surface.js", reader);
    if (call.includes("designIcon(")) add("./icons.js", "designIcon");
    if (call.includes("CHROME[")) add("./chrome-metrics.js", "CHROME");
  }
  for (const line of provideLines) {
    for (const [, reader] of line.matchAll(/\b(spec[A-Z]\w*)\(/g)) add("./spec-surface.js", reader);
  }
  const lines = [`// ${SPEC_KIND_HEADER}`, ""];
  for (const file of [...imports.keys()].sort()) lines.push(`import { ${[...imports.get(file)].sort().join(", ")} } from ${JSON.stringify(file)};`);
  lines.push("",
    "/**",
    " * The drawer of each generated component by its name: the kinds that a spec surface draws on the page (docs/spec/spec-renderer.md).",
    " * A drawer takes the document doc, the drawn node n, the elements of its children and the context ctx of the renderer, and returns the",
    " * element that the generated factory of the page creates.",
    " */",
    "export const generatedSpecKinds = () => ({");
  for (const [component, call] of calls) lines.push(`  ${JSON.stringify(specKindName(component))}: (doc, n, children, ctx) => ${call},`);
  lines.push("});", ...provideLines, "");
  return lines.join("\n");
}

// A stack is the top layer of a window that holds the toasts of the workbench, and a countdown is the bar of a toast that the timer of
// the toast drives, so no spec surface draws either; a spec shows a time with ElapsedText.
// A component of the family generic of no kind is a part of a kind (the suggestion list of a TextArea, the row box of a List).
// A column of a scroll parameter keeps its position in a state that its caller holds across frames, which a spec node has none of, so no
// spec surface draws it either (F1987-8.81).
// An image shows the decoded picture that its host holds (F1987-8.62), which no prop of a spec node carries, so no spec surface draws it.
export const SPEC_DRAWN_FAMILIES = (component) => FAMILIES[component.family].mygo !== null && FAMILIES[component.family].gpuikit !== null
  && component.parts.kind !== "stack" && component.parts.kind !== "countdown" && component.parts.kind !== "suggest"
  && component.parts.kind !== "corners" && component.parts.kind !== "plate" && component.parts.kind !== "seam" && component.parts.kind !== "border"
  && component.parts.kind !== "handle" && component.parts.kind !== "image" && !component.params.some((param) => param.kind === "scroll")
  && !(component.family === "generic" && component.kind === undefined);

/**
 * The theme tokens that a color prop of a spec may name, in the order of themeTokens of the declaration: a token that a mode of a theme
 * colors, or that the chrome colors on light and on dark, as the text on the accent (docs/spec/settings.md#theme-tokens).
 */
export function specColorTokens(declaration) {
  const colored = new Set((declaration.themes ?? []).flatMap((theme) => ["dark", "light"].flatMap((mode) => Object.keys(theme[mode] ?? {}))));
  const chrome = declaration.chrome ?? {};
  return (declaration.themeTokens ?? []).map((token) => token.replace(/^--/, ""))
    .filter((token) => colored.has(token) || (chrome[`${token}-on-light`] !== undefined && chrome[`${token}-on-dark`] !== undefined));
}

/**
 * The text of ui-kinds.js of the plugin kit: a builder of each generic kind (docs/spec/spec-renderer.md#generic-kinds). A kind of children
 * takes them as a container of ui-builder.js does, List is the builder of ui-builder.js, Each takes its items and its item, and any other
 * kind takes its props.
 */
function kitSpecKinds(components) {
  // The suggestion list is a part of TextArea, no kind of its own.
  const generic = components.filter((component) => component.family === "generic" && component.kind !== undefined);
  const lines = [`// ${SPEC_KIND_HEADER}`, "", 'import { List, kind, node } from "./ui-builder.js";', "",
    "const isPlain = (value) => value !== null && typeof value === \"object\" && !Array.isArray(value) && value.kind === undefined;", "",
    "/** A kind of children: an optional first argument holds its props, as {props, ...members}. */",
    "const container = (name) => (first, ...rest) => (isPlain(first) ? node(name, first, rest) : node(name, {}, [first, ...rest]));", "",
    "export { List };", ""];
  for (const component of generic) {
    if (component.kind === "List") continue;
    const children = component.params.some((param) => param.kind === "children");
    lines.push(`/** ${component.summary.replace(/^./, (ch) => ch.toUpperCase())}. */`,
      `export const ${component.kind} = ${children ? "container" : "kind"}(${JSON.stringify(component.kind)});`, "");
  }
  lines.push("/** Draws item once per element of items, an array value, with the element as the row item:. */",
    "export const Each = ({ items, item }) => node(\"Each\", { props: { items }, item });", "");
  return lines.join("\n");
}

/**
 * The contexts that the kinds of components provide, each {kind, prop, value, context}: a node of the kind provides the context to the
 * nodes under it while its prop has the value (F1987-6.97).
 */
export const specProvides = (components) => components.flatMap((component) => (component.provides ?? [])
  .map((each) => ({ kind: specKindName(component), prop: specPropName(component, each.param), value: each.value, context: each.context })));

/** The two files of the drawers of the spec kinds for components: path → text. */
export function specKindFiles(components, declaration = JSON.parse(readFileSync(join(ROOT, DECLARATION), "utf8"))) {
  const tokens = specColorTokens(declaration);
  const drawn = components.filter(SPEC_DRAWN_FAMILIES);
  const goLines = [`// ${SPEC_KIND_HEADER}`, "", "package workbench", "", 'import "github.com/egoist/mygo/ui"', "",
    "// generatedSpecKinds is the drawer of each generated component by its name: the kinds that a spec surface draws (docs/spec/spec-renderer.md).",
    "func generatedSpecKinds() map[string]SpecDrawer {", "\tkinds := map[string]SpecDrawer{}"];
  for (const component of drawn) {
    goLines.push(`\tkinds[${JSON.stringify(specKindName(component))}] = func(s *Shell, c *ui.Context, n SpecDrawn, children func()) {`, `\t\t${goSpecCall(component)}`, "\t}");
  }
  goLines.push("\treturn kinds", "}", "",
    "// generatedSpecProps is the props of each generated component that a spec node of its kind must hold or that name a theme token: a",
    "// param without a default is required, and a color prop names a theme token (docs/spec/spec-renderer.md).",
    "func generatedSpecProps() map[string][]SpecProp {", "\tprops := map[string][]SpecProp{}");
  for (const component of drawn) {
    const props = specProps(component);
    if (props.length === 0) continue;
    const each = props.map((prop) => `{Name: ${JSON.stringify(prop.name)}, Kind: ${JSON.stringify(prop.kind)}${prop.required ? ", Required: true" : ""}}`);
    goLines.push(`\tprops[${JSON.stringify(specKindName(component))}] = []SpecProp{${each.join(", ")}}`);
  }
  goLines.push("\treturn props", "}", "",
    "// specPaletteColors is the color of each theme token that a color prop may name, in the palette p (docs/spec/settings.md#theme-tokens).",
    "func specPaletteColors(p Palette) map[string]PaletteColor {", "\treturn map[string]PaletteColor{",
    // gofmt aligns the values of the keys: one space after the colon of the longest key.
    ...tokens.map((token) => `\t\t${`${JSON.stringify(token)}:`.padEnd(Math.max(...tokens.map((each) => each.length)) + 4)}p.${goName(token, true)},`),
    "\t}", "}", "",
    "// specIsToken reports whether name is a theme token that a color prop may name.",
    "func specIsToken(name string) bool {", "\t_, ok := specPaletteColors(Palette{})[name]", "\treturn ok", "}", "");
  const provides = specProvides(drawn);
  goLines.push(
    "// specProvide gives each node of tree the contexts of its holders, held, and the nodes under it the contexts that it provides too: a",
    "// node of a kind provides a context while a prop has a value (docs/spec/spec-renderer.md#contexts).",
    "func specProvide(tree []SpecDrawn, held []string) {", "\tfor i := range tree {", "\t\ttree[i].Context = held",
    ...(provides.length === 0 ? ["\t\tspecProvide(tree[i].Children, held)"] : ["\t\town := held",
      ...provides.flatMap((each) => [`\t\tif tree[i].Kind == ${JSON.stringify(each.kind)} && specText(tree[i], ${JSON.stringify(each.prop)}) == ${JSON.stringify(each.value)} {`,
        `\t\t\town = append(own[:len(own):len(own)], ${JSON.stringify(each.context)})`, "\t\t}"]),
      "\t\tspecProvide(tree[i].Children, own)"]),
    "\t}", "}", "",
    "// specContext reports whether a holder of the drawn node n provides the context name.",
    "func specContext(n SpecDrawn, name string) bool {", "\tfor _, each := range n.Context {", "\t\tif each == name {", "\t\t\treturn true", "\t\t}", "\t}",
    "\treturn false", "}", "");
  const rustLines = [`// ${SPEC_KIND_HEADER}`, "", "use std::{collections::BTreeMap, rc::Rc};", "", "use gpui_kit::{AnyElement, App, IntoElement, ParentElement, Rgba, Window};", "",
    "use crate::binder::Binder;", "use crate::components::FrameLook;", "use crate::spec_surface::*;", "",
    "/// generated_spec_kinds is the drawer of each generated component by its name: the kinds that a spec surface draws",
    "/// (docs/spec/spec-renderer.md), with the binder of the elements, the look of the frame and the press that runs an event of a node.",
    "#[rustfmt::skip]",
    "pub fn generated_spec_kinds(binder: Rc<Binder>, look: FrameLook, press: SpecPress) -> BTreeMap<String, SpecDrawer> {",
    "    let mut kinds: BTreeMap<String, SpecDrawer> = BTreeMap::new();"];
  for (const component of drawn) {
    const call = rustSpecCall(component);
    const captured = ["binder", "press"].filter((name) => new RegExp(`&${name}\\b`).test(call));
    const clones = captured.length === 0 ? "" : captured.length === 1 ? `let ${captured[0]} = ${captured[0]}.clone(); `
      : `let (${captured.join(", ")}) = (${captured.map((name) => `${name}.clone()`).join(", ")}); `;
    const children = /[(,] ?children[),]/.test(call) || call.includes("children.into_iter()") ? "children" : "_children";
    const node = /\bn\b/.test(call) ? "n" : "_n";
    // A drawer of a field reads the window and the app, which keep the input state of the field.
    const [window, cx] = call.includes("window, cx") ? ["window", "cx"] : ["_window", "_cx"];
    rustLines.push(`    kinds.insert(${JSON.stringify(specKindName(component))}.into(), { ${clones}SpecDrawer::new(move |${node}: &SpecDrawn, ${children}: Vec<AnyElement>, ${window}: &mut Window, ${cx}: &mut App| ${call}) });`);
  }
  rustLines.push("    kinds", "}", "",
    "/// generated_spec_props is the props of each generated component that a spec node of its kind must hold or that name a theme token:",
    "/// a param without a default is required, and a color prop names a theme token (docs/spec/spec-renderer.md).",
    "#[rustfmt::skip]",
    "pub fn generated_spec_props() -> BTreeMap<&'static str, Vec<SpecProp>> {",
    "    let mut props: BTreeMap<&'static str, Vec<SpecProp>> = BTreeMap::new();");
  for (const component of drawn) {
    const props = specProps(component);
    if (props.length === 0) continue;
    const each = props.map((prop) => `SpecProp { name: ${JSON.stringify(prop.name)}, kind: ${JSON.stringify(prop.kind)}, required: ${prop.required} }`);
    rustLines.push(`    props.insert(${JSON.stringify(specKindName(component))}, vec![${each.join(", ")}]);`);
  }
  rustLines.push("    props", "}", "",
    "/// SPEC_TOKENS are the theme tokens that a color prop may name (docs/spec/settings.md#theme-tokens); spec_token gives each its color.",
    "#[rustfmt::skip]",
    `pub const SPEC_TOKENS: [&str; ${tokens.length}] = [${tokens.map((token) => JSON.stringify(token)).join(", ")}];`, "",
    "/// spec_token is the color of the theme token name in the palette of look, none for a name that is no token of SPEC_TOKENS.",
    "#[rustfmt::skip]",
    "pub fn spec_token(look: &FrameLook, name: &str) -> Option<Rgba> {", "    let p = &look.palette;", "    Some(match name {",
    ...tokens.map((token) => `        ${JSON.stringify(token)} => p.${rustField(token)},`), "        _ => return None,", "    })", "}", "",
    "/// spec_provide gives each node of tree the contexts of its holders, held, and the nodes under it the contexts that it provides too:",
    "/// a node of a kind provides a context while a prop has a value (docs/spec/spec-renderer.md#contexts).",
    "#[rustfmt::skip]",
    "pub fn spec_provide(tree: &mut [SpecDrawn], held: &[String]) {", "    for n in tree.iter_mut() {", "        n.context = held.to_vec();",
    ...(provides.length === 0 ? ["        spec_provide(&mut n.children, held);"] : ["        let mut own = held.to_vec();",
      ...provides.map((each) => `        if n.kind == ${JSON.stringify(each.kind)} && spec_text(n, ${JSON.stringify(each.prop)}) == ${JSON.stringify(each.value)} { own.push(${JSON.stringify(each.context)}.into()); }`),
      "        spec_provide(&mut n.children, &own);"]),
    "    }", "}", "",
    "/// spec_context reports whether a holder of the drawn node n provides the context name.",
    "pub fn spec_context(n: &SpecDrawn, name: &str) -> bool {", "    n.context.iter().any(|each| each == name)", "}", "");
  // The values that a spec surface of mygo reads of the component set, a color of the theme and a key of a text field, are types of a
  // component file, so a draw source names no ui item of its own (F1987-36.14).
  const goTypes = [`// ${SPEC_KIND_HEADER}`, "", "package workbench", "", 'import "github.com/egoist/mygo/ui"', "",
    "// PaletteColor is a color of the theme that a part of the set draws, as a color prop of a spec node names it.", "type PaletteColor = ui.Color", "",
    "// SpecTextKey is a key that a text field of the set takes, which the suggestion list of a spec text area reads.", "type SpecTextKey = ui.TextKey", ""];
  return { [SPEC_KIND_FILES.mygo]: goLines.join("\n"), [SPEC_KIND_FILES.gpuikit]: rustLines.join("\n"), [SPEC_KIND_FILES.page]: pageSpecKinds(drawn),
    [SPEC_KIND_FILES.kit]: kitSpecKinds(components), "packages/workbench-mygo/src/components_spec_types.go": goTypes.join("\n") };
}

/** The sources of the workbenches that may hold a SpecDrawer: the renderer and the generated kinds. */
const SPEC_DRAWER_HOMES = Object.freeze(["spec_surface.go", "spec_kinds.go", "spec_surface.rs", "components_spec.rs", "components_spec_kinds.rs"]);

/**
 * One finding per source of mygo or gpuikit under root, other than a test, the renderer and the generated kinds, that writes a
 * SpecDrawer: a kind drawn by hand. planted maps more paths to their texts, read as if they stood under root.
 */
export function specDrawerFindings(root = ROOT, planted = {}) {
  const sources = {};
  for (const folder of ["packages/workbench-mygo/src", "packages/workbench-gpuikit/src"]) {
    for (const name of readdirSync(join(root, folder), { recursive: true })) {
      if (/\.(go|rs)$/.test(name)) sources[`${folder}/${name}`] = null;
    }
  }
  Object.assign(sources, planted);
  const findings = [];
  for (const [path, held] of Object.entries(sources).sort(([a], [b]) => a.localeCompare(b))) {
    const name = path.replace(/^.*\//, "");
    if (name.endsWith("_test.go") || path.includes("/tests/") || SPEC_DRAWER_HOMES.includes(name)) continue;
    const text = held ?? readFileSync(join(root, path), "utf8");
    if (/\bSpecDrawer\b/.test(text)) findings.push(`${path}: a SpecDrawer is written by hand; the drawers of the kinds come from scripts/generate-components.mjs`);
  }
  return findings;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { files, findings } = componentOutputs(repositorySpec());
  const unplaced = findings.filter((finding) => !/ differs? from /.test(finding));
  if (unplaced.length > 0) {
    for (const finding of unplaced) console.error(`generate-components: ${finding}`);
    process.exit(1);
  }
  for (const [path, text] of Object.entries(files)) writeFileSync(join(ROOT, path), text);
  console.log(`Wrote the generated blocks of ${Object.keys(files).join(", ")}.`);
  // The plugin kit copies the page files of the controls, so it follows the blocks just written.
  const { viewUiFiles } = await import("./generate-view-ui.mjs");
  for (const [path, text] of Object.entries(await viewUiFiles(ROOT))) writeFileSync(join(ROOT, path), text);
}
