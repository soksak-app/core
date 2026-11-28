import { matchSettings } from "./settings-match.js";
// The core setting rows of the settings tab (docs/spec/settings.md#pages). The rows of a page are the items of the sections of its declaration
// in settingsPages, in the order the page draws them. The search reads the same rows (docs/spec/settings.md#search), so a label, a description
// or a key is written once.
// A row names its form, and the form picks its control (docs/spec/settings.md#controls). The forms `sidebar`, `sets`, `theme`, `setup` and
// `debug` are drawn by their own pages (settings-pages.js, settings-sets.js).
import { PROBLEM_TOAST_DISMISS_SECONDS, FONTS, LAYOUT_RANGES, MEMORY_SAVER_DELAY, MENU_LANGUAGES, SHAPE_RANGES, CHOICES, THEMES } from "./settings.js";
import declaration from "./workbench.json" with { type: "json" };

/** Refuses a workbench declaration of an earlier form (docs/spec/settings.md#declarations). */
export function checkRowsDeclaration(source) {
  if (source.rows?.groups !== undefined) throw new Error("workbench.json: rows.groups is not read; the core pages are declared in settingsPages");
}

checkRowsDeclaration(declaration);

/** The declared pages of the settings tab: the label, description, icon and sections of each page (docs/spec/settings.md#menu). */
export const DECLARED_PAGES = declaration.settingsPages;

/**
 * The groups of the settings menu of a declaration, in order: the id and label of each group of settingsMenu, and its pages
 * (docs/spec/settings.md#menu). A page with an icon in settingsPages takes its menu entry from that entry; the other pages take it from
 * rows.pages until they declare an icon. The mygo host resolves the same menu in settings_search.go.
 */
export function menuGroups(source) {
  const page = (id) => {
    const declared = source.settingsPages.find((item) => item.id === id);
    if (declared?.icon) return { id, name: declared.label, description: declared.description, icon: declared.icon };
    const row = source.rows.pages.find((item) => item.id === id);
    if (!row) throw new Error(`the settings menu lists the page ${id}, which no declaration draws`);
    return row;
  };
  return source.settingsMenu.map((group) => ({ id: group.id, label: group.label, pages: group.pages.map(page) }));
}

/** The groups of the settings menu (docs/spec/settings.md#menu). */
export const MENU = menuGroups(declaration);

/** The core pages of the group settings, in menu order (docs/spec/settings.md#menu). */
export const PAGES = MENU.find((group) => group.id === "settings").pages;

/** The description of the account group of a plugin page, the one text that both workbenches draw (docs/spec/settings.md#plugins). */
export const ACCOUNTS_DESCRIPTION = declaration.rows.accounts.description;

/** The labels of the choices that have one. A choice without a label is shown by its value (docs/spec/settings.md#pages). The static labels
 * come from the rows section of the declaration; the language and font labels come from the menu languages and the fonts. */
const LABELS = Object.freeze({
  ...declaration.rows.labels,
  language: { ...declaration.rows.labels.language, ...Object.fromEntries(MENU_LANGUAGES.map((language) => [language.id, language.label])) },
  font: Object.fromEntries(FONTS.map((font) => [font.id, font.name])),
});

/** The labels of a choice setting, in the declared order (docs/spec/settings.md#values). */
export function choicesOf(key) {
  // default: a choice without a label is shown as its value.
  return CHOICES[key].map((choice) => [choice, LABELS[key]?.[choice] ?? String(choice)]);
}

// default: a key without a declared range has no range (null).
const range = (key) => (LAYOUT_RANGES[key] ?? SHAPE_RANGES[key] ?? (key === "memorySaverDelay" ? MEMORY_SAVER_DELAY
  : key === "problemToastDismissSeconds" ? PROBLEM_TOAST_DISMISS_SECONDS : null));

/** The bounds of a slider or stepper row: [min, max] (docs/spec/settings.md#values). */
export function rangeOf(key) {
  const bounds = range(key);
  if (!bounds) throw new Error(`settings row ${key} has no range`);
  return bounds;
}

/** The form of each declared component of a core page that draws a setting row (docs/spec/settings.md#controls). */
const FORM_OF_COMPONENT = Object.freeze({
  Segmented: "choice", Select: "select", Slider: "slider", Number: "stepper", Toggle: "switch", Folder: "folder", Theme: "theme", Order: "sidebar",
});

/**
 * The setting row of one declared item of a section: {key, label, form, description, unit, step, depends, group, section, page}. A Toggle that
 * runs core.settings.debug is the debug switch, whose key is its command (docs/spec/settings.md#search); an item of another component with
 * neither a key nor a command, such as a preview or a list, is no setting row and gives null.
 */
export function rowOfItem(page, section, item) {
  if (item.component === "Toggle" && item.command === "core.settings.debug") {
    return { key: item.command, label: item.label, form: "debug", component: item.component, command: item.command, description: item.description ?? null, unit: "", step: 1, depends: null, group: section.label, section: section.id, page };
  }
  if (item.key === undefined) return null;
  const form = FORM_OF_COMPONENT[item.component];
  if (!form) throw new Error(`workbench.json: settings page ${page} section ${section.id} item ${item.key} has the component ${item.component}, which draws no setting row`);
  return {
    key: item.key, label: item.label, form, component: item.component, command: undefined, description: item.description ?? null, unit: item.unit ?? "", step: item.step ?? 1,
    depends: item.dependsOn ?? null, group: section.label, section: section.id, page,
  };
}

/** The declared sections of a core page (docs/spec/settings.md#declarations). */
export function sectionsOf(page) {
  const declared = DECLARED_PAGES.find((item) => item.id === page);
  if (!declared) throw new Error(`workbench.json: no declared settings page ${page}`);
  return declared.sections;
}

/** The declaration of a core page, with its head title and description (docs/spec/settings.md#page-head). */
export function pageOf(page) {
  const declared = DECLARED_PAGES.find((item) => item.id === page);
  if (!declared) throw new Error(`workbench.json: no declared settings page ${page}`);
  return declared;
}

/** The declared sections that have rules, each with its page id, over every core page (docs/spec/settings.md#controls). */
export const ruledSections = () => DECLARED_PAGES.flatMap((page) => page.sections.filter((item) => item.rules !== undefined)
  .map((item) => ({ page: page.id, section: item })));

/** The setting rows of a page in order, over its declared sections. */
export const rowsOf = (page) => sectionsOf(page).flatMap((section) => section.items.map((item) => rowOfItem(page, section, item)).filter((row) => row !== null));

/** Every core setting row, which the search reads (docs/spec/settings.md#search). */
export const ALL_ROWS = PAGES.flatMap((page) => rowsOf(page.id));

/** The keys of the core rows whose value is a choice, Segmented or Select, so a toast names the label of each value (docs/spec/settings.md#saving-and-undo). */
/** The names of the declared side orders, such as sidebarOrder, which the order rows and the toasts name (docs/spec/settings.md#order-rows). */
export const ORDER_KEYS = Object.keys(declaration.settings.orders);
/** The keys of the window sides, whose switches show a toast with the side name (docs/spec/settings.md#saving-and-undo). */
export const SIDE_KEYS = Object.values(declaration.settings.orders).flat();
/** The keys that a component of the component set stores beyond its declared key (docs/spec/settings.md#scope-of-a-control). */
export const STORED_KEYS = Object.freeze({ Order: [...SIDE_KEYS, "links"], SetList: ["sets", "links"] });
/** The keys of the sections that hold a Theme component, which redraw the swatch grid when one of them changes (docs/spec/settings.md#pages). */
export const THEME_KEYS = DECLARED_PAGES.flatMap((page) => page.sections.filter((section) => section.items.some((item) => item.component === "Theme"))
  .flatMap((section) => section.items.map((item) => item.key).filter((key) => key !== undefined)));
export const CHOICE_KEYS = ALL_ROWS.filter((row) => row.form === "choice" || row.form === "select").map((row) => row.key);

/**
 * The keys of the core rows that match a query, in the order of ALL_ROWS. A row matches when the lower-case query is a substring of its label,
 * description, group name or key (docs/spec/settings.md#search). The Go host matches the same rows with the same rule (settings_search.go).
 */
export function matchingRowKeys(query) {
  return matchSettings({ query, rows: ALL_ROWS, pluginUnits: [], settingDefs: {}, plugins: [] }).settings;
}

/** The page of a row key, or null for a key that no core page draws. */
// default: a key that no core page draws has no page.
export const pageOfKey = (key) => ALL_ROWS.find((row) => row.key === key)?.page ?? null;

/** The theme names in the order of the swatch grid (docs/spec/settings.md#pages). */
export const THEME_NAMES = THEMES.map((theme) => theme.name);
