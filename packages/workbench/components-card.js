// The components of a card of the plane (docs/spec/example-model.md#card). Each object of a card is drawn here once, and plane.js composes
// these components. A component carries its element name and runs its declared command through the shared binder (commands.js).

import { mark } from "./commands.js";

/** Creates an element with a class and a text. */
function element(tag, className = "", text = null) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** An icon of a card head button: an svg of the 16 point grid with the body of a declared icon. */
function headIcon(body) {
  return `<svg viewBox="0 0 16 16" aria-hidden="true">${body}</svg>`;
}

/** The article of a card: a window sidebar card (place) or a content card, with the parts of its kind. */
export function cardArticle(place) {
  const el = element("article", "card");
  el.dataset.expose = "core.card";
  if (place) el.append(sidebarHead(), cardSet(), sidebarStatus());
  else el.append(cardHead(), cardSlot(), cardStatus());
  return el;
}

/** The head of a window sidebar card. */
export function sidebarHead() {
  const head = element("header", "chrome sidebar-head");
  head.dataset.expose = "core.sidebar.head";
  return head;
}

/** The section of a card or sidebar: the holder of the set. */
export function cardSet() {
  return element("div", "set");
}

/** The status line of a window sidebar card. */
export function sidebarStatus() {
  const status = element("footer", "sidebar-status");
  status.dataset.expose = "core.sidebar.status";
  return status;
}

/** The head of a content card. */
export function cardHead() {
  const head = element("header", "chrome");
  head.dataset.expose = "core.card.header";
  return head;
}

/** The slot of a content card: the place of the surface of its active tab. */
export function cardSlot() {
  return element("div", "slot");
}

/** The status line of a content card. */
export function cardStatus() {
  const status = element("footer", "status");
  status.dataset.expose = "core.card.status";
  return status;
}

/** The tab-list button of a card head. */
export function chromeHam(body) {
  const ham = element("button", "chrome__ham");
  ham.dataset.expose = "core.card.tab-list";
  ham.type = "button";
  ham.title = "탭 목록";
  ham.innerHTML = headIcon(body);
  return ham;
}

/** The space app button of a card head. */
export function chromeApps(body) {
  const apps = element("button", "chrome__apps");
  apps.dataset.expose = "core.card.space-apps";
  apps.type = "button";
  apps.title = "스페이스 앱";
  apps.setAttribute("aria-label", apps.title);
  apps.innerHTML = headIcon(body);
  return apps;
}

/** The menu button that replaces the tools of a narrow card head. */
export function chromeMore(body) {
  const more = element("button", "chrome__more");
  more.dataset.expose = "core.card.tools";
  more.type = "button";
  more.title = "카드 도구";
  more.setAttribute("aria-label", more.title);
  more.innerHTML = headIcon(body);
  return more;
}

/** The strip of the tabs of a card head. */
export function chromeTabs() {
  return element("div", "chrome__tabs");
}

/** One tab of the strip: its name and its close button. The press selects the tab by its command. */
export function chromeTab({ id, name }) {
  const tab = element("span", "tab");
  tab.dataset.expose = "core.card.tab";
  tab.dataset.tabId = id;
  tab.draggable = false;
  mark(tab, "core.tab.select", { tab: id });
  tab.append(element("span", "tab__name", name), closeTab());
  tab.title = name;
  return tab;
}

/** The close button of a tab. */
function closeTab() {
  const close = element("button", "tab__x", "✕");
  close.title = "닫기";
  close.dataset.expose = "core.card.tab-close";
  return close;
}

/** The text of the status line of a content card, which the card paints by its state. */
export function statusText() {
  return element("span", "status__text");
}

