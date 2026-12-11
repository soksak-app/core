#!/usr/bin/env node
// The coverage of the components spec (docs/spec/host-parity.md#components-from-one-spec): docs/spec/component-inventory.json lists every
// design part that the workbenches draw and where each workbench draws it. A part is written from the spec when it names a component of
// docs/spec/components/<family>.json and each of the three workbenches, and the plugin kit that copies the page controls, draws it only
// inside the generated block of that component; every other part is drawn by hand. The count of the parts drawn by hand is what remains
// of F1987.
// A place of the inventory is where a part is drawn: an element of its own or a look. A caller that only composes generated parts and
// gives them the model, the commands, the focus and the sizes that its layout measured places them and draws nothing, so the inventory
// names no such caller (F1987-25.30): the size of a measured layout is placement, not drawing.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { scaleOf } from "../packages/workbench/scale.js";
import { blocksOf, FAMILIES } from "./generate-components.mjs";
import { splitTop } from "./style-oracle.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
// The key of the plugin kit among the hosts of a part: the state of the kit that the plugin binding draws (F1987-6.x).
const PLUGIN_HOST = "plugin";

export const INVENTORY = "docs/spec/component-inventory.json";
export const HOSTS = Object.freeze(["page", "mygo", "gpuikit", "plugin"]);
// The workbenches whose places the inventory names. The plugin kit of @soksak/plugin-api has no places of its own: scripts/generate-view-ui.mjs
// copies components-form.js into ui-shapes.js and the kit rules of settings.css into ui-style.js, so the kit draws the parts that the page
// draws in those places, in the state of the page there.
const PLACED = HOSTS.slice(0, 3);
const KIT_SHAPES = "packages/workbench/components-form.js";
const KIT_RULES = "packages/workbench/settings.css";
const KIT_STYLE = "packages/plugin-api/ui-style.js";
// The custom elements of the plugin binding, one generated block for each component of a family that a plugin draws.
const ELEMENTS = "packages/plugin-api/ui-elements.js";
// The code that the plugin kit writes by hand beside the copies of the generator: a class of a part that it names as a literal is drawn by
// hand, whatever the spec gives (F1987-40.22).
const KIT_HAND = "packages/plugin-api/ui.js";
const PLUGIN_FAMILIES = Object.freeze(["controls", "room"]);
// The plugin that draws a family in a repository of its own, by the family: the views of the clubhouse plugin draw the room. The inventory
// names under the name of the plugin the places where it draws a part by hand, which this script cannot read, so each such place is a
// place drawn by hand until the plugin no longer draws the part itself (docs/spec/host-parity.md#targets-of-the-generator).
const OUTSIDE = Object.freeze({ room: "clubhouse" });
const OUTSIDE_NAMES = Object.freeze([...new Set(Object.values(OUTSIDE))]);

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/**
 * The line index where symbol is defined in text, by the kind of the file at path: a Go func or method, a Rust fn, struct or enum, a CSS
 * rule that starts with the selector, or a JS function or const. -1 when the text defines no such symbol.
 */
export function symbolLine(text, path, symbol) {
  const name = escape(symbol);
  const pattern = path.endsWith(".go")
    ? new RegExp(`^func (\\([^)]*\\) )?${name}[\\[(]`)
    : path.endsWith(".rs")
      ? new RegExp(`^\\s*(pub(\\([^)]*\\))? )?(fn|struct|enum) ${name}\\b`)
      : path.endsWith(".css")
        ? new RegExp(`^\\s*${name}\\s*[{,]`)
        : new RegExp(`^\\s*(export )?(async )?(function\\*? ${name}\\s*\\(|const ${name}\\s*=)`);
  return text.split("\n").findIndex((line) => pattern.test(line));
}

/**
 * The count of the lines of the definition that starts at line start: up to the line that closes it at the indent of its first line
 * (Go, Rust, JS) or to the line that closes the rule (CSS).
 */
export function symbolLength(text, path, start) {
  const lines = text.split("\n");
  if (path.endsWith(".css")) {
    for (let index = start; index < lines.length; index += 1) if (lines[index].includes("}")) return index - start + 1;
    return lines.length - start;
  }
  const indent = /^\s*/.exec(lines[start])[0];
  if (/[;}]\s*$/.test(lines[start]) && !lines[start].trimEnd().endsWith("{")) return 1;
  for (let index = start + 1; index < lines.length; index += 1) if (lines[index].startsWith(`${indent}}`)) return index - start + 1;
  return lines.length - start;
}

/**
 * The state of each part of inventory in each workbench: "spec" when every place of the workbench lies inside the generated block of the
 * component that the part names, "hand" when a place lies outside it, and "none" when the workbench does not draw the part. Refuses a place
 * whose file or symbol does not exist, so the inventory follows the code. read gives the text of a repository path.
 */
export function coverage(inventory, read) {
  const texts = new Map();
  const textOf = (path) => {
    if (!texts.has(path)) texts.set(path, read(path));
    return texts.get(path);
  };
  return inventory.parts.map((part) => {
    const hosts = {};
    const hand = [];
    // A workbench that has no file of the family draws none of its parts.
    const drawn = (host) => FAMILIES[part.family]?.[host] !== null;
    for (const host of PLACED) {
      const places = part[host] ?? [];
      if (places.length > 0 && !drawn(host)) throw new Error(`${INVENTORY}: the part ${part.name} names a place of ${host}, which draws no part of the family ${part.family}`);
      if (places.length === 0) {
        hosts[host] = "none";
        continue;
      }
      let state = "spec";
      for (const { file, symbol } of places) {
        const text = textOf(file);
        const line = symbolLine(text, file, symbol);
        if (line < 0) throw new Error(`${INVENTORY}: the part ${part.name} names ${symbol} in ${file}, which does not define it`);
        const block = part.spec === null ? undefined : blocksOf(text, file).get(part.spec);
        if (block === undefined || line < block.start || line > block.end) {
          state = "hand";
          hand.push({ file, symbol, lines: symbolLength(text, file, line) });
        }
      }
      hosts[host] = state;
    }
    const kitRule = (symbol) => new RegExp(`${escape(symbol)}(?![\\w-])`).test(textOf(KIT_STYLE));
    const kit = (part.page ?? []).filter(({ file, symbol }) => file === KIT_SHAPES || (file === KIT_RULES && kitRule(symbol)));
    hosts[PLUGIN_HOST] = kit.length === 0 ? "none" : kit.every(({ file, symbol }) => {
      const text = textOf(file);
      const line = symbolLine(text, file, symbol);
      const block = part.spec === null ? undefined : blocksOf(text, file).get(part.spec);
      return block !== undefined && line >= block.start && line <= block.end;
    }) ? "spec" : "hand";
    // A class that the kit file names as a literal is drawn by hand: the kit writes it where no generator writes it.
    const classes = (part.page ?? []).filter(({ symbol }) => symbol.startsWith(".")).map(({ symbol }) => symbol.slice(1).split(/[\s:.]/)[0]);
    // A fixture of the coverage may hold no kit file: its text is then empty.
    const kitText = (() => { try { return textOf(KIT_HAND) ?? ""; } catch { return ""; } })();
    for (const cls of kitClassFindings(kitText, classes)) {
      hosts[PLUGIN_HOST] = "hand";
      hand.push({ file: KIT_HAND, symbol: `.${cls}`, lines: 1 });
    }
    // binding: whether a part of a plugin family has its custom element, the block of its component in ui-elements.js; null for a part
    // that only core draws, and for a part that the plugin composes from the generic kinds of core, whose elements draw it (F1987-6.94).
    const binding = !PLUGIN_FAMILIES.includes(part.family) || (part.composition ?? null) !== null ? null
      : part.spec !== null && blocksOf(textOf(ELEMENTS), ELEMENTS).has(part.spec);
    for (const name of OUTSIDE_NAMES) {
      if (OUTSIDE[part.family] !== name && (part[name] ?? []).length > 0) {
        throw new Error(`${INVENTORY}: the part ${part.name} names a place of ${name}, which draws no part of the family ${part.family}`);
      }
    }
    // outside: the places where the plugin of OUTSIDE draws the part by hand.
    const outside = OUTSIDE[part.family] === undefined ? [] : [...(part[OUTSIDE[part.family]] ?? [])];
    // composition: the node of the spec of the plugin of OUTSIDE that composes the part from the generic kinds of core (F1987-6.94). Core
    // owns generic kinds only, so such a part has no component and no place of core, and it is written from the spec when the plugin draws
    // it in no place by hand.
    const composition = part.composition ?? null;
    if (composition !== null) {
      if (OUTSIDE[part.family] === undefined) throw new Error(`${INVENTORY}: the part ${part.name} names a composition, but no plugin draws the family ${part.family}`);
      if (part.spec !== null || PLACED.some((host) => hosts[host] !== "none")) {
        throw new Error(`${INVENTORY}: the part ${part.name} names a composition of ${OUTSIDE[part.family]} and a component or a place of core`);
      }
      return { name: part.name, family: part.family, hosts, hand, outside, binding, composition, fromSpec: outside.length === 0 };
    }
    return { name: part.name, family: part.family, hosts, hand, outside, binding, composition,
      fromSpec: (PLACED.every((host) => hosts[host] === "spec" || (!drawn(host) && hosts[host] === "none"))
        // A part that no workbench draws is from the spec, unless a plugin draws its family, whose part needs its composition.
        || (PLACED.every((host) => hosts[host] === "none") && OUTSIDE[part.family] === undefined)) && hosts[PLUGIN_HOST] !== "hand"
        && outside.length === 0 };
  });
}

/**
 * The parts, the hand-drawn parts, the hand-drawn lines and the places drawn by hand outside this repository of each family of a coverage,
 * in the order of their first part. A definition that draws several parts of a family counts its lines once in that family, and a place
 * outside counts once as well.
 */
export function families(states) {
  const out = new Map();
  for (const state of states) {
    const family = out.get(state.family) ?? { family: state.family, parts: 0, hand: 0, lines: 0, outside: 0, seen: new Set(), away: new Set() };
    for (const { file, symbol } of state.outside ?? []) {
      if (family.away.has(`${file} ${symbol}`)) continue;
      family.away.add(`${file} ${symbol}`);
      family.outside += 1;
    }
    family.parts += 1;
    if (!state.fromSpec) family.hand += 1;
    for (const { file, symbol, lines } of state.hand) {
      if (family.seen.has(`${file} ${symbol}`)) continue;
      family.seen.add(`${file} ${symbol}`);
      family.lines += lines;
    }
    out.set(state.family, family);
  }
  return [...out.values()].map(({ seen, away, ...family }) => family);
}

/**
 * The theme shape radii: r of a card and r-rail of the rail around the cards, which the settings write from the theme and the gap
 * (docs/spec/settings.md#values). They are tokens, as a color is, so a radius of them is on the scale. The radius card is the radius
 * of a card frame: var(--r) in the page and the theme radius of mygo and gpuikit, which the seam line takes away (F1987-45.08).
 */
const THEME_RADII = new Set(["r", "r-rail", "card"]);
/**
 * The space tokens of the theme that the settings write from the gap, which the scale does not hold (docs/spec/settings.md#values):
 * half-gap and gutter, twice it, which a gap and a padding side of a row take (F1987-61.04).
 */
const THEME_SPACES = new Set(["half-gap", "gutter"]);

/** The fields of a look that take a step of the scale, by the kind of the step (docs/spec/host-parity.md#the-scale). */
const STEP_FIELDS = Object.freeze({ size: "size", line: "line", weight: "weight", padX: "u", gap: "u", radius: "r" });

/** The names of the chrome metrics that workbench.json declares. */
function chromeNames(root = ROOT) {
  return new Set(Object.keys(JSON.parse(readFileSync(join(root, "packages/workbench/workbench.json"), "utf8")).chrome));
}

/**
 * Each value of a look of components that is neither a step of the scale of its field nor the name of a chrome metric that
 * workbench.json declares, as "<family> <name>: <place> <field> <value>": a number or an undeclared name where the field takes a step,
 * in the look, the row text and each state. A row height of a text step and a space step is on the scale. A font and a color are
 * tokens, which the scale does not hold.
 */
export function outsideScale(components, steps = new Set(Object.keys(scaleOf({ size: 13, radius: 10 }))), chrome = chromeNames()) {
  const findings = [];
  // A named ratio of a step or a chrome metric is on the scale when the scale declares the ratio; a radius of a ratio alone is the theme
  // radius at a chrome ratio, as the card of a dialog takes r-sm-ratio (F1987-8.64).
  const onScale = (field, value) => (value !== null && typeof value === "object"
    ? (value.of === undefined ? field === "radius" && chrome.has(value.ratio)
      : steps.has(value.ratio) && value.ratio.startsWith("ratio-") && onScale(field, value.of))
    : typeof value === "string" && (chrome.has(value) || (field === "radius" && THEME_RADII.has(value))
      || (steps.has(value) && value.startsWith(`${STEP_FIELDS[field]}-`))));
  // A width is also a ratio of the scale of the width of the holder, {ratio: "ratio-<name>"} (F1987-6.85).
  const width = (value) => (value !== null && typeof value === "object" ? Object.keys(value).join() === "ratio" && steps.has(value.ratio)
    && value.ratio.startsWith("ratio-") : chrome.has(value) || (steps.has(value) && String(value).startsWith("w-")));
  const words = (value) => (value !== null && typeof value === "object" ? `${value.ratio} of ${value.of ?? "the theme radius"}` : value);
  // A length parameter of the component is measured by its caller; a padding {metric, border} is a chrome metric inside the line of the
  // frame; a theme space is written by the settings from the gap (F1987-32.10).
  const given = (component, value) => typeof value === "string" && (component.params ?? []).some((param) => param.name === value && param.kind === "length");
  // The text size of a row of lines may be size, the size setting itself, a theme token (F1987-61.05).
  const placed = (component, field, value) => given(component, value) || (typeof value === "string" && THEME_SPACES.has(value))
    || (field === "size" && value === "size")
    || (value !== null && typeof value === "object" && Object.keys(value).sort().join() === "border,metric" && chrome.has(value.metric))
    || onScale(field, value);
  const check = (component, place, look) => {
    // The line of a group card and of a card head is the color of the rule under its head (F1987-32.32).
    const ruled = ["group", "head"].includes(component.parts?.kind);
    for (const field of Object.keys(STEP_FIELDS)) {
      if (field === "line" && ruled) continue;
      if (look[field] !== undefined && !placed(component, field, look[field])) findings.push(`${component.family} ${component.name}: ${place} ${field} ${words(look[field])}`);
    }
    // A row is a chrome metric high, and a progress bar a space step (F1987-6.22).
    const barHeight = component.parts?.kind === "progress" && steps.has(look.height) && String(look.height).startsWith("u-");
    if (typeof look.height === "string" && !chrome.has(look.height) && !barHeight && !given(component, look.height)) findings.push(`${component.family} ${component.name}: ${place} height ${look.height}`);
    // A track of a grid is fr, auto, a width of the scale or a chrome metric, or a track object of one chrome metric: {fill} repeats as
    // many columns of that least width as fit and {shrink} shrinks from that width to none (F1987-14.14); rows hold the same tracks.
    const track = (value) => (value !== null && typeof value === "object"
      ? Object.keys(value).length === 1 && ["fill", "shrink"].some((key) => chrome.has(value[key]))
      : value === "fr" || value === "auto" || width(value));
    for (const field of ["columns", "rows"]) {
      for (const each of look[field] ?? []) {
        if (!track(each)) findings.push(`${component.family} ${component.name}: ${place} ${field} ${typeof each === "object" ? JSON.stringify(each) : each}`);
      }
    }
    // A padding of four sides holds space steps or chrome metrics, and u-0 for no space.
    for (const side of look.padding ?? []) {
      if (side !== "u-0" && !onScale("padX", side) && !(typeof side === "string" && THEME_SPACES.has(side))) findings.push(`${component.family} ${component.name}: ${place} padding ${side}`);
    }
    // A width names a width step w-<role> of the scale or a chrome metric.
    for (const field of ["width", "minWidth", "maxWidth"]) {
      if (look[field] !== undefined && !width(look[field])) {
        findings.push(`${component.family} ${component.name}: ${place} ${field} ${look[field]}`);
      }
    }
    // The icon of a button of an icon draws at a text step or a chrome metric, or an image icon at a chrome metric -at-base (F1987-6.24),
    // in a box of widths of the scale or chrome metrics. An icon part names its declared icon in its look and its size beside it (F1987-7.87).
    if (look.icon !== undefined && typeof look.icon === "object") {
      if (look.icon.scale !== undefined) {
        if (!chrome.has(look.icon.scale)) findings.push(`${component.family} ${component.name}: ${place} icon scale ${look.icon.scale}`);
      } else if (!onScale("size", look.icon.size)) findings.push(`${component.family} ${component.name}: ${place} icon size ${words(look.icon.size)}`);
      for (const field of ["width", "height"]) {
        if (look.icon[field] !== undefined && !width(look.icon[field])) findings.push(`${component.family} ${component.name}: ${place} icon ${field} ${look.icon[field]}`);
      }
    }
    // scale names the chrome metric of a text size at the base size, which follows the size setting; a keyword is a finding.
    if (look.scale !== undefined && !chrome.has(look.scale)) findings.push(`${component.family} ${component.name}: ${place} scale ${look.scale}`);
  };
  for (const component of components) {
    if (component.parts.kind === "space") continue;
    check(component, "the look", component.look);
    if (component.look.text !== undefined) check(component, "the look text", component.look.text);
    for (const state of component.states) check(component, `the state ${state.state}`, state.look);
  }
  return findings;
}

/** A color written as a value: a hexadecimal color, a color function of CSS or a named color, none of which follows a theme token. */
const COLOR_LITERAL = /^(?:#[0-9a-f]{3,8}|(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(.*\)|black|white|transparent|currentcolor)$/i;
/** The fields whose number is the form of a part, not a value that a token gives: the grow of a space. */
const FORM_NUMBERS = new Set(["grow"]);

/**
 * Each literal value of a look of components, as "<family> <name>: <place> <field> <value>": a number or a color written as a value in
 * the look, its text, each state and each mix of a color, which names no token and so does not follow a change of one
 * (docs/spec/host-parity.md#values-are-tokens). A boolean, a token and the grow of a space are no literal.
 */
export function literals(components) {
  const findings = [];
  const walk = (component, place, value) => {
    for (const [field, item] of Object.entries(value)) {
      if (item !== null && typeof item === "object") walk(component, `${place} ${field}`, item);
      else if ((typeof item === "number" && !FORM_NUMBERS.has(field)) || (typeof item === "string" && COLOR_LITERAL.test(item))) {
        findings.push(`${component.family} ${component.name}: ${place} ${field} ${item}`);
      }
    }
  };
  for (const component of components) {
    walk(component, "the look", component.look);
    for (const state of component.states ?? []) walk(component, `the state ${state.state}`, state.look);
  }
  return findings;
}

/**
 * The classes of a list that the text names as a string literal, in quotes or a template: a class the plugin kit writes by hand
 * (F1987-40.22). A class inside a longer literal, such as set-row-pad for set-row, is no finding of set-row.
 */
export function kitClassFindings(text, classes) {
  const written = [...text.matchAll(/(?:className\s*=\s*|classList\.(?:add|remove|toggle)\(|\bclass=|setAttribute\(\s*"class",\s*)(["'`])([^"'`]*)\1/g)]
    .flatMap((match) => match[2].split(/\s+/));
  return classes.filter((cls) => written.includes(cls));
}

/**
 * The rules of the workbench stylesheets at paths that draw by hand while no place of inventory names them (F1987-27.85): each rule at the
 * top of a stylesheet outside its generated blocks whose first selector no place of the inventory in that file names. A rule that sets only
 * custom properties declares values and draws nothing. read gives the text of a repository path; the default reads the repository.
 */
export function unplacedRules(inventory, read, paths) {
  if (read === undefined) {
    read = (path) => readFileSync(join(ROOT, path), "utf8");
    inventory = JSON.parse(read(INVENTORY));
    paths = [...new Set(Object.values(FAMILIES).map((family) => family?.css).filter((path) => typeof path === "string"))];
  }
  const named = new Set(inventory.parts.flatMap((part) => PLACED.flatMap((host) => part[host] ?? [])).map(({ file, symbol }) => `${file} ${symbol}`));
  const found = [];
  for (const path of paths) {
    const text = read(path);
    const inside = new Set([...blocksOf(text, path).values()].flatMap(({ start, end }) => Array.from({ length: end - start + 1 }, (_, at) => start + at)));
    // The text without comments, the same length, so an index keeps its line.
    const plain = text.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));
    let depth = 0;
    let start = 0;
    for (let at = 0; at < plain.length; at += 1) {
      const ch = plain[at];
      if (ch === "{") {
        if (depth === 0) {
          const selector = plain.slice(start, at).trim();
          const line = plain.slice(0, start + plain.slice(start, at).search(/\S/)).split("\n").length - 1;
          const close = plain.indexOf("}", at);
          const body = plain.slice(at + 1, close);
          const draws = body.split(";").some((declaration) => declaration.trim() !== "" && !declaration.trim().startsWith("--"));
          // The first selector of the list, split outside the parentheses: :is(.a, .b) .c is one selector.
          const first = splitTop(selector, ",")[0].trim();
          if (selector !== "" && !selector.startsWith("@") && draws && !inside.has(line) && !named.has(`${path} ${first}`)) {
            found.push({ file: path, line: line + 1, selector: first, head: selector, body: body.trim() });
          }
        }
        depth += 1;
      } else if (ch === "}") {
        depth -= 1;
        if (depth === 0) start = at + 1;
      } else if (ch === ";" && depth === 0) start = at + 1;
    }
  }
  return found;
}

/**
 * The drawing setters of the native workbenches (F1987-70.08): the calls that give a part its look, as the declarations of a loose rule of
 * a stylesheet do. gpuikit (GPUI): the colors bg, text_color and text_decoration_color, the borders border, border_<side>, border_color and
 * border_dashed, the radii rounded and rounded_<corner>, the shadows shadow and shadow_<size>, and the text text_size, text_<step>,
 * font_weight and font_family. mygo (the ui package): the colors Background, TextColor, DecorationColor, PlaceholderColor, CaretColor,
 * SelectionColor, FocusRingColor, TextBackground and the gradients, the borders Border, BorderWidth, BorderStartWidth, BorderEndWidth,
 * BorderStyle, BorderColor and the border gradients, the radius Radius, the shadows Shadow, InsetShadow and TextShadow, and the text
 * FontSize, FontWeight, Bold, Italic and Font. The size, the position, the flex, the padding, the gap, the line height and the opacity
 * of a measured layout place a part and draw nothing (F1987-25.30), so they are no drawing setters.
 */
export const NATIVE_DRAWING = Object.freeze({
  rs: /\.(bg|text_color|text_decoration_color|border(?:_(?:t|r|b|l|x|y|color|dashed|\d+))?|rounded(?:_[a-z0-9]+)?|shadow(?:_[a-z0-9]+)?|text_size|text_(?:xs|sm|base|lg|xl|2xl|3xl)|font_weight|font_family)\(/g,
  go: /\.(Background|TextColor|DecorationColor|PlaceholderColor|CaretColor|SelectionColor|FocusRingColor|TextBackground|LinearGradient|RadialGradient|ConicGradient|Border|BorderWidth|BorderStartWidth|BorderEndWidth|BorderStyle|BorderColor|BorderLinearGradient|BorderConicGradient|Radius|Shadow|InsetShadow|TextShadow|FontSize|FontWeight|Bold|Italic|Font)\(/g,
});
// The import path of the ui package of mygo: a Go file that does not import it draws nothing, so its Background or Radius is another call.
const MYGO_UI = "github.com/egoist/mygo/ui";
// The source folders of the native workbenches whose drawing the coverage reads.
const NATIVE_SOURCES = Object.freeze(["packages/workbench-gpuikit/src", "packages/workbench-mygo/src"]);

/** text with its comments and its string literals blanked to spaces, the same length line by line, so a call in either is no call. */
function codeOf(text, go) {
  return text.replace(go ? /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|`[^`]*`/g : /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\])*"/g,
    (token) => token.replace(/[^\n]/g, " "));
}

/**
 * The functions of a Go or Rust text as {name, start, end} line ranges: a Go func or method, and a Rust fn, named Type::fn inside the impl
 * of Type. Rust modules of #[cfg(test)] come back in tests, as ranges, since a test draws no part of the workbench.
 */
function functionsOf(text, go) {
  const lines = text.split("\n");
  const path = go ? "x.go" : "x.rs";
  const functions = [];
  const tests = [];
  const impls = [];
  lines.forEach((line, index) => {
    if (go) {
      const func = /^func (?:\([^)]*\) )?(\w+)/.exec(line);
      if (func !== null) functions.push({ name: func[1], start: index, end: index + symbolLength(text, path, index) - 1 });
      return;
    }
    if (/^\s*#\[cfg\(test\)\]/.test(line) && index + 1 < lines.length) tests.push({ start: index, end: index + symbolLength(text, path, index + 1) });
    const impl = /^\s*impl(?:<[^>]*>)?\s+(?:[\w:<>, ]+?\s+for\s+)?([A-Za-z_]\w*)/.exec(line);
    if (impl !== null) impls.push({ name: impl[1], start: index, end: index + symbolLength(text, path, index) - 1 });
    const fn = /^\s*(?:pub(?:\([^)]*\))? )?(?:const )?(?:async )?(?:unsafe )?fn (\w+)/.exec(line);
    if (fn !== null) {
      const owner = impls.filter(({ start, end }) => index > start && index <= end).at(-1);
      functions.push({ name: owner === undefined ? fn[1] : `${owner.name}::${fn[1]}`, type: owner?.name, start: index, end: index + symbolLength(text, path, index) - 1 });
    }
  });
  return { functions, tests };
}

/**
 * The loose native drawing (F1987-70.08), the native counterpart of unplacedRules: each call of a drawing setter of NATIVE_DRAWING in a
 * source of gpuikit or mygo outside its generated blocks and outside every place of inventory, as {file, line, fn, call}, where fn is the
 * function that makes the call. A Go file that does not import the ui package of mygo, a call on an imported Go package (context.Background)
 * and a Rust module of #[cfg(test)] draw nothing. read gives the text of a repository path; the default reads the sources of the repository.
 */
export function looseNativeDrawing(inventory, read, paths) {
  if (read === undefined) {
    read = (path) => readFileSync(join(ROOT, path), "utf8");
    inventory = JSON.parse(read(INVENTORY));
    const walk = (dir) => readdirSync(join(ROOT, dir), { withFileTypes: true }).flatMap((entry) => (entry.isDirectory()
      ? walk(`${dir}/${entry.name}`) : [`${dir}/${entry.name}`]));
    paths = NATIVE_SOURCES.flatMap(walk).filter((path) => (path.endsWith(".rs") || path.endsWith(".go")) && !path.endsWith("_test.go")).sort();
  }
  const placed = new Set(inventory.parts.flatMap((part) => PLACED.flatMap((host) => part[host] ?? [])).map(({ file, symbol }) => `${file} ${symbol}`));
  const found = [];
  for (const path of paths) {
    const go = path.endsWith(".go");
    const text = read(path);
    if (go && !text.includes(`"${MYGO_UI}"`)) continue;
    const inside = [...blocksOf(text, path).values()];
    const code = codeOf(text, go);
    const { functions, tests } = functionsOf(code, go);
    // The names of the imported Go packages, whose functions are no setters of an element.
    const packages = new Set(go ? [...text.matchAll(/^\s*(?:import\s+)?(?:(\w+)\s+)?"([^"]+)"\s*$/gm)].map(([, alias, from]) => alias ?? from.split("/").at(-1)) : []);
    code.split("\n").forEach((line, index) => {
      if (inside.some(({ start, end }) => index >= start && index <= end) || tests.some(({ start, end }) => index >= start && index <= end)) return;
      for (const match of line.matchAll(NATIVE_DRAWING[go ? "go" : "rs"])) {
        const receiver = /(\w+)$/.exec(line.slice(0, match.index))?.[1];
        if (go && receiver !== undefined && packages.has(receiver)) continue;
        const owner = functions.filter(({ start, end }) => index >= start && index <= end).at(-1);
        const names = owner === undefined ? [] : [owner.name, owner.name.split("::").at(-1), owner.type].filter(Boolean);
        if (names.some((name) => placed.has(`${path} ${name}`))) continue;
        found.push({ file: path, line: index + 1, fn: owner?.name ?? "(top level)", call: match[1] });
      }
    });
  }
  return found;
}

export function repositoryCoverage(root = ROOT) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  return coverage(JSON.parse(read(INVENTORY)), read);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const states = repositoryCoverage();
  for (const { family, parts, hand, lines, outside } of families(states)) {
    const away = outside === 0 ? "" : `, ${outside} places in ${OUTSIDE[family]}`;
    console.log(`${family}: ${hand} of ${parts} parts by hand, ${lines} lines${away}`);
  }
  const hand = states.filter((state) => !state.fromSpec).length;
  const kit = states.filter((state) => state.hosts[PLUGIN_HOST] !== "none");
  console.log(`plugin kit: ${kit.filter((state) => state.hosts[PLUGIN_HOST] === "hand").length} of ${kit.length} parts by hand`);
  console.log(`${hand} of ${states.length} parts are drawn by hand`);
  const loose = unplacedRules();
  console.log(`${loose.length} loose hand rules`);
  const native = looseNativeDrawing();
  for (const { file, line, fn, call } of native) console.log(`loose native drawing: ${file}:${line} ${fn} ${call}`);
  console.log(`${native.length} loose native drawing calls`);
  const { repositorySpec } = await import("./generate-components.mjs");
  const outside = outsideScale(repositorySpec());
  for (const finding of outside) console.log(`outside the scale: ${finding}`);
  console.log(`${outside.length} values of the spec are outside the scale`);
  const written = literals(repositorySpec());
  for (const finding of written) console.log(`literal: ${finding}`);
  console.log(`${written.length} values of the spec are literals`);
  // The goal of F1987: no part and no rule of the stylesheets drawn by hand (docs/spec/host-parity.md#components-from-one-spec).
  process.exitCode = hand === 0 && loose.length === 0 && native.length === 0 && outside.length === 0 && written.length === 0 ? 0 : 1;
}
