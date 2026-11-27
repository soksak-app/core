// The components of the notice view (F1290-13): each one builds or fills one object of the center, the toasts or the bell. notice-view.js
// composes them and sets their state, so the view creates no element of its own.
import { icon } from "./icons.js";

/** An element of the tag with its class and its text. */
export const el = (document, tag, className, text) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
};

/** Fills a node with the icon of a name. */
export function setIcon(node, name) {
  node.innerHTML = icon(name);
}

/** Fills the bell with its icon and the count of unread notices, which stays hidden until the count is set. */
export function bellFace(button) {
  button.innerHTML = `${icon("bell")}<span class="notice-bell__count" hidden></span>`;
}
