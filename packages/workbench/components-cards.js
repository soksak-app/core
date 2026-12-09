// The component set of the web workbench (F1290). Each visible object that a drawing module shows is an instance of a component of
// this module, which creates the element and the attributes of the object. A drawing module composes these components and creates no
// element itself, so one component of an object serves every screen that shows it.
import { bind, mark } from "./commands.js";
import { cardToolRowElement, groupNameElement } from "./components-card.js";
import { formSegmented } from "./components-form.js";
import { iconMarkup } from "./icons.js";
import { showError } from "./shown-errors.js";

/** Whether the event e is a left press on no button, tool menu or field of the group card. */
const pressOutsideControls = (e) => e.button === 0 && !e.target.closest("button, input, .chrome__acts, .chrome__more");

/**
 * Creates the element of the group card id: the frame with its header, the name, the button row and the tool menu button ⋯, which the
 * header shows in place of its folded buttons (docs/spec/groups.md#headers).
 */
export function groupCardElement(id) {
  const el = document.createElement("section");
  el.className = "group";
  el.dataset.expose = "core.group";
  el.dataset.groupCard = id;
  // A left press on the frame, the header or the name of a group card outside its buttons, its tool menu and its rename field clears the
  // focus: a group card takes no ring, and the press lands on no content card (docs/spec/groups.md#focus).
  bind(el, "core.card.focus", { card: null }, { event: "pointerdown", when: pressOutsideControls });
  const head = document.createElement("header");
  head.className = "group__head";
  head.dataset.expose = "core.group.header";
  // The name, groupName of the spec, fills the header outside its controls: a press clears the focus, a double press renames the group
  // card and a drag moves it, which the plane takes (docs/spec/groups.md#moving-and-dropping).
  const name = groupNameElement(document, { name: "core.group.name", text: "" });
  mark(name, "core.card.focus", { card: null });
  const acts = cardToolRowElement(document.createElement("span"));
  const more = document.createElement("button");
  more.type = "button";
  more.className = "chrome__more";
  more.dataset.expose = "core.card.tools";
  more.title = "카드 도구";
  more.setAttribute("aria-label", more.title);
  more.innerHTML = iconMarkup("card-more");
  bind(more, "core.card.tools", { card: id });
  head.append(name, acts, more);
  el.append(head);
  return el;
}

/**
 * Creates the choices of the header of the group card id, which a plugin owns: the Segmented of the view component kit of the accessible
 * name of the group-layout label, the element core.group.choices, with one segment core.group.choice per name of choices, the segment of choice pressed, whose
 * press runs core.group.choice (docs/spec/groups.md#owned-groups).
 */
export function groupChoices(id, choices, choice) {
  const { box, segments } = formSegmented(document, {
    options: choices.map((name) => ({ value: name, text: name })), now: choice, label: "배치",
    report: (text) => showError(document, "workbench", text),
  });
  box.dataset.expose = "core.group.choices";
  box.classList.add("group__choices");
  for (const { value, el } of segments) {
    el.dataset.expose = "core.group.choice";
    bind(el, "core.group.choice", { group: id, choice: value });
  }
  return box;
}

/** Places the element of a group card on its drawn rectangle rect, with the body color of its look (docs/spec/groups.md#drawing). */
export function placeGroupCard(el, rect, background) {
  Object.assign(el.style, { left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.w}px`, height: `${rect.h}px`, background });
}

/** Draws the header of a group card: its height, its background and the line under it (docs/spec/groups.md#headers). */
export function drawGroupHead(header, { height, background, line }) {
  header.style.height = `${height}px`;
  header.style.backgroundColor = background;
  header.style.borderBottomColor = line;
}

/**
 * Marks an owned group card, whose frame the stylesheet draws in rail, the color frame of groupLook, which the mark of the focus does not
 * color and which colors the line around it at the seam (docs/spec/groups.md#drawing).
 */
export function markOwnedGroup(el, owned) {
  if (owned && el.dataset.owned !== "true") el.dataset.owned = "true";
  if (!owned && el.dataset.owned !== undefined) delete el.dataset.owned;
}

/** Sets the share of the focus fade of a group card, or removes it for null (docs/spec/groups.md#focus). */
export function drawGroupFocus(el, share) {
  if (share === null) {
    if (el.style.getPropertyValue("--group-focus") !== "") el.style.removeProperty("--group-focus");
    return;
  }
  if (el.style.getPropertyValue("--group-focus") !== share) el.style.setProperty("--group-focus", share);
}

/** Creates the button of one head tool of a group header, bound to the command of the tool. */
export function groupToolButton(tool) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "chrome__act";
  button.dataset.do = tool.do;
  button.dataset.expose = tool.expose;
  bind(button, tool.command, tool.params);
  return button;
}

/** Sets the icon of a head tool button of a group header to the declared icon named name. */
export function setToolIcon(button, name) {
  button.innerHTML = iconMarkup(name);
}

/** Creates the element of the native surface id, placed in the plane by its drawing module. */
export function nativeSurfaceElement(id) {
  const el = document.createElement("div");
  el.className = "surface";
  el.style.position = "absolute";
  el.style.overflow = "hidden";
  el.dataset.nativeSurfaceId = id;
  return el;
}

/** Sets the label markup of a native surface element. */
export function setSurfaceLabel(el, label) {
  el.innerHTML = label;
}

/** Empties a slot of the native surfaces. */
export function emptySlot(slot) {
  slot.innerHTML = "";
}

/** Creates the stand-in of a native surface that shows the markup html it last showed. */
export function standInElement(html) {
  const el = document.createElement("div");
  el.className = "standin";
  el.innerHTML = html;
  return el;
}
