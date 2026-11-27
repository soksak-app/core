// The components of the notice view (F1290-13): each one builds or fills one object of the center, the toasts or the bell. notice-view.js
// composes them and sets their state, so the view creates no element of its own.
import { bind } from "./commands.js";
import { icon } from "./icons.js";

/** An element of the tag with its class and its text. */
export const el = (document, tag, className, text) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
};

/** The status line of a card notice: its element with the kind and the notice id; its parts are appended by the view (docs/spec/notifications.md#card-status-line). */
export function noticeLine(document, notice) {
  const line = document.createElement("div");
  line.className = "notice-line";
  line.dataset.notice = notice.id;
  line.dataset.kind = notice.kind;
  line.dataset.expose = "core.card.notice";
  line.setAttribute("role", notice.kind === "error" ? "alert" : "status");
  return line;
}

/** The dot of a card status line, which marks its kind. */
export function noticeDot(document) {
  const dot = document.createElement("span");
  dot.className = "notice-line__dot";
  return dot;
}

/** The tab name of a card status line, shown when the notice comes from a tab that is not the active tab of its card. */
export function noticeTab(document, name) {
  const tab = document.createElement("span");
  tab.className = "notice-line__tab";
  tab.textContent = name;
  return tab;
}

/** The title of a card status line. */
export function noticeTitle(document, title) {
  const node = document.createElement("span");
  node.className = "notice-line__title";
  node.textContent = title;
  return node;
}

/** The text of a card status line. */
export function noticeText(document, text) {
  const node = document.createElement("span");
  node.className = "notice-line__text";
  node.textContent = text;
  return node;
}

/** The middot between the parts of a card status line, which assistive technology skips. */
export function noticeSeparator(document) {
  const separator = document.createElement("span");
  separator.className = "notice-line__sep";
  separator.textContent = " · ";
  separator.setAttribute("aria-hidden", "true");
  return separator;
}

/** The holder of the toasts under the bell, which the view hides when no toast is shown (docs/spec/notifications.md#toasts). */
export function noticeToasts(document) {
  const node = document.createElement("div");
  node.className = "toasts";
  return node;
}

/** One toast: its body, its close control and its bar of remaining time (docs/spec/notifications.md#toasts). */
export function noticeToast(document) {
  const node = document.createElement("div");
  node.className = "toast";
  return node;
}

/** The body of a toast: its head, its text and its actions. */
export function noticeToastBody(document) {
  const node = document.createElement("div");
  node.className = "toast__body";
  return node;
}

/** The head of a toast: its kind mark and its title. */
export function noticeToastHead(document) {
  const node = document.createElement("div");
  node.className = "toast__head";
  return node;
}

/** The kind mark of a toast, which carries the icon of its kind. */
export function noticeToastMark(document) {
  const node = document.createElement("span");
  node.className = "toast__mark";
  return node;
}

/** The title of a toast. */
export function noticeToastTitle(document) {
  const node = document.createElement("span");
  node.className = "toast__title";
  return node;
}

/** The text of a toast, hidden when the notice has none. */
export function noticeToastText(document) {
  const node = document.createElement("div");
  node.className = "toast__text";
  return node;
}

/** The actions of a toast. */
export function noticeToastActions(document) {
  const node = document.createElement("div");
  node.className = "toast__actions";
  return node;
}

/** The bar of a toast, which shows the remaining time of its notice. */
export function noticeToastBar(document) {
  const node = document.createElement("div");
  node.className = "toast__bar";
  return node;
}

/** The column of the other toasts under the line form while its list is open. */
export function noticeToastList(document) {
  const node = document.createElement("div");
  node.className = "toast__list";
  return node;
}

/** A button of the notice view that runs its declared command with its parameters, and is named by the element name (docs/spec/exposure.md). */
export function noticeButton(document, className, label, name, command, params) {
  const node = document.createElement("button");
  node.type = "button";
  if (className) node.className = className;
  if (label !== undefined) node.textContent = label;
  node.dataset.expose = name;
  bind(node, command, params);
  return node;
}

/** Fills a node with the icon of a name. */
export function setIcon(node, name) {
  node.innerHTML = icon(name);
}

/** Fills the bell with its icon and the count of unread notices, which stays hidden until the count is set. */
export function bellFace(button) {
  button.innerHTML = `${icon("bell")}<span class="notice-bell__count" hidden></span>`;
}
