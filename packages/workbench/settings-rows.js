import { matchSettings } from "./settings-match.js";
// The core setting rows of the settings tab (docs/spec/settings.md#pages). Each page lists its groups, and each group lists its rows in the
// order the page draws them. The search reads the same rows (docs/spec/settings.md#search), so a label, a description or a key is written once.
// A row names its form, and the form picks its control (docs/spec/settings.md#controls). The forms `sidebar`, `sets`, `theme`, `setup` and
// `debug` are drawn by their own pages (settings-pages.js, settings-sets.js).
import { PROBLEM_TOAST_DISMISS_SECONDS, FONTS, LAYOUT_RANGES, MEMORY_SAVER_DELAY, MENU_LANGUAGES, SHAPE_RANGES, CHOICES, THEMES } from "./settings.js";
import declaration from "./workbench.json" with { type: "json" };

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

/**
 * The groups of the pages, read from the rows section of the workbench declaration. A row is {key, label, form, description?, scope?, depends?}:
 * scope is `global` for a global setting (the default is `both`), and depends names the parent whose off state disables the row.
 */
export const GROUPS = declaration.rows.groups;

/** The rows of a page in order, flattened over its groups. */
export const rowsOf = (page) => GROUPS[page].flatMap((group) => group.rows.map((row) => ({ ...row, group: group.name, page })));

/**
 * The rows of a page that rows.groups does not list: the items of its declared sections. An item is matched by its command, because a
 * switch that runs a command has no key of the values table (docs/spec/settings.md#search).
 */
const sectionRowsOf = (page) => DECLARED_PAGES.find((item) => item.id === page).sections.flatMap((section) => section.items.map((item) => ({
  key: item.command, label: item.label, description: item.description, group: section.label, page,
})));

/** Every core setting row, which the search reads (docs/spec/settings.md#search). */
export const ALL_ROWS = PAGES.flatMap((page) => (GROUPS[page.id] ? rowsOf(page.id) : sectionRowsOf(page.id)));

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
