import { MODAL_DISMISS } from "./card.js";
import * as parts from "./components-shell.js";

// The content of the picker layer. It draws one question line and, for each group, the title (if any) and the items. A title does not receive presses, and the chosen index counts only
// items (docs/spec/example-model.md#card-fullscreen). plane.js does the positioning and the opening and closing.

/**
 * Empties el, draws the question ask and the groups groups, and returns the item keys in choosing order.
 *
 *   groups  [{ heading: null | { id, name, depth, map }, items: [{ key, name, mark, svg, viewBox?, active?, notice?, expose? }] }]
 *           map is the SVG content of the group title icon, and depth is the indentation level of the title.
 *           expose is the element name of an item that has its own, such as an item of the tab context menu.
 *   mark    (button, index, item) attaches the choose command to an item button.
 *
 * Item names and titles are set with `textContent`. A tab title is user input, so inserting it as markup could change the layer structure.
 */
export function fillPicker(el, ask, groups, mark) {
  el.textContent = "";
  // A layer without a question, such as the menu of a tab without a title, draws no head, so it opens with no empty first row.
  if (ask) {
    el.appendChild(parts.pickerHead(ask, el.ownerDocument));
  }
  const keys = [];
  // A layer of groups widens the icon slot of its items to the map of a heading, so the names start at one x.
  const grouped = groups.some((group) => group.heading);
  for (const { heading, items } of groups) {
    if (heading) {
      // The heading is pickerGroup of the spec: the map of the plane and the name, keyed by the group.
      el.appendChild(parts.pickerGroupElement(el.ownerDocument.createElement("div"),
        { group: heading.id, plane: heading.map, label: heading.name, depth: heading.depth }));
    }
    for (const item of items) {
      const b = parts.pickerItem(item, heading, el.ownerDocument, grouped);
      mark(b, keys.length, item);
      keys.push(item.key);
      el.appendChild(b);
    }
  }
  return keys;
}

/** The state of a drawn item. The group of an item without a group is null, and icon tells whether its icon slot draws an icon. */
export function pickerItems(el) {
  return [...el.querySelectorAll(".picker__item")].map((b) => ({
    key: b.dataset.key,
    name: b.querySelector('[data-expose="core.picker.item-name"]').textContent,
    active: b.hasAttribute("data-active"),
    group: b.dataset.group === undefined ? null : b.dataset.group,
    icon: b.querySelector('[data-expose="core.picker.item-icon"]').childElementCount > 0,
  }));
}

const columnX = (node, origin) => Math.round((node.getBoundingClientRect().left - origin) * 100) / 100;

/**
 * The columns of the drawn headings and items: the x of the icon and of the name of each, relative to the left edge of the
 * picker. The main document hides the picker once the native view draws it, so the columns are measured while the layout is
 * alive and kept in the status.
 */
export function pickerColumns(el) {
  const origin = el.getBoundingClientRect().left;
  const of = (row, icon, name) => ({ icon: columnX(row.querySelector(`[data-expose="${icon}"]`), origin), name: columnX(row.querySelector(`[data-expose="${name}"]`), origin) });
  return {
    groups: [...el.querySelectorAll(".picker__group")].map((g) => of(g, "core.picker.group-icon", "core.picker.group-name")),
    items: [...el.querySelectorAll(".picker__item")].map((b) => of(b, "core.picker.item-icon", "core.picker.item-name")),
  };
}

/** The state of a drawn group title. Titles are in drawing order, and depth is the indentation level. */
export function pickerGroups(el) {
  return [...el.querySelectorAll(".picker__group")].map((g) => ({
    id: g.querySelector('[data-expose="core.picker.group-name"]').dataset.key,
    name: g.querySelector('[data-expose="core.picker.group-name"]').textContent,
    depth: Number(g.style.getPropertyValue("--depth")),
  }));
}

/**
 * The receiver of the answers of a native picker. A key of an item picks that item by its index. The dismiss answer, which the
 * native view sends for Escape, runs core.modal.dismiss. Any other key is refused, because no control of the picker sends it.
 *
 *   keys  the item keys in choosing order, as fillPicker returns them.
 *   run   runs a declared command by name and parameters.
 */
export function pickerAnswer(keys, run) {
  return (key) => {
    if (key === MODAL_DISMISS) return run(MODAL_DISMISS);
    const index = keys.indexOf(key);
    if (index < 0) throw new Error(`picker answer ${key} is not an item of the menu`);
    return run("core.picker.pick", { index });
  };
}
