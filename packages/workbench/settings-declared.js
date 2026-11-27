// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component (settings-components.js).
import { THEMES } from "./settings.js";
import * as set from "./settings-components.js";
import { editable, row, scopeMarks } from "./settings-controls.js";
import { group } from "./settings-pages.js";
import { declaredOrderRows } from "./settings-sides.js";
import { shownValue, writeScope } from "./settings-state.js";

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

/** The current value of the source of an item. */
function sourceOf(item) {
  const read = sources.get(item.source);
  if (!read) throw new Error(`settings source ${item.source} has no reader`);
  return read();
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
  Search: (item) => ({ control: set.search({ placeholder: item.placeholder ?? item.label, command: item.command, expose: "core.settings-tab.find" }) }),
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
    control: set.order({ key: item.key, now: shownValue(item.key), labels: SIDE_NAMES, disabled, scope: writeScope(), ...declaredOrderRows(item) }), wide: true,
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

/** The row of one item, drawn with its component. A dependent item is indented and disabled while its parent is off. */
function itemRow(item) {
  const draw = COMPONENTS[item.component];
  if (!draw) throw new Error(`component ${item.component} is not in the component set`);
  const stored = item.key !== undefined;
  const depends = item.dependsOn ?? null;
  const disabled = (stored && !editable(item.key)) || (depends !== null && shownValue(depends) === false);
  const { control, wide = false, labels = null } = draw(item, disabled);
  // default: an item without a key keeps no key on its row and has no scope marks.
  const key = stored ? item.key : null;
  const el = row({
    label: item.label, description: item.description ?? null, control, key, wide, indent: depends !== null,
    extras: stored ? scopeMarks(item.key, item.label, labels, item.unit ?? "") : [],
  });
  el.dataset.component = item.component;
  return el;
}

/** The sections of a declared page, each a group of its rows. An item that its component refuses refuses the whole page, and the error
 * names the page, the section, the item and the reason. */
export function declaredPage(page) {
  return page.sections.map((section) => {
    const rows = section.items.map((item, index) => {
      try {
        return itemRow(item);
      } catch (error) {
        throw new Error(`settings page ${page.id}, section ${section.id}, item ${index}: ${error.message}`, { cause: error });
      }
    });
    return group(section.label, section.description ?? null, rows, section.id);
  });
}
