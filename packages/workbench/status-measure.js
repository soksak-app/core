// The measure of the work status bar (docs/spec/plugins.md#layers, Status bar overflow drawing): each layer button in its forms, the fold
// button and the other items of the bar are measured as the bar lays them out, with the generated components in the bar itself, so the
// fonts, the paddings and the gaps are those of the generated rules. mygo and gpuikit measure in their own fonts alike.

import { statusButtonElement, statusFoldElement, statusLayerIconElement, statusTextElement, statusWaitingElement } from "./components-bars.js";
import { activityIconElement } from "./components-shell.js";
import { designIcon } from "./icons.js";

/**
 * The width that element takes in the bar root, its box and its margins, laid out as an item of the bar and removed again in the same
 * task, before the page paints, so it never shows; the generated rules give it every font, padding and margin, and the measure writes no
 * style of its own.
 */
function laidOut(root, element) {
  root.append(element);
  const style = getComputedStyle(element);
  // default: a margin that the rules do not set is 0, which getComputedStyle may give as an empty value.
  const width = element.getBoundingClientRect().width + (Number.parseFloat(style.marginLeft) || 0) + (Number.parseFloat(style.marginRight) || 0);
  element.remove();
  return width;
}

/**
 * The measure of the bar root for drawnLayers: layer(entry, form) the width that the layer button of entry takes in form, with the icon
 * of its activity and the bar gap before it while it has an activity; fold(count) the width of the running fold of count buttons; gap
 * the bar gap.
 */
export function statusMeasure(root) {
  const doc = root.ownerDocument;
  // default: a bar of no gap rule computes its column gap as normal, which is 0 in a flex row.
  const gap = Number.parseFloat(getComputedStyle(root).columnGap) || 0;
  // The icon of an activity stands before its layer button as its own item of the bar, with the bar gap after it.
  const mark = laidOut(root, activityIconElement(doc, { name: "core.activity.layer", activity: "running", label: "", iconOf: designIcon }));
  return {
    gap,
    layer: (entry, form) => {
      // default: a layer of no title is named by its plugin, and a plugin of no icon draws the empty icon, as the bar draws them.
      const button = statusLayerIconElement(doc, { name: "core.statusbar.layer", label: entry.title || entry.plugin, icon: entry.icon ?? "", activity: entry.activity || "idle", form });
      return laidOut(root, button) + (entry.activity ? mark + gap : 0);
    },
    fold: (count) => laidOut(root, statusFoldElement(doc, { name: "core.statusbar.fold", label: `진행 +${count}` })),
  };
}

/**
 * The room that the items of the bar root other than its layer, fold and waiting buttons leave for those buttons, for values, the values
 * of the bar as it draws them next: the width of the bar less its padding, the widths of the other shown items, the waiting buttons of
 * rooms and the bar gap after each of them. The items are the generated parts of the bar, laid out in it.
 */
export function statusRoom(root, measure, values, rooms) {
  const doc = root.ownerDocument;
  const style = getComputedStyle(root);
  const text = (content) => laidOut(root, statusTextElement(doc, { text: content }));
  const items = [
    laidOut(root, statusButtonElement(doc, { name: "core.statusbar.home", label: "홈" })),
    ...(values.project ? [text(values.project)] : []),
    text(`카드 ${values.cards}`),
    text(`${values.theme} · ${values.mode}`),
    0,
    ...(values.settingsKey ? [text(`${values.settingsKey} 설정`)] : []),
    ...rooms.map((room) => laidOut(root, statusWaitingElement(doc, { name: "core.statusbar.waiting", label: `대기 ${room.count}` }))),
  ];
  // default: a padding that the rules do not set is 0.
  const width = root.getBoundingClientRect().width - (Number.parseFloat(style.paddingLeft) || 0) - (Number.parseFloat(style.paddingRight) || 0);
  return items.reduce((room, item) => room - item - measure.gap, width);
}
