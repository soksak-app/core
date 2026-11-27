// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component (settings-components.js).
import { THEMES, missingPluginValue, pluginsOfCategory } from "./settings.js";
import * as set from "./settings-components.js";
import { editable, row, scopeMarks } from "./settings-controls.js";
import { SETUP_NAMES } from "./settings-pages.js";
import { setupParts } from "./setup-exposure.js";
import { declaredOrderRows } from "./settings-sides.js";
import { pluginUnits } from "./environment.js";
import { shownValue, writeScope } from "./settings-state.js";
import { hideTabError, showTabError } from "./settings-errors.js";

/** The options of a choice item, [value, label] in the declared order. */
const optionsOf = (item) => item.values.map(({ value, label }) => [value, label]);

/** The labels of the values of a choice item, by value, for the scope marks of its row. */
const labelsOf = (item) => Object.fromEntries(optionsOf(item));

/** The names of the sides of an Order item (docs/spec/settings.md#dependency-and-validation-rules). */
const SIDE_NAMES = { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" };

/**
 * The sources of the data components: a table from a source name to the function that reads its current value. A host status or a
 * host-computed value registers its reader here; an item whose source has no reader refuses its page.
 */
const sources = new Map();

/** Registers the reader of a source. A second reader of the same source is a fault of the caller. */
export function registerSource(name, read) {
  if (sources.has(name)) throw new Error(`settings source ${name} already has a reader`);
  sources.set(name, read);
}

/** The current value of the source of an item; null when the source gives no value. */
function sourceOf(item) {
  const read = sources.get(item.source);
  if (!read) throw new Error(`settings source ${item.source} has no reader`);
  return read();
}

// The host status core.setup: its value is {parts, running}, and the status of the setup parts is the parts list of that value.
registerSource("core.setup", () => setupParts.status());

/** The state badges of a source: each value is {label, tone}. A source that gives null draws no badge. */
const badges = (item) => set.chipRow((sourceOf(item) ?? []).map(({ label, tone }) => set.badge({ text: label, tone })));

/** The state badge of a setup part (docs/spec/settings.md#status-rows): a part with reason differs shows 다름, one with reason absent 없음. */
function partBadge(part) {
  if (part.state === "ok") return { text: "설치됨", tone: "ok", icon: "badge-ok" };
  if (part.state === "error") return { text: "오류", tone: "warn", icon: "badge-warn" };
  if (part.state === "missing" && part.reason?.endsWith("differs") === true) return { text: "다름", tone: "warn", icon: "badge-warn" };
  if (part.state === "missing" && part.reason?.endsWith("absent") === true) return { text: "없음", tone: "warn", icon: "badge-warn" };
  throw new Error(`setup part ${part.part} has state ${part.state} and reason ${part.reason ?? "none"}`);
}

/** The row of a setup part: its name, its file, its state badge, and the action that installs it when it is missing. */
function partRow(part, command) {
  const name = SETUP_NAMES[part.part];
  if (name === undefined) throw new Error(`setup part ${part.part} has no name`);
  const where = `setup:${part.part}:${part.file}`;
  if (part.state === "error") showTabError(where, part.error);
  else hideTabError(where);
  return {
    key: where, badge: partBadge(part), title: name, path: part.file,
    action: part.state === "missing" ? { label: "고치기", command, params: { parts: [part.part] }, expose: "core.settings-tab.setup-install" } : undefined,
  };
}

/**
 * The components of the set, each returning the control of the row, whether it takes the whole row, and the labels of its values for the
 * scope marks. A component of a stored setting (`key`) runs `core.settings.change {key, value, scope}`, or `core.settings.theme` for Theme.
 */
const COMPONENTS = {
  Toggle: (item, disabled) => ({ control: set.toggle({ key: item.key, now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }) }),
  Segmented: (item, disabled) => ({
    control: set.segmented({ key: item.key, options: optionsOf(item), now: shownValue(item.key), icons: item.icons ?? {}, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  }),
  Select: (item, disabled) => (item.category === undefined ? {
    control: set.select({ key: item.key, options: optionsOf(item), now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  } : categorySelect(item, disabled)),
  Text: (item, disabled) => ({
    control: set.text({ key: item.key, now: String(shownValue(item.key)), kind: item.kind ?? "text", placeholder: item.placeholder ?? null,
      maxLength: item.maxLength ?? null, label: item.label, disabled, scope: writeScope() }),
  }),
  Number: (item, disabled) => ({
    control: set.number({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step ?? 1, unit: item.unit ?? "",
      label: item.label, disabled, scope: writeScope() }),
  }),
  Slider: (item, disabled) => ({
    control: set.slider({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step, unit: item.unit, label: item.label,
      disabled, scope: writeScope() }),
  }),
  // default: a Search without a shortcut shows no hint (docs/spec/settings.md#controls).
  Search: (item) => ({ control: set.search({ placeholder: item.placeholder ?? item.label, command: item.command, expose: "core.settings-tab.find",
    kbd: item.shortcut === undefined ? null : set.shortcutText(item.shortcut) }) }),
  Badge: (item) => ({ control: badges(item) }),
  Chip: (item) => {
    // default: a Chip without remove has no × on its chips; remove is a boolean, and × runs the item command with the value of the chip.
    const removable = item.remove === true;
    // A Chip with source takes its {value, label} list from the source; a source that gives null draws no chip.
    const options = item.source === undefined ? optionsOf(item) : (sourceOf(item) ?? []).map(({ value, label }) => [value, label]);
    return { control: set.chipRow(options.map(([value, label]) => set.chip({ text: label, key: String(value),
      remove: removable ? { command: item.command, params: { value } } : null }))) };
  },
  Order: (item, disabled) => ({
    control: set.order({ key: item.key, now: shownValue(item.key), labels: SIDE_NAMES, disabled, scope: writeScope(), ...declaredOrderRows(item) }), wide: true,
  }),
  Theme: (item, disabled) => ({ control: set.theme({ themes: THEMES, now: shownValue("theme"), mode: shownValue("mode"), disabled, scope: writeScope() }), wide: true }),
  Button: (item) => ({
    control: set.button({ label: item.label, variant: item.variant ?? "secondary", size: item.size ?? "md", icon: item.icon ?? null,
      iconOnly: item.icon !== undefined && item.iconOnly === true, disabled: item.disabled === true, command: item.command }),
  }),
  Status: (item) => {
    const [command] = item.commands;
    // The parts of the value of core.setup; a source that gives null has no parts.
    const parts = sourceOf(item)?.parts ?? [];
    return { control: set.status({ rows: parts.map((part) => partRow(part, command)) }), wide: true };
  },
};

/**
 * A category select: the loaded and enabled plugins of the category by name, and the empty choice 선택 while the setting has no value. A
 * value that names no plugin of the category shows the badge `<value> 필요` (docs/spec/settings.md#plugins).
 */
function categorySelect(item, disabled) {
  const now = shownValue(item.key);
  const plugins = pluginsOfCategory(item.category).map(({ id, name }) => [id, name]);
  // default: docs/spec/settings.md#plugins, a plugin setting without a value shows the empty choice labelled 선택.
  const options = now === undefined ? [["", "선택"], ...plugins] : plugins;
  const missing = missingPluginValue(item.key);
  return {
    control: set.select({ key: item.key, options, now: now ?? "", label: item.label, disabled, scope: writeScope() }),
    labels: Object.fromEntries(plugins),
    marks: missing === undefined ? [] : [set.badge({ text: `${missing} 필요`, tone: "warn" })],
  };
}

/** The item of a plugin page with its key and its dependency under the plugin id, as the store keeps the plugin settings. */
function pluginItem(item, plugin) {
  const named = { ...item };
  if (item.key !== undefined) named.key = `${plugin}.${item.key}`;
  if (item.dependsOn !== undefined) named.dependsOn = `${plugin}.${item.dependsOn}`;
  return named;
}

/** The row of one item, drawn with its component. A dependent item is indented and disabled while its parent is off. */
function itemRow(item) {
  const draw = COMPONENTS[item.component];
  if (!draw) throw new Error(`component ${item.component} is not in the component set`);
  const stored = item.key !== undefined;
  const depends = item.dependsOn ?? null;
  const disabled = (stored && !editable(item.key)) || (depends !== null && shownValue(depends) === false);
  // default: a component without marks of its own adds none to the scope marks of its row.
  const { control, wide = false, labels = null, marks = [] } = draw(item, disabled);
  // default: an item without a key keeps no key on its row and has no scope marks.
  const key = stored ? item.key : null;
  const el = row({
    label: item.label, description: item.description ?? null, control, key, wide, indent: depends !== null,
    extras: [...(stored ? scopeMarks(item.key, item.label, labels, item.unit ?? "") : []), ...marks],
  });
  el.dataset.component = item.component;
  return el;
}

/** The sections of a declared page, each a group of its rows. An item that its component refuses refuses the whole page, and the error
 * names the page, the section, the item and the reason. The page of a plugin names its keys without the plugin id, and plugin is that
 * id; a core page has none. */
export function declaredPage(page, { plugin = null } = {}) {
  return page.sections.map((section) => {
    const rows = section.items.map((item, index) => {
      try {
        return itemRow(plugin === null ? item : pluginItem(item, plugin));
      } catch (error) {
        throw new Error(`settings page ${page.id}, section ${section.id}, item ${index}: ${error.message}`, { cause: error });
      }
    });
    // default: a section without a description draws none (docs/spec/settings.md#declarations).
    return set.section({ id: section.id, label: section.label, description: section.description ?? null, rows });
  });
}

/** The items of the declared pages of the loaded plugins, each with its key and its dependency under its plugin id. */
const pluginItems = () => pluginUnits().flatMap((unit) => unit.settings.flatMap((page) => page.sections.flatMap((section) =>
  section.items.map((item) => pluginItem(item, unit.id)))));

/**
 * The row of the plugin item that stores key, drawn as its plugin page draws it, for the redraw of a changed key and for a search result
 * (docs/spec/settings.md#performance); null when no declared page of a loaded plugin stores key.
 */
export function pluginKeyRow(key) {
  const item = pluginItems().find((candidate) => candidate.key === key);
  return item === undefined ? null : itemRow(item);
}

/** The keys of the plugin items that depend on one of keys: their rows show the state of that setting, so a change draws them again. */
export const pluginDependents = (keys) => pluginItems().filter((item) => item.dependsOn !== undefined && keys.includes(item.dependsOn)).map((item) => item.key);
