// Generates the tracked files of the view component kit of @soksak/plugin-api (docs/spec/plugins.md#view-component-kit) from the sources of
// the form components of the workbench, so a view draws the components that core draws and the two cannot drift:
//
//   packages/plugin-api/ui-shapes.js  the bytes of packages/workbench/components-form.js, the shapes of the form components, and the generated
//                                     block of the surface of packages/workbench/settings-components.js
//   packages/plugin-api/ui-style.js   the rules of packages/workbench/settings.css and ROW_WIDTH_RULES of chrome-metrics.js whose every
//                                     selector names only classes of the kit, at the top or inside a container query, with the custom properties that those rules read and that a
//                                     view does not receive as theme tokens: the chrome metrics of workbench.json and the :root values of
//                                     app.css, declared on the elements of the kit
//   packages/plugin-api/ui-icons.js   the core icons of packages/workbench/icons.js and the design icons of workbench.json
//   packages/plugin-api/view-theme.js the names of the theme tokens of workbench.json and their values in the default settings
//                                     (theme-tokens.js), the start theme of the testing host
//   packages/plugin-api/ui-room.js    the bytes of packages/workbench/components-room.js, the shapes of the room components
//   packages/plugin-api/ui-room-style.js the rules of packages/workbench/room.css with the values that they read
//
// scripts/check-generated-copies.mjs compares the tracked files with what this module produces now and fails on any difference.
//
//   node scripts/generate-view-ui.mjs          writes the six files
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { isProgram } from "./program.mjs";
import { scaleProperties } from "../packages/workbench/scale.js";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The six generated files, from the repository root. */
export const VIEW_UI_FILES = Object.freeze({
  shapes: "packages/plugin-api/ui-shapes.js",
  style: "packages/plugin-api/ui-style.js",
  icons: "packages/plugin-api/ui-icons.js",
  theme: "packages/plugin-api/view-theme.js",
  declaration: "packages/plugin-api/workbench-declaration.json",
  room: "packages/plugin-api/ui-room.js",
  roomStyle: "packages/plugin-api/ui-room-style.js",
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

/** The custom properties that a value reads. */
const readsOf = (value) => [...value.matchAll(/var\(\s*(--[\w-]+)/g)].map((match) => match[1]);

/** The theme tokens that core sends to every view: themeTokens of workbench.json (docs/spec/settings.md#theme-tokens). */
export function themeTokenNames(declaration) {
  if (!Array.isArray(declaration.themeTokens)) throw new Error("packages/workbench/workbench.json has no themeTokens");
  return new Set(declaration.themeTokens);
}

/**
 * The stylesheet of the kit: the declarations of the custom properties that its rules read, on the elements of the kit, then each rule of
 * settings.css with its kit selectors and its declarations as settings.css writes them. Returns {css, properties}.
 */
export function kitStyle({ settingsCss, appCss, chrome, tokens, classes = KIT_CLASSES, scale = scaleProperties() }) {
  const kit = new Set(classes);
  const kitSelectors = (prelude) => splitTop(prelude, ",").filter((selector) => {
    const classes = classesOf(selector);
    return classes.length > 0 && classes.every((name) => kit.has(name));
  });
  // A rule stands at the top or inside a container query, which the kit keeps with the rules of the kit inside it; another at-rule
  // stays out of the kit.
  const rules = [];
  for (const { prelude, body } of cssBlocks(settingsCss)) {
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
  const appRoot = new Map();
  for (const { prelude, body } of cssBlocks(appCss)) if (prelude === ":root") for (const [property, value] of declarationsOf(body)) appRoot.set(property, value);
  const ownProperties = new Set(rules.flatMap(({ declarations }) => declarations.map(([property]) => property).filter((property) => property.startsWith("--"))));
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
  for (const metric of SELECT_METRICS) if (!Object.hasOwn(chrome, metric)) throw new Error(`the chrome metric ${metric} of the Select is not declared`);
  // The values stand on the elements of the kit only, with zero specificity, so they neither change a custom property of the page of the
  // same name nor keep a page from setting one on a component.
  const lines = [`:where(${classes.map((name) => `.${name}`).join(", ")}) {`];
  for (const name of [...properties.keys()].sort()) lines.push(`  ${name}: ${properties.get(name)};`);
  lines.push("}");
  const ruleLines = (selectors, declarations, indent) => [`${indent}${selectors.join(`,\n${indent}`)} {`,
    ...declarations.map(([property, value]) => `${indent}  ${property}: ${value};`), `${indent}}`];
  for (const rule of rules) {
    lines.push("");
    if (rule.condition === undefined) lines.push(...ruleLines(rule.selectors, rule.declarations, ""));
    else {
      lines.push(`${rule.condition} {`);
      rule.inner.forEach(({ selectors, declarations }, index) => {
        if (index > 0) lines.push("");
        lines.push(...ruleLines(selectors, declarations, "  "));
      });
      lines.push("}");
    }
  }
  return { css: `${lines.join("\n")}\n`, properties };
}

const HEADER = (what) => `// Generated by scripts/generate-view-ui.mjs from the workbench: ${what}. Do not edit; change the source and generate it again
// (docs/spec/plugins.md#view-component-kit).
`;

/** The texts of the six generated files under root, by path. */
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
export const UI_STYLE = ${JSON.stringify(css)};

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
export const ROOM_STYLE = ${JSON.stringify(roomClasses.length === 0 ? "" : roomCss)};
`;
  return { [VIEW_UI_FILES.shapes]: `${read(SHAPES_SOURCE)}\n${generatedBlock(read(SETTINGS_SHAPES), "settingsSurface")}`, [VIEW_UI_FILES.style]: style, [VIEW_UI_FILES.icons]: icons, [VIEW_UI_FILES.theme]: theme,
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
