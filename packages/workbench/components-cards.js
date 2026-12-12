// The component set of the web workbench (F1290). Each visible object that a drawing module shows is an instance of a component of
// this module, which creates the element and the attributes of the object. A drawing module composes these components and creates no
// element itself, so one component of an object serves every screen that shows it.
import { bind } from "./commands.js";
import { drawGroupFocus, placeGroupCard } from "./components-card.js";

export { drawGroupFocus, placeGroupCard };
import { formSegmented } from "./components-form.js";
import { showError } from "./shown-errors.js";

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

