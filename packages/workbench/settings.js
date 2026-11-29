// Settings outside the plane: theme, mode and shape.
//
// A changed value also changes the layout of the plane, but this module does not call the plane; it only notifies the change.
// If settings referred to the plane, every added setting would require choosing which plane function to call.

/* ── Theme ──────────────────────────────────────────────────────────────────
   There are two axes. The theme sets the shape and the colors, and the mode selects one of the dark and light
   variants of that theme. Every theme has both.

   The shape (corner radius, gap width, border width, font, font size) does not depend on the mode.
   There is no reason for the corners to change when the brightness changes.

   There are four line colors, one per role. If one accent color were reused with only its density changed, it
   would not show what belongs together.

     edge   the border of a card and a box. One step lighter than the background
     rule   the boundary line that divides the plane, and the divider
     rail   the line that joins a sidebar and a card into one
     focus  the place that currently receives input

   When the gap is 0 the cards touch and the two cards share one boundary line. That state
   is called the seam and is derived from the gap value. There is no separate setting for it.

   Applying means setting the values on the root. A surface and a modal are separate documents and cannot inherit
   the style sheet of this document, so the host sends these values as they are.     */

import { host as bridge } from "@soksak/runtime";
import { log, surfaces as host } from "./host.js";
import { checkSidebarReferences, isSettingAddress, isSettingFolder, settingDeclarations, validateSidebars } from "@soksak/plugin-api";
import { effectiveSettings } from "./settings-scope.js";
import { chooseLink, resolveSidebar } from "./sidebar-sets.js";
import { TEXT_STEPS, notifyTextSize } from "./text-size.js";
import { reportTraceAtStart, setTraceEnabled } from "./performance.js";
import { setLogPolicy } from "./log-policy.js";
import { showError } from "./shown-errors.js";
import { groupLook } from "./group-look.js";
import { accentForeground } from "./accent-foreground.js";
import { CHROME } from "./chrome-metrics.js";
import { logPolicyOf } from "./log-gate.js";
import { CLASSES } from "./event-classes.js";
import { beginOperation } from "./operations.js";
import declaration from "./workbench.json" with { type: "json" };
import { GLOBAL } from "./settings-global.js";

/* The theme catalog, the fonts, the menu languages and the setting definitions are the declaration file workbench.json, which every host
   embeds as it is (docs/spec/settings.md#values). This module reads them from it and holds no copy. */

/* The selectable fonts. A theme designates one of them as its default, and the settings change it.
   A name that is not installed falls through to the next name of the list. */
export const FONTS = declaration.fonts;

/* The themes: the shape (r, gap, bw, font, size) and the dark and light colors. A theme whose gap is 0 makes the cards touch and share
   one boundary line. */
export const THEMES = declaration.themes;

/* The palette modes, dark and light, of each theme. The choices of the setting mode are CHOICES.mode, which adds system (docs/spec/settings.md#pages). */
export const MODES = declaration.modes;

/* The theme of the defaults. Its shape gives the defaults of the four shape settings. */
const defaultTheme = THEMES.find((theme) => theme.name === declaration.settings.defaults.theme);
if (!defaultTheme) throw new Error(`the default theme ${declaration.settings.defaults.theme} is not a theme of workbench.json`);

/**
 * The current settings. A single object that is the JSON storage format as it is.
 *
 * With a variable per value, the list of stored values would need separate management and would have to
 * be edited whenever a value is added.
 *
 *   projectOpening   how a project opens: tabs or windows
 *   theme, mode      the theme and its dark or light variant
 *   language         the language of the application menu. auto = the system language (the default language if it is not supported)
 *   diagnostics.performance
 *                    the performance trace, present in every build. When it is on, the layers store the events of the trace in the event
 *                    files under <config-dir>/logs; when it is off, no layer builds or stores one. It is off by default and the debug switch
 *                    turns it on (docs/spec/settings.md, the section of core.settings.debug)
 *   diagnostics.log  the policy of the event log (docs/spec/logging.md#classes-and-policy): the least severe level that is stored for the
 *                    classes that the object names, one of off, error, warn, info, debug and trace; a class it does not name stores the level
 *                    error. The default stores only the errors of every class, and the debug switch sets every class to trace
 *   projectTabs      the position of the project tabs. top = the chrome row, bottom = a row under the work area, left and right = a column at that side
 *   left, right      whether the left and right regions are shown. links decides what they show
 *   dim              whether a surface that lost focus is dimmed
 *   focusInd         how the focused card is shown. border = a border, corner = marks at the four corners
 *   fullRule         where the boundary line of the section that a card crosses is drawn. over = over the surface, under = under the card,
 *                    none = not drawn
 *   gap, radius, font, size
 *                    the distance (px) between two adjacent cards (0 = the cards share one line), the corner radius (px) of a card (--r-sm and --r-xs are
 *                    derived from it), the font (an id of FONTS) and the font size (px). They start at the shape of the default theme, and
 *                    from then on the value the user specified is used. Choosing the theme again returns them to the values of that theme
 *   textSize         the scale of the text size applied to the frame chrome and every card: a value of TEXT_STEPS (docs/spec/text-size.md)
 *   sets, links      a sidebar is made by combining sets. A set holds sections in order, and links connects a set to a position. A link
 *                    uses the id, not the title. The defaults are decided by the sidebars of environment.json (setSidebarDefaults)
 *   sidebarMinWidth, sidebarMaxWidth, sidebarWidth
 *                    layout values (pt): the minimum and maximum width of a card sidebar and the initial width of a new sidebar
 *                    (docs/spec/settings.md)
 *   viewProcess      the WebContent process of a new view (docs/spec/plugin-processes.md#view-processes). plugin = the views of a plugin
 *                    share one process, view = each view starts its own. Global
 *   memorySaver, memorySaverDelay
 *                    the memory saver (docs/spec/plugins.md#memory-saver): whether hidden tabs are unloaded, and the minutes a tab stays
 *                    hidden before it is unloaded. Both are global
 */
export const defaults = {
  ...declaration.settings.defaults,
  gap: parseFloat(defaultTheme.shape.gap),
  radius: parseFloat(defaultTheme.shape.r),
  font: defaultTheme.shape.font,
  size: parseFloat(defaultTheme.shape.size),
};

/* The range of memorySaverDelay in minutes and of problemToastDismissSeconds in seconds (docs/spec/settings.md#values). */
export const PROBLEM_TOAST_DISMISS_SECONDS = declaration.settings.problemToastDismissSeconds;
export const MEMORY_SAVER_DELAY = declaration.settings.memorySaverDelay;


/* The range of the layout values. Only integers are accepted. The three values share one range so that the same value is at the same slider position. */
export const LAYOUT_RANGES = declaration.settings.layoutRanges;

/* The languages that the application menu supports. A new language is added to this declaration and to the menu table of the host contract together. */
export const MENU_LANGUAGES = declaration.menuLanguages;
export const CATEGORY_LABELS = declaration.categoryLabels;
/* The default language used when the system language is not in the table. */
const DEFAULT_LANGUAGE = declaration.defaultLanguage;

/* The range (px) of the shape values. Only integers are accepted, and the slider of the settings tab uses the same range. */
export const SHAPE_RANGES = declaration.settings.shapeRanges;

/* The core settings that take one choice. The select control of the settings tab shows the choices in this order (docs/spec/settings.md#values).
   workbench.json states the fixed lists; the theme, mode, font, text size and language choices are the catalogs above. */
const { projectOpening, mode, viewProcess, projectTabs, focusInd, fullRule, toastStyle, noticeCenterStyle } = declaration.settings.choices;
export const CHOICES = {
  projectOpening,
  viewProcess,
  theme: THEMES.map((theme) => theme.name),
  mode,
  font: FONTS.map((font) => font.id),
  textSize: TEXT_STEPS,
  projectTabs,
  focusInd,
  fullRule,
  toastStyle,
  noticeCenterStyle,
  language: ["auto", ...MENU_LANGUAGES.map((language) => language.id)],
  ...PARTY_CHOICES,
};

/* The party look settings that take a number between two bounds in a step: [minimum, maximum, step] (docs/spec/settings.md#values). */
export const PARTY_RANGES = declaration.settings.partyRanges;

/* The party colors party-1 and party-2 of each mode that the setting party.palette apart gives (docs/spec/settings.md#values). */
export const PARTY_PALETTES = declaration.settings.partyPalettes;

/* The core settings that take an integer range. The layout values and the shape values do not share keys. */
const RANGES = { ...LAYOUT_RANGES, ...SHAPE_RANGES };

/* The core settings that take a boolean. */
const SWITCHES = declaration.settings.switches;

/* The core settings that hold an object or a list: the log policy, and the sets and links that checkSidebars validates. */
const STRUCTURED = ["diagnostics.log", "sets", "links"];

/* The core settings whose value is an order of their listed values, each once: the order of the window sidebars
   (docs/spec/settings.md#values). The order rows of the settings tab show the values in the current order. */
export const ORDERS = declaration.settings.orders;

/** Whether value is an array that holds each of the values once. */
function isOrder(value, values) {
  return Array.isArray(value) && value.length === values.length && values.every((item) => value.includes(item));
}

/** The side order of a plugin's window sidebars and of its card sidebars: <plugin>.win.order and <plugin>.card.order (docs/spec/settings.md#values). */
const PLUGIN_ORDER = /^([^.]+)\.(win|card)\.order$/;

/** The listed values of an order setting, or null when the key is not an order setting. */
function orderValues(key) {
  if (Object.hasOwn(ORDERS, key)) return ORDERS[key];
  const match = PLUGIN_ORDER.exec(key);
  return match === null ? null : ORDERS.sidebarOrder;
}

/** Validates the effective settings: the sidebar sets and links. A relation between the widths is stored and drawn with its line (docs/spec/settings.md#layout-values). */
function checkValues(values) {
  checkSidebars(values);
}

let settings = structuredClone(defaults);
const pluginDefinitions = new Map();
/* The manifest of the environment. The sections of the stored sets and the plugins of the links are validated against this list. */
let manifestList = [];
/* The stored plugin settings that name no loaded plugin of their category, {key: plugin id}. Their keys have no value. */
let missing = new Map();
/* The loaded and enabled plugins of each plugin category, {category: [{id, name}]}. The values of the type plugin name one of them. */
let categories = {};

/** Validates the sets and links of the effective settings with the same function as the sidebars of environment.json. */
function checkSidebars(values) {
  const sidebars = { sets: values.sets, links: values.links };
  validateSidebars(sidebars, "settings", new Set(manifestList.map((manifest) => manifest.id)));
  checkSidebarReferences(sidebars, manifestList, "settings");
}

let common = {};
let overrides = {};
let projectId = null;
// The folder of the project whose settings the window shows, from the snapshot that applied them; null for the project home.
let projectRoot = null;
/* Whether a refresh reported the stored switch at the start of the page; only a later change takes the change path. */
let reported = false;
let store;
let writing = Promise.resolve();
let changes = 0;
let revision = 0;

/** Validates one value in the declared format of its setting. sets and links are validated by checkSidebars over the whole effective settings. */
function validateValue(key, value) {
  const choices = CHOICES[key];
  if (choices && !choices.includes(value)) {
    throw new Error(`Invalid setting ${key}: ${JSON.stringify(value)} is not one of ${choices.map((choice) => JSON.stringify(choice)).join(", ")}`);
  }
  if (SWITCHES.includes(key) && typeof value !== "boolean") {
    throw new Error(`Invalid setting ${key}: ${JSON.stringify(value)} is not a boolean`);
  }
  const order = orderValues(key);
  if (order !== null && !isOrder(value, order)) {
    throw new Error(`Invalid setting ${key}: ${JSON.stringify(value)} is not an order of ${order.map((item) => JSON.stringify(item)).join(", ")}`);
  }
  if (key === "diagnostics.log") {
    try {
      logPolicyOf(value);
    } catch (error) {
      throw new Error(`Invalid setting ${key}: ${error.message}`, { cause: error });
    }
    for (const [name, level] of Object.entries(value)) {
      if (!["off", "error", "warn", "info", "debug", "trace"].includes(level)) {
        throw new Error(`Invalid setting ${key}: the level ${JSON.stringify(level)} of the class ${name} is not one of off, error, warn, info, debug, trace`);
      }
    }
  }
  if (key === "projectsFolder" && !(typeof value === "string" && (value.startsWith("/") || value.startsWith("~/")))) {
    throw new Error(`Invalid setting projectsFolder: ${JSON.stringify(value)} is not an absolute path or a path that starts with ~/`);
  }
  if (key === "memorySaverDelay" && (!Number.isInteger(value) || value < MEMORY_SAVER_DELAY[0] || value > MEMORY_SAVER_DELAY[1])) {
    throw new Error(`Invalid setting memorySaverDelay: ${JSON.stringify(value)}`);
  }
  if (key === "problemToastDismissSeconds"
    && (!Number.isInteger(value) || value < PROBLEM_TOAST_DISMISS_SECONDS[0] || value > PROBLEM_TOAST_DISMISS_SECONDS[1])) {
    throw new Error(`Invalid setting problemToastDismissSeconds: ${JSON.stringify(value)} is not an integer from ${PROBLEM_TOAST_DISMISS_SECONDS[0]} to ${PROBLEM_TOAST_DISMISS_SECONDS[1]}`);
  }
  const range = RANGES[key];
  if (range && (!Number.isInteger(value) || value < range[0] || value > range[1])) {
    throw new Error(`Invalid setting ${key}: ${JSON.stringify(value)} is not an integer from ${range[0]} to ${range[1]}`);
  }
  const stepped = PARTY_RANGES[key];
  if (stepped && !inSteps(value, stepped)) {
    throw new Error(`Invalid setting ${key}: ${JSON.stringify(value)} is not a number from ${stepped[0]} to ${stepped[1]} in steps of ${stepped[2]}`);
  }
  const definition = pluginDefinitions.get(key);
  if (!definition) return;
  if (definition.type === "boolean" && typeof value !== "boolean") {
    throw new Error(`Invalid setting ${key}: boolean value is not true or false`);
  }
  if (definition.type === "enum" && !definition.values.includes(value)) {
    throw new Error(`Invalid setting ${key}: value is not declared`);
  }
  if (definition.type === "integer" &&
      (!Number.isInteger(value) || value < definition.minimum || value > definition.maximum)) {
    throw new Error(`Invalid setting ${key}: integer value is outside its declared range`);
  }
  if (definition.type === "string" &&
      (typeof value !== "string" || value.length === 0 || value.length > definition.maxLength)) {
    throw new Error(`Invalid setting ${key}: string value must be non-empty and at most ${definition.maxLength} characters`);
  }
  if (definition.type === "address" && !isSettingAddress(value)) {
    throw new Error(`Invalid setting ${key}: address value must be empty or an http or https address`);
  }
  if (definition.type === "folder" && !isSettingFolder(value)) {
    throw new Error(`Invalid setting ${key}: folder value must be an absolute path or a path that starts with ~/`);
  }
  if (definition.type === "plugin" && !(typeof value === "string" && /^[a-z][a-z0-9-]*$/.test(value))) {
    throw new Error(`Invalid setting ${key}: plugin value must be a plugin id`);
  }
}

/**
 * Refuses a written plugin value that names no loaded and enabled plugin of its category (docs/spec/plugins.md#plugin-categories). A stored
 * value is not refused at load: its key is missing (missingPluginKeys) and the other settings apply.
 */
function checkPluginChoice(key, value) {
  const definition = pluginDefinitions.get(key);
  if (definition?.type === "plugin" && !pluginsOfCategory(definition.category).some((plugin) => plugin.id === value)) {
    throw new Error(`${key}: plugin ${value} is not a ${definition.category} plugin`);
  }
}

/** Whether value is a number from the minimum to the maximum of range that lies a whole number of steps above the minimum. */
function inSteps(value, [minimum, maximum, step]) {
  return typeof value === "number" && value >= minimum && value <= maximum && Number.isInteger((value - minimum) / step);
}

/** The JavaScript type of the values of a setting, which its declaration decides. */
export function settingType(key) {
  if (SWITCHES.includes(key)) return "boolean";
  if (STRUCTURED.includes(key) || orderValues(key) !== null) return "object";
  if (Object.hasOwn(RANGES, key) || key === "memorySaverDelay" || key === "problemToastDismissSeconds") return "number";
  if (key === "projectsFolder") return "string";
  if (CHOICES[key]) return typeof CHOICES[key][0];
  const definition = pluginDefinitions.get(key);
  if (!definition) throw new Error(`Unknown setting: ${key}`);
  if (definition.type === "boolean") return "boolean";
  if (definition.type === "integer") return "number";
  if (definition.type === "enum") return typeof definition.values[0];
  return "string";
}

/**
 * The value of a setting from the input of a control. A control gives a string, so a string becomes the boolean or the number that the
 * setting declares; every other input stays as it is, and validateValue refuses a value of another type with its cause.
 */
export function controlValue(key, input) {
  if (typeof input !== "string") return input;
  const type = settingType(key);
  if (type === "boolean" && (input === "true" || input === "false")) return input === "true";
  if (type === "number" && input.trim() !== "" && Number.isFinite(Number(input))) return Number(input);
  return input;
}

/**
 * Whether this is a stored setting of a plugin that is not loaded. The part of such a key before the first `.` is a plugin id that is not a loaded plugin,
 * and the key stays in the file as it is, neither validated nor applied (docs/spec/plugins.md).
 */
function keptSetting(key) {
  const dot = key.indexOf(".");
  return !Object.hasOwn(defaults, key) && dot > 0 && !manifestList.some((manifest) => manifest.id === key.slice(0, dot));
}

/** Keeps only the settings to apply. The settings of a plugin that is not loaded exist only in the store. */
function applied(values) {
  return Object.fromEntries(Object.entries(values).filter(([key]) => !keptSetting(key)));
}

export { GLOBAL };

/** It is an error when a project setting holds a global key. */
function checkGlobal(values) {
  for (const key of GLOBAL) {
    if (Object.hasOwn(values, key)) throw new Error(`project settings: ${key} is global`);
  }
}

function validateValues(values, where) {
  if (!values || typeof values !== "object") throw new Error(`${where} are not an object`);
  for (const [key, value] of Object.entries(values)) {
    if (keptSetting(key)) continue;
    if (!Object.hasOwn(defaults, key)) throw new Error(`${where}: unknown setting ${key}`);
    try {
      validateValue(key, value);
    } catch (error) {
      // A stored value names its file in the refusal, so the person finds the value to correct (docs/spec/settings.md#values).
      throw new Error(`${where}: ${error.message}`, { cause: error });
    }
  }
}

/** The loaded and enabled plugins of a plugin category, {id, name} in the order of their ids. */
export function pluginsOfCategory(category) {
  // default: a category that no loaded plugin serves has no plugins, which the callers report as a missing plugin.
  return categories[category] ?? [];
}

/**
 * The errors of the plugin settings that have no value: each setting of the type plugin whose value is not chosen and whose plugin category does
 * not have exactly one plugin shows the choice of the person (docs/spec/plugins.md#plugin-categories).
 */
export function pluginChoiceErrors() {
  return [...pluginDefinitions.entries()]
    .filter(([key, definition]) => definition.type === "plugin" && settings[key] === undefined && !missing.has(key))
    .map(([key, definition]) => ({ key, text: `${key}: choose a ${definition.category} plugin` }));
}

/** The plugin settings whose stored value names no loaded plugin of their category, sorted by key (docs/spec/plugins.md#settings-declarations). */
export const missingPluginKeys = () => [...missing.keys()].sort();

/** The stored plugin id of a missing plugin setting, or undefined when key is not missing. */
export const missingPluginValue = (key) => missing.get(key);

/** The load error of each missing plugin setting: its key alone, with the stored value and the category (docs/spec/plugins.md#settings-declarations). */
export function missingPluginErrors() {
  return [...missing].map(([key, id]) => ({ key, text: `${key}: plugin ${id} is not a ${pluginDefinitions.get(key).category} plugin` }));
}

/**
 * Registers the validated plugin settings before the persistent settings are loaded. categoryPlugins is the loaded and enabled plugins of each
 * plugin category, {category: [{id, name}]}, which the values of the type plugin name.
 */
export function setPluginSettings(manifests, applicationValues = {}, categoryPlugins = {}) {
  if (store) throw new Error("plugin settings must be set before settings are connected");
  manifestList = manifests;
  categories = categoryPlugins;
  for (const manifest of manifests) {
    // Each plugin has the side orders of its window sidebars, and of its card sidebars when it has a surface (docs/spec/settings.md#plugin-page).
    defaults[`${manifest.id}.win.order`] = [...ORDERS.sidebarOrder];
    if (manifest.surface !== undefined) defaults[`${manifest.id}.card.order`] = [...ORDERS.sidebarOrder];
    // The keyed items of the settings pages, each in the value form of its component (docs/spec/plugins.md#settings-declarations).
    if (manifest.settings !== undefined && !Array.isArray(manifest.settings)) {
      throw new Error(`plugin ${manifest.id}: plugin.json settings: the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)`);
    }
    for (const [key, definition] of Object.entries(settingDeclarations(manifest))) {
      const local = definition.key;
      if (pluginDefinitions.has(key) || Object.hasOwn(defaults, key)) {
        throw new Error(`duplicate setting: ${key}`);
      }
      // docs/spec/settings.md#declarations: a Text of kind text states a non-empty default of at most maxLength characters; the same refusal as plugin-api.
      if (definition.type === "string" && !(Number.isInteger(definition.maxLength) && definition.maxLength > 0 &&
          typeof definition.default === "string" && definition.default.length > 0 && definition.default.length <= definition.maxLength)) {
        throw new Error(`plugin ${key}: string default and maxLength are invalid`);
      }
      pluginDefinitions.set(key, Object.freeze({ ...definition, local }));
      // default: a plugin setting has no default; without a value it names the one plugin of its category when there is exactly one (undefined otherwise).
      defaults[key] = definition.type === "plugin"
        ? (pluginsOfCategory(definition.category).length === 1 ? pluginsOfCategory(definition.category)[0].id : undefined)
        : definition.default;
      // default: a plugin to which environment.json gives no initial value has no initial value.
      if (Object.hasOwn(applicationValues[manifest.id] ?? {}, local)) {
        validateValue(key, applicationValues[manifest.id][local]);
        defaults[key] = applicationValues[manifest.id][local];
      }
    }
  }
  settings = structuredClone(defaults);
}

export const settingDefinitions = () => Object.fromEntries(
  [...pluginDefinitions.entries()].map(([key, definition]) => [key, structuredClone(definition)]),
);

export function pluginSettings(pluginId) {
  const values = {};
  for (const [key, definition] of pluginDefinitions) {
    if (definition.plugin === pluginId) values[definition.local] = settings[key];
  }
  return values;
}

/** Registers the sidebar defaults of environment.json. Call it before the settings store is connected. */
export function setSidebarDefaults(sidebars) {
  if (store) throw new Error("sidebar defaults must be set before settings are connected");
  defaults.sets = structuredClone(sidebars.sets);
  defaults.links = structuredClone(sidebars.links);
  settings = structuredClone(defaults);
}

/** The file of the settings of a project of the snapshot (docs/spec/projects.md#settings). */
const projectSettingsFile = (project) => `${project.root}/.soksak/settings.json`;

/**
 * Applies the settings of the first screen from the snapshot of the start document (docs/spec/native-host.md#page-start). id is the project that the window opens, and
 * it is null for the project home. Connecting the store and later changes are handled by connectSettings.
 */
export function beginSettings(snapshot, id) {
  const nextCommon = snapshot.common;
  const project = snapshot.projects.find((p) => p.id === id);
  // default: a project that overrides no setting has no settings.
  const nextOverrides = project?.settings ?? {};
  validateValues(nextCommon, "settings.json");
  if (project) validateValues(nextOverrides, projectSettingsFile(project));
  checkGlobal(nextOverrides);
  checkValues(effectiveSettings(defaults, applied(nextCommon), applied(nextOverrides)));
  // The page theme before the change: connectSettings has sent it for the common settings when the store connected.
  const shownTheme = JSON.stringify(pageTheme());
  projectId = id;
  // default: without a shown project no project root resolves a setting.
  projectRoot = project?.root ?? null;
  common = nextCommon;
  overrides = nextOverrides;
  settle();
  // A project whose settings change the theme sends the new theme to the host through the same install that apply uses
  // (docs/spec/native-surfaces.md#view-surfaces). Without a change the theme that connectSettings sent stays the theme of the host.
  if (JSON.stringify(pageTheme()) !== shownTheme) install();
  announce();
}

/**
 * Connects the store of the window. startRead is the store read that the start issues before it connects (docs/spec/native-host.md#page-start):
 * the settings and the registry of the first screen apply that one read, so the start makes one read of the store.
 */
export async function connectSettings(storage, startRead = storage.snapshot()) {
  store = storage;
  await connectAppearance();
  store.onChange((read) => { if (!changes) return refresh(read).catch((e) => dispatchEvent(new ErrorEvent("error", { message: e.message }))); });
  await refresh(() => startRead.then((snapshot) => structuredClone(snapshot)));
}

// default: a read that no change of the store gave reads the store itself.
async function refresh(read = () => store.snapshot()) {
  const mine = ++revision;
  const snapshot = await read();
  if (changes || mine !== revision) return;
  const project = snapshot.projects.find((p) => p.id === projectId);
  // The settings file of the shown project that the host now refuses is reported, and the applied settings stay
  // (docs/spec/projects.md#settings).
  if (project?.settingsError) throw new Error(project.settingsError);
  // default: a project that overrides no setting has no settings.
  const nextOverrides = project?.settings ?? {};
  validateValues(snapshot.common, "settings.json");
  if (project) validateValues(nextOverrides, projectSettingsFile(project));
  checkGlobal(nextOverrides);
  checkValues(effectiveSettings(defaults, applied(snapshot.common), applied(nextOverrides)));
  // default: without a shown project no project root resolves a setting.
  projectRoot = project?.root ?? null;
  // The first refresh of a window always applies the settings, so the host receives the theme and the menu language at start.
  if (!reported || JSON.stringify(common) !== JSON.stringify(snapshot.common) || JSON.stringify(overrides) !== JSON.stringify(nextOverrides)) {
    common = snapshot.common;
    overrides = nextOverrides;
    apply();
  }
  // The first refresh that applied the snapshot reports the stored switch unchanged: the switch of the host can be on
  // from a page that ended while the stored setting says off, and only this report turns a stale switch off
  // (docs/spec/performance-trace.md#the-switch). A refresh that bailed on an in-flight change reports nothing, so the
  // first report always carries the stored value and never the defaults.
  if (reported) await setTraceEnabled(settings["diagnostics.performance"]);
  else {
    reported = true;
    await reportTraceAtStart(settings["diagnostics.performance"]);
  }
  await setLogPolicy(settings["diagnostics.log"]);
}

// The values of the settings from the stored snapshot. The start calls it without the page output, so the first refresh of the window
// applies the theme after the appearance read (docs/spec/projects.md#shared-appearance).
function settle() {
  settings = effectiveSettings(defaults, applied(common), applied(overrides));
  missing = new Map();
  for (const [key, definition] of pluginDefinitions) {
    const id = settings[key];
    if (definition.type !== "plugin" || id === undefined) continue;
    if (!pluginsOfCategory(definition.category).some((plugin) => plugin.id === id)) missing.set(key, id);
    if (missing.has(key)) delete settings[key];
  }
}

function apply() {
  settle();
  install();
  announce();
}

export async function selectProject(id) {
  await writing;
  projectId = id;
  await refresh();
}

export const settingProject = () => projectId;
/** The folder of the project whose settings the window shows, or null for the project home. */
export const settingProjectRoot = () => projectRoot;
/** The sets and links of a project that is not necessarily the selected one: its own overrides over the common settings. */
export function projectSidebars(project) {
  // default: a project that overrides no setting has no settings.
  const { sets, links } = effectiveSettings(defaults, applied(common), applied(project.settings ?? {}));
  return { sets, links };
}
export const scopedValue = (key, scope) => scope === "common"
  // default: a setting without a stored common value takes its default value.
  ? (common[key] ?? defaults[key]) : settings[key];
export const overridden = (key) => Object.hasOwn(overrides, key);
/** The scope that the applied value of key comes from: the project while the selected project overrides key, and otherwise the common scope (docs/spec/settings.md#scope-of-a-control). */
export const sourceScope = (key) => (projectId && overridden(key) ? "project" : "common");
/** The parameters of core.settings.set that write value of key to the scope that the applied value of key comes from. */
export const appliedPatch = (key, next) => ({ patch: { [key]: next }, scope: sourceScope(key) });
export const flushSettings = () => writing;
/** Removes the project override of each key of keys in one write. It refuses an empty list and a repeated key by name; set refuses an undeclared key, a global key and an invalid effective value by name. */
export function reset(keys, actor) {
  if (!Array.isArray(keys) || keys.length === 0) throw new Error("core.settings.reset needs at least one key");
  const patch = {};
  for (const key of keys) {
    if (Object.hasOwn(patch, key)) throw new Error(`core.settings.reset names ${key} twice`);
    patch[key] = undefined;
  }
  return set(patch, "project", actor);
}

/** Returns the theme by name. Throws when the name is not in the list. */
function themeOf(name) {
  const found = THEMES.find((t) => t.name === name);
  if (!found) throw new Error(`unknown theme: ${name}`);
  return found;
}

/** The text color on an accent, from the chrome values acc-fg-dark, acc-fg-light and acc-fg-threshold of workbench.json. */
const ACCENT_LOOK = { dark: CHROME["acc-fg-dark"], light: CHROME["acc-fg-light"], threshold: Number(CHROME["acc-fg-threshold"]) };

/** The current token values. A surface and a modal receive the same values. */
function themeTokens() {
  const theme = themeOf(settings.theme);
  const c = theme[effectiveMode()];
  return {
    "--bg": c.bg, "--card": c.card, "--fg": c.fg, "--muted": c.muted,
    "--edge": c.edge, "--rule": c.rule, "--rail": c.rail, "--acc-fg": accentForeground(c.rail), "--focus": c.focus,
    "--no": c.no, "--fail": c.fail, "--ok": c.ok, "--warn": c.warn, "--bg4": c.bg4, "--line2": c.line2,
    "--bg0": c.bg0, "--bg1": c.bg1, "--bg2": c.bg2, "--line": c.line, "--fg2": c.fg2, "--fg3": c.fg3, "--acc-soft": c["acc-soft"],
    // The four shape values are kept by the settings, not by the theme. A theme sets the values once when it is
    // selected (applyTheme). Writing the theme values here would erase the values the user changed.
    "--r": `${settings.radius}px`, "--half-gap": `${halfGap()}px`,
    "--bw": theme.shape.bw,
    "--font": fontOf(settings.font).stack, "--font-mono": fontOf("mono-system").stack, "--set-preview-font": fontOf(settings.font.startsWith("mono-") ? settings.font : "mono-system").stack, "--order-badge-font-stack": fontOf(CHROME["order-badge-font"]).stack, "--sidebar-head-font-stack": fontOf(CHROME["sidebar-head-font"]).stack, "--sidebar-section-font-stack": fontOf(CHROME["sidebar-section-font"]).stack, "--bar-tab-font-stack": fontOf(CHROME["bar-tab-font"]).stack, "--card-tab-font-stack": fontOf(CHROME["card-tab-font"]).stack, "--size": `${settings.size}px`,
  };
}

/** Returns the font by id. Throws when the id is not in the list. */
function fontOf(id) {
  const found = FONTS.find((f) => f.id === id);
  if (!found) throw new Error(`unknown font: ${id}`);
  return found;
}

/**
 * The seam. When the gap is 0 the cards share one line; otherwise the gap separates the cards.
 *
 * There is no separate setting for it. With two values there could be a state with gap 0 and a seam of gap, and
 * there is nothing to draw in that state.
 */
export const seam = () => (settings.gap === 0 ? "line" : "gap");

/* A page that the application serves is a separate document and does not inherit the style sheet of this document.
   It receives the token values that are sent and sets them on its own root. */
const pageTheme = () => ({ scheme: effectiveMode(), tokens: themeTokens() });

/**
 * Applies the theme and the mode.
 *
 * Sets the values on the root. The style sheet is not replaced, so the values the user specified with a color input
 * are kept.
 */
export function applyTheme(name, next, scope, actor) {
  if (!CHOICES.mode.includes(next)) throw new Error(`unknown mode: ${next}`);
  const theme = themeOf(name);
  // Choosing a theme also sets the four shape values.
  return set({
    theme: theme.name, mode: next,
    gap: parseFloat(theme.shape.gap), radius: parseFloat(theme.shape.r),
    font: theme.shape.font, size: parseFloat(theme.shape.size),
  }, scope, actor);
}

/** Returns one setting value. */
export const value = (key) => settings[key];

/**
 * Changes part of the settings, applies the values and then notifies the change.
 *
 * This function is the only path of change. With a function per value, some function would omit the application. `actor` names
 * what changes the settings: the command, or the surface of a gesture. The change is the operation `workbench.settings.change`
 * (docs/spec/logging.md#operation-chains), and its identifiers go with the write to the host.
 */
export function set(patch, scope = projectId ? "project" : "common", actor) {
  if (typeof actor !== "string" || actor === "") throw new Error("set requires the actor that changes the settings");
  const id = scope === "project" ? projectId : null;
  if (scope === "project" && !id) throw new Error("No project is selected");
  for (const key of GLOBAL) if (id && Object.hasOwn(patch, key)) throw new Error(`${key} is global`);
  for (const [key, val] of Object.entries(patch)) {
    if (!Object.hasOwn(defaults, key)) throw new Error(`Unknown setting: ${key}`);
    if (val !== undefined) {
      validateValue(key, val);
      checkPluginChoice(key, val);
    }
  }
  const target = id ? overrides : common;
  const patched = { ...target };
  for (const [key, val] of Object.entries(patch)) {
    if (val === undefined) delete patched[key];
    else patched[key] = val;
  }
  checkValues(id ? effectiveSettings(defaults, applied(common), applied(patched)) : effectiveSettings(defaults, applied(patched), applied(overrides)));
  const cids = beginOperation("workbench.settings.change", { scope: id ? "project" : "common", actor, keys: Object.keys(patch).join(",") });
  for (const [key, val] of Object.entries(patch)) {
    if (val === undefined) delete target[key];
    else target[key] = val;
  }
  changes++;
  revision++;
  apply();
  const propagation = Promise.all([
    Object.hasOwn(patch, "diagnostics.performance") ? setTraceEnabled(settings["diagnostics.performance"]) : undefined,
    Object.hasOwn(patch, "diagnostics.log") ? setLogPolicy(settings["diagnostics.log"], cids) : undefined,
  ]);
  const saved = Promise.all([writing, propagation]).then(() => store.settings(id, patch, cids));
  const finished = saved.finally(async () => {
    changes--;
    if (changes) return;
    await refresh();
    savedListener();
  });
  // The refusal reaches the caller through finished; the next write does not depend on it.
  writing = finished.then(() => undefined, () => undefined);
  return finished;
}

/**
 * Turns the debug switch on or off (docs/spec/settings.md, the section of core.settings.debug). On sets the trace on and every class of the policy to trace; off sets the
 * trace off and the policy to the empty object, which stores only the errors. Both values are common settings.
 */
export function setDebug(on, actor) {
  return set({
    "diagnostics.performance": on,
    "diagnostics.log": on ? Object.fromEntries(CLASSES.map((name) => [name, "trace"])) : {},
  }, "common", actor);
}

/** Whether the debug switch is on: the trace is on and every class of the policy is at trace. */
/** The keys that the debug switch sets (docs/spec/settings.md#pages). */
export const DEBUG_KEYS = ["diagnostics.performance", "diagnostics.log"];
export const debugOn = () => settings["diagnostics.performance"] === true
  && CLASSES.every((name) => settings["diagnostics.log"][name] === "trace");

let savedListener = () => {};

/** Returns whether a settings change is being saved. */
export const saving = () => changes > 0;

/** Calls fn when every change that is being saved has been saved. */
export function onSaved(fn) {
  savedListener = fn;
}

/* The appearance of the system that the host reports (core.appearance, docs/spec/exposure.md#workbench-statuses). The page reads it once
   when the settings connect, and then applies each value that the host publishes on the appearance event; it holds no media query. */
let systemAppearance = null;
const APPEARANCE_EVENT = "appearance";

/** The mode of a reported appearance, which the host sends as {mode}. A value of another form is refused with its cause. */
function appearanceMode(value) {
  if (value?.mode !== "dark" && value?.mode !== "light") throw new Error(`the system appearance is not dark or light: ${JSON.stringify(value)}`);
  return value.mode;
}

/** The appearance that the host reports, for the status core.appearance. */
export function systemAppearanceState() {
  if (systemAppearance === null) throw new Error("the system appearance is read before the settings connect");
  return { mode: systemAppearance };
}

/** The palette mode, dark or light, of a mode choice: the choice itself, or the reported appearance for the choice system. */
export function schemeOf(mode) {
  if (mode === "system") return systemAppearanceState().mode;
  if (!MODES.includes(mode)) throw new Error(`unknown mode: ${mode}`);
  return mode;
}

/** The mode that the page shows: the palette mode of the stored mode. */
export const effectiveMode = () => schemeOf(settings.mode);

/** Reads the appearance of the system and follows each published value while the stored mode is system. */
async function connectAppearance() {
  systemAppearance = appearanceMode(await bridge.call(APPEARANCE_EVENT));
  await bridge.on(APPEARANCE_EVENT, (value) => {
    systemAppearance = appearanceMode(value);
    if (settings.mode === "system") apply();
  });
}

/** Sets the values on the document root. It is called once at start and then on every change. */
export function install() {
  const root = document.documentElement;
  root.style.colorScheme = effectiveMode();
  // It is read when the style sheet chooses a different color per mode (the letters of the logo).
  root.dataset.mode = effectiveMode();
  // The two values that the style sheet reads. Only the display changes, so the plane is not recreated.
  root.dataset.focusInd = settings.focusInd;
  root.dataset.fullRule = settings.fullRule;
  root.dataset.seam = seam();
  // The frame text scale that the CSS zoom of the frame chrome reads is not written here. The drawing of the prepared layout uses it (frame-text.js).
  // A surface reads its actual scale again.
  notifyTextSize();
  installTokens(root);
  // A page that the host serves does not inherit the style sheet of this document, so the values are
  // sent separately.
  sendTheme(pageTheme());
  // The language of the application menu. The host recreates the menu only when the effective language changes.
  host.menuLanguage(menuLanguage());
}

/**
 * Sets the theme tokens of the current settings on root. Before the settings connect they are the tokens of the default theme, so the page
 * sets them first and an error that stops the start is shown in the shape of the default theme.
 */
export function installTokens(root) {
  for (const [token, value] of Object.entries(themeTokens())) {
    root.style.setProperty(token, value);
  }
}

/** The effective language of the application menu. When the setting is auto, the primary tag of the system language is looked up in the table, and the default language is used if it is not found. */
export function menuLanguage() {
  const chosen = settings.language;
  if (chosen !== "auto") return chosen;
  // default: navigator.language can be empty in an embedded context and similar cases, and then the default language of the contract replaces the system language.
  const tag = (navigator.language ?? DEFAULT_LANGUAGE).split("-")[0].toLowerCase();
  return MENU_LANGUAGES.some((language) => language.id === tag) ? tag : DEFAULT_LANGUAGE;
}
/** The corner radius (px) of a card. When the seam is line, the cards are square. */
export const cardRadius = () => (seam() === "line" ? 0 : settings.radius);

/* The receiver of settings changes. One plane is connected. */
const listeners = new Set();

/** Registers the function to call when the settings change. */
export function onSettingsChange(fn) {
  if (typeof fn !== "function") throw new TypeError("settings listener must be a function");
  listeners.add(fn);
  return () => listeners.delete(fn);
}

const announce = () => { for (const fn of listeners) fn(); };

/**
 * Registers fn for the changes of the settings of one plugin. fn receives the values of the plugin only when they differ from the values
 * it received last, so a change of another plugin's setting reaches no view of this plugin (docs/spec/native-surfaces.md#view-surfaces).
 */
export function onPluginSettingsChange(pluginId, fn) {
  if (typeof fn !== "function") throw new TypeError("settings listener must be a function");
  let last = JSON.stringify(pluginSettings(pluginId));
  return onSettingsChange(() => {
    const values = pluginSettings(pluginId);
    const text = JSON.stringify(values);
    if (text === last) return;
    last = text;
    fn(values);
  });
}

/** Returns every set. It is used as the list of choices when a sidebar is edited. */
export const sets = () => settings.sets;

/**
 * Changes one sidebar choice. choice is a set id, off or inherit (the sidebar choice in docs/spec/settings.md).
 */
export function link(place, plugin, choice, scope, actor) {
  return set({ links: chooseLink(scopedValue("links", scope), place, plugin, choice) }, scope, actor);
}

/** Returns the set to show at the position. For left and right, the choice of a plugin takes precedence over the general choice. Returns null when there is none. */
export const linkedSet = (place, plugin) => resolveSidebar(settings.links, settings.sets, place, plugin);

/**
 * The palette of the shown theme and mode, with the party colors party-1 and party-2 of the setting party.palette apart in their place
 * (docs/spec/settings.md#values). A new party and the color menu take their colors from it.
 */
export function shownPalette() {
  const palette = themeOf(settings.theme)[settings.mode];
  return settings["party.palette"] === "apart" ? { ...palette, ...PARTY_PALETTES.apart[settings.mode] } : palette;
}

/** Returns the current theme name and mode. */
export const themeName = () => settings.theme;

/** The share of bg in the body of a group card for each level, the chrome value group-fill-fade (docs/spec/groups.md#drawing). */
const GROUP_FILL_FADE = Number(CHROME["group-fill-fade"]);

/** The colors of a group card whose members stand on level in the current theme, mode and gap (groupLook of group-look.js). */
export const currentGroupLook = (level) => groupLook(themeOf(settings.theme)[effectiveMode()], level,
  { seam: settings.gap === 0, fade: GROUP_FILL_FADE });
export const modeName = () => effectiveMode();

/**
 * Half the distance (px) between two adjacent cards: half the gap setting. The plane sets its gap to twice this value, and the
 * stage margin is this value (docs/spec/settings.md#values).
 *
 * When the setting is 0, returns half the line width. With a gap of 0 the rects of the cards touch, so
 * there is no place to draw the boundary line, and two native surfaces also touch, so the line goes behind the surfaces.
 * If the cards are separated by one line, that place becomes the border that the two cards share.
 */
export function halfGap() {
  if (settings.gap > 0) return settings.gap / 2;
  return parseFloat(themeOf(settings.theme).shape.bw) / 2;
}

/** The line width (px) of the current theme. The card border and the rail are drawn with this width. */
export const borderWidth = () => parseFloat(themeOf(settings.theme).shape.bw);

/**
 * The distance (px) by which the plane extends into the stage. It is the bleed of the view.
 *
 * It is the inner margin of the stage, and the line extends out of the plane by that amount to reach the border of the stage.
 * It is not half the gap: at the seam the style sheet sets that margin to 0, and half the gap is
 * half the line width, so using the half would put the line outside a plane that has no margin and
 * draw it over the border.
 */
export const stagePad = () => (seam() === "line" ? 0 : halfGap());

/** The gap value (px) held in the settings. It is the value the slider shows. */
export const gapSetting = () => settings.gap;
