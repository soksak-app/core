// Generates the tracked files of the view component kit of @soksak/plugin-api (docs/spec/plugins.md#view-component-kit) from the sources of
// the form components of the workbench, so a view draws the components that core draws and the two cannot drift:
//
//   packages/plugin-api/ui-shapes.js  the bytes of packages/workbench/components-form.js, the shapes of the form components, and the generated
//                                     block of the surface of packages/workbench/settings-components.js
//   packages/plugin-api/ui-style.js   the rules of packages/workbench/settings.css and ROW_WIDTH_RULES of chrome-metrics.js whose every
//                                     selector names only classes of the kit, at the top or inside a container query, with the custom properties that those rules read and that a
//                                     view does not receive as theme tokens: the chrome metrics of workbench.json and the :root values of
//                                     app.css, declared on the elements of the kit; a rule of a generated block stands in the same block
//   packages/plugin-api/ui-icons.js   the core icons of packages/workbench/icons.js and the design icons of workbench.json
//   packages/plugin-api/view-theme.js the names of the theme tokens of workbench.json and their values in the default settings
//                                     (theme-tokens.js), the start theme of the testing host
//   packages/plugin-api/ui-room.js    the bytes of packages/workbench/components-room.js, the shapes of the room components
//   packages/plugin-api/ui-room-style.js the rules of packages/workbench/room.css with the values that they read
//   packages/plugin-api/ui-frames.js  the bytes of packages/workbench/components-frames.js, the shapes of the frames of a view
//   packages/plugin-api/ui-frames-style.js the rules of packages/workbench/frames.css with the values that they read
//
// scripts/check-generated-copies.mjs compares the tracked files with what this module produces now and fails on any difference.
//
//   node scripts/generate-view-ui.mjs          writes the files
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { isProgram } from "./program.mjs";
import { scaleProperties } from "../packages/workbench/scale.js";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The generated files, from the repository root. */
export const VIEW_UI_FILES = Object.freeze({
  shapes: "packages/plugin-api/ui-shapes.js",
  style: "packages/plugin-api/ui-style.js",
  icons: "packages/plugin-api/ui-icons.js",
  theme: "packages/plugin-api/view-theme.js",
  declaration: "packages/plugin-api/workbench-declaration.json",
  room: "packages/plugin-api/ui-room.js",
  roomStyle: "packages/plugin-api/ui-room-style.js",
  frames: "packages/plugin-api/ui-frames.js",
  framesStyle: "packages/plugin-api/ui-frames-style.js",
});

/** The source of the shapes, which the kit copies byte for byte. */
export const SHAPES_SOURCE = "packages/workbench/components-form.js";
/** The family file of the settings components, whose generated block of the surface the kit copies beside the shapes (F1987-40.22). */
const SETTINGS_SHAPES = "packages/workbench/settings-components.js";

/** The generated block of a component in text, with its markers, as the kit copies it. */
function generatedBlock(text, name) {
  const lines = text.split("\n");
  const begin = lines.findIndex((line) => line.includes(`generated:begin ${name} `));
  const end = lines.findIndex((line) => line.includes(`generated:end ${name}`));
  if (begin < 0 || end < begin) throw new Error(`${name} has no generated block in ${SETTINGS_SHAPES}`);
  return `${lines.slice(begin, end + 1).join("\n")}\n`;
}

/**
 * The sources of the room components, which the views of the clubhouse plugin draw and no workbench does: the shapes, which the kit copies
 * byte for byte, and the rules, every rule of which the kit carries with the values that it reads.
 */
export const ROOM_SOURCE = "packages/workbench/components-room.js";
export const ROOM_RULES = "packages/workbench/room.css";

/**
 * The sources of the frames that the kit draws in the document of a view, the head of a layer and the frame of a modal, which no workbench
 * page draws (F1987-71.42): the shapes, which the kit copies byte for byte, and the rules with the values that they read.
 */
export const FRAMES_SOURCE = "packages/workbench/components-frames.js";
export const FRAMES_RULES = "packages/workbench/frames.css";

/**
 * The classes of the elements that the shapes draw. A rule of settings.css is a rule of the kit when every selector that it keeps names
 * only these classes; a selector of a rule that names any other class stays out of the kit.
 */
export const KIT_CLASSES = Object.freeze([
  "set-surface", "set-icon", "set-group", "set-group__name", "set-group__desc", "set-box", "set-fold", "set-fold__label",
  "set-fold__end", "set-fold__summary", "set-fold-title", "set-fold-box", "set-row-pad", "set-row", "set-row-wide", "set-row-lead", "set-row-branch", "set-row__label", "set-row__name", "set-row__control",
  "set-row-lead__mark", "set-row-lead__head", "set-row-wide__label", "set-row-wide__control", "set-row-wide__main",
  "set-caption", "set-caption--help", "set-btn", "set-btn__label", "set-btn--iconOnly", "set-btn--selected", "set-overlay-toggle", "set-overlay-toggle__label", "set-toggle", "set-segmented", "set-segmented__b", "set-badge", "set-badge__text", "set-badge--chip",
  "set-chip", "set-chip--removable", "set-chip__text", "set-chip__x", "set-chip--missing", "set-input", "set-input--invalid", "set-input--mono",
  "set-text-w", "set-select-w", "set-select", "set-select__v", "set-pop", "set-opt", "set-opt--hi", "set-opt__check", "set-opt__hint", "set-help",
  "set-help--err", "set-help--warn", "set-toast", "set-toast__text", "set-keys", "set-path", "set-path--elide", "set-value", "set-value--mono",
  "set-choice", "set-choice__body", "set-choice__text", "set-keys__item", "set-keys__key", "set-keys__label", "set-folder-box",
  "set-activity-dot",
  "set-link",
]);

/** The chrome metrics that the Select of the kit reads in script: the distances of its list from the box and from the edge of the window. */
export const SELECT_METRICS = Object.freeze(["set-pop-gap", "set-pop-edge"]);

/** Removes the comments of a stylesheet. */
const withoutComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, "");

/** Splits text at each separator outside parentheses, brackets and quotes. */
export function splitTop(text, separator) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quote !== null) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth++;
    else if (ch === ")" || ch === "]") depth--;
    else if (ch === separator && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter((part) => part !== "");
}

/** The top-level blocks of a stylesheet without comments: {prelude, body}; an at-rule keeps its whole body. */
export function cssBlocks(css) {
  const text = withoutComments(css);
  const blocks = [];
  let at = 0;
  while (at < text.length) {
    const open = text.indexOf("{", at);
    if (open < 0) {
      if (text.slice(at).trim() !== "") throw new Error(`the stylesheet ends with text outside a block: ${text.slice(at).trim().slice(0, 40)}`);
      break;
    }
    let depth = 1;
    let quote = null;
    let close = open + 1;
    for (; close < text.length && depth > 0; close++) {
      const ch = text[close];
      if (quote !== null) {
        if (ch === "\\") close++;
        else if (ch === quote) quote = null;
      } else if (ch === '"' || ch === "'") quote = ch;
      else if (ch === "{") depth++;
      else if (ch === "}") depth--;
    }
    if (depth !== 0) throw new Error(`the block ${text.slice(at, open).trim()} has no end`);
    blocks.push({ prelude: text.slice(at, open).trim(), body: text.slice(open + 1, close - 1) });
    at = close;
  }
  return blocks;
}

/** The declarations of a rule body: [property, value] in order. */
const declarationsOf = (body) => splitTop(body, ";").map((declaration) => {
  const colon = declaration.indexOf(":");
  if (colon < 0) throw new Error(`the declaration ${declaration} has no value`);
  return [declaration.slice(0, colon).trim(), declaration.slice(colon + 1).trim()];
});

/** The classes that a selector names. */
const classesOf = (selector) => [...selector.replace(/\[[^\]]*\]/g, "").matchAll(/\.([A-Za-z_][\w-]*)/g)].map((match) => match[1]);

/**
 * The custom properties that a value reads. A var() with a fallback reads a property that the code that owns it sets at run time, as the
 * measured top of a frame, so only the properties of its fallback are read (F1987-71.45).
 */
const readsOf = (value) => [...value.matchAll(/var\(\s*(--[\w-]+)\s*(,)?/g)].filter((match) => match[2] === undefined).map((match) => match[1]);

/** The theme tokens that core sends to every view: themeTokens of workbench.json (docs/spec/settings.md#theme-tokens). */
export function themeTokenNames(declaration) {
  if (!Array.isArray(declaration.themeTokens)) throw new Error("packages/workbench/workbench.json has no themeTokens");
  return new Set(declaration.themeTokens);
}

/** A line of a stylesheet that opens or ends a generated block of scripts/generate-components.mjs, with the name of its block. */
const BLOCK_MARK = /^\s*\/\*\s*generated:(begin|end) (\w+)\b.*\*\/\s*$/;

/**
 * The parts of a stylesheet in order: each generated block with its two marker lines and its text, and each text between two blocks with
 * the name null. Refuses an unpaired marker.
 */
export function markedParts(css) {
  const parts = [];
  let open = null;
  let lines = [];
  for (const line of css.split("\n")) {
    const mark = BLOCK_MARK.exec(line);
    if (mark === null) {
      lines.push(line);
      continue;
    }
    const [, kind, name] = mark;
    if (kind === "begin") {
      if (open !== null) throw new Error(`the block ${name} begins inside the block ${open.name}`);
      parts.push({ name: null, text: lines.join("\n") });
      open = { name, begin: line.trim() };
    } else {
      if (open?.name !== name) throw new Error(`the block ${name} ends without its begin`);
      parts.push({ ...open, end: line.trim(), text: lines.join("\n") });
      open = null;
    }
    lines = [];
  }
  if (open !== null) throw new Error(`the block ${open.name} has no end`);
  parts.push({ name: null, text: lines.join("\n") });
  return parts;
}

/**
 * The stylesheet of the kit: each rule of settings.css with its kit selectors and its declarations as settings.css writes them, and the
 * declarations of the custom properties that the rules read, on the elements of the kit. A rule of a generated block of the page stands in
 * the same block of the kit, between the marker lines of that block, beside the values that the rules of the block read, so the kit draws
 * each rule where the generator writes it (F1987-71.40); a rule outside a block stays outside, after the values that those rules read.
 * Returns {css, properties}, properties every value that a rule reads.
 */
export function kitStyle({ settingsCss, appCss, chrome, tokens, classes = KIT_CLASSES, scale = scaleProperties() }) {
  const kit = new Set(classes);
  const kitSelectors = (prelude) => splitTop(prelude, ",").filter((selector) => {
    const named = classesOf(selector);
    return named.length > 0 && named.every((name) => kit.has(name));
  });
  // A rule stands at the top or inside a container query, which the kit keeps with the rules of the kit inside it; another at-rule
  // stays out of the kit.
  const rulesOf = (css) => {
    const rules = [];
    for (const { prelude, body } of cssBlocks(css)) {
      if (prelude.startsWith("@container")) {
        const inner = cssBlocks(body).map((block) => ({ selectors: kitSelectors(block.prelude), declarations: declarationsOf(block.body) }))
          .filter(({ selectors }) => selectors.length > 0);
        if (inner.length > 0) rules.push({ condition: prelude, inner, declarations: inner.flatMap(({ declarations }) => declarations) });
        continue;
      }
      if (prelude.startsWith("@")) continue;
      const selectors = kitSelectors(prelude);
      if (selectors.length > 0) rules.push({ selectors, declarations: declarationsOf(body) });
    }
    return rules;
  };
  const parts = markedParts(settingsCss).map((part) => ({ ...part, rules: rulesOf(part.text) })).filter(({ rules }) => rules.length > 0);
  const appRoot = new Map();
  for (const { prelude, body } of cssBlocks(appCss)) if (prelude === ":root") for (const [property, value] of declarationsOf(body)) appRoot.set(property, value);
  const all = parts.flatMap(({ rules }) => rules);
  const ownProperties = new Set(all.flatMap(({ declarations }) => declarations.map(([property]) => property).filter((property) => property.startsWith("--"))));
  /** The values that rules read and a view does not receive, with the values that those read, in the order that they are read. */
  const valuesOf = (rules) => {
    const properties = new Map();
    const pending = rules.flatMap(({ declarations }) => declarations.flatMap(([, value]) => readsOf(value)));
    while (pending.length > 0) {
      const name = pending.shift();
      if (properties.has(name) || tokens.has(name) || ownProperties.has(name)) continue;
      const metric = name.slice(2);
      let value;
      if (Object.hasOwn(chrome, metric)) value = chrome[metric];
      else if (Object.hasOwn(scale, metric)) value = scale[metric];
      else if (appRoot.has(name)) value = appRoot.get(name);
      else throw new Error(`the kit reads ${name}, which is no theme token, no chrome metric, no step of the scale and no :root value of app.css`);
      properties.set(name, value);
      pending.push(...readsOf(value));
    }
    return properties;
  };
  const properties = valuesOf(all);
  for (const metric of SELECT_METRICS) if (!Object.hasOwn(chrome, metric)) throw new Error(`the chrome metric ${metric} of the Select is not declared`);
  const ruleLines = (selectors, declarations, indent) => [`${indent}${selectors.join(`,\n${indent}`)} {`,
    ...declarations.map(([property, value]) => `${indent}  ${property}: ${value};`), `${indent}}`];
  const lines = [];
  for (const part of parts) {
    // The values stand on the elements of the kit only, with zero specificity, so they neither change a custom property of the page of
    // the same name nor keep a page from setting one on a component. The values of a block stand on the classes that its rules name,
    // each of which is a class of the element that a rule of the block draws or of an element that holds it.
    const values = valuesOf(part.rules);
    const named = new Set(part.rules.flatMap((rule) => (rule.inner ?? [rule]).flatMap(({ selectors }) => selectors.flatMap(classesOf))));
    const on = part.name === null ? classes : classes.filter((name) => named.has(name));
    const body = [];
    if (values.size > 0) {
      body.push(`:where(${on.map((name) => `.${name}`).join(", ")}) {`);
      for (const name of [...values.keys()].sort()) body.push(`  ${name}: ${values.get(name)};`);
      body.push("}");
    }
    for (const rule of part.rules) {
      if (body.length > 0) body.push("");
      if (rule.condition === undefined) body.push(...ruleLines(rule.selectors, rule.declarations, ""));
      else {
        body.push(`${rule.condition} {`);
        rule.inner.forEach(({ selectors, declarations }, index) => {
          if (index > 0) body.push("");
          body.push(...ruleLines(selectors, declarations, "  "));
        });
        body.push("}");
      }
    }
    if (lines.length > 0) lines.push("");
    lines.push(...(part.name === null ? body : [part.begin, ...body, part.end]));
  }
  return { css: `${lines.join("\n")}\n`, properties };
}

/**
 * A stylesheet as the text of a JavaScript template literal, one line of the stylesheet on one line of the module, so a reader of the
 * module finds each rule and each marker of a generated block on its own line.
 */
export const cssLiteral = (css) => `\`${css.replace(/[\\`]|\$\{/g, (match) => `\\${match}`)}\``;

const HEADER = (what) => `// Generated by scripts/generate-view-ui.mjs from the workbench: ${what}. Do not edit; change the source and generate it again
// (docs/spec/plugins.md#view-component-kit).
`;

/** The texts of the generated files under root, by path. */
export async function viewUiFiles(root = ROOT) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  // The values of the root that a rule reads by name: every chrome metric and every named stroke of iconStrokes as icon-stroke-<name>, as
  // installChromeMetrics of chrome-metrics.js sets them (F1987-6.9).
  const rootValues = {
    ...declaration.chrome,
    ...Object.fromEntries(Object.entries(declaration.iconStrokes).map(([name, value]) => [`icon-stroke-${name}`, value])),
  };
  // The rules of a row in a narrow box stand in chrome-metrics.js, whose conditions take the chrome metrics (docs/spec/settings.md#rows).
  const { ROW_WIDTH_RULES } = await import(pathToFileURL(join(root, "packages/workbench/chrome-metrics.js")).href);
  const { css } = kitStyle({
    settingsCss: `${read("packages/workbench/settings.css")}\n${ROW_WIDTH_RULES}`,
    appCss: read("packages/workbench/app.css"),
    chrome: rootValues,
    tokens: themeTokenNames(declaration),
  });
  const metrics = Object.fromEntries(SELECT_METRICS.map((metric) => [metric, parseFloat(declaration.chrome[metric])]));
  const style = `${HEADER("the rules of the form components of settings.css and the values that they read")}
/** The stylesheet of the kit, which createUi adopts in the document or the shadow root of a view. */
export const UI_STYLE = ${cssLiteral(css)};

/** The distances in points of the list of a Select from its box and from the edge of the window. */
export const SELECT_METRICS = Object.freeze(${JSON.stringify(metrics)});
`;
  const { contextIcons } = await import(pathToFileURL(join(root, "packages/workbench/icons.js")).href);
  const icons = `${HEADER("the core icons of icons.js and the design icons of workbench.json")}
/** The declared icons of icon(name) by context name, each with its SVG elements, the box of their coordinates and its shape. */
export const CONTEXT_ICONS = Object.freeze(${JSON.stringify(contextIcons, null, 2)});

/** The declared icons by name, each with its SVG elements, the box of their coordinates and its shape: the icons of the components and of
 * designIcon(name). */
export const DESIGN_ICONS = Object.freeze(${JSON.stringify(declaration.icons, null, 2)});

/** The named stroke widths of iconStrokes, of which designIcon(name, stroke) draws one. */
export const ICON_STROKES = Object.freeze(${JSON.stringify(declaration.iconStrokes, null, 2)});
`;
  const { THEME_TOKENS, defaultTokens } = await import(pathToFileURL(join(root, "packages/workbench/theme-tokens.js")).href);
  const theme = `${HEADER("the theme tokens of workbench.json and theme-tokens.js")}
/** The names of the theme tokens that core sends to every view, the one list of workbench.json. */
export const THEME_TOKENS = Object.freeze(${JSON.stringify(THEME_TOKENS, null, 2)});

/** The theme of the default settings of core: the default theme in its mode with every theme token, the start theme of the testing host. */
export const DEFAULT_THEME = Object.freeze({ scheme: ${JSON.stringify(declaration.settings.defaults.mode)}, tokens: Object.freeze(${JSON.stringify(defaultTokens(), null, 2)}) });
`;
  const roomRules = read(ROOM_RULES);
  const roomClasses = [...new Set(cssBlocks(roomRules).flatMap(({ prelude }) => splitTop(prelude, ",").flatMap(classesOf)))];
  const roomCss = kitStyle({ settingsCss: roomRules, appCss: read("packages/workbench/app.css"), chrome: rootValues,
    tokens: themeTokenNames(declaration), classes: roomClasses }).css;
  const roomStyle = `${HEADER("the rules of the room components of room.css and the values that they read")}
/** The stylesheet of the room components, which a view of the clubhouse plugin adopts beside the stylesheet of the kit. */
export const ROOM_STYLE = ${cssLiteral(roomClasses.length === 0 ? "" : roomCss)};
`;
  const framesRules = read(FRAMES_RULES);
  const framesClasses = [...new Set(cssBlocks(framesRules).flatMap(({ prelude }) => splitTop(prelude, ",").flatMap(classesOf)))];
  const framesCss = kitStyle({ settingsCss: framesRules, appCss: read("packages/workbench/app.css"), chrome: rootValues,
    tokens: themeTokenNames(declaration), classes: framesClasses }).css;
  const framesStyle = `${HEADER("the rules of the frames of frames.css and the values that they read")}
/** The stylesheet of the frames of a view, the head of a layer and the frame of a modal, which the view bridge draws in the view document. */
export const FRAMES_STYLE = ${cssLiteral(framesCss)};

/** The height in points of the head of a layer, below which the body of the page of the view starts. */
export const LAYER_HEAD_HEIGHT = ${JSON.stringify(parseFloat(declaration.chrome["layer-head-h"]))};

/** The alpha of the black backdrop of a dialog and of a modal, the chrome alpha scrim-alpha of the scrim of core. */
export const SCRIM_ALPHA = ${JSON.stringify(Number(declaration.chrome["scrim-alpha"]))};
`;
  return { [VIEW_UI_FILES.frames]: read(FRAMES_SOURCE), [VIEW_UI_FILES.framesStyle]: framesStyle, [VIEW_UI_FILES.shapes]: `${read(SHAPES_SOURCE)}\n${generatedBlock(read(SETTINGS_SHAPES), "settingsSurface")}`, [VIEW_UI_FILES.style]: style, [VIEW_UI_FILES.icons]: icons, [VIEW_UI_FILES.theme]: theme,
    [VIEW_UI_FILES.room]: read(ROOM_SOURCE), [VIEW_UI_FILES.roomStyle]: roomStyle,
    // The copy of the declaration that the tests of the package read, so that no test reads a path of another package.
    [VIEW_UI_FILES.declaration]: read("packages/workbench/workbench.json") };
}

/** One finding per generated file whose tracked text differs from what the sources produce now, or that is missing. */
export async function viewUiFindings(root = ROOT) {
  const findings = [];
  for (const [path, text] of Object.entries(await viewUiFiles(root))) {
    let tracked;
    try {
      tracked = readFileSync(join(root, path), "utf8");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      findings.push(`${path}: the generated file is missing; node scripts/generate-view-ui.mjs writes it`);
      continue;
    }
    if (tracked !== text) findings.push(`${path}: the generated file differs from its workbench sources; node scripts/generate-view-ui.mjs writes it`);
  }
  return findings;
}

if (isProgram(import.meta.url)) {
  for (const [path, text] of Object.entries(await viewUiFiles())) writeFileSync(join(ROOT, path), text);
  console.log(`Wrote ${Object.values(VIEW_UI_FILES).join(", ")}.`);
}
