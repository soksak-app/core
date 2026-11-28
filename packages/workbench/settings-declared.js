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
import { registry } from "./exposure.js";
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

/**
 * The last value of each status that the shown plugin page reads, by status name: the statuses that the plugin declares, which its
 * surfaces send. A status that no surface sent has no value here.
 */
const pluginValues = new Map();
let watchedPlugin = null;
let stopWatches = [];

/**
 * Follows the statuses that the data items of the declared pages of plugin read, while its plugin page is shown, and calls changed after
 * each value that a surface sends; plugin null ends the watches. Showing the same plugin again keeps its watches.
 */
export function showPluginSources(plugin, changed) {
  if (plugin === watchedPlugin) return;
  for (const stop of stopWatches) stop();
  stopWatches = [];
  pluginValues.clear();
  watchedPlugin = plugin;
  if (plugin === null) return;
  // default: a plugin that is not loaded has no unit and so no data item to follow.
  const pages = pluginUnits().find((unit) => unit.id === plugin)?.settings ?? [];
  const names = new Set(pages.flatMap((page) => page.sections.flatMap((section) => section.items.flatMap((item) =>
    item.source === undefined ? [] : [item.source]))));
  for (const name of names) {
    stopWatches.push(registry.observe(name, undefined, (value) => {
      // The observation starts with null while no surface sends the status, which the page already draws as no value.
      if (value === null && !pluginValues.has(name)) return;
      pluginValues.set(name, value);
      changed();
    }));
  }
}

const isText = (value) => typeof value === "string";
const isList = (value, row) => Array.isArray(value) && value.every((entry) => entry !== null && typeof entry === "object" && row(entry));

/** The value form of a plugin status for each data component (docs/spec/settings.md#controls), as the text of its form. */
const PLUGIN_FORMS = {
  Badge: ["[{label, tone}] with a tone of ok, warn, acc or neutral",
    (value) => isList(value, (entry) => isText(entry.label) && ["ok", "warn", "acc", "neutral"].includes(entry.tone))],
  Chip: ["[{value, label}] with a text or number value and a text label",
    (value) => isList(value, (entry) => (isText(entry.value) || Number.isFinite(entry.value)) && isText(entry.label))],
  Status: ["[{id, label, path, state}] of texts with a state of ok, diff, missing or error",
    (value) => isList(value, (entry) => isText(entry.id) && isText(entry.label) && isText(entry.path) && Object.hasOwn(PLUGIN_STATE_BADGES, entry.state))],
};

/**
 * The current value of the source of an item; null when the source gives no value. A plugin item reads the status of its plugin, which a
 * surface sends: a value outside the form of the component shows its error through the error display path and draws as no value, until a
 * value of the form withdraws the error.
 */
function sourceOf(item) {
  if (item.plugin !== undefined) {
    // default: a status that no surface of the plugin sent gives no value.
    const value = pluginValues.get(item.source) ?? null;
    const where = `settings-source:${item.source}`;
    const [form, valid] = PLUGIN_FORMS[item.component];
    if (value !== null && !valid(value)) {
      showTabError(where, `plugin ${item.plugin} status ${item.source}: the ${item.component} reads ${form}, it has ${JSON.stringify(value)}`);
      return null;
    }
    hideTabError(where);
    return value;
  }
  const read = sources.get(item.source);
  if (!read) throw new Error(`settings source ${item.source} has no reader`);
  return read();
}

// The host status core.setup: its value is {parts, running}, and the status of the setup parts is the parts list of that value.
registerSource("core.setup", () => setupParts.status());

/** The state badges of a source: each value is {label, tone}. A source that gives null draws no badge. */
const badges = (item) => set.chipRow((sourceOf(item) ?? []).map(({ label, tone }) => set.badge({ text: label, tone })));

/** The state badge of a setup part (docs/spec/settings.md#status-rows): a part with reason differs shows the differs badge, one with reason absent the absent badge. */
function partBadge(part) {
  if (part.state === "ok") return { text: "설치됨", tone: "ok", icon: "badge-ok" };
  if (part.state === "error") return { text: "오류", tone: "warn", icon: "badge-warn" };
  if (part.state === "missing" && part.reason?.endsWith("differs") === true) return { text: "다름", tone: "warn", icon: "badge-warn" };
  if (part.state === "missing" && part.reason?.endsWith("absent") === true) return { text: "없음", tone: "warn", icon: "badge-warn" };
  throw new Error(`setup part ${part.part} has state ${part.state} and reason ${part.reason ?? "none"}`);
}

/** The state badges of a row of a plugin status, by its state (docs/spec/settings.md#controls). */
const PLUGIN_STATE_BADGES = {
  ok: { text: "설치됨", tone: "ok", icon: "badge-ok" },
  diff: { text: "다름", tone: "warn", icon: "badge-warn" },
  missing: { text: "없음", tone: "warn", icon: "badge-warn" },
  error: { text: "오류", tone: "warn", icon: "badge-warn" },
};

/** The row of a plugin status: its label, its path, its state badge, and the item command button with its id while the state is not ok. */
function pluginStatusRow(source, row, command) {
  const badge = PLUGIN_STATE_BADGES[row.state];
  const key = `${source}:${row.id}`;
  return { key, badge, title: row.label, path: row.path, action: row.state === "ok" ? undefined : { label: "고치기", command, params: { id: row.id } } };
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
  // A Search of a plugin page is its own field, keyed by its command; the menu search field core.settings-tab.find is the core one.
  Search: (item) => ({ control: set.search({ placeholder: item.placeholder ?? item.label, command: item.command,
    expose: item.plugin === undefined ? "core.settings-tab.find" : "core.settings-tab.item-search", key: item.plugin === undefined ? null : item.command,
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
    if (item.plugin !== undefined) {
      // A plugin status is a list of {id, label, path, state}; a status that gives null has no rows.
      const rows = (sourceOf(item) ?? []).map((row) => pluginStatusRow(item.source, row, command));
      // A Status without rows draws no list: the bordered box of the design holds rows, and an empty box is a line the design does not show.
      return { control: rows.length === 0 ? null : set.status({ rows, expose: "core.settings-tab.status-row" }), wide: true };
    }
    // The parts of the value of core.setup; a source that gives null has no parts.
    const parts = sourceOf(item)?.parts ?? [];
    return { control: set.status({ rows: parts.map((part) => partRow(part, command)) }), wide: true };
  },
};

/**
 * A category select: the loaded and enabled plugins of the category by name, and the empty choice while the setting has no value. A
 * value that names no plugin of the category shows the badge that names the value as required (docs/spec/settings.md#plugins).
 */
function categorySelect(item, disabled) {
  const now = shownValue(item.key);
  const plugins = pluginsOfCategory(item.category).map(({ id, name }) => [id, name]);
  // default: docs/spec/settings.md#plugins, a plugin setting without a value shows the empty choice.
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
  named.plugin = plugin;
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
