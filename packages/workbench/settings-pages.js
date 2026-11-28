// The core pages of the settings tab: Appearance, Workspace, Behavior, Agent integration and Diagnostics (docs/spec/settings.md#pages). Each row is drawn from the
// declaration of settings-rows.js, and each control runs the declared command of its form (docs/spec/settings.md#controls).
import { debugOn, overridden, THEMES } from "./settings.js";
import { ALL_ROWS, choicesOf, rangeOf, rowOfItem, rowsOf, sectionsOf } from "./settings-rows.js";
import { badge, button, choice, row, scopeMarks, slider, toggle, editable } from "./settings-controls.js";
import { number, section, segmented, select as designSelect } from "./settings-components.js";
import { folderBox, folderPath, previewBox, previewCard, previewLine, setupActions, setupControl, themeGridBox, themeSwatch } from "./components-pages.js";
import { workspaceSideRow, workspaceSideSection } from "./settings-sides.js";
import { state, shownValue, writeScope, projectSelected, projectTitle, global } from "./settings-state.js";
import { setupParts } from "./setup-exposure.js";
import { hideTabError, showTabError } from "./settings-errors.js";
import { mark } from "./commands.js";

/** The labels of a choice setting, by value, for a badge or a chip. */
const labelsOf = (key) => Object.fromEntries(choicesOf(key));

/** The swatch of one theme: its colors are the colors of that theme, and it runs core.settings.theme (docs/spec/settings.md#pages). */
function swatch(theme) {
  const c = theme[shownValue("mode")];
  const gap = parseFloat(theme.shape.gap);
  // The swatch is drawn in its own colors, so the difference of two themes shows; a gap of 0 keeps a 1px line between the two cards.
  const slit = gap === 0 ? 1 : Math.max(2, Math.round(gap / 4));
  const between = gap === 0 ? c.rule : c.bg;
  const radius = Math.min(parseFloat(theme.shape.r) / 2, 5);
  return themeSwatch({ name: theme.name, pressed: theme.name === shownValue("theme"), scope: writeScope(), colors: c, slit, between, radius });
}

/** The swatch grid of the themes, the control of the component Theme (docs/spec/settings.md#controls). */
export function themeGrid() {
  return themeGridBox(THEMES.map((theme) => swatch(theme)));
}

/** The theme row: the swatch grid of the themes, with the chip of a project override (docs/spec/settings.md#scope-of-a-control). */
function themeRow() {
  const marks = scopeMarks("theme", "테마");
  return row({ wide: true, control: themeGrid(), key: "theme", extras: marks });
}

/**
 * The Folder of key: the stored path and the button 찾아보기 that runs command with the key and the scope, which stores the chosen folder
 * under the key (docs/spec/settings.md#controls).
 */
export function folderControl(key, disabled, command = "core.settings.choose-folder") {
  const path = folderPath(String(shownValue(key)));
  const choose = button("찾아보기", { expose: "core.settings-tab.choose-folder", command, params: { key, scope: writeScope() }, key, disabled });
  return folderBox([path, choose]);
}

/** One row of a core setting, drawn with the control of its form. */
export function settingRow(def) {
  const { key, label, form, unit = "", description = null, depends = null, step = 1 } = def;
  const parentOff = depends !== null && shownValue(depends) === false;
  const disabled = !editable(key) ? true : parentOff;
  const labels = form === "choice" || form === "select" ? labelsOf(key) : null;
  let control;
  if (form === "choice") control = choice(key, choicesOf(key), shownValue(key), { disabled });
  // A declared Select is the Select of the design, as on a plugin page (docs/spec/settings.md#controls).
  else if (form === "select") control = designSelect({ key, options: choicesOf(key), now: shownValue(key), label, disabled, scope: writeScope() });
  else if (form === "switch") control = toggle(key, shownValue(key), { disabled, label });
  else if (form === "slider") control = slider(key, rangeOf(key), shownValue(key), { label, unit, disabled });
  else if (form === "stepper") {
    const [min, max] = rangeOf(key);
    control = number({ key, now: shownValue(key), min, max, step, unit, label, disabled, scope: writeScope() });
  }
  else if (form === "folder") control = folderControl(key, disabled);
  else throw new Error(`settings row ${key} has form ${form}, which settingRow does not draw`);
  return row({ label, description, control, key, indent: depends !== null, extras: scopeMarks(key, label, labels, unit) });
}

/** The element of one core row of any form, as the pages and the search draw it (docs/spec/settings.md#pages). */
export function coreRowFor(def) {
  if (def.form === "theme") return themeRow();
  if (def.form === "debug") return debugRow(def);
  if (def.form === "sidebar") return workspaceSideRow();
  return settingRow(def);
}

/** The debug switch of the declared row: on when the performance trace is on and every log class is at trace (docs/spec/settings.md#pages). */
function debugRow(def) {
  const el = toggle("debug", debugOn(), { command: "core.settings.debug", params: {}, valueName: "on", label: def.label, expose: "core.settings-tab.debug" });
  return row({ label: def.label, control: el, key: "debug" });
}

/** The look page: the sections of its declaration in settingsPages, the first of them the preview of the cards (docs/spec/settings.md#pages). */
export function lookPage() {
  return sectionsOf("look").map((item) => {
    if (item.items.some((def) => def.component === "LookPreview")) return section({ id: item.id, card: lookPreview() });
    return section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow("look", item)) });
  });
}

/** The preview of the cards with the applied values (docs/spec/settings.md#pages). */
function lookPreview() {
  const cards = ["터미널", "브라우저"].map((name) => previewCard([
    previewLine("set-preview__head", name),
    previewLine("set-preview__body", name === "터미널" ? "~/project $ claude" : "GET /settings   200"),
  ]));
  return previewBox(cards);
}

/** The window sidebar rows of Workspace, the set select of the side and the on/off switch (docs/spec/settings.md#pages). */
/**
 * The size section of the workspace page: its Slider rows and the lines of its rules over the shown values (docs/spec/settings.md#layout-values).
 * A rule shows its line under the group, once; the first violated rule of the declaration decides the line and the fix button.
 */
export function sizeGroup() {
  const item = sectionsOf("workspace").find((section) => section.id === "sidebar-size");
  const rows = item.items.map(declaredRow("workspace", item));
  const after = [];
  const where = `settings ${item.id}`;
  const failed = item.rules.map((rule) => ruleError(item, rule)).find((error) => error !== null);
  if (failed) {
    showTabError(where, failed.message);
    if (failed.fix !== null) after.push(button("범위 안으로 맞추기", {
      expose: "core.settings-tab.fix", command: "core.settings.change", params: { key: failed.fix.key, value: failed.fix.value, scope: writeScope() }, key: failed.fix.key, variant: "sm",
    }));
  } else hideTabError(where);
  return section({ id: item.id, label: item.label, description: item.description, rows, after });
}

/** The declared Slider item of a key of a size rule; a rule that names another item is an error. */
function sizeItem(item, key) {
  const def = item.items.find((candidate) => candidate.key === key && candidate.component === "Slider");
  if (def === undefined) throw new Error(`size rule names ${key}, which is no Slider item of section ${item.id}`);
  return def;
}

/**
 * The error of one declared rule over the shown values, or null: `minBelowMax` for a minimum that is not below its maximum, `inRange` for a
 * value outside the range of a non-empty range (docs/spec/settings.md#layout-values).
 */
function ruleError(item, rule) {
  if (rule.rule === "minBelowMax") {
    const min = sizeItem(item, rule.min);
    const max = sizeItem(item, rule.max);
    const lo = shownValue(rule.min);
    const hi = shownValue(rule.max);
    if (lo < hi) return null;
    return { message: `${min.label}(${lo}${min.unit ?? ""})이 ${max.label}(${hi}${max.unit ?? ""})보다 작아야 한다.`, fix: null };
  }
  if (rule.rule === "inRange") {
    const def = sizeItem(item, rule.key);
    const lo = shownValue(rule.min);
    const hi = shownValue(rule.max);
    const value = shownValue(rule.key);
    if (lo >= hi || (value >= lo && value <= hi)) return null;
    const cut = Math.min(hi, Math.max(lo, value));
    const fix = rule.fix === true ? { key: rule.key, value: cut } : null;
    return { message: `${def.label} ${value}${def.unit ?? ""}가 범위 ${lo}–${hi}${def.unit ?? ""} 밖이다.`, fix };
  }
  throw new Error(`size section ${item.id} has the unknown rule ${rule.rule}`);
}

/** The workspace page: the project and position groups, the four-row sidebar list, and the sizes (docs/spec/settings.md#pages). */
export function workspacePage() {
  return sectionsOf("workspace").map((item) => {
    if (item.id === "sidebar-size") return sizeGroup();
    // The four-side list draws its own card, and the line of the shortcuts and the reset follows the box (docs/spec/settings.md#order-rows).
    if (item.items.some((def) => def.component === "Order")) return workspaceSideSection(item);
    return section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow("workspace", item)) });
  });
}

/** The behavior page: the sections of its declaration in settingsPages, language, memory and notifications (docs/spec/settings.md#behavior). */
export function behaviorPage() {
  return sectionsOf("behavior").map((item) => section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow("behavior", item)) }));
}

/** The diagnostics page: the sections of its declaration in settingsPages (docs/spec/settings.md#pages). */
export function diagPage() {
  return sectionsOf("diag").map((item) => section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow("diag", item)) }));
}

/** The declared section of the workspace page that holds the side list, the Order item (docs/spec/settings.md#order-rows). */
export function workspaceSidebarSection() {
  const found = sectionsOf("workspace").filter((item) => item.items.some((def) => def.component === "Order"));
  if (found.length !== 1) throw new Error(`the workspace page declares ${found.length} sections with an Order, not one`);
  return found[0];
}

/**
 * The row element of each declared item of a section of a core page: the row of the item's setting, drawn with the control of its form
 * (docs/spec/settings.md#controls).
 */
const declaredRow = (page, declared) => (item) => {
  const def = rowOfItem(page, declared, item);
  if (def === null) throw new Error(`workbench.json: settings page ${page} section ${declared.id} has the item ${item.component}, which no web row draws`);
  return coreRowFor(def);
};

/** The count of setup parts that are not ok, for the menu badge (docs/spec/settings.md#menu). */
export const setupWarnings = () => setupParts.parts().filter((part) => part.state !== "ok").length;

/** The keys of a page that a project can override: its rows, the sidebar keys of Workspace, and the sets of Sidebar sets (docs/spec/settings.md#scope-of-a-control). */
const PAGE_KEYS = {
  look: () => rowsOf("look").map((def) => def.key),
  workspace: () => [...rowsOf("workspace").map((def) => def.key), "left", "right", "top", "bottom", "links"],
  sets: () => ["sets", "links"],
  behavior: () => rowsOf("behavior").map((def) => def.key),
  agents: () => [],
  diag: () => [],
};

/** The pages that have a setting outside rowsOf and that no project can override: the agent page, whose setup parts are common (docs/spec/settings.md#agents). */
const GLOBAL_PAGES = new Set(["agents"]);

/**
 * The scope control of the page head (docs/spec/settings.md#page-head): the segment global | <project> · <n> while a project is selected and the page
 * has a setting that a project can override, the badge global only when the page has settings but none that a project can override, and null otherwise.
 */
export function headScope(page) {
  const overridable = PAGE_KEYS[page]().filter((key) => !global(key));
  if (overridable.length === 0) return ALL_ROWS.some((row) => row.page === page) || GLOBAL_PAGES.has(page) ? badge("전역 전용", "neutral") : null;
  return projectSelected() ? scopeSegment(overridable) : null;
}

/** The scope segment global | <project> · <n>; n counts the keys of the page that the selected project overrides. */
export function scopeSegment(keys) {
  const count = keys.filter((key) => overridden(key)).length;
  return segmented({
    key: "scope", options: [["common", "전역"], ["project", `${projectTitle()} · ${count}`]], now: state.scope, command: "core.settings-tab.scope",
    expose: "core.settings-tab.scope", params: (scope) => ({ scope }), label: "설정 범위",
  });
}
