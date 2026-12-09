// Manages the display and the command bindings of the card header tools.
import { bind } from "./commands.js";
import { cardToolbarElement } from "./components-bars.js";
import { cardHeadButtonElement, cardToolPairElement } from "./components-card.js";
import declaration from "./workbench.json" with { type: "json" };

/** The names of the card tools and the reasons of their refusals, declared in workbench.json for both workbenches (docs/spec/example-model.md#card-tools). */
const names = declaration.cardTools;

export const CARD_TOOL_MENUS = { add: "add", x: "split-x", y: "split-y", gx: "group-x", gy: "group-y" };
const definitions = [
  ["add", names.add, "core.card.add", "card-add"],
  ["x", names["split-x"], "core.card.split-x", "card-split-x"],
  ["y", names["split-y"], "core.card.split-y", "card-split-y"],
  ["gx", names["group-x"], "core.card.group-x", "card-split-x"],
  ["gy", names["group-y"], "core.card.group-y", "card-split-y"],
  ["leader", names.leader, "core.card.leader", "card-leader"],
  ["fullscreen", names.fullscreen, "core.card.fullscreen", "card-expand"],
  ["close", names.close, "core.card.close", "card-close"],
];

/**
 * What the body of a card shows (docs/spec/example-model.md#empty-card, docs/spec/cases/empty-card.json): null for a card that holds a tab,
 * and otherwise the empty state, with its line, the label of its button, whether the button is enabled and its tooltip. The button runs the
 * add menu of the head tool, so it takes the name of that tool and, in a fullscreen card, its state and its reason as its tooltip; an
 * enabled button has no tooltip, because its label names the action.
 */
export function emptyCardBody({ tabs, fullscreen }) {
  if (tabs > 0) return null;
  return { line: names.empty, action: names.add, enabled: !fullscreen, title: fullscreen ? names["layout-held"] : null };
}

/** The icon of a head button of the declared icon name, as cardHeadButton draws it. */
export const iconOf = (name) => cardHeadButtonElement(document, { name: "", label: "", icon: name }).querySelector(":scope > svg");

export function createCardTools(card) {
  const toolbar = cardToolbarElement(document);
  for (const [action, title, expose, iconName] of definitions) {
    const button = cardHeadButtonElement(document, { name: expose, label: title, icon: iconName });
    button.dataset.do = action;
    button.dataset.title = title;
    const menu = CARD_TOOL_MENUS[action];
    if (menu) bind(button, "core.card.menu", { card, menu });
    else if (action === "leader") bind(button, "core.group.leader", { card });
    else bind(button, expose, { card });
    toolbar.appendChild(button);
  }
  framePair(toolbar);
  return toolbar;
}

/**
 * Puts the group split buttons of the tool row toolbar into one frame, the rounded frame that encloses the pair with the padding
 * card-group-frame-pad (docs/spec/groups.md#headers).
 */
export function framePair(toolbar) {
  const gx = toolbar.querySelector(":scope > .chrome__act[data-do=gx]");
  const gy = toolbar.querySelector(":scope > .chrome__act[data-do=gy]");
  if (!gx || !gy) return;
  // The frame is cardToolPair of the spec, a group named by the names of its two buttons, as in every host.
  const frame = cardToolPairElement(toolbar.ownerDocument.createElement("span"), { label: `${names["group-x"]}, ${names["group-y"]}` });
  gx.before(frame);
  frame.append(gx, gy);
}

/**
 * The tool table of the card head (docs/spec/example-model.md#card-tools): the key of each tool in the order of the row, its name in
 * cardTools, whether it changes the layout, which layout-held disables, and the member of can that enables it, none for a tool that is
 * enabled while the layout is free.
 */
const TOOL_TABLE = [
  { key: "add", name: "add", layout: true, can: null },
  { key: "x", name: "split-x", layout: true, can: "x" },
  { key: "y", name: "split-y", layout: true, can: "y" },
  { key: "gx", name: "group-x", layout: true, can: "gx" },
  { key: "gy", name: "group-y", layout: true, can: "gy" },
  { key: "leader", name: "leader", layout: true, can: null },
  { key: "fullscreen", name: "fullscreen", layout: false, can: null },
  { key: "close", name: "close", layout: true, can: "close" },
];

/** The tools that an owned group without tools shows on its cards (docs/spec/example-model.md#card-tools). */
const OWNED_DEFAULT = ["fullscreen"];

/**
 * The tool row of a card over its holds (docs/spec/cases/card-tools.json): each shown tool in the order of the row with whether it is
 * enabled and its tooltip. fullscreen is layout-held, owned is null for a card of the person or the owned members {tools?} of the nearest
 * owned group (owned-held), can tells whether each close, split and group split would succeed, leads whether the level of the card holds
 * two or more members. Whether the card leads its level presses the leader tool and does not change the row.
 */
export function cardToolRow({ fullscreen, owned, can, leads }) {
  // default: an owned group that stores no tools shows the fullscreen tool alone, because the owner arranges its group.
  const declared = owned === null ? null : (owned.tools ?? OWNED_DEFAULT);
  return TOOL_TABLE.filter(({ key }) => (key !== "leader" || leads) && (declared === null || declared.includes(key))).map(({ key, name, layout, can: member }) => {
    if (fullscreen && layout) return { key, enabled: false, title: names["layout-held"] };
    if (key === "fullscreen") return { key, enabled: true, title: fullscreen ? names.restore : names.fullscreen };
    const enabled = member === null || can[member];
    return { key, enabled, title: !enabled && key === "close" ? names["close-refused"] : names[name] };
  });
}

/** Whether a tab shows its close button: every tab of a card of the person, and only a closable tab of a card of an owned group. */
export function tabCloseShown({ owned, closable }) {
  // A tab of the person always shows it; an owned card shows it only on a closable tab.
  return owned === false || closable;
}

/**
 * Draws the state of the card tools from the row of cardToolRow over the holds of the card: a tool that the row does not hold is hidden,
 * and the fullscreen and the leader buttons are pressed on a fullscreen card and on the leader (docs/spec/groups.md#headers).
 */
export function updateCardTools(toolbar, { canClose, canSplitX, canSplitY, canGroupX, canGroupY, leads, leader, fullscreen, owned = null }) {
  const row = new Map(cardToolRow({ fullscreen, owned, can: { close: canClose, x: canSplitX, y: canSplitY, gx: canGroupX, gy: canGroupY }, leads, leader })
    .map((tool) => [tool.key, tool]));
  for (const button of toolbar.querySelectorAll(".chrome__act")) {
    const action = button.dataset.do;
    // A button that is no tool of the table, such as a sidebar toggle, keeps its own state.
    if (!TOOL_TABLE.some(({ key }) => key === action)) continue;
    const tool = row.get(action);
    const hidden = tool === undefined;
    if (button.hidden !== hidden) button.hidden = hidden;
    if (hidden) continue;
    if (button.disabled !== !tool.enabled) button.disabled = !tool.enabled;
    if (action === "fullscreen") {
      const pressed = String(fullscreen);
      if (button.getAttribute("aria-pressed") !== pressed) {
        // The toggle shows the restore icon on a fullscreen card: the icon of a head button of that icon takes the place of its icon.
        button.querySelector(":scope > svg").replaceWith(iconOf(fullscreen ? "card-restore" : "card-expand"));
        button.setAttribute("aria-pressed", pressed);
      }
    }
    if (action === "leader") {
      const pressed = String(leader);
      if (button.getAttribute("aria-pressed") !== pressed) button.setAttribute("aria-pressed", pressed);
    }
    if (button.title !== tool.title) button.title = tool.title;
    if (button.getAttribute("aria-label") !== tool.title) button.setAttribute("aria-label", tool.title);
  }
}
