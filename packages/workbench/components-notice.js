// The components of the notice view (F1290-13): each one builds or fills one object of the center, the toasts or the bell. notice-view.js
// composes them and sets their state, so the view creates no element of its own.
import { bind } from "./commands.js";
import { designIcon, icon } from "./icons.js";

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

/** The middot between the parts of a card status line, which assistive technology skips. */
export function noticeSeparator(document) {
  const separator = document.createElement("span");
  separator.className = "notice-line__sep";
  separator.textContent = " · ";
  separator.setAttribute("aria-hidden", "true");
  return separator;
}

// The stack of the toasts above the status bar: toastStack of docs/spec/components/toast.json (docs/spec/notifications.md#toasts).
// generated:begin toastStack by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the stack of the toasts above the status bar of the window, newest lowest, in the form form: toast-right from the right edge and toast-bottom above the status bar, or in the form line centered toast-line-bottom above it; at most toast-width wide and toast-stack-share of the height of the window high, scrolled when taller; in the form deck each item behind the front one rises by toast-deck-lift at the scale toast-deck-scale until spread spreads them in the document doc. */
export function toastStackElement(doc, { form = "card", spread = false } = {}) {
  return toastStackUpdate(doc.createElement("div"), { form, spread });
}

/** Sets the class of el to the stack toastStack, its form form and its spread spread, and returns el. */
export function toastStackUpdate(el, { form = "card", spread = false } = {}) {
  el.className = "toasts";
  el.dataset.form = form;
  if (spread) el.dataset.spread = "";
  else delete el.dataset.spread;
  return el;
}
// generated:end toastStack

// The box of a toast in the card and the deck forms, the line of the line form, the body of a toast and the row of its actions:
// docs/spec/components/toast.json (docs/spec/notifications.md#toasts).
// generated:begin toastBox by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the div of the box of a toast in the card and the deck forms: its body, its close control and its bar in the document doc and returns it. */
export function toastBoxElement(doc) {
  return toastBoxApply(doc.createElement("div"));
}

/** Sets the class and the attributes of toastBox on root, an element that the caller holds, and returns root. */
export function toastBoxApply(root) {
  root.className = "toast";
  return root;
}
// generated:end toastBox

// generated:begin toastLine by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the div of the line of a toast in the line form, in inverted colors: its head, its first action, its close control and its bar in the document doc and returns it. */
export function toastLineElement(doc) {
  return toastLineApply(doc.createElement("div"));
}

/** Sets the class and the attributes of toastLine on root, an element that the caller holds, and returns root. */
export function toastLineApply(root) {
  root.className = "toast-line";
  return root;
}
// generated:end toastLine

// generated:begin toastBody by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the div of the body of a toast, which grows: its head, its text and the row of its actions in the document doc and returns it. */
export function toastBodyElement(doc) {
  return toastBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of toastBody on root, an element that the caller holds, and returns root. */
export function toastBodyApply(root) {
  root.className = "toast__body";
  return root;
}
// generated:end toastBody

// generated:begin toastActionRow by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the div of the row of the actions of a toast, below its text in the document doc and returns it. */
export function toastActionRowElement(doc) {
  return toastActionRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of toastActionRow on root, an element that the caller holds, and returns root. */
export function toastActionRowApply(root) {
  root.className = "toast__actions";
  return root;
}
// generated:end toastActionRow

// generated:begin toastHead by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the div of the head of a toast: the mark of its kind and its title, at the first line of the title in the document doc and returns it. */
export function toastHeadElement(doc) {
  return toastHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of toastHead on root, an element that the caller holds, and returns root. */
export function toastHeadApply(root) {
  root.className = "toast__head";
  return root;
}
// generated:end toastHead

// generated:begin toastMark by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the mark of the kind of a toast before its title in the document doc, drawing the declared icon icon in the tone of kind, which turns while turning is set. */
export function toastMarkElement(doc, { icon, kind = null, turning = false } = {}) {
  const el = doc.createElement("span");
  el.className = "toast__mark";
  if (kind !== null) el.dataset.kind = kind;
  if (turning) el.dataset.turning = "";
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end toastMark

// generated:begin toastTitle by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the title of a toast, which wraps in the document doc, showing text. */
export function toastTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "toast__title";
  el.textContent = text;
  return el;
}
// generated:end toastTitle

// generated:begin toastText by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the text of a toast, which wraps in the document doc, showing text. */
export function toastTextElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "toast__text";
  el.textContent = text;
  return el;
}
// generated:end toastText

// generated:begin toastBar by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the bar of the remaining time of a toast that closes by itself, along its bottom edge in the document doc, from the share left of its full width to none in time milliseconds, which stands while held is set, or no bar while left is null or the motion is reduced. */
export function toastBarElement(doc, { left, time, held = false } = {}) {
  const el = doc.createElement("div");
  el.className = "toast__bar";
  if (left === null) el.hidden = true;
  else el.style.setProperty("--countdown-left", String(Math.min(Math.max(left, 0), 1)));
  el.style.animationDuration = `${time}ms`;
  if (held) el.dataset.held = "";
  return el;
}
// generated:end toastBar

/** The notice center, the section of the popover or the drawer form; the view sets its state and its position (docs/spec/notifications.md#notice-center). */
export function noticeCenter(document) {
  const node = document.createElement("section");
  node.className = "notice-center";
  return node;
}

/** The head of the notice center: its title and its icon buttons. */
export function noticeCenterHead(document) {
  const node = document.createElement("header");
  node.className = "notice-center__head";
  return node;
}

// generated:begin noticeHeading by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the title of the head of the notice center in one line in the document doc, showing text, exposed when name is a string. */
export function noticeHeadingElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("strong");
  el.className = "notice-center__heading";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeHeading

/** The row of the filter buttons of the notice center. */
export function noticeCenterFilters(document) {
  const node = document.createElement("div");
  node.className = "notice-center__filters";
  return node;
}

/** The spacer that pushes the quiet switch of the filter row to its end. */
export function noticeCenterSpacer(document) {
  const node = document.createElement("span");
  node.className = "notice-center__spacer";
  return node;
}

// generated:begin noticeQuietLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the label of the quiet switch of the notice center in one line in the document doc, showing text, exposed when name is a string. */
export function noticeQuietLabelElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__quiet-label";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeQuietLabel

/** The column of the groups of entries of the notice center. */
export function noticeCenterGroups(document) {
  const node = document.createElement("div");
  node.className = "notice-center__groups";
  return node;
}

/** One group of entries of the notice center: its label and its entries. */
export function noticeCenterGroup(document) {
  const node = document.createElement("section");
  node.className = "notice-center__group";
  return node;
}

/** The label of a group of the notice center, which holds the group name and its clear button. */
export function noticeCenterLabel(document) {
  const node = document.createElement("div");
  node.className = "notice-center__label";
  return node;
}

// generated:begin noticeGroupName by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the name of a group of the notice center in one line in the document doc, showing text, exposed when name is a string. */
export function noticeGroupNameElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__group-name";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeGroupName

/** The foot of the notice center: its retention text and its clear-all button. */
export function noticeCenterFoot(document) {
  const node = document.createElement("footer");
  node.className = "notice-center__foot";
  return node;
}

// generated:begin noticeFootText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the rule of the lifetime of the entries in the foot of the notice center, which wraps in the document doc, showing text, exposed when name is a string. */
export function noticeFootTextElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__foot-text";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeFootText

/** The empty state of the notice list: its mark and its text. */
export function noticeCenterEmpty(document) {
  const node = document.createElement("div");
  node.className = "notice-center__empty";
  return node;
}

/** The bell mark of the empty state of the notice list. */
export function noticeCenterEmptyMark(document) {
  return document.createElement("span");
}

// generated:begin noticeEmptyText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the text of the empty state of the notice center in one line in the document doc, showing text, exposed when name is a string. */
export function noticeEmptyTextElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__empty-text";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeEmptyText

/** One entry of the notice center; the view sets its kind, id and read state. */
export function noticeCenterEntry(document) {
  const node = document.createElement("div");
  node.className = "notice-center__entry";
  return node;
}

/** The kind mark of an entry of the notice center, which carries the icon of its kind. */
export function noticeCenterMark(document) {
  const node = document.createElement("span");
  node.className = "notice-center__mark";
  return node;
}

/** The body of an entry of the notice center: its title, its text, its progress, its meta line and its actions. */
export function noticeCenterBody(document) {
  const node = document.createElement("div");
  node.className = "notice-center__body";
  return node;
}

// generated:begin noticeEntryTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the title of an entry of the notice center, which wraps in the document doc, showing text, exposed when name is a string. */
export function noticeEntryTitleElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "notice-center__title";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeEntryTitle

// generated:begin noticeEntryText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the text of an entry of the notice center, which wraps in the document doc, showing text, exposed when name is a string. */
export function noticeEntryTextElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "notice-center__text";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeEntryText

// generated:begin noticeProgressBar by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the progress bar of a progress entry in the document doc, filled by the share fraction of 0 to 1, or empty while fraction is null. */
export function noticeProgressBarElement(doc, fraction) {
  const el = doc.createElement("div");
  el.className = "notice-center__progress";
  el.setAttribute("role", "progressbar");
  el.setAttribute("aria-valuemin", "0");
  el.setAttribute("aria-valuemax", "1");
  const share = fraction === null ? 0 : Math.min(Math.max(fraction, 0), 1);
  if (fraction !== null) el.setAttribute("aria-valuenow", String(share));
  const fill = doc.createElement("span");
  fill.className = "notice-center__progress-fill";
  fill.style.width = `${share * 100}%`;
  el.append(fill);
  return el;
}
// generated:end noticeProgressBar


// generated:begin noticeSource by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the source chip of an entry of the notice center: its text in one line of the mono font on its fill in the document doc, showing text, exposed when name is a string. */
export function noticeSourceElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__source";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeSource



// generated:begin noticeTime by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the time of an entry of the notice center in one line of the mono font in the document doc, showing text, exposed when name is a string. */
export function noticeTimeElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("time");
  el.className = "notice-center__time";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeTime

// generated:begin noticeUnreadDot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the unread dot at the left of an unread entry in the document doc, in the tone of kind. */
export function noticeUnreadDotElement(doc, { kind = null } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__dot";
  if (kind !== null) el.dataset.kind = kind;
  return el;
}
// generated:end noticeUnreadDot

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the clear-all control of the foot of the notice center, which runs core.notices.clear-all in one line in the document doc, showing text, exposed as the element name. */
export function noticeClearAllButtonElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__clear-all";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeClearAllButton

// generated:begin noticeCenterFilter by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates one filter choice of the notice center (전체 n, 오류·경고 n, 진행 중 n), a text radio whose chosen one is fg at the strong weight in the document doc, showing text, exposed as the element name. */
export function noticeCenterFilterElement(doc, { name, text, item = "", checked = false } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__filter";
  el.type = "button";
  el.setAttribute("role", "radio");
  el.setAttribute("aria-checked", String(checked));
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = text;
  return el;
}
// generated:end noticeCenterFilter
// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the clear control of a group of the notice center, which runs core.notices.clear with its group in one line in the document doc, showing text, exposed as the element name. */
export function noticeClearButtonElement(doc, { name, text, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__clear";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = text;
  return el;
}
// generated:end noticeClearButton

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the action of the status line of a card, in brackets, which runs its command in one line in the document doc, showing text, exposed as the element name. */
export function noticeCardActionElement(doc, { name, text, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-line__action";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = text;
  return el;
}
// generated:end noticeCardAction

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the text of the status line of a card, in one line at the size of the line that ends in an ellipsis where the line cuts it in the document doc, showing text, exposed when name is a string. */
export function noticeCardTextElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__text";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardText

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

// generated:begin toastAction by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates an action of a toast, whose press runs its command and closes the toast in the document doc, showing text, exposed as the element name. */
export function toastActionElement(doc, { name, text, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "toast__action";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = text;
  return el;
}
// generated:end toastAction

// generated:begin toastClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the close control of a toast, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function toastCloseElement(doc, { name, text, icon = "settings-close", item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "toast__close";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end toastClose

// generated:begin toastLineClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the close control of a toast in the line form, in the inverted foregrounds of the line, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function toastLineCloseElement(doc, { name, text, icon = "settings-close", item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "toast-line__close";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end toastLineClose

// generated:begin toastMore by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the count of the toasts that the stack does not show in the document doc, showing text, in the tone of tone, exposed as the element name. */
export function toastMoreElement(doc, { name, text, tone = null } = {}) {
  const el = doc.createElement("button");
  el.className = "toast__more";
  el.type = "button";
  if (tone !== null) el.dataset.tone = tone;
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end toastMore
// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of meta row of an entry under its text: the source chip (gpuikit also the actions) in the document doc and returns it. */
export function noticeMetaElement(doc) {
  return noticeMetaApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeMeta on root, an element that the caller holds, and returns root. */
export function noticeMetaApply(root) {
  root.className = "notice-center__meta";
  return root;
}
// generated:end noticeMeta
// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of row of the action buttons of an entry in the document doc and returns it. */
export function noticeEntryActionsElement(doc) {
  return noticeEntryActionsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeEntryActions on root, an element that the caller holds, and returns root. */
export function noticeEntryActionsApply(root) {
  root.className = "notice-center__actions";
  return root;
}
// generated:end noticeEntryActions
// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of side column of an entry: time above the close control in the document doc and returns it. */
export function noticeSideElement(doc) {
  return noticeSideApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeSide on root, an element that the caller holds, and returns root. */
export function noticeSideApply(root) {
  root.className = "notice-center__side";
  return root;
}
// generated:end noticeSide
// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates close control of a card notice line in the document doc, showing text, exposed as the element name. */
export function noticeCardCloseElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-line__close";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardClose

/** Fills a node with the icon of a name. */
export function setIcon(node, name) {
  node.innerHTML = icon(name);
}

