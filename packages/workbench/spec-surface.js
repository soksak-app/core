// The shadow tree of a spec surface on the page (docs/spec/spec-renderer.md). A spec surface is drawn by the workbench document from the
// tree that its plugin declares as data: the shadow tree resolves that spec against the surface state of the plugin UI protocol
// (docs/spec/plugin-ui.md), applies the messages of the service once per frame with the reader of the protocol (ui-protocol.js of
// @soksak/plugin-api), windows every list, keeps the drafts of the text widgets, and gives the dispatcher the resolved nodes that the
// generated factories of the page draw (spec-kinds.js). The mygo workbench holds the same structure in spec_surface.go.

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

/**
 * The text of a value: a text, a number in its JSON form, true or false, and the empty text for null or a missing value; null for an
 * array or an object, which has no text.
 */
export function specWord(value) {
  if (value === null || value === undefined) return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return JSON.stringify(value);
  return null;
}

// The readings of a resolved node for the generated drawers (spec-kinds.js): each reads one prop of the node. A prop that is missing or
// of another shape reads as the default of its factory param, as a param that the caller leaves out.

/** The text prop of n: a text, or the JSON text of a number or a boolean; the empty text otherwise. */
export const specText = (n, prop) => specWord(n.props[prop]) ?? "";

/** The text prop of n, or fallback, the default of its spec param, when the prop is missing or null. */
export const specTextOr = (n, prop, fallback) => specNow(n, prop) ?? fallback;

/** The text prop of n, null when the prop is missing or null. */
export function specNow(n, prop) {
  const value = n.props[prop];
  if (value === undefined || value === null) return null;
  return specWord(value) ?? "";
}

/** The chosen value prop of n, undefined when the prop is missing or null, as a factory reads a now that the caller leaves out. */
export const specChosen = (n, prop) => specNow(n, prop) ?? undefined;

/** The boolean prop of n. */
export const specFlag = (n, prop) => n.props[prop] === true;

/** The depth prop of n, a count of levels; a missing or negative one is 0. */
export function specDepth(n, prop) {
  const depth = n.props[prop];
  return typeof depth === "number" ? Math.max(Math.trunc(depth), 0) : 0;
}

/** The fraction prop of n, null when it is no number. */
export const specFraction = (n, prop) => (typeof n.props[prop] === "number" ? n.props[prop] : null);

/** The options prop of n: each option an object {value, text, icon?, hint?}, or a word that is its value and its text. */
export function specChoices(n, prop) {
  const options = Array.isArray(n.props[prop]) ? n.props[prop] : [];
  return options.map((option) => {
    if (!isObject(option)) {
      const word = specWord(option) ?? "";
      return { value: word, text: word };
    }
    const choice = { value: specWord(option.value) ?? "", text: specWord(option.text) ?? "" };
    if (option.icon !== undefined) choice.icon = specWord(option.icon) ?? "";
    if (option.hint !== undefined) choice.hint = specWord(option.hint) ?? "";
    return choice;
  });
}

/** The element name of n, null when n has none, for a factory whose element name is optional. */
export const specOwn = (n) => (n.expose === "" ? null : n.expose);

/** The element name of the part prop of n: the name of n, a dot and prop; the empty text when n has no name. */
export const specName = (n, prop) => (n.expose === "" ? "" : `${n.expose}.${prop}`);

/** The root element of a row of n, which the factory of the row gives its class. */
export const specRoot = (doc) => doc.createElement("div");

/** root with the elements of the children of its node appended. */
export function specParent(root, children) {
  root.append(...children);
  return root;
}

/**
 * The box of radios {box, segments} for n: each radio carries the element name of the part element and its value as its key, and its
 * press runs the select of n with its value.
 */
export function specRadios(ctx, n, element, { box, segments }) {
  for (const { value, el } of segments) {
    if (n.expose !== "") el.dataset.expose = specName(n, element);
    el.dataset.key = String(value);
    el.addEventListener("click", () => ctx.select(n, value));
  }
  return box;
}

/** The wrap of a select {wrap, box, shown} for n: the box carries the element name of n and the shown value the part element. */
export function specSelectBox(n, element, { wrap, box, shown }) {
  if (n.expose !== "") {
    box.dataset.expose = n.expose;
    shown.dataset.expose = specName(n, element);
  }
  return wrap;
}

/** The marks of an option of a select of n: the element name of the part element and its value as its key. */
export const specOption = (n, element) => (item, value) => {
  if (n.expose !== "") item.dataset.expose = specName(n, element);
  item.dataset.key = String(value);
};
