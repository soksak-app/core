// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component (settings-components.js).
import { missingPluginValue, pluginsOfCategory, THEMES } from "./settings.js";
import * as set from "./settings-components.js";
import { badge, editable, row, scopeMarks } from "./settings-controls.js";
import { registry } from "./exposure.js";
import { group } from "./settings-pages.js";
import { redrawSettingsTab } from "./settings-ui.js";
import { shownValue, writeScope } from "./settings-state.js";

/** The options of a choice item, [value, label] in the declared order. */
const optionsOf = (item) => item.values.map(({ value, label }) => [value, label]);

/** The labels of the values of a choice item, by value, for the scope marks of its row. */
const labelsOf = (item) => Object.fromEntries(optionsOf(item));

/** The names of the sides of an Order item (docs/spec/settings.md#dependency-and-validation-rules). */
const SIDE_NAMES = { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" };

/**
 * The followed sources of the data components, by status name. A source is a status of core or of a plugin, read through the one path
 * that every status reader uses (registry.observe): the first read starts to follow the status, and each later value redraws the tab.
 * A source that no surface publishes yet has the value null and draws no entry.
 */
const followed = new Map();

/** The current value of the source of an item. */
function sourceOf(item) {
  if (!followed.has(item.source)) {
    const entry = { value: null, started: false };
    followed.set(item.source, entry);
    registry.observe(item.source, null, (value) => {
      entry.value = value;
      // The first value of a core status arrives while the page draws; a later value redraws the tab that shows it.
      if (entry.started) redrawSettingsTab();
    });
    entry.started = true;
  }
  const { value } = followed.get(item.source);
  if (value !== null && !Array.isArray(value)) throw new Error(`settings source ${item.source} is ${JSON.stringify(value)}, which is not a list`);
  return value ?? [];
}

/** The state badges of a source: each value is {label, tone}. */
const badges = (item) => {
  const wrap = document.createElement("span");
  wrap.className = "set-chips";
  wrap.append(...sourceOf(item).map(({ label, tone }) => set.badge({ text: label, tone })));
  return wrap;
};

/** The state badge of a setup part (docs/spec/settings.md#status-rows). */
const PART_BADGES = { ok: { text: "설치됨", tone: "ok", icon: "badge-ok" }, differs: { text: "다름", tone: "warn", icon: "badge-warn" },
  absent: { text: "없음", tone: "warn", icon: "badge-warn" } };

/**
 * The components of the set, each returning the control of the row, whether it takes the whole row, and the labels of its values for the
 * scope marks. A component of a stored setting (`key`) runs `core.settings.change {key, value, scope}`, or `core.settings.theme` for Theme.
 */
const COMPONENTS = {
  // A Select of a category lists the loaded and enabled plugins of the category by name, with the empty choice 선택 while the setting has
  // no value (docs/spec/settings.md#controls, docs/spec/plugins.md#plugin-categories).
  Category: (item, disabled) => {
    const now = shownValue(item.key);
    const options = [...(now === undefined ? [["", "선택"]] : []), ...pluginsOfCategory(item.category).map(({ id, name }) => [id, name])];
    return { control: set.select({ key: item.key, options, now: now ?? "", label: item.label, disabled, scope: writeScope() }) };
  },
  Toggle: (item, disabled) => ({ control: set.toggle({ key: item.key, now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }) }),
  Segmented: (item, disabled) => ({
    control: set.segmented({ key: item.key, options: optionsOf(item), now: shownValue(item.key), icons: item.icons ?? {}, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  }),
  Select: (item, disabled) => ({
    control: set.select({ key: item.key, options: optionsOf(item), now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  }),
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
    const wrap = document.createElement("span");
    wrap.className = "set-chips";
    // default: a Chip without remove has no × on its chips.
    const remove = item.remove ?? null;
    wrap.append(...optionsOf(item).map(([value, label]) => set.chip({ text: label, key: String(value),
      remove: remove === null ? null : { command: remove, params: { value } } })));
    return { control: wrap };
  },
  Order: (item, disabled) => ({
    control: set.order({ key: item.key, now: shownValue(item.key), labels: SIDE_NAMES, disabled, scope: writeScope() }), wide: true,
  }),
  Theme: (item, disabled) => ({ control: set.theme({ themes: THEMES, now: shownValue("theme"), mode: shownValue("mode"), disabled, scope: writeScope() }), wide: true }),
  Button: (item) => ({
    control: set.button({ label: item.label, variant: item.variant ?? "secondary", size: item.size ?? "md", icon: item.icon ?? null,
      iconOnly: item.icon !== undefined && item.iconOnly === true, disabled: item.disabled === true, command: item.command }),
  }),
  Status: (item) => {
    const [command] = item.commands;
    return {
      control: set.status({ rows: sourceOf(item).map((part) => ({ key: part.id, badge: PART_BADGES[part.state], title: part.label, path: part.path,
        action: part.state === "ok" ? undefined : { label: "고치기", command, params: { id: part.id }, expose: "core.settings-tab.setup-install" } })) }),
      wide: true,
    };
  },
};

/**
 * The row of one item, drawn with its component. The key of an item of a plugin page is local to the plugin and is stored as
 * `<plugin>.<key>`; Theme always stores the theme of the application. A dependent item is indented and disabled while its parent is off.
 */
function itemRow(declared, plugin) {
  const component = declared.category !== undefined ? "Category" : declared.component;
  const draw = COMPONENTS[component];
  if (!draw) throw new Error(`component ${declared.component} is not in the component set`);
  const stored = declared.key !== undefined;
  // Theme stores the theme of the application, so its key is the core key theme on every page.
  const keyOf = () => (declared.component === "Theme" ? "theme" : plugin === null ? declared.key : `${plugin}.${declared.key}`);
  const item = stored ? { ...declared, key: keyOf() } : declared;
  const depends = item.dependsOn === undefined ? null : plugin === null ? item.dependsOn : `${plugin}.${item.dependsOn}`;
  const disabled = (stored && !editable(item.key)) || (depends !== null && shownValue(depends) === false);
  const { control, wide = false, labels = null } = draw(item, disabled);
  // default: an item without a stored key keeps no key on its row and has no scope marks.
  const key = stored ? item.key : null;
  const extras = stored ? scopeMarks(item.key, item.label, labels, item.unit ?? "") : [];
  if (component === "Category" && missingPluginValue(item.key) !== undefined) extras.push(badge(`${missingPluginValue(item.key)} 필요`, "warn"));
  const el = row({ label: item.label, description: item.description ?? null, control, key, wide, indent: depends !== null, extras });
  el.dataset.component = declared.component;
  return el;
}

/** The row of the stored setting `local` of a plugin, drawn from the first item of its settings pages that declares the key. */
export function pluginItemRow(plugin, pages, local) {
  for (const page of pages) {
    for (const section of page.sections) {
      const found = section.items.find((item) => item.key === local);
      if (found) return itemRow(found, plugin);
    }
  }
  throw new Error(`plugin ${plugin} declares no settings item of the key ${local}`);
}

/** The sections of a declared page, each a group of its rows. An item that its component refuses refuses the whole page, and the error
 * names the page, the section, the item and the reason. */
export function declaredPage(page, { plugin = null } = {}) {
  return page.sections.map((section) => {
    const rows = section.items.map((item, index) => {
      try {
        return itemRow(item, plugin);
      } catch (error) {
        throw new Error(`settings page ${page.id}, section ${section.id}, item ${index}: ${error.message}`, { cause: error });
      }
    });
    // The rows of a section stand in the box of the design (.c-card) (docs/spec/settings.md#pages).
    const card = document.createElement("div");
    card.className = "set-box";
    card.append(...rows);
    const el = group(section.label, section.description ?? null, [card], section.id);
    el.classList.add("set-group--card");
    return el;
  });
}
