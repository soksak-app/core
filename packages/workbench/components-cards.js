// The component set of the web workbench (F1290). Each visible object that a drawing module shows is an instance of a component of
// this module, which creates the element and the attributes of the object. A drawing module composes these components and creates no
// element itself, so one component of an object serves every screen that shows it.
import { bind, mark } from "./commands.js";
import { cardHeadButtonElement, cardToolRowElement, drawGroupFocus, groupCardFrame, groupHeadElement, groupNameElement, placeGroupCard } from "./components-card.js";

export { drawGroupFocus, placeGroupCard };
import { formSegmented } from "./components-form.js";
import { showError } from "./shown-errors.js";

/** Whether the event e is a left press on no button, tool menu or field of the group card. */
const pressOutsideControls = (e) => e.button === 0 && !e.target.closest("button, input, .chrome__acts, .chrome__more");

/**
 * Creates the element of the group card id: the frame with its header, the name, the button row and the tool menu button ⋯, which the
 * header shows in place of its folded buttons (docs/spec/groups.md#headers).
 */
export function groupCardElement(id) {
  // The frame is groupCard of the spec, which the plane places and marks.
  const el = groupCardFrame(document.createElement("section"));
  el.dataset.expose = "core.group";
  el.dataset.groupCard = id;
  // A left press on the frame, the header or the name of a group card outside its buttons, its tool menu and its rename field clears the
  // focus: a group card takes no ring, and the press lands on no content card (docs/spec/groups.md#focus).
  bind(el, "core.card.focus", { card: null }, { event: "pointerdown", when: pressOutsideControls });
  // The header, groupHead of the spec, whose height and colors its group sets (docs/spec/groups.md#drawing).
  const head = groupHeadElement(document.createElement("header"));
  head.dataset.expose = "core.group.header";
  // The name, groupName of the spec, fills the header outside its controls: a press clears the focus, a double press renames the group
  // card and a drag moves it, which the plane takes (docs/spec/groups.md#moving-and-dropping).
  const name = groupNameElement(document, { name: "core.group.name", text: "" });
  mark(name, "core.card.focus", { card: null });
  const acts = cardToolRowElement(document.createElement("span"));
  const more = cardHeadButtonElement(document, { name: "core.card.tools", label: "카드 도구", icon: "card-more" });
  more.classList.add("chrome__more");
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

/**
 * Marks an owned group card, whose frame the stylesheet draws in rail, the color frame of groupLook, which the mark of the focus does not
 * color and which colors the line around it at the seam (docs/spec/groups.md#drawing).
 */
export function markOwnedGroup(el, owned) {
  if (owned && el.dataset.owned !== "true") el.dataset.owned = "true";
  if (!owned && el.dataset.owned !== undefined) delete el.dataset.owned;
}

/** Sets the label markup of a native surface element. */
export function setSurfaceLabel(el, label) {
  el.innerHTML = label;
}

/** Empties a slot of the native surfaces. */
export function emptySlot(slot) {
  slot.innerHTML = "";
}

