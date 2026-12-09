// The components of the notice view (F1290-13): each one builds or fills one object of the center, the toasts or the bell. notice-view.js
// composes them and sets their state, so the view creates no element of its own.
import { bind } from "./commands.js";
import { designIcon, icon } from "./icons.js";

// The status line of a card notice: noticeCardLine of docs/spec/components/notice.json (docs/spec/notifications.md#card-status-line).
// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the status line of a card that shows its newest notice, `● <title> · <text> · [<action>] · ×`, keyed by its card, in the free width of the status row of the card, cut at its end, in the light tone of a warning or an error, in the tone of kind, an alert while kind is error and returns root. */
export function noticeCardLineElement(root, { kind = null } = {}) {
  root.className = "notice-line";
  root.setAttribute("role", kind === "error" ? "alert" : "status");
  if (kind !== null) root.dataset.kind = kind;
  else delete root.dataset.kind;
  return root;
}
// generated:end noticeCardLine

// The stack of the toasts above the status bar: toastStack of docs/spec/components/toast.json (docs/spec/notifications.md#toasts).
// generated:begin toastStack by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the stack of the toasts above the status bar of the window, newest lowest, in the form form: toast-right from the right edge and toast-bottom above the status bar, or in the form line centered toast-line-bottom above it; at most toast-width wide and toast-stack-share of the height of the window high, scrolled when taller; in the form deck each item behind the front one rises by toast-deck-lift at the scale toast-deck-scale until spread spreads them, and returns root. */
export function toastStackElement(root, { form = "card", spread = false } = {}) {
  root.className = "toasts";
  root.dataset.form = form;
  if (spread) root.dataset.spread = "";
  else delete root.dataset.spread;
  return root;
}
// generated:end toastStack

// The box of a toast in the card and the deck forms, the line of the line form, the body of a toast and the row of its actions:
// docs/spec/components/toast.json (docs/spec/notifications.md#toasts).
// generated:begin toastBox by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the box of a toast in the card and the deck forms: its body, its close control and its bar and returns root. */
export function toastBoxElement(root) {
  root.className = "toast";
  return root;
}
// generated:end toastBox

// generated:begin toastLine by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the line of a toast in the line form, in inverted colors: its head, its first action, its close control and its bar and returns root. */
export function toastLineElement(root) {
  root.className = "toast-line";
  return root;
}
// generated:end toastLine

// generated:begin toastBody by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the body of a toast, which grows: its head, its text and the row of its actions and returns root. */
export function toastBodyElement(root) {
  root.className = "toast__body";
  return root;
}
// generated:end toastBody

// generated:begin toastActionRow by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the row of the actions of a toast, below its text and returns root. */
export function toastActionRowElement(root) {
  root.className = "toast__actions";
  return root;
}
// generated:end toastActionRow

// generated:begin toastHead by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Sets the class of root to the head of a toast: the mark of its kind and its title, at the first line of the title and returns root. */
export function toastHeadElement(root) {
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

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the filter row of the notice center: the filters, a space, the label and the switch 조용히, over a rule and returns root. */
export function noticeFiltersElement(root) {
  root.className = "notice-center__filters";
  return root;
}
// generated:end noticeFilters

// generated:begin noticeFilterGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the filters of the notice center, a text radio per filter with its count in the document doc: a radio per choice {value, text, icon?} of options, now checked. */
export function noticeFilterGroupElement(doc, { name, choice, label, options, now, report }) {
  const box = doc.createElement("span");
  box.className = "notice-center__filter-group";
  box.setAttribute("role", "radiogroup");
  box.dataset.expose = name;
  if (typeof label === "string") box.setAttribute("aria-label", label);
  // A now that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "noticeFilterGroup: the options are empty"
    : now !== undefined && !known ? `noticeFilterGroup: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  const off = error !== null;
  const stop = known && error === null ? now : options[0]?.value;
  const segments = options.map(({ value, text, icon }) => {
    const el = doc.createElement("button");
    el.type = "button";
    el.className = "notice-center__filter-group__b";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(error === null && value === now));
    el.tabIndex = value === stop ? 0 : -1;
    el.disabled = off;
    el.dataset.expose = choice;
    if (icon !== undefined) el.insertAdjacentHTML("afterbegin", icon);
    el.append(text);
    box.append(el);
    return { value, el };
  });
  // The arrows move the focus to the previous or the next radio, round at the ends, and Home and End to the first and the last; the
  // moved focus chooses its radio by its press.
  box.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const at = segments.findIndex(({ el }) => el === event.target);
    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: segments.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    const next = segments[(to + segments.length) % segments.length].el;
    for (const { el } of segments) el.tabIndex = el === next ? 0 : -1;
    next.focus();
    if (next.getAttribute("aria-checked") !== "true") next.click();
  });
  return { box, segments };
}
// generated:end noticeFilterGroup

/** The column of the groups of entries of the notice center. */
export function noticeCenterGroups(document) {
  const node = document.createElement("div");
  node.className = "notice-center__groups";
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

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the head of the notice center: its title, a space and its buttons and returns root. */
export function noticeHeadElement(root) {
  root.className = "notice-center__head";
  return root;
}
// generated:end noticeHead

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the flexible space that moves the items after it to the end of a row of the notice center in the document doc. */
export function noticeSpacerElement(doc) {
  const el = doc.createElement("span");
  el.className = "notice-center__spacer";
  return el;
}
// generated:end noticeSpacer

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the label row of a group of the notice center: its name and its clear button at the two ends and returns root. */
export function noticeGroupLabelElement(root) {
  root.className = "notice-center__label";
  return root;
}
// generated:end noticeGroupLabel

// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the row under the text of an entry that holds its source chip and returns root. */
export function noticeMetaElement(root) {
  root.className = "notice-center__meta";
  return root;
}
// generated:end noticeMeta

// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the row of the actions of an entry of the notice center and returns root. */
export function noticeEntryActionsElement(root) {
  root.className = "notice-center__actions";
  return root;
}
// generated:end noticeEntryActions

// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the side column of an entry: its time above its close control at its end and returns root. */
export function noticeSideElement(root) {
  root.className = "notice-center__side";
  return root;
}
// generated:end noticeSide

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the empty state of the list of the notice center: its mark above its text and returns root. */
export function noticeEmptyElement(root) {
  root.className = "notice-center__empty";
  return root;
}
// generated:end noticeEmpty

// generated:begin noticeEmptyMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the mark of the empty state of the notice center in the document doc, drawing the declared icon icon in muted. */
export function noticeEmptyMarkElement(doc, { icon } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__empty-mark";
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeEmptyMark

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the foot of the notice center: its text and its clear-all button at the two ends, under a rule and returns root. */
export function noticeFootElement(root) {
  root.className = "notice-center__foot";
  return root;
}
// generated:end noticeFoot

// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the button that clears a group of the notice center, in the caption of its label in the document doc, showing text, exposed as the element name. */
export function noticeClearButtonElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__clear";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeClearButton

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the button of the foot of the notice center that clears every entry in the document doc, showing text, exposed as the element name. */
export function noticeClearAllButtonElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__clear-all";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeClearAllButton

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates an icon button of the head of the notice center, read all or close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeHeadButtonElement(doc, { name, text, icon = "notice-read", disabled = false } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__head-button";
  el.type = "button";
  el.disabled = disabled;
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeHeadButton

// generated:begin noticeSettingsButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the gear of the head of the notice center, the settings icon at the size and stroke of the title bar gear, which opens the settings of the notices in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeSettingsButtonElement(doc, { name, text, icon = "settings" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__settings";
  el.type = "button";
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "act");
  return el;
}
// generated:end noticeSettingsButton

// generated:begin noticeRemove by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the close control of an entry of the notice center, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeRemoveElement(doc, { name, text, icon = "close" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__remove";
  el.type = "button";
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeRemove

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the mark of the kind of an entry of the notice center, in the column before its body in the document doc, drawing the declared icon icon in the tone of kind, which turns while turning is set. */
export function noticeEntryMarkElement(doc, { icon, kind = null, turning = false } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__mark";
  if (kind !== null) el.dataset.kind = kind;
  if (turning) el.dataset.turning = "";
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeEntryMark

// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to a group of the notice center: its label row above its entries and returns root. */
export function noticeGroupElement(root) {
  root.className = "notice-center__group";
  return root;
}
// generated:end noticeGroup

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Sets the class of root to the body of an entry of the notice center: its title, text, progress, meta row and actions, in the free width of the entry and returns root. */
export function noticeEntryBodyElement(root) {
  root.className = "notice-center__body";
  return root;
}
// generated:end noticeEntryBody

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the mark of the kind of the status line of a card notice, the icon of the kind at its start in the document doc, drawing the declared icon icon in the tone of kind, which turns while turning is set. */
export function noticeCardMarkElement(doc, { icon, kind = null, turning = false } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__mark";
  if (kind !== null) el.dataset.kind = kind;
  if (turning) el.dataset.turning = "";
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeCardMark

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the tab name and the title of the status line of a card notice, cut with an ellipsis in the document doc, showing text, exposed when name is a string. */
export function noticeCardTitleElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__title";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardTitle

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the text of the status line of a card notice, cut with an ellipsis in the document doc, showing text, exposed when name is a string. */
export function noticeCardTextElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__text";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardText

// generated:begin noticeCardSeparator by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the middot between two parts of the status line of a card notice in the document doc, showing text, exposed when name is a string. */
export function noticeCardSeparatorElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__sep";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardSeparator

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the first action of the status line of a card notice, in brackets in the document doc, showing text, exposed as the element name. */
export function noticeCardActionElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-line__action";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end noticeCardAction

// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the close control of the status line of a card notice, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeCardCloseElement(doc, { name, text, icon = "close" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-line__close";
  el.type = "button";
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeCardClose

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
export function toastActionElement(doc, { name, text } = {}) {
  const el = doc.createElement("button");
  el.className = "toast__action";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end toastAction

// generated:begin toastClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the close control of a toast, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function toastCloseElement(doc, { name, text, icon = "settings-close" } = {}) {
  const el = doc.createElement("button");
  el.className = "toast__close";
  el.type = "button";
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end toastClose

// generated:begin toastLineClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the close control of a toast in the line form, in the inverted foregrounds of the line, which runs core.notices.close in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function toastLineCloseElement(doc, { name, text, icon = "settings-close" } = {}) {
  const el = doc.createElement("button");
  el.className = "toast-line__close";
  el.type = "button";
  el.dataset.expose = name;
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

/** Fills a node with the icon of a name. */
export function setIcon(node, name) {
  node.innerHTML = icon(name);
}

/** Fills the bell with its icon; the refresh of the bell adds the count of unread notices, the badge chromeBellCount. */
export function bellFace(button) {
  button.innerHTML = icon("bell");
}
