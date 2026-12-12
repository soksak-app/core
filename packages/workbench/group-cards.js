// The drawing of the group cards of a space (docs/spec/groups.md#drawing): each group card is one container, its frame of the card
// border and radius on its drawn rectangle filled with the color of its level, and its header, the band of head-h at the top of the frame, with
// the name of the group and the head buttons of the group in the style of the head of a content card.
import { framePair, iconOf } from "./card-tools.js";
import { bind, mark } from "./commands.js";
import {
  cardHeadButtonElement, cardToolRowElement, groupCardElement, groupHeadApply, groupHeadElement, groupHeadHeight, groupNameDraw, groupNameElement,
} from "./components-card.js";
import { drawGroupFocus, groupChoices, markOwnedGroup, placeGroupCard } from "./components-cards.js";
import { CHROME } from "./chrome-metrics.js";
import { currentGroupLook } from "./settings.js";
import declaration from "./workbench.json" with { type: "json" };

/** The names of the card tools, declared in workbench.json for both workbenches (docs/spec/example-model.md#card-tools). */
const names = declaration.cardTools;

/** Whether the event e is a left press on no button, tool menu or field of the group card. */
const pressOutsideControls = (e) => e.button === 0 && !e.target.closest("button, input, .chrome__acts, .chrome__more");

/**
 * Creates the element of the group card id: the frame with its header, the name, the button row and the tool menu button ⋯, which the
 * header shows in place of its folded buttons (docs/spec/groups.md#headers).
 */
function createGroupCard(id) {
  // The frame is groupCard of the spec, which the plane places and marks.
  const el = groupCardElement(document);
  el.dataset.expose = "core.group";
  el.dataset.groupCard = id;
  // A left press on the frame, the header or the name of a group card outside its buttons, its tool menu and its rename field clears the
  // focus: a group card takes no ring, and the press lands on no content card (docs/spec/groups.md#focus).
  bind(el, "core.card.focus", { card: null }, { event: "pointerdown", when: pressOutsideControls });
  // The header, groupHead of the spec, whose height and colors its group sets (docs/spec/groups.md#drawing).
  const head = groupHeadElement(document);
  head.dataset.expose = "core.group.header";
  // The name, groupName of the spec, fills the header outside its controls: a press clears the focus, a double press renames the group
  // card and a drag moves it, which the plane takes (docs/spec/groups.md#moving-and-dropping).
  const name = groupNameElement(document, { name: "core.group.name", text: "" });
  mark(name, "core.card.focus", { card: null });
  const acts = cardToolRowElement(document);
  const more = cardHeadButtonElement(document, { name: "core.card.tools", label: "카드 도구", icon: "card-more" });
  more.classList.add("chrome__more");
  bind(more, "core.card.tools", { card: id });
  head.append(name, acts, more);
  el.append(head);
  return el;
}

/** The refusal of a change of the layout of the card id while the card shown is fullscreen (docs/spec/example-model.md#card-fullscreen). */
export const layoutHeld = (id, shown) => `card ${id}: the layout does not change while card ${shown} is fullscreen; restore the arrangement first`;

/**
 * What core.group.menu opens for the group card id while the card fullscreen is fullscreen, null while none is, and whose owner tab is
 * owner, null for a group of the person (docs/spec/groups.md#headers, docs/spec/groups.md#owned-groups,
 * docs/spec/cases/group-close-menu.json): {items} with the key, the name and whether it draws an icon of each item of the close menu, or
 * {refused} with the refusal of the layout tools while a card is fullscreen, which opens no menu. An owned group lists only the close-group item,
 * which closes its owner tab, because the owner arranges its group.
 */
export function groupCloseMenu(id, fullscreen, owner = null) {
  if (fullscreen !== null) return { refused: layoutHeld(id, fullscreen) };
  if (owner !== null) return { items: [{ key: "close", name: names["group-close"], icon: false }] };
  return { items: [{ key: "close", name: names["group-close"], icon: false }, { key: "dissolve", name: names["group-dissolve"], icon: false }] };
}

/**
 * The head buttons of the group card id in the order of docs/spec/groups.md#headers: the two splits, the two group splits, enabled while
 * their group succeeds, the leader button in a level of two or more members, fullscreen and close; a group header holds no add button.
 * Each is {do, expose, command, params, title, icon, enabled, pressed}. A fullscreen card holds the layout, so every button that changes it waits.
 */
export function groupHeadTools(tree, id, { fullscreen }) {
  const held = fullscreen !== null;
  const changes = (tool, can) => ({ ...tool, enabled: !held && can, title: held ? names["layout-held"] : tool.title, pressed: false });
  const tools = [
    changes({ do: "x", expose: "core.group.split-x", command: "core.card.menu", params: { card: id, menu: "split-x" }, title: names["split-x"],
      icon: "card-split-x" }, tree.canSplit(id, "right")),
    changes({ do: "y", expose: "core.group.split-y", command: "core.card.menu", params: { card: id, menu: "split-y" }, title: names["split-y"],
      icon: "card-split-y" }, tree.canSplit(id, "bottom")),
    changes({ do: "gx", expose: "core.group.group-x", command: "core.card.menu", params: { card: id, menu: "group-x" }, title: names["group-x"],
      icon: "card-split-x" }, tree.canGroup(id, "right")),
    changes({ do: "gy", expose: "core.group.group-y", command: "core.card.menu", params: { card: id, menu: "group-y" }, title: names["group-y"],
      icon: "card-split-y" }, tree.canGroup(id, "bottom")),
  ];
  const parent = tree.parentOf(id);
  if (tree.leadCount(parent) >= 2) {
    tools.push({ ...changes({ do: "leader", expose: "core.card.leader", command: "core.group.leader", params: { card: id }, title: names.leader,
      icon: "card-leader" }, true), pressed: tree.leaderOf(parent) === id });
  }
  // The fullscreen button stays enabled while its group card is fullscreen, so a second press restores the arrangement.
  const whole = fullscreen === id;
  tools.push({ do: "fullscreen", expose: "core.group.fullscreen", command: "core.card.fullscreen", params: { card: id },
    title: whole ? names.restore : names.fullscreen, icon: whole ? "card-restore" : "card-expand", enabled: true, pressed: whole });
  tools.push(changes({ do: "group-menu", expose: "core.group.close", command: "core.group.menu", params: { group: id }, title: names["group-menu"],
    icon: "card-close" }, true));
  return tools;
}

/** Draws the buttons of a group header, replacing the row only when the set of buttons changed, so a press keeps its node. */
function drawTools(acts, tools) {
  const key = tools.map((tool) => tool.do).join(",");
  if (acts.dataset.tools !== key) {
    acts.dataset.tools = key;
    acts.replaceChildren(...tools.map((tool) => {
      const button = cardHeadButtonElement(document, { name: tool.expose, label: tool.title, icon: tool.icon });
      button.dataset.do = tool.do;
      button.dataset.icon = tool.icon;
      bind(button, tool.command, tool.params);
      return button;
    }));
    framePair(acts);
  }
  const buttons = acts.querySelectorAll(".chrome__act");
  tools.forEach((tool, k) => {
    const button = buttons[k];
    if (button.disabled !== !tool.enabled) button.disabled = !tool.enabled;
    if (button.title !== tool.title) {
      button.title = tool.title;
      button.setAttribute("aria-label", tool.title);
    }
    const pressed = tool.do === "fullscreen" || tool.do === "leader" ? String(tool.pressed) : null;
    if (pressed !== null && button.getAttribute("aria-pressed") !== pressed) button.setAttribute("aria-pressed", pressed);
    // A tool whose icon changed takes the icon of a head button of that icon, as the fullscreen toggle turns into the restore tool.
    if (button.dataset.icon !== tool.icon) {
      button.dataset.icon = tool.icon;
      button.querySelector(":scope > svg").replaceWith(iconOf(tool.icon));
    }
  });
}

/**
 * Draws the choices of the header of the group card id from the members of its owner owned before the head buttons, replacing them only
 * when the choices or the choice changed, or removes them from a header whose group offers none (docs/spec/groups.md#owned-groups).
 */
function drawChoices(header, id, owned) {
  const box = header.querySelector(":scope > .group__choices");
  // default: a group of the person and an owned group without choices offer none.
  const offered = owned?.choices === undefined ? null : JSON.stringify([owned.choices, owned.choice]);
  if (box?.dataset.offered === offered) return;
  box?.remove();
  if (offered === null) return;
  const drawn = groupChoices(id, owned.choices, owned.choice);
  drawn.dataset.offered = offered;
  header.querySelector(":scope > .chrome__acts").before(drawn);
}

/** Shows the rename field in the place of the name of a group header while editing, and the name again after it. */
function drawRename(header, name, editing, renameField) {
  const field = header.querySelector(":scope > [data-expose=\"core.rename.input\"]");
  if (editing && !field) {
    const input = renameField({ grow: true });
    name.hidden = true;
    name.after(input);
  } else if (!editing && field) {
    field.remove();
    name.hidden = false;
  }
}

/** The share of the focus color in the frame of a group card d levels above the focused card, group-focus-fade to the power d. */
const FOCUS_FADE = Number(CHROME["group-focus-fade"]);

/**
 * Marks the frame of a group card that holds the focused card: data-focus is the number of levels d up to it, and --group-focus the
 * share of the focus color that the stylesheet mixes into its frame (docs/spec/groups.md#focus); a frame outside the focus has neither.
 */
function markHeldFocus(el, d) {
  if (d === null) {
    if (el.dataset.focus !== undefined) delete el.dataset.focus;
    drawGroupFocus(el, null);
    return;
  }
  const share = `${100 * FOCUS_FADE ** d}%`;
  if (el.dataset.focus !== String(d)) el.dataset.focus = String(d);
  drawGroupFocus(el, share);
}

/**
 * Draws the group cards of the tree on the plane element planeEl (docs/spec/groups.md#drawing): rects is the drawn rectangle of each
 * shown group card by id, which a fullscreen group card gives the group cards inside it, head the height of a header and focused the
 * focused content card, whose group cards mark their frames. A group card that rects does not hold is hidden; the element of a group
 * card that the tree no longer holds is removed. Each group card stands in the document right before the first box inside it, so the
 * document holds the plane in workbench order, as the layout library holds the cards, and the frame stands below its cards.
 * renaming is the rename in progress of core.rename: the header of the group card that it names shows the field that renameField
 * creates in the place of its name (docs/spec/groups.md#headers).
 */
export function drawGroupCards(planeEl, tree, rects, { head, fullscreen, focused, renaming, renameField }) {
  const live = new Set();
  const order = tree.order();
  const elementOf = (id, node) => planeEl.querySelector(node ? `:scope > .group[data-group-card="${CSS.escape(id)}"]` : `:scope > [data-card-id="${CSS.escape(id)}"]`);
  // From the last entry to the first, so the box after each group card already stands at its place.
  for (let index = order.length - 1; index >= 0; index--) {
    const { id, node } = order[index];
    if (!node) continue;
    let el = elementOf(id, node);
    if (!el) el = createGroupCard(id);
    const next = elementOf(order[index + 1].id, order[index + 1].node);
    if (el.nextElementSibling !== next) planeEl.insertBefore(el, next);
  }
  for (const { id, node } of order) {
    if (!node) continue;
    live.add(id);
    const el = elementOf(id, node);
    const rect = rects.get(id);
    el.hidden = rect === undefined;
    if (!rect) continue;
    // An owned group draws its frame in rail (docs/spec/groups.md#drawing). No group of this tree records an owner yet: the owner record
    // of the owned groups (F1973) gives owned from the box of the group.
    const owned = false;
    const look = currentGroupLook(tree.level(id) + 1, owned);
    placeGroupCard(el, rect, look.body);
    markOwnedGroup(el, owned);
    markHeldFocus(el, tree.focusDistance(id, focused));
    const header = el.querySelector(".group__head");
    // The height and the colors of groupHead are its parameters, which its group gives (docs/spec/groups.md#headers).
    groupHeadHeight(header, head);
    groupHeadApply(header, { head: look.head, line: look.line });
    const name = header.querySelector(".group__name");
    groupNameDraw(name, { text: node.name });
    drawRename(header, name, renaming?.kind === "group" && renaming.id === id, renameField);
    drawTools(header.querySelector(".chrome__acts"), groupHeadTools(tree, id, { fullscreen }));
    drawChoices(header, id, node.owned);
  }
  for (const el of planeEl.querySelectorAll(":scope > .group")) if (!live.has(el.dataset.groupCard)) el.remove();
}
