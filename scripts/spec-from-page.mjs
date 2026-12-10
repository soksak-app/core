#!/usr/bin/env node
// The converter of a part drawn by hand on the page into a spec draft (F1987-11). It reads the places of a part of
// docs/spec/component-inventory.json on the page, the CSS rules of its class and the page code that builds it, and prints the component of
// docs/spec/components/<family>.json in the format that scripts/generate-components.mjs reads. Whatever it does not convert, a gesture, a
// state rule, a conditional rule, a CSS property that no look field holds or a field that the generator of this checkout refuses, goes into
// the todo list of the draft; it guesses nothing and writes no spec file.
//
//   node scripts/spec-from-page.mjs <part>      the draft of one part as JSON
//   node scripts/spec-from-page.mjs --all       the parts drawn by hand on the page, sorted into A (empty todo), B (gestures and states
//                                               only) and C (a field the generator lacks first), as JSON; a dry run that writes nothing
//   node scripts/spec-from-page.mjs --rates <file> [rev]  the match rate of the draft of each component of a file of {parts: [{component}]}, on the page at rev
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { coverage, INVENTORY } from "./component-coverage.mjs";
import { DECLARATION, FAMILIES, holderMark, LAYERS, NESTED_ROW_LOOK_KEYS, readSpec, specFile } from "./generate-components.mjs";
import { splitTop } from "./generate-view-ui.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const readRepo = (path) => readFileSync(join(ROOT, path), "utf8");
const PAGE_DIR = "packages/workbench";

// ---- CSS ------------------------------------------------------------------------------------------------------------------------------

/**
 * The rules of a stylesheet: {selectors, decls: [[property, value]], media, body} in the order of the file; media is the at-rule
 * around it and body the text of the declarations as written. A selector list splits at each comma outside its parentheses, so
 * :is(.a, .b) .c is one selector.
 */
export function cssRules(text) {
  const rules = [];
  const source = text.replace(/\/\*[\s\S]*?\*\//g, "");
  const walk = (body, media) => {
    let index = 0;
    while (index < body.length) {
      const open = body.indexOf("{", index);
      if (open < 0) break;
      const head = body.slice(index, open).trim();
      let depth = 1;
      let close = open + 1;
      for (; close < body.length && depth > 0; close += 1) {
        if (body[close] === "{") depth += 1;
        else if (body[close] === "}") depth -= 1;
      }
      const inner = body.slice(open + 1, close - 1);
      if (head.startsWith("@")) {
        if (/^@(media|supports|container)/.test(head)) walk(inner, head);
      } else {
        const decls = inner.split(";").map((decl) => decl.trim()).filter(Boolean).map((decl) => {
          const colon = decl.indexOf(":");
          return [decl.slice(0, colon).trim().toLowerCase(), decl.slice(colon + 1).trim().replace(/\s+/g, " ")];
        });
        rules.push({ selectors: splitTop(head, ",").map((selector) => selector.replace(/\s+/g, " ")), decls, media, body: inner.trim() });
      }
      index = close;
    }
  };
  walk(source, null);
  return rules;
}

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const camel = (text) => text.replace(/-([a-z0-9])/g, (_, c) => c.toUpperCase());
/** The token that var(--name) names, or null. */
const token = (value) => /^var\(--([a-z0-9-]+)\)$/.exec(value.trim())?.[1] ?? null;

/** The rules of every page stylesheet that name the class base, sorted by how they name it. */
function rulesOf(base, sheets) {
  const own = [];
  const modifiers = new Map();
  const states = [];
  const conditional = [];
  const children = [];
  const siblings = [];
  const b = escape(base);
  for (const { path, rules } of sheets) {
    for (const rule of rules) {
      for (const selector of rule.selectors) {
        const where = `${path}: ${selector}${rule.media ? ` (${rule.media})` : ""}`;
        if (!new RegExp(`\\.${b}(?![\\w-])|\\.${b}(--|__)`).test(selector)) continue;
        if (rule.media) {
          conditional.push({ where, decls: rule.decls });
          continue;
        }
        if (selector === `.${base}` || new RegExp(`^[a-z]+\\.${b}$`).test(selector)) own.push({ where, decls: rule.decls });
        else if (new RegExp(`^\\.${b}--([\\w-]+)$`).test(selector)) {
          const name = new RegExp(`^\\.${b}--([\\w-]+)$`).exec(selector)[1];
          modifiers.set(name, [...(modifiers.get(name) ?? []), ...rule.decls]);
        } else if (new RegExp(`^\\.${b}__[\\w-]+(:first-child|:last-child)?$`).test(selector)) children.push({ selector, decls: rule.decls });
        // The line between the items as the generator writes it: every item after the first draws a top border (F1987-12).
        else if (new RegExp(`^\\.${b} ?> ?\\* ?\\+ ?\\*$`).test(selector)) siblings.push({ where, decls: rule.decls });
        else if (new RegExp(`^\\.${b}(:[\\w-]+(\\([^)]*\\))?|\\[[^\\]]+\\])+$`).test(selector)) states.push({ where, decls: rule.decls });
        else if (new RegExp(`(^|\\s|>)\\.${b}(?![\\w-])`).test(selector)) conditional.push({ where, decls: rule.decls });
      }
    }
  }
  return { own, modifiers, states, conditional, children, siblings };
}

/** The sides of a padding shorthand as tokens: one value stays one, else four (top, right, bottom, left); null when a side is no token. */
function paddingOf(value) {
  const parts = value.split(/\s+(?![^(]*\))/).map((part) => (part === "0" ? "u-0" : token(part)));
  if (parts.includes(null)) return null;
  if (parts.length === 1) return parts;
  const [top, right = top, bottom = top, left = right] = parts;
  return [top, right, bottom, left];
}

/** A border of bw in a token: {color} or null. */
const borderOf = (value) => {
  const match = /^var\(--bw\) solid var\(--([a-z0-9-]+)\)$/.exec(value.trim());
  return match === null ? null : match[1];
};

// The text keys of a row's look that its items take, which the generator holds in look.text of a row.
const ROW_TEXT_KEYS = Object.freeze(["font", "size", "line", "weight", "scale", "mono", "tracking"]);

// The families that the plugin kit draws (PLUGIN_FAMILIES of scripts/component-coverage.mjs).
const KIT_FAMILIES = Object.freeze(["controls", "room"]);
const WEIGHTS = Object.freeze({ 400: "weight-regular", 600: "weight-strong" });
// The text sizes whose scale names a text step at the base size (SCALES of the generator).
const SCALED = Object.freeze(["caption", "small", "control"]);

// The declarations that the handle kind draws by itself: a handle grows over the room of its holder, cut with an ellipsis in one line,
// takes no selection and shows the grab cursor (the handle of feat/card-parts-b-F1987, F1987-8.36).
const HANDLE_DRAWS = Object.freeze({
  flex: "1 1 auto", "min-width": "0", overflow: "hidden", "text-overflow": "ellipsis", "white-space": "nowrap", cursor: "grab", "user-select": "none",
});

/**
 * The look of declarations for a part kind: {look, todo}. Each declaration either becomes a look field or a todo item that names it;
 * a declaration that the kind draws by itself (consumed) is neither.
 */
export function lookOf(decls, kind, where, consumed = {}) {
  const look = {};
  const todo = [];
  const values = Object.fromEntries(decls);
  // The axes of a least size of zero: shrink width, height or both (F1987-13.05).
  const shrinks = new Set();
  const unconverted = (property, value, why = "no look field holds it") =>
    todo.push({ kind: "generator", where, what: `${property}: ${value}`, why });
  for (const [property, value] of decls) {
    if (consumed[property] === value) continue;
    const name = token(value);
    switch (property) {
      case "display":
        // A flex or grid box is the row kind; a block is the default of a part.
        if (["flex", "inline-flex", "grid", "block"].includes(value)) continue;
        unconverted(property, value);
        break;
      case "flex-direction":
        if (value === "column") look.direction = "column";
        else if (value !== "row") unconverted(property, value);
        break;
      case "align-items":
        if (["center", "start", "end"].includes(value)) look.align = value;
        else if (value === "flex-start" || value === "flex-end") look.align = value.slice("flex-".length);
        else unconverted(property, value);
        break;
      case "gap":
      case "column-gap":
        if (name) look.gap = name;
        else unconverted(property, value);
        break;
      case "padding": {
        const sides = paddingOf(value);
        if (sides) look.padding = sides;
        else unconverted(property, value);
        break;
      }
      case "padding-top":
      case "padding-right":
      case "padding-bottom":
      case "padding-left":
        break;
      case "border": {
        const color = borderOf(value);
        if (color) look.border = { sides: ["top", "right", "bottom", "left"], color };
        else if (value !== "0" && value !== "none") unconverted(property, value);
        break;
      }
      case "border-radius":
        if (name) look.radius = name;
        else unconverted(property, value);
        break;
      case "background":
      case "background-color":
        if (name) look.background = name;
        else if (value !== "transparent" && value !== "none") unconverted(property, value);
        break;
      case "color":
        // The color of a row passes to the texts in it; the generator takes it as a theme token only, and its reader refuses another.
        if (name) look.color = name;
        else unconverted(property, value);
        break;
      case "height":
        if (name) look.height = name;
        else unconverted(property, value);
        break;
      case "width":
      case "min-width":
      case "max-width":
        if (property === "min-width" && value === "0") shrinks.add("width");
        else if (name) look[camel(property)] = name;
        else unconverted(property, value);
        break;
      case "font-size": {
        const step = /^text-([a-z]+)$/.exec(name ?? "")?.[1];
        if (step && SCALED.includes(step)) look.scale = `text-${step}-at-base`;
        else if (name) look.size = name;
        else unconverted(property, value);
        break;
      }
      case "font-weight":
        // A number goes to the nearer weight of the scale, 650 to strong (F1987-1-4).
        if (/^\d+$/.test(value)) look.weight = Number(value) >= 500 ? WEIGHTS[600] : WEIGHTS[400];
        else if (name?.startsWith("weight-")) look.weight = name;
        else unconverted(property, value);
        break;
      case "font-family":
        // mono is the code font (font-mono); font names any other font token (pageDeclarations of the generator).
        if (name === "font-mono") look.mono = true;
        else if (name) look.font = name;
        else unconverted(property, value);
        break;
      case "font":
      case "letter-spacing":
        // The font of the holder, which a part takes when it names none: the reset of a button or a field of the page.
        if (value !== "inherit") unconverted(property, value);
        break;
      case "flex-wrap":
        if (value === "wrap" && kind === "row") look.wrap = true;
        else if (value !== "nowrap") unconverted(property, value);
        break;
      case "border-top":
      case "border-right":
      case "border-bottom":
      case "border-left": {
        const color = borderOf(value);
        const side = property.slice("border-".length);
        if (color && (look.border === undefined || look.border.color === color)) look.border = { sides: [...new Set([...(look.border?.sides ?? []), side])], color };
        else if (value !== "0" && value !== "none") unconverted(property, value);
        break;
      }
      case "min-height":
        if (name) look.minHeight = name;
        else if (value !== "0") unconverted(property, value);
        else shrinks.add("height");
        break;
      case "overflow-y":
        if (value === "auto" && kind === "row") look.scroll = true;
        else unconverted(property, value);
        break;
      case "line-height":
        if (name) look.line = name;
        else unconverted(property, value);
        break;
      case "overflow-wrap":
      case "text-overflow":
      case "white-space":
        // A row holds no wrap of text: the texts in it name their own (the wrap of a row is the wrap of its items).
        if (kind === "row") {
          todo.push({ kind: "generator", where, what: `${property}: ${value}`, why: "a row has no text wrap field; its texts name their own" });
          break;
        }
        if (property === "overflow-wrap") {
          if (value === "anywhere") look.wrap = "anywhere";
          else unconverted(property, value);
        } else if (property === "text-overflow") {
          if (value === "ellipsis") look.wrap = "ellipsis";
          else unconverted(property, value);
        } else if (value === "nowrap") look.wrap ??= values["text-overflow"] === "ellipsis" ? "ellipsis" : "none";
        else unconverted(property, value);
        break;
      case "overflow":
        if (value === "hidden" && kind === "row") look.clip = true;
        else if (value === "auto" && kind === "row") look.scroll = true;
        else if (value === "hidden" && values["text-overflow"] === "ellipsis") break;
        else unconverted(property, value);
        break;
      case "flex":
        if (/^0 0 auto$|^none$/.test(value)) look.fixed = true;
        // A row grows by true, a text or a button by the factor 1 (the look grow of the generator).
        else if (/^1( 1)?( (auto|0|0%))?$/.test(value)) look.grow = kind === "row" ? true : 1;
        else unconverted(property, value);
        break;
      case "margin-left":
        if (value === "auto") look.end = true;
        else if (kind !== "row" || (value !== "0" && token(value) === null)) unconverted(property, value);
        break;
      case "margin": {
        // A margin of tokens on a row is its margin, one to four sides (ROW_LOOK_KEYS of the generator).
        const sides = value === "0" ? null : paddingOf(value);
        if (value === "0") break;
        if (sides && kind === "row") look.margin = sides;
        else unconverted(property, value);
        break;
      }
      case "margin-top":
      case "margin-right":
      case "margin-bottom":
        // The longhand sides of a margin of a row are read together after the loop.
        if (kind !== "row" || (value !== "0" && token(value) === null)) unconverted(property, value);
        break;
      case "justify-content":
        // The generator holds the free room between the items of a row; start is the default of a flex box.
        if (kind === "row" && value === "space-between") look.justify = "between";
        else if (!["flex-start", "start", "normal"].includes(value)) unconverted(property, value);
        break;
      case "flex-shrink":
        if (value === "0" && kind === "row") look.fixed = true;
        else if (value !== "1") unconverted(property, value);
        break;
      case "grid-column":
        // A row that spans every track of its grid.
        if (kind === "row" && value.replace(/\s+/g, "") === "1/-1") look.span = "all";
        else unconverted(property, value);
        break;
      case "box-sizing":
        if (value !== "border-box") unconverted(property, value);
        break;
      // The placement and the grid tracks are read together after the loop (placementOf, tracksOf).
      case "position":
      case "top":
      case "right":
      case "bottom":
      case "left":
      case "inset":
      case "transform":
      case "z-index":
      case "grid-template-columns":
      case "grid-template-rows":
        break;
      case "cursor":
      case "user-select":
        todo.push({ kind: "gesture", where, what: `${property}: ${value}`, why: "the pointer look of a gesture, which the page code binds" });
        break;
      default:
        unconverted(property, value);
    }
  }
  // Longhand sides of a padding: four sides, a missing one is u-0; a text of equal start and end only is the padding at its ends.
  const sides = ["top", "right", "bottom", "left"].map((side) => values[`padding-${side}`]);
  if (sides.some((side) => side !== undefined)) {
    const tokens = sides.map((side) => (side === undefined || side === "0" ? "u-0" : token(side)));
    if (tokens.includes(null)) unconverted("padding", sides.join(" "));
    else if (kind !== "row" && sides[0] === undefined && sides[2] === undefined && tokens[1] === tokens[3]) look.pad = tokens[1];
    else if (kind === "row" && sides[0] === undefined && sides[2] === undefined && tokens[1] === tokens[3]) look.padX = tokens[1];
    else look.padding = tokens;
  }
  // Longhand sides of a margin of a row: a missing side is u-0, as the generator writes margin sides.
  const margins = ["top", "right", "bottom", "left"].map((side) => values[`margin-${side}`]);
  if (kind === "row" && values.margin === undefined && margins.some((side) => side !== undefined && side !== "auto")) {
    const tokens = margins.map((side) => (side === undefined || side === "0" ? "u-0" : token(side)));
    if (!tokens.includes(null)) look.margin = tokens;
  }
  // A row of grow has the least size zero in both axes already, so its shrink adds nothing.
  if (shrinks.size > 0 && look.grow !== true) look.shrink = shrinks.size === 2 ? "both" : [...shrinks][0];
  placementOf(values, look, unconverted);
  for (const [property, key] of [["grid-template-columns", "columns"], ["grid-template-rows", "rows"]]) {
    if (values[property] === undefined) continue;
    const tracks = tracksOf(values[property]);
    if (tracks === null) unconverted(property, values[property]);
    else look[key] = tracks;
  }
  return { look, todo };
}

/** The level of LAYERS of each z-index of the page. */
const LEVELS = new Map(Object.entries(LAYERS).map(([name, level]) => [String(level), name]));
const PLACING = Object.freeze(["position", "top", "right", "bottom", "left", "inset", "transform"]);

/**
 * The placement of a part into look (F1987-14.08): position relative without offsets is stage; absolute or fixed (over the window) at
 * offsets of tokens or 0 is place at the anchor that the offsets name, a side at 50% moved back by half of the own size is the middle of
 * that axis, and inset is fill; z-index is the level of LAYERS of its number. A placement the model does not hold, a part that the caller places by
 * inline offsets, an offset of a calc or a sticky part, goes to the todo with each of its properties.
 */
function placementOf(values, look, unconverted) {
  const present = PLACING.filter((property) => values[property] !== undefined);
  const fail = () => present.forEach((property) => unconverted(property, values[property]));
  const position = values.position;
  // A dialog layer covers the window at a chrome z-index, fixed at inset 0 as the generator writes look.layer (F1987-8.64); it is no
  // place and no level of LAYERS.
  const layer = values["z-index"] === undefined ? null : token(values["z-index"]);
  if (layer !== null && position === "fixed" && values.inset === "0" && present.every((property) => ["position", "inset", "z-index"].includes(property))) {
    look.layer = layer;
    return;
  }
  if (values["z-index"] !== undefined) {
    if (LEVELS.has(values["z-index"])) look.level = LEVELS.get(values["z-index"]);
    else unconverted("z-index", values["z-index"]);
  }
  if (present.length === 0) return;
  if (position === "relative") {
    if (present.length === 1) look.stage = true;
    else fail();
    return;
  }
  if (position !== "absolute" && position !== "fixed") return fail();
  const offset = (value) => (value === "0" ? undefined : token(value) ?? null);
  const place = {};
  if (values.inset !== undefined) {
    if (present.some((property) => !["position", "inset"].includes(property))) return fail();
    const sides = values.inset.split(/\s+/);
    if (sides.length > 2) return fail();
    const [y, x = y] = sides.map(offset);
    if (x === null || y === null) return fail();
    Object.assign(place, { anchor: "fill" }, x === undefined ? {} : { x }, y === undefined ? {} : { y });
  } else {
    const translate = (values.transform ?? "").replace(/\s+/g, "");
    const middle = { x: values.left === "50%" && /^translate(X\(-50%\)|\(-50%,-50%\))$/.test(translate), y: values.top === "50%" && /^translate(Y\(-50%\)|\(-50%,-50%\))$/.test(translate) };
    if (values.transform !== undefined && !middle.x && !middle.y) return fail();
    const side = (axis, start, end) => {
      if (middle[axis]) return { name: null };
      if (values[start] !== undefined && values[end] !== undefined) return undefined;
      if (values[start] !== undefined) return { name: start, value: offset(values[start]) };
      if (values[end] !== undefined) return { name: end, value: offset(values[end]) };
      return undefined;
    };
    const y = side("y", "top", "bottom");
    const x = side("x", "left", "right");
    if (x === undefined || y === undefined || x.value === null || y.value === null) return fail();
    place.anchor = y.name === null && x.name === null ? "center" : [y.name, x.name].filter((name) => name !== null).join("-");
    if (x.value !== undefined) place.x = x.value;
    if (y.value !== undefined) place.y = y.value;
  }
  if (position === "fixed") place.over = "window";
  look.place = place;
}

/**
 * The tracks of a grid template, or null: minmax(0, 1fr) and 1fr are fr, auto is auto, a custom property is its metric, repeat(n, t) is
 * n tracks t, and repeat(auto-fill, minmax(m, 1fr)) is the one fill track of least width m.
 */
function tracksOf(template) {
  const text = template.replace(/\s+/g, " ").replace(/([(,])\s+/g, "$1").replace(/\s+([),])/g, "$1").trim();
  const fill = /^repeat\(auto-fill,minmax\(var\(--([a-z0-9-]+)\),1fr\)\)$/.exec(text);
  if (fill) return [{ fill: fill[1] }];
  const items = [];
  let depth = 0;
  let start = 0;
  for (let at = 0; at <= text.length; at += 1) {
    const ch = text[at];
    if (ch === "(") depth += 1;
    else if (ch === ")") depth -= 1;
    else if ((ch === " " || ch === undefined) && depth === 0) items.push(text.slice(start, at)), (start = at + 1);
  }
  const tracks = [];
  for (const item of items.filter((each) => each !== "")) {
    const repeat = /^repeat\((\d+),(.+)\)$/.exec(item);
    const one = (value) => (value === "1fr" || value === "minmax(0,1fr)" ? "fr" : value === "auto" ? "auto" : token(value));
    if (repeat) {
      const track = one(repeat[2]);
      if (track === null) return null;
      tracks.push(...Array.from({ length: Number(repeat[1]) }, () => track));
    } else {
      const track = one(item);
      if (track === null) return null;
      tracks.push(track);
    }
  }
  return tracks.length === 0 ? null : tracks;
}

// ---- page code ------------------------------------------------------------------------------------------------------------------------

/** The body of the function or const named symbol in text, or null; at is the line of its definition when the caller knows it. */
function bodyOf(text, symbol, at = null) {
  const lines = text.split("\n");
  const pattern = new RegExp(`^(export )?(async )?(function\\*? ${escape(symbol)}\\s*\\(|const ${escape(symbol)}\\s*=)`);
  // The definition at the line at, or the first one at the top level of the file.
  const start = at ?? lines.findIndex((line) => pattern.test(line));
  if (start < 0) return null;
  const indent = /^\s*/.exec(lines[start])[0];
  let end = start + 1;
  if (!(/[;}]\s*$/.test(lines[start]) && !lines[start].trimEnd().endsWith("{"))) {
    while (end < lines.length && !lines[end].startsWith(`${indent}}`)) end += 1;
    end += 1;
  }
  return { name: symbol, text: lines.slice(start, end).join("\n") };
}

/** The functions of the page files whose bodies create an element of the class base: {file, fn, variable, tag, text, args}. */
export function creatorsOf(base, files) {
  const found = [];
  const b = escape(base);
  // The class may stand anywhere in the class list of the element.
  const classText = `["'\`](?:[^"'\`]*\\s)?${b}(\\s[^"'\`]*)?["'\`]`;
  const patterns = [
    // const v = part(doc, "tag", "base", text), element("tag", "base", text), or a return of one, whose class may be an expression that
    // holds the class
    new RegExp(`(?:(?:const|let) (\\w+) = |return |\\b)(?:part|element)\\((?:doc, )?"(\\w+)", (?:"\\w+", )?[^,]*?${classText}[^,]*?(?:, ([^)]+))?\\)`),
    // v.className = "base"
    new RegExp(`(\\w+)\\.className = ${classText}`),
    // const v = helper(document, "base", …), a helper of the page that creates an element of the class it takes (helperTag)
    new RegExp(`(?:(?:const|let) (\\w+) = |return |\\b)([a-z]\\w*)\\((?:doc(?:ument)?, )?${classText}`),
  ];
  for (const [file, text] of files) {
    const lines = text.split("\n");
    lines.forEach((line, index) => {
      for (const pattern of patterns) {
        const match = pattern.exec(line);
        if (match === null) continue;
        let fnStart = index;
        while (fnStart > 0 && !/^\s*(export )?(async )?(function\*? \w+|const \w+ = (\([^)]*\)|\w+) =>)/.test(lines[fnStart])) fnStart -= 1;
        const fn = /(?:function\*? |const )(\w+)/.exec(lines[fnStart])?.[1] ?? null;
        const body = fn === null ? null : bodyOf(text, fn, fnStart);
        let tag = match[2] ?? null;
        let textArg = match[4] ?? null;
        if (textArg === "null") textArg = null;
        if (pattern === patterns[2]) {
          // The helper's tag is the element it creates; its class is a parameter that it sets as className.
          tag = helperTag(match[2], files);
          if (tag === null) continue;
          textArg = null;
        } else if (pattern === patterns[1]) {
          tag = new RegExp(`${escape(match[1])} = (?:document|doc)\\.createElement\\("(\\w+)"\\)`).exec(body?.text ?? "")?.[1] ?? null;
          textArg = new RegExp(`${escape(match[1])}\\.textContent = (\\w+)`).exec(body?.text ?? "")?.[1] ?? null;
        }
        const args = /\(([^)]*)\)/.exec(lines[fnStart])?.[1] ?? "";
        // An element made in the body of a loop is one of many items, which the enclosing lines of smaller indent show.
        let inLoop = false;
        for (let at = index - 1, indent = /^\s*/.exec(line)[0].length; at > fnStart && indent > 0; at -= 1) {
          const own = /^\s*/.exec(lines[at])[0].length;
          if (lines[at].trim() === "" || own >= indent) continue;
          indent = own;
          if (/\bfor \(|\.forEach\(|\.map\(/.test(lines[at])) inLoop = true;
        }
        const helper = pattern === patterns[2] ? match[2] : null;
        // part(tag, id, class) of the shell names an id before the class; the generator gives a part no id.
        const id = pattern === patterns[0] && new RegExp(`part\\("\\w+", "[\\w-]+", ${classText}`).test(line);
        found.push({ file, fn, variable: match[1], tag, text: textArg, args, body: body?.text ?? "", inLoop, helper, id });
      }
    });
  }
  return found;
}

/** The tag of the element that the page function fn creates with a class it takes as className, or null. */
function helperTag(fn, files) {
  if (["part", "element"].includes(fn)) return null;
  for (const text of files.values()) {
    const body = bodyOf(text, fn);
    if (body === null) continue;
    if (!/\.className = (?!["'`])\w+/.test(body.text)) return null;
    return /createElement\("(\w+)"\)|element\("(\w+)"/.exec(body.text)?.slice(1).find(Boolean) ?? null;
  }
  return null;
}

const TAG_ROLES = Object.freeze({ p: "paragraph", button: "button", a: "link", h1: "heading", h2: "heading", h3: "heading", h4: "heading", input: "textbox" });
const EVENTS = Object.freeze(["click", "dblclick", "pointerdown", "pointerup", "pointermove", "keydown", "dragstart", "contextmenu", "input", "change"]);

/** What the page code tells of an element: {tag, role, element, label, text, children, events, sources}. */
function pageFacts(base, part, files) {
  // The creators that the inventory names come first: another function may create the class for a composite of its own.
  const named = new Set((part.page ?? []).map((place) => place.symbol));
  const all = creatorsOf(base, files);
  const creators = all.some((creator) => named.has(creator.fn)) ? all.filter((creator) => named.has(creator.fn)) : all;
  const facts = { tag: null, role: null, element: false, item: false, id: false, label: null, text: false, children: false, events: [], sources: [] };
  // The bodies to read: the creators and the JS places of the inventory, which may hold the caller that names the element.
  const bodies = creators.map((creator) => ({ ...creator }));
  for (const place of part.page ?? []) {
    if (!place.file.endsWith(".js")) continue;
    const text = files.get(place.file);
    const body = text === undefined ? null : bodyOf(text, place.symbol);
    if (body !== null) bodies.push({ file: place.file, fn: place.symbol, variable: null, body: body.text });
  }
  const creatorFns = new Set(creators.map((creator) => creator.fn).filter(Boolean));
  for (const creator of creators) {
    facts.tag ??= creator.tag;
    if (creator.id || new RegExp(`${escape(creator.variable ?? "\\0")}\\.id = `).test(creator.body)) facts.id = true;
    // A helper that makes the element names it for the exposure and binds its command in its own body.
    const helper = creator.helper ? [...files.values()].map((text) => bodyOf(text, creator.helper)).find((body) => body !== null) : null;
    if (helper) {
      if (/\.dataset\.expose = /.test(helper.text)) facts.element = true;
      if (/\.textContent = /.test(helper.text)) facts.text = true;
      if (/\bbind\(/.test(helper.text)) facts.events.push(`click (${creator.file}: ${creator.helper})`);
    }
    if (creator.text !== null) facts.text = true;
    facts.sources.push(`${creator.file}: ${creator.fn}`);
  }
  for (const each of bodies) {
    // The variables that hold the element: the one a creator makes, or a call of a creator in a caller.
    const vars = new Set(each.variable ? [each.variable] : []);
    for (const fn of creatorFns) {
      for (const match of each.body.matchAll(new RegExp(`(?:const|let) (\\w+) = ${escape(fn)}\\(`, "g"))) vars.add(match[1]);
    }
    for (const v of vars) {
      const name = escape(v);
      const role = new RegExp(`${name}\\.setAttribute\\("role", "(\\w+)"\\)`).exec(each.body)?.[1];
      if (role) facts.role = role;
      if (new RegExp(`${name}\\.dataset\\.expose = `).test(each.body)) facts.element = true;
      // A key of the element tells the parts of one name apart: an item parameter of the generator.
      if (new RegExp(`${name}\\.dataset\\.key = `).test(each.body)) facts.item = true;
      const label = new RegExp(`${name}\\.setAttribute\\("aria-label", (\\w+)\\)`).exec(each.body)?.[1];
      if (label) facts.label = label;
      if (new RegExp(`${name}\\.(append|appendChild|replaceChildren)\\(`).test(each.body)) facts.children = true;
      for (const event of EVENTS) {
        if (new RegExp(`${name}\\.addEventListener\\("${event}"|bind\\(${name},[^)]*event: "${event}"|${name}\\.on${event} =`).test(each.body)) facts.events.push(`${event} (${each.file}: ${each.fn})`);
      }
      // A creator that takes a text argument and puts it into a child names the row by that text.
      if (each.variable === v && /\btext\b/.test(each.args ?? "") && new RegExp(`${name}\\.append\\([^;]*\\btext\\b`).test(each.body)) facts.label ??= "text";
    }
  }
  facts.events = [...new Set(facts.events)];
  return facts;
}

// ---- the draft -------------------------------------------------------------------------------------------------------------------------

/** The page sources: the stylesheets and the code of packages/workbench as path → text, read once. */
let pageCache = null;
export function pageSources(read) {
  if (read === readRepo && pageCache !== null) return pageCache;
  const listing = JSON.parse(read(INVENTORY));
  const paths = new Set();
  for (const part of listing.parts) for (const place of part.page ?? []) paths.add(place.file);
  // Every page file of this checkout, so a part is found where the page builds it, also outside the places of the inventory.
  const known = readdirSync(join(ROOT, PAGE_DIR)).filter((name) => name.endsWith(".js") || name.endsWith(".css")).map((name) => `${PAGE_DIR}/${name}`);
  for (const path of known) paths.add(path);
  const files = new Map();
  for (const path of paths) {
    try {
      files.set(path, read(path));
    } catch {
      // A place whose file is gone is a finding of scripts/component-coverage.mjs, not of the converter.
    }
  }
  const sheets = [...files].filter(([path]) => path.endsWith(".css")).map(([path, text]) => ({ path, rules: cssRules(text) }));
  // The code of the page outside the generated blocks: a generated factory is no hand creator of a class (F1987-27). The lines of a
  // block stay as empty lines, so the lines of the hand code keep their numbers.
  const blank = (text) => text.replace(/^\/\/ generated:begin [\s\S]*?^\/\/ generated:end \w+$/gm, (block) => block.replace(/[^\n]/g, ""));
  const code = new Map([...files].filter(([path]) => path.endsWith(".js")).map(([path, text]) => [path, blank(text)]));
  const result = { listing, sheets, code };
  if (read === readRepo) pageCache = result;
  return result;
}

let specCache = null;
/** The components of the spec of every family that read finds. */
function specComponents(read) {
  if (read === readRepo && specCache !== null) return specCache;
  const components = [];
  for (const family of Object.keys(FAMILIES)) {
    try {
      components.push(...JSON.parse(read(specFile(family))).components);
    } catch {
      // A family without a spec file has no component to hold a part.
    }
  }
  if (read === readRepo) specCache = components;
  return components;
}

// The over-look fields of a holder entry from their CSS declarations; another declaration stays todo.
const HOLDER_PROPERTIES = Object.freeze({
  color: (value) => (token(value) === null ? undefined : ["color", token(value)]),
  background: (value) => (token(value) === null ? undefined : ["background", token(value)]),
  "background-color": (value) => (token(value) === null ? undefined : ["background", token(value)]),
  "border-color": (value) => (token(value) === null ? undefined : ["border", token(value)]),
  border: (value) => (borderOf(value) === null ? undefined : ["border", borderOf(value)]),
  "font-weight": (value) => (WEIGHTS[value] === undefined ? undefined : ["weight", WEIGHTS[value]]),
});

/**
 * A conditional rule of the part as a holder entry (F1987-12): .holder<mark> > .part or .holder<mark> .part, whose holder is a component
 * of the spec, whose mark is a condition of the holder (holderMark of the generator) and whose declarations are over-look fields, on a
 * text or a button part. Returns {entry?, todo}: the entry of the fields it converts and a todo of the rest.
 */
function holderOf(rule, base, kind, components, parts, owners = new Map(), self = null) {
  const conditional = (decls) => (decls.length === 0 ? []
    : [{ kind: "conditional", where: rule.where, what: decls.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a rule of a holder, a descendant or a media query" }]);
  if (/\(@media/.test(rule.where)) return { todo: conditional(rule.decls) };
  const selector = rule.where.slice(rule.where.indexOf(": ") + 2).replace(/ ?> ?/g, " > ");
  // A rule whose subject, its last compound, is another class or a tag draws an inner part that the part holds: a look of that inner
  // part, which needs a component of its own with a holder entry, not a rule of this part.
  const subject = selector.replace(/\[[^\]]*\]|\([^)]*\)/g, "").split(/[\s>+~]+/).filter(Boolean).at(-1) ?? "";
  if (!new RegExp(`^\\.${escape(base)}(?![\\w-])`).test(subject)) {
    // A rule over the class of another part is a holder rule of that part, which its own draft reads with the rules of its class.
    const other = /^\.([\w-]+)/.exec(subject)?.[1];
    if (other !== undefined && owners.has(other) && owners.get(other) !== self) return { todo: [] };
    return { todo: [{ kind: "source", where: rule.where, what: "inner part", why: "a rule the part holds over an inner class or a tag; it is a look of that inner part, which needs a component of its own" }] };
  }
  const match = new RegExp(`^\\.([\\w-]+)((?:\\[[^\\]]+\\]|:[\\w-]+|\\.[\\w-]+)*)( > | )\\.${escape(base)}$`).exec(selector);
  if (match === null) return { todo: conditional(rule.decls) };
  const [, holderClass, mark, combinator] = match;
  // A holder of the spec gives its conditions by its parameters; a holder drawn by hand that the inventory lists marks one by
  // data-<flag>, which the draft reads from the mark, and names its page class (F1987-12.06).
  const spec = components.find((each) => each.targets?.page?.class === holderClass);
  const hand = spec === undefined ? parts.find((part) => baseClassOf(part) === holderClass) : undefined;
  if (spec === undefined && hand === undefined) {
    return { todo: [{ kind: "source", where: rule.where, what: `holder .${holderClass}`, why: `the holder .${holderClass} is no part of the inventory; its rule waits for it` }] };
  }
  // The page writes a data value in double quotes, as holderMark does.
  const written = mark.replace(/=([^"\]]+)\]/g, '="$1"]');
  const gestures = [{ flag: "hover" }, { flag: "focus" }];
  let condition;
  if (spec !== undefined) {
    const conditions = [{}, ...gestures, ...spec.params.flatMap((param) => (param.kind === "flag" ? [{ flag: param.name }]
      : param.kind === "choice" ? param.values.map((value) => ({ flag: param.name, value })) : []))];
    condition = conditions.find((each) => holderMark(spec, each.flag, each.value) === written);
  } else {
    const data = /^\[data-([a-z][a-z0-9-]*)(?:="([\w-]+)")?\]$/.exec(written);
    condition = written === "" ? {} : data !== null ? { flag: data[1], ...(data[2] === undefined ? {} : { value: data[2] }) }
      : gestures.find((each) => holderMark({}, each.flag) === written);
  }
  const holder = spec ?? { name: hand.name };
  if (condition === undefined || !["text", "button"].includes(kind)) return { todo: conditional(rule.decls) };
  const look = {};
  const rest = [];
  for (const [property, value] of rule.decls) {
    const field = HOLDER_PROPERTIES[property]?.(value);
    if (field === undefined) rest.push([property, value]);
    else look[field[0]] = field[1];
  }
  if (Object.keys(look).length === 0) return { todo: conditional(rule.decls) };
  return { entry: { holder: holder.name, ...(spec === undefined ? { page: holderClass } : {}), ...condition, ...(combinator === " > " ? { direct: true } : {}), look }, todo: conditional(rest) };
}

/** The base class of a part: the first page CSS symbol that is a plain class, else null. */
// A CSS place names the class alone or after its tag, as button.set-fold.
// A part whose only plain class is a modifier of a shared class, as .tabs--space of the row .tabs, takes the modifier: its rules are the
// rules of the part, and the shared class is the class of another part.
export const baseClassOf = (part) => {
  const classes = (part.page ?? []).map((place) => /^(?:[a-z]+)?\.([\w-]+)$/.exec(place.symbol)?.[1]).filter((name) => name !== undefined);
  return classes.find((name) => !name.includes("--")) ?? classes[0] ?? null;
};

/**
 * The descendant selector of a part whose inventory places name no class of its own: the first CSS place of the form <holder> <last>,
 * where holder is a class (after an optional tag) and last a tag or a class, as {selector, own, tag}; own is the kebab name of the part
 * and tag the tag of last, or null. A place with a state or an attribute after last is a rule of the same element, read by ownSheets.
 */
function descendantOf(part) {
  for (const place of part.page ?? []) {
    if (!place.file.endsWith(".css")) continue;
    const match = /^((?:[a-z]+)?\.[\w-]+) ([a-z]+|(?:[a-z]+)?\.[\w-]+)$/.exec(place.symbol);
    if (match === null) continue;
    const tag = /^[a-z]+/.exec(match[2])?.[0] ?? null;
    return { selector: place.symbol, own: part.name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`), tag };
  }
  return null;
}

/** The stylesheets with each selector that starts with the descendant selector read as the own class of the part, its state kept. */
function ownSheets(sheets, { selector, own }) {
  const pattern = new RegExp(`^${escape(selector)}(?![\\w-])`);
  return sheets.map(({ path, rules }) => ({
    path,
    rules: rules.map((rule) => ({ ...rule, selectors: rule.selectors.map((each) => each.replace(pattern, `.${own}`)) })),
  }));
}

/**
 * The class of a part whose inventory places name no CSS class: the first class that a JS place of the part creates, {base}; or what the
 * part is instead: a pseudo element of a rule ({pseudo}), the placement of another part under a class of the caller ({placed, by}), or
 * a composition of the parts of other functions ({composed}).
 */
function baseFromCode(part, code) {
  const pseudo = (part.page ?? []).find((place) => /::?(before|after)\b/.test(place.symbol));
  if (pseudo) return { pseudo: pseudo.symbol };
  // The first JS place is the builder of the part; the others are helpers it calls.
  const calls = new Set();
  for (const place of (part.page ?? []).filter((each) => each.file.endsWith(".js")).slice(0, 1)) {
    const body = code.has(place.file) ? bodyOf(code.get(place.file), place.symbol) : null;
    if (body === null) continue;
    const created = /(?:part|element)\((?:doc, )?"\w+", (?:"\w+", )?"([\w-]+)"/.exec(body.text)?.[1] ?? /\.className = "([\w-]+)"/.exec(body.text)?.[1];
    if (created) return { base: created };
    const option = /place: "([\w-]+)"/.exec(body.text);
    if (option) {
      // The function whose call holds the option: the open parenthesis before it that is not closed.
      let depth = 0;
      for (let at = option.index; at >= 0; at -= 1) {
        if (body.text[at] === ")") depth += 1;
        else if (body.text[at] === "(" && depth-- === 0) return { placed: option[1], by: /(\w+)$/.exec(body.text.slice(0, at))?.[1] ?? "?" };
      }
    }
    for (const match of body.text.matchAll(/(?:return |push\(|\[|, |\? |: )([a-z]\w*)\(/g)) if (builds(match[1], code)) calls.add(match[1]);
  }
  if (calls.size > 0) return { composed: [...calls] };
  // JS places that all exist and none of which builds an element make data only, as the text of a notice.
  const places = (part.page ?? []).filter((each) => each.file.endsWith(".js"));
  const bodies = places.map((place) => (code.has(place.file) ? bodyOf(code.get(place.file), place.symbol) : null));
  const data = places.length > 0 && !(part.page ?? []).some((each) => each.file.endsWith(".css")) && bodies.every((body) => body !== null)
    && places.every((place) => !builds(place.symbol, code));
  return data ? { data: true } : {};
}

/** Whether a function of the page code builds an element: it creates one, or calls a function that does (three calls deep). */
const BUILDS = new WeakMap();
function builds(fn, code, depth = 0) {
  if (!BUILDS.has(code)) BUILDS.set(code, new Map());
  const known = BUILDS.get(code);
  if (known.has(fn)) return known.get(fn);
  let result = false;
  for (const text of code.values()) {
    const body = bodyOf(text, fn);
    if (body === null) continue;
    if (/\b(part|element)\(|createElement\(/.test(body.text)) result = true;
    else if (depth < 3) {
      const called = new Set([...body.text.matchAll(/\b([a-z]\w*)\(/g)].map((match) => match[1]).filter((name) => name !== fn));
      result = [...called].some((name) => builds(name, code, depth + 1));
    }
    break;
  }
  if (depth === 0 || result) known.set(fn, result);
  return result;
}

/**
 * The spec draft of a class that no part of the inventory names: the element the page code builds by hand under that class
 * (F1987-27.99). The draft is the draft of a part of that class in the family, named by the class: {component, todo}.
 */
export function convertClass(base, family, read = readRepo) {
  return draftOf({ name: camel(base.replace(/__/g, "-")), family, summary: `the element of the class .${base}`, page: [] }, read, base, new Set());
}

/**
 * The spec draft of the part named name: {component, todo}. todo lists each thing the draft does not hold, by its kind: gesture, state,
 * conditional, generator (a field the generator lacks or refuses) and source (the page code does not show it).
 */
export function convertPart(name, read = readRepo) {
  const { listing } = pageSources(read);
  const part = listing.parts.find((each) => each.name === name);
  if (part === undefined) throw new Error(`${INVENTORY} lists no part ${name}`);
  return draftOf(part, read, null, new Set());
}

/**
 * The draft of a part of the inventory, or of an item class that a part makes once per entry (given, F1987-27): {component, todo,
 * uses?, companions?}. Each item class becomes a companion draft of its own, named by the class, whose todo names its part.
 */
function draftOf(part, read, given, seen) {
  const { listing, sheets: pageSheets, code } = pageSources(read);
  let sheets = pageSheets;
  const { name } = part;
  const todo = [];
  let base = given ?? baseClassOf(part);
  // A part that the page styles only through a descendant selector of its holder, as .notice-center__head button, takes a class of its
  // own, the kebab name of the part: its rules are the rules of that selector, and the page gives the element the class.
  const descendant = base === null ? descendantOf(part) : null;
  if (descendant !== null) {
    base = descendant.own;
    sheets = ownSheets(pageSheets, descendant);
    todo.push({ kind: "source", where: descendant.selector, what: "own class", why: `the page gives the element the class ${descendant.own}, which its rules name as ${descendant.selector}` });
  }
  if (base === null) {
    const found = baseFromCode(part, code);
    base = found.base ?? null;
    if (found.pseudo) todo.push({ kind: "generator", where: found.pseudo, what: "pseudo element", why: "a part drawn by a pseudo element of a rule, which no part kind draws" });
    else if (found.placed) todo.push({ kind: "source", where: `${found.by}(…, { place: "${found.placed}" })`, what: "placement", why: `the part is ${found.by} placed under the class ${found.placed} of its caller; it is a use of that component` });
    else if (found.composed) todo.push({ kind: "source", where: (part.page ?? []).map((place) => place.symbol).join(", "), what: "composition", why: `the page builds it of the parts ${found.composed.join(", ")}; its spec is a placement of them` });
    else if (found.data) todo.push({ kind: "source", where: (part.page ?? []).map((place) => place.symbol).join(", "), what: "no element", why: "the page code of the part makes no element; it is data that another part draws" });
    else if (base === null) todo.push({ kind: "source", where: INVENTORY, what: "page class", why: "neither the inventory nor the page code names a class of the part" });
    if (base === null) return { component: { name, family: part.family, summary: part.summary }, todo };
  }
  const rules = rulesOf(base, sheets);
  const facts = pageFacts(base, part, code);
  if (descendant !== null && descendant.tag !== null) facts.tag ??= descendant.tag;
  const own = rules.own.flatMap((rule) => rule.decls);
  const ownValues = Object.fromEntries(own);
  const where = rules.own.map((rule) => rule.where).join("; ") || `.${base}`;
  if (rules.own.length === 0) todo.push({ kind: "source", where: `.${base}`, what: "CSS rule", why: "no stylesheet of the page has a rule of the class alone" });

  // The kind: a text the person drags is a handle, a flex or grid box or an element that holds children is a row, a button tag a
  // button, anything else a text.
  let kind;
  if (ownValues.cursor === "grab" && !facts.children) kind = "handle";
  // A button element stays a button when it lays its children in a flex box: the generator nests parts in a button.
  else if (facts.tag === "button") kind = "button";
  else if (["flex", "inline-flex", "grid"].includes(ownValues.display) || facts.children) kind = "row";
  else kind = "text";

  const { look, todo: lookTodo } = lookOf(own, kind, where, kind === "handle" ? HANDLE_DRAWS : {});
  todo.push(...lookTodo);
  // The font of a row is the text look that its items take (look.text of a row of the generator).
  if (kind === "row") {
    const text = Object.fromEntries(ROW_TEXT_KEYS.filter((key) => look[key] !== undefined).map((key) => [key, look[key]]));
    if (Object.keys(text).length > 0) {
      for (const key of Object.keys(text)) delete look[key];
      if (look.color !== undefined) text.color = look.color, delete look.color;
      look.text = text;
    }
  }
  // A column of a block element: the rows of a box that sets no display stand one under the other.
  if (kind === "row" && (ownValues.display === undefined || ownValues.display === "block")) look.direction = "column";
  if (kind === "row" && ownValues.display === "grid" && look.columns === undefined) todo.push({ kind: "generator", where, what: `display: grid; grid-template-columns: ${ownValues["grid-template-columns"] ?? ""}`, why: "a grid of named tracks" });
  if (kind === "row" && ownValues.width === "var(--fill)") look.width = "fill";

  // The line between two items: the child rows draw a top border that the first one drops.
  for (const child of rules.children) {
    const top = child.decls.find(([property]) => property === "border-top");
    const first = rules.children.find((each) => each.selector === `${child.selector}:first-child`);
    if (top && borderOf(top[1]) && first?.decls.some(([property, value]) => property === "border-top" && value === "0")) look.between = borderOf(top[1]);
  }

  for (const sibling of rules.siblings) {
    const top = sibling.decls.find(([property]) => property === "border-top");
    if (top && borderOf(top[1]) && sibling.decls.length === 1) look.between = borderOf(top[1]);
    else todo.push({ kind: "conditional", where: sibling.where, what: sibling.decls.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a rule of a holder, a descendant or a media query" });
  }

  // The inner elements: the other CSS places of the part and the classes of its inner rules. A class that another part or a component owns
  // is a use of that part; a plain class that nobody owns is a nested part of this one (F1987-11.05); a rule of a holder or a context is a
  // conditional rule.
  const owners = classOwners(listing, read);
  const inner = new Set([
    ...(part.page ?? []).filter((place) => place.file.endsWith(".css")).map((place) => place.symbol),
    ...rules.children.map((child) => child.selector.replace(/:(first|last)-child$/, "")),
  ]);
  const nested = [];
  const uses = [];
  const companions = [];
  for (const selector of inner) {
    if (selector === `.${base}` || selector.startsWith(`.${base}--`)) continue;
    if (descendant !== null && selector === descendant.selector) continue;
    // A rule that names the class of the part in a context, a state or a holder is read by rulesOf with the rules of the class; a tag before
    // a plain class names that class.
    if (new RegExp(`\\.${escape(base)}(?![\\w-])`).test(selector)) continue;
    const plain = /^(?:[a-z]+)?\.([\w-]+)$/.exec(selector)?.[1];
    if (plain === undefined) {
      todo.push({ kind: "conditional", where: selector, what: "inner rule", why: "a rule of a holder or a context over an inner element" });
      continue;
    }
    const owner = owners.get(plain);
    if (owner !== undefined && owner !== name) {
      uses.push({ class: plain, part: owner });
      continue;
    }
    if (/--[\w-]+$/.test(plain) && inner.has(`.${plain.replace(/--[\w-]+$/, "")}`)) {
      todo.push({ kind: "generator", part: `.${plain.replace(/--[\w-]+$/, "")}`, where: selector, what: "modifier of a nested part", why: "a nested part takes no modifier" });
      continue;
    }
    // An element that the page code makes once per item is an item of the children of the caller, as the rows of a list, with the
    // elements made in the same loop; it needs a component of its own.
    // An element made in the same loop as the part itself belongs to each one of them.
    const baseLoops = new Set(creatorsOf(base, code).filter((creator) => creator.inLoop).map((creator) => `${creator.file}:${creator.fn}`));
    if (creatorsOf(plain, code).some((creator) => creator.inLoop && !baseLoops.has(`${creator.file}:${creator.fn}`))) {
      // The item is a component of its own, a draft named by its class, which the caller places in the children of the part.
      if (seen.has(plain)) continue;
      seen.add(plain);
      const itemName = camel(plain.replace(/__/g, "-"));
      const item = draftOf({ name: itemName, family: part.family, summary: `an item of ${part.summary}`, page: [] }, read, plain, seen);
      companions.push(item.component, ...(item.companions ?? []));
      todo.push(...item.todo.map((each) => ({ part: `.${plain}`, ...each })));
      continue;
    }
    // An inner class that no creator of the part makes is drawn by other code: a part of its own, not a nested part of this one.
    // The code of the part is each function that makes its class and each function that one calls.
    // The code of the part is also every JS place that the inventory names for it.
    const makers = new Set([...(part.page ?? []).filter((place) => place.file.endsWith(".js")).map((place) => place.symbol), ...creatorsOf(base, code).flatMap((creator) => [creator.fn, ...[...creator.body.matchAll(/\b([a-z]\w*)\(/g)].map((match) => match[1])])]);
    if (!creatorsOf(plain, code).some((creator) => makers.has(creator.fn))) {
      todo.push({ kind: "source", where: selector, what: "inner part", why: "an inner class that the code of the part does not make; it needs a component of its own" });
      continue;
    }
    const child = innerPart(plain, sheets, code);
    nested.push(child.part);
    todo.push(...child.todo);
    // The generator names the class of a nested part <class>__<key or text> (childClass); a page class of another name would change
    // the page, so the draft waits for a nested part of the page's own class (F1987-27).
    const written = `${base}__${(child.part.key ?? child.part.text ?? "").replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`)}`;
    if (written !== plain) todo.push({ kind: "generator", part: `.${plain}`, where: selector, what: "nested class", why: "the generator names a nested part <class>__<key>, not the class of the page" });
  }

  // The modifiers: a class base--name is a flag parameter of that name whose look draws over the look.
  const modifiers = [];
  for (const [modifier, decls] of rules.modifiers) {
    const { look: over, todo: overTodo } = lookOf(decls, kind, `.${base}--${modifier}`);
    // A modifier states only what differs from the look.
    for (const key of Object.keys(over)) if (JSON.stringify(over[key]) === JSON.stringify(look[key])) delete over[key];
    todo.push(...overTodo);
    modifiers.push({ modifier: camel(modifier), look: over });
  }

  for (const state of rules.states) todo.push({ kind: "state", where: state.where, what: state.decls.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a state rule; the spec needs its flag and state" });
  const holders = [];
  // A rule over the svg of the part, .base svg, is the look of the icon that the part draws before its other parts: an icon child of an
  // icon parameter at the size of the rule and the named stroke that the page code draws the icon at (F1987-27.62).
  let iconChild = null;
  let iconRule = null;
  for (const each of rules.conditional) {
    const selector = each.where.slice(each.where.indexOf(": ") + 2).replace(/ ?> ?/g, " > ");
    if (iconChild !== null || /\(@media/.test(each.where) || !new RegExp(`^\\.${escape(base)}(?: > | )svg$`).test(selector)) continue;
    const values = Object.fromEntries(each.decls);
    const size = /^var\(--([\w-]+)\)$/.exec(values.width ?? "")?.[1];
    if (size === undefined || values.height !== values.width) continue;
    const rest = each.decls.filter(([property, value]) => !["width", "height"].includes(property) && !(property === "flex" && value === "none"));
    const drawn = creatorsOf(base, code).map((creator) => /\bdesignIcon\(\s*["'][\w-]+["']\s*(?:,\s*["']([\w-]+)["']\s*)?\)/.exec(creator.body)).find((match) => match);
    iconChild = { kind: "icon", icon: "icon", look: { size, ...(drawn ? { stroke: drawn[1] ?? "design" } : {}) } };
    iconRule = each;
    if (!drawn) todo.push({ kind: "source", where: each.where, what: "icon stroke", why: "no page code of the part draws its icon, so the named stroke is not read" });
    if (rest.length > 0) todo.push({ kind: "conditional", where: each.where, what: rest.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a rule over the icon of the part" });
  }
  for (const each of rules.conditional) {
    if (each === iconRule) continue;
    const held = holderOf(each, base, kind, specComponents(read), listing.parts, owners, name);
    if (held.entry !== undefined) holders.push(held.entry);
    todo.push(...held.todo);
  }
  for (const event of facts.events) todo.push({ kind: "gesture", where: event, what: event.split(" ")[0], why: "an event the page code binds; the spec needs its behavior" });
  if (facts.sources.length === 0) todo.push({ kind: "source", where: PAGE_DIR, what: `the code that creates .${base}`, why: "no page function creates the class, so the role and the parameters are not read" });

  // The role, the element and the parameters.
  let role = facts.role ?? TAG_ROLES[facts.tag] ?? null;
  const params = [];
  const parts = { kind };
  let behaviors = [];
  if (facts.element) params.push({ name: "name", kind: "element" });
  if (facts.element && facts.item) params.push({ name: "key", kind: "item" });
  if (facts.id) todo.push({ kind: "source", where: `.${base}`, what: "id", why: "the page gives the element an id, which no part kind writes" });
  if (kind === "handle") {
    // The handle contract: a button keyed by an item, of its text, that drops its start padding by its lead flag and carries the press,
    // the double press and the drag (F1987-8.36).
    role = "button";
    params.push({ name: "key", kind: "item" }, { name: "text", kind: "text" }, { name: "lead", kind: "flag" });
    Object.assign(parts, { text: "text", lead: "lead" });
    behaviors = ["press", "doublePress", "drag"];
    // The handle draws these gestures by its contract.
    for (let index = todo.length - 1; index >= 0; index -= 1) if (todo[index].kind === "gesture") todo.splice(index, 1);
  } else if (kind === "row") {
    // An exposed box that names no role is a group of its parts for the exposure, the role the generator gives a named row of no other.
    if (facts.element && role === null) role = "group";
    if (facts.label !== null) params.push({ name: facts.label === "text" ? "text" : "label", kind: "text" });
    params.push({ name: "children", kind: "children" });
    parts.children = "children";
    if (facts.label !== null) parts.label = facts.label === "text" ? "text" : "label";
  } else {
    params.push({ name: "text", kind: "text" });
    parts.text = "text";
    // A button of the role button whose press the page binds carries the press, which the generator binds to its command.
    if (kind === "button" && role === "button" && facts.events.some((event) => event.startsWith("click "))) {
      behaviors = ["press"];
      for (let index = todo.length - 1; index >= 0; index -= 1) if (todo[index].kind === "gesture") todo.splice(index, 1);
    }
  }
  // The nested parts, in the child format of the generator: each text of its own text parameter, each nested row of a children parameter
  // of its key, and the children of the caller in a slot after them; a button and a row nest parts (F1987-18.01).
  if (nested.length > 0) {
    for (const child of nested) {
      const param = child.kind === "row" ? { name: child.key, kind: "children" } : child.text !== undefined ? { name: child.text, kind: "text" } : null;
      if (param !== null && !params.some((each) => each.name === param.name)) params.push(param);
    }
    const slot = parts.children === "children" ? [{ kind: "slot", children: "children" }] : [];
    parts.children = [...nested, ...slot];
    if (!["button", "row"].includes(kind)) todo.push({ kind: "generator", where: `.${base}`, what: "nested parts", why: `the generator nests parts in a button and a row only, not in a ${kind}` });
  }
  if (iconChild !== null) {
    params.push({ name: "icon", kind: "icon" });
    if (Array.isArray(parts.children)) parts.children = [iconChild, ...parts.children];
    else if (parts.children === "children") parts.children = [iconChild, { kind: "slot", children: "children" }];
    else if (kind === "button") parts.children = [iconChild, { kind: "text", text: parts.text }];
    else todo.push({ kind: "generator", where: `.${base} svg`, what: "icon child", why: `the generator nests an icon in a button and a row only, not in a ${kind}` });
  }
  for (const { modifier } of modifiers) params.push({ name: modifier, kind: "flag" });

  // A part that the page builds in components-form.js is copied into the plugin kit, which draws the families controls and room, so its
  // draft is in controls when the inventory names another family; the kit factory stays unnamed there, as the draft moved it.
  const page = { class: base };
  let family = part.family;
  // A part is a kit part when the inventory names a place in components-form.js or the code there creates its class.
  const kit = (part.page ?? []).find((place) => place.file === `${PAGE_DIR}/components-form.js`)?.symbol
    ?? creatorsOf(base, code).find((creator) => creator.file === `${PAGE_DIR}/components-form.js`)?.fn;
  if (kit && KIT_FAMILIES.includes(part.family)) page.kit = kit;
  else if (kit) {
    family = "controls";
    todo.push({ kind: "source", where: `${PAGE_DIR}/components-form.js: ${kit}`, what: `family ${part.family} -> controls`,
      why: "the kit copies this part, so its spec is in a kit family; set targets.page.kit and the inventory family when the part moves" });
  }

  const component = {
    name,
    family,
    summary: part.summary,
    element: facts.element ? "name" : null,
    role,
    params,
    parts,
    look,
    states: [],
    ...(modifiers.length > 0 ? { modifiers } : {}),
    ...(holders.length > 0 ? { holders } : {}),
    behaviors,
    targets: { page },
  };

  // A text or a button that names no color takes the color of its holder on the page, which mygo and gpuikit cannot inherit: the draft
  // waits for the color that its holder gives it (F1987-27).
  if ((kind === "text" || kind === "button") && look.color === undefined && holders.length === 0) {
    todo.push({ kind: "source", where, what: "color", why: "a text that names no color inherits the color of its holder, which the draft does not know" });
  }
  // The generator of this checkout reads the draft as it reads the spec; a refusal names the field it lacks.
  try {
    // The holders of the draft are components of the spec, read with it.
    const holderSpecs = [...new Set(holders.map((entry) => entry.holder))].map((holder) => specComponents(read).find((each) => each.name === holder)).filter((each) => each !== undefined);
    readSpec({ components: [...holderSpecs, component] }, JSON.parse(read(DECLARATION)));
  } catch (error) {
    todo.push({ kind: "generator", where: "scripts/generate-components.mjs", what: "readSpec", why: error.message.replace(/^[^:]*: component \w+: /, "") });
  }
  return { component, todo, ...(uses.length > 0 ? { uses } : {}), ...(companions.length > 0 ? { companions } : {}) };
}

/** The owner of each page class: the part of the inventory whose first class it is, or the component of the spec that writes it. */
export function classOwners(listing, read) {
  const owners = new Map();
  for (const family of Object.keys(FAMILIES)) {
    let spec;
    try {
      spec = JSON.parse(read(specFile(family)));
    } catch {
      continue;
    }
    for (const component of spec.components ?? []) if (component.targets?.page?.class) owners.set(component.targets.page.class, component.name);
  }
  for (const each of listing.parts) {
    const base = baseClassOf(each);
    if (base !== null && !owners.has(base)) owners.set(base, each.name);
  }
  return owners;
}

/** The text parameter that a text argument of the page code names: part.title and title name title; a literal names none. */
const paramNameOf = (arg) => (arg === null || arg === undefined ? null : /(?:^|\.)([a-z][A-Za-z0-9]*)$/.exec(arg.trim())?.[1] ?? null);

/**
 * A nested part of the class cls: {part, todo}. The part is a text {kind, text, look} named after the text that the page code gives the
 * element, or after the class; an element that holds others is a row, which the child format does not hold. Each todo names the part.
 */
function innerPart(cls, sheets, code) {
  const rules = rulesOf(cls, sheets);
  const own = rules.own.flatMap((rule) => rule.decls);
  const values = Object.fromEntries(own);
  const creators = creatorsOf(cls, code);
  const textArg = creators.find((creator) => creator.text !== null)?.text ?? null;
  const box = ["flex", "inline-flex", "grid"].includes(values.display) || (textArg === null && creators.some((creator) => new RegExp(`${escape(creator.variable ?? "\\0")}\\.append\\(`).test(creator.body)));
  const kind = box ? "row" : "text";
  const where = rules.own.map((rule) => rule.where).join("; ") || `.${cls}`;
  const { look, todo } = lookOf(own, kind, where);
  const text = paramNameOf(textArg) ?? camel(cls.replace(/^.*__/, ""));
  // A nested row is named by its key, the last word of its class, and holds the parts that the page code appends to it, which its caller
  // gives through a slot of a children parameter of that key (F1987-18.02).
  const key = camel(cls.replace(/^.*__/, ""));
  // A nested row takes the look keys of a nested row only; any other key of its look, as shrink, is a todo of its part.
  const outside = kind === "row" ? Object.keys(look).filter((field) => !NESTED_ROW_LOOK_KEYS.includes(field)) : [];
  for (const field of outside) {
    todo.push({ kind: "generator", where, what: `look ${field}`, why: `a nested row takes no look field ${field}` });
    delete look[field];
  }
  const part = kind === "text" ? { kind, text, look } : { kind, key, look, children: [{ kind: "slot", children: key }] };
  if (rules.own.length === 0) todo.push({ kind: "source", where: `.${cls}`, what: "CSS rule", why: "no stylesheet of the page has a rule of the class alone" });
  for (const [modifier] of rules.modifiers) todo.push({ kind: "generator", where: `.${cls}--${modifier}`, what: "modifier of a nested part", why: "a nested part takes no modifier" });
  for (const state of rules.states) todo.push({ kind: "state", where: state.where, what: state.decls.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a state rule of a nested part" });
  for (const each of rules.conditional) todo.push({ kind: "conditional", where: each.where, what: each.decls.map(([p, v]) => `${p}: ${v}`).join("; "), why: "a rule of a holder, a descendant or a media query" });
  return { part, todo: todo.map((item) => ({ part: `.${cls}`, ...item })) };
}

// ---- the match rate --------------------------------------------------------------------------------------------------------------------

/** The leaves of a value as path → JSON; params are keyed by their names. */
function leaves(value, path, out) {
  if (Array.isArray(value) && value.every((each) => each && typeof each === "object" && typeof each.name === "string")) {
    for (const each of value) leaves(each, `${path}.${each.name}`, out);
  } else if (Array.isArray(value) && value.every((each) => each && typeof each === "object" && typeof each.modifier === "string")) {
    for (const each of value) leaves(each.look, `${path}.${each.modifier}`, out);
  } else if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const [key, each] of Object.entries(value)) leaves(each, path === "" ? key : `${path}.${key}`, out);
  } else out.set(path, JSON.stringify(value));
  return out;
}

/** The fields that the match rate compares: all but the name, the family and the summary, which are prose or identity. */
const COMPARED = Object.freeze(["element", "role", "params", "parts", "look", "states", "modifiers", "behaviors", "targets"]);

/** The share of the compared leaves of draft and truth that are equal: {rate, equal, total, differ}. */
export function matchRate(draft, truth) {
  const pick = (component) => Object.fromEntries(COMPARED.map((key) => [key, component[key] ?? (key === "element" || key === "role" ? null : [])]));
  const a = leaves(pick(draft), "", new Map());
  const b = leaves(pick(truth), "", new Map());
  const keys = [...new Set([...a.keys(), ...b.keys()])].filter((key) => !(a.get(key) === "[]" && !b.has(key)) && !(b.get(key) === "[]" && !a.has(key)));
  const differ = keys.filter((key) => a.get(key) !== b.get(key)).sort();
  return { rate: keys.length === 0 ? 1 : (keys.length - differ.length) / keys.length, equal: keys.length - differ.length, total: keys.length, differ };
}

// ---- the sort ---------------------------------------------------------------------------------------------------------------------------

/** The group of a draft: A with an empty todo, B with gestures and states only, C when a field the generator lacks or a source comes first. */
export function groupOf(todo) {
  if (todo.length === 0) return "A";
  if (todo.every((item) => item.kind === "gesture" || item.kind === "state")) return "B";
  return "C";
}

/**
 * The features that a draft of group C waits for, each named once: a look field of a CSS property, a rule of a holder or a media query,
 * a refusal of the generator, or a source the inventory does not name.
 */
export function missingOf(todo) {
  const names = todo.filter((item) => item.kind !== "gesture" && item.kind !== "state").map((item) => {
    if (item.kind === "conditional") return /\(@media/.test(item.where) ? "media query rules" : "holder rules: a look that a holder or a context draws over the part";
    if (item.kind === "source" && item.what === "inner part") return "source: inner classes that need components of their own";
    if (item.kind === "source") return `source: ${item.why}`;
    if (item.what === "readSpec") return `generator refuses: ${item.why}`;
    if (item.why === "no look field holds it") return `look field for ${item.what.replace(/:.*/, "")}`;
    return item.why;
  });
  return [...new Set(names)];
}

/** The parts that the page draws by hand, each with its draft group and its todo. Writes nothing. */
export function sortHandParts(read = readRepo) {
  const { listing } = pageSources(read);
  const states = coverage(listing, read);
  const sorted = [];
  for (const [index, part] of listing.parts.entries()) {
    if (states[index].hosts.page !== "hand") continue;
    const { todo } = convertPart(part.name, read);
    const group = groupOf(todo);
    sorted.push({ name: part.name, family: part.family, group, ...(group === "C" ? { missing: missingOf(todo) } : {}), todo });
  }
  return sorted;
}

/**
 * Writes the drafts of group A into the spec of their families (F1987-27): each draft and its companions is appended to
 * docs/spec/components/<family>.json unless the family already has a component of its name. names limits the parts; returns the names
 * written by family.
 */
export function writeDrafts(names = null, read = readRepo) {
  const written = {};
  const byFamily = new Map();
  for (const part of sortHandParts(read)) {
    if (part.group !== "A" || (names !== null && !names.includes(part.name))) continue;
    const { component, companions = [] } = convertPart(part.name, read);
    for (const each of [component, ...companions]) {
      if (!byFamily.has(each.family)) byFamily.set(each.family, []);
      byFamily.get(each.family).push(each);
    }
  }
  for (const [family, components] of byFamily) {
    const path = join(ROOT, specFile(family));
    const spec = JSON.parse(readFileSync(path, "utf8"));
    for (const component of components) {
      if (spec.components.some((each) => each.name === component.name)) continue;
      spec.components.push(component);
      (written[family] ??= []).push(component.name);
    }
    writeFileSync(path, `${JSON.stringify(spec, null, 2)}\n`);
  }
  return written;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [arg] = process.argv.slice(2);
  if (arg === undefined) {
    console.error("usage: node scripts/spec-from-page.mjs <part> | --all | --rates <file> [rev]");
    process.exit(2);
  }
  // --rates <file>: the match rate of the draft of each component of a file of {parts: [{component}]}, as the fixture of the test.
  // An optional revision reads the page as it was there, as the test reads the hand code of its truth.
  const at = process.argv[4];
  const readAt = at === undefined ? readRepo : (path) => execFileSync("git", ["show", `${at}:${path}`], { cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
  const rates = (path) => JSON.parse(readFileSync(path, "utf8")).parts.map(({ component }) => ({ name: component.name, ...matchRate(convertPart(component.name, readAt).component, component) }));
  if (arg === "--write") {
    console.log(JSON.stringify(writeDrafts(process.argv.length > 3 ? process.argv.slice(3) : null), null, 2));
    process.exit(0);
  }
  const output = arg === "--all" ? sortHandParts() : arg === "--rates" ? rates(process.argv[3]) : convertPart(arg);
  console.log(JSON.stringify(output, null, 2));
}
