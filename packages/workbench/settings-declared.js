// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component.
import { choice, editable, row, scopeMarks, select, slider, stepper, toggle } from "./settings-controls.js";
import { group, themeGrid } from "./settings-pages.js";
import { shownValue, writeScope } from "./settings-state.js";

/** The options of a choice item, [value, label] in the declared order. */
const optionsOf = (item) => item.values.map(({ value, label }) => [value, label]);

/** The labels of the values of a choice item, by value, for the scope marks of its row. */
const labelsOf = (item) => Object.fromEntries(optionsOf(item));

/**
 * The components of the set that draw a stored setting (`key`), each returning the control of the row and whether the control takes the
 * whole row. Each runs `core.settings.change {key, value, scope}`, or `core.settings.theme {name, scope}` for Theme.
 */
const COMPONENTS = {
  Toggle: (item, disabled) => ({ control: toggle(item.key, shownValue(item.key), { disabled }) }),
  Segmented: (item, disabled) => ({ control: choice(item.key, optionsOf(item), shownValue(item.key), { disabled }), labels: labelsOf(item) }),
  Select: (item, disabled) => ({
    control: select(item.key, optionsOf(item), shownValue(item.key), { params: { key: item.key, scope: writeScope() }, disabled, expose: "core.settings-tab.choice" }),
    labels: labelsOf(item),
  }),
  Slider: (item, disabled) => ({ control: slider(item.key, [item.min, item.max], shownValue(item.key), { unit: item.unit, step: item.step, disabled }) }),
  Number: (item, disabled) => ({ control: stepper(item.key, [item.min, item.max], shownValue(item.key), { unit: item.unit ?? "", disabled }) }),
  Theme: () => ({ control: themeGrid(), wide: true }),
};

/** The row of one item, drawn with its component. A dependent item is indented and disabled while its parent is off. */
function itemRow(item) {
  const draw = COMPONENTS[item.component];
  if (!draw) throw new Error(`component ${item.component} is not in the component set`);
  const depends = item.dependsOn ?? null;
  const disabled = !editable(item.key) || (depends !== null && shownValue(depends) === false);
  const { control, wide = false, labels = null } = draw(item, disabled);
  const el = row({
    label: item.label, description: item.description ?? null, control, key: item.key, wide, indent: depends !== null,
    extras: scopeMarks(item.key, item.label, labels, item.unit ?? ""),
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
