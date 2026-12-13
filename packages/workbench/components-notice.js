// The components of the notice view (F1290-13): each one builds or fills one object of the center, the toasts or the bell. notice-view.js
// composes them and sets their state, so the view creates no element of its own.
import { designIcon } from "./icons.js";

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
  if (!["card","line","deck"].includes(form)) throw new Error(`toastStack form ${form} is not one of card, line, deck`);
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

// generated:begin noticePanel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the section of the panel of the notice center: a popover under the bell or a drawer at the right edge below the title bar, which scrolls its head, filters, groups and foot, a group labelled by label in the document doc and returns it. */
export function noticePanelElement(doc, { name, label = "", style = "popover" } = {}) {
  if (!["popover","drawer"].includes(style)) throw new Error(`noticePanel style ${style} is not one of popover, drawer`);
  return noticePanelApply(doc.createElement("section"), { name, label, style });
}

/** Sets the class and the attributes of noticePanel on root, an element that the caller holds, and returns root. */
export function noticePanelApply(root, { name, label = "", style = "popover" } = {}) {
  root.className = "notice-center";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.dataset.style = style;
  return root;
}
/** Places el, an element of noticePanel, at the lengths below, room in px by style, and returns el. */
export function noticePanelPlace(el, { below, room, style = "popover" } = {}) {
  el.style.top = `${typeof below === "number" ? `${below}px` : below}`;
  el.style.height = style === "drawer" ? `${typeof room === "number" ? `${room}px` : room}` : "";
  el.style.right = style === "drawer" ? "0px" : "var(--toast-right)";
  el.style.maxHeight = style === "drawer" ? "" : `min(var(--notice-center-max-h), ${typeof room === "number" ? `${room}px` : room})`;
  return el;
}
// generated:end noticePanel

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

// generated:begin noticeEntry by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of one entry of the notice center, one press target: its mark, its body and its side column under a rule, on bg while it is shown, a group labelled by label in the document doc and returns it. */
export function noticeEntryElement(doc, { name, item = "", label = "", shown = false, reveal = false } = {}) {
  return noticeEntryApply(doc.createElement("div"), { name, item, label, shown, reveal });
}

/** Sets the class and the attributes of noticeEntry on root, an element that the caller holds, and returns root. */
export function noticeEntryApply(root, { name, item = "", label = "", shown = false, reveal = false } = {}) {
  root.className = "notice-center__entry";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "button");
  if (label !== "") root.setAttribute("aria-label", label);
  root.tabIndex = 0;
  if (item !== "") root.dataset.key = item;
  if (reveal) queueMicrotask(() => root.scrollIntoView({ block: "nearest" }));
  root.classList.toggle("notice-center__entry--shown", shown);
  return root;
}
// generated:end noticeEntry

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the body of an entry of the notice center: its title, its text, its progress, its meta line and its actions in the document doc and returns it. */
export function noticeEntryBodyElement(doc) {
  return noticeEntryBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeEntryBody on root, an element that the caller holds, and returns root. */
export function noticeEntryBodyApply(root) {
  root.className = "notice-center__body";
  return root;
}
// generated:end noticeEntryBody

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

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the mark of the kind of an entry of the notice center, whose ring turns while a progress entry runs in the document doc, drawing the declared icon icon in the tone of kind, which turns while turning is set, exposed while name is given. */
export function noticeEntryMarkElement(doc, { name = null, item = "", icon, kind = null, turning = false } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-center__mark";
  if (kind !== null) el.dataset.kind = kind;
  if (turning) el.dataset.turning = "";
  if (name !== null) {
    el.dataset.expose = name;
    el.setAttribute("role", "img");
    if (item !== "") el.dataset.key = item;
  }
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end noticeEntryMark

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the empty state of the list of the notice center: its bell above the text of the filter in the document doc and returns it. */
export function noticeEmptyElement(doc) {
  return noticeEmptyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeEmpty on root, an element that the caller holds, and returns root. */
export function noticeEmptyApply(root) {
  root.className = "notice-center__empty";
  return root;
}
// generated:end noticeEmpty

// generated:begin noticeEmptyBell by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the bell of the empty state of the notice center in the document doc: icon is the markup of the declared icon bell at the stroke icon. */
export function noticeEmptyBellElement(doc, { icon }) {
  const el = doc.createElement("span");
  el.className = "notice-center__empty-mark";
  el.setAttribute("aria-hidden", "true");
  el.innerHTML = icon;
  return el;
}
// generated:end noticeEmptyBell

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the footer of the foot of the notice center below a rule: its text and its clear-all button at the two ends in the document doc and returns it. */
export function noticeFootElement(doc) {
  return noticeFootApply(doc.createElement("footer"));
}

/** Sets the class and the attributes of noticeFoot on root, an element that the caller holds, and returns root. */
export function noticeFootApply(root) {
  root.className = "notice-center__foot";
  return root;
}
// generated:end noticeFoot

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the header of the head of the notice center: its title, its quiet switch and its icon buttons in the document doc and returns it. */
export function noticeHeadElement(doc) {
  return noticeHeadApply(doc.createElement("header"));
}

/** Sets the class and the attributes of noticeHead on root, an element that the caller holds, and returns root. */
export function noticeHeadApply(root) {
  root.className = "notice-center__head";
  return root;
}
// generated:end noticeHead

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the label row of a group of the notice center: its name and its clear control at the two ends in the document doc and returns it. */
export function noticeGroupLabelElement(doc) {
  return noticeGroupLabelApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeGroupLabel on root, an element that the caller holds, and returns root. */
export function noticeGroupLabelApply(root) {
  root.className = "notice-center__label";
  return root;
}
// generated:end noticeGroupLabel

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the title or the tab name of a card status line in one line in the document doc, showing text. */
export function noticeCardTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__title";
  el.textContent = text;
  return el;
}
// generated:end noticeCardTitle

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the empty space that takes the free width of a row of the notice center in the document doc. */
export function noticeSpacerElement(doc) {
  const el = doc.createElement("span");
  el.className = "notice-center__spacer";
  return el;
}
// generated:end noticeSpacer

// generated:begin noticeGroups by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the column of groups of entries in the notice center in the document doc and returns it. */
export function noticeGroupsElement(doc) {
  return noticeGroupsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeGroups on root, an element that the caller holds, and returns root. */
export function noticeGroupsApply(root) {
  root.className = "notice-center__groups";
  return root;
}
// generated:end noticeGroups

// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the section of a group of the notice center: its label row above its entries in the document doc and returns it. */
export function noticeGroupElement(doc) {
  return noticeGroupApply(doc.createElement("section"));
}

/** Sets the class and the attributes of noticeGroup on root, an element that the caller holds, and returns root. */
export function noticeGroupApply(root) {
  root.className = "notice-center__group";
  return root;
}
// generated:end noticeGroup

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the dot of the kind of a card status line in the document doc, in the tone of kind. */
export function noticeCardMarkElement(doc, { kind = null } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-line__dot";
  if (kind !== null) el.dataset.kind = kind;
  return el;
}
// generated:end noticeCardMark

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates an icon button of the head of the notice center, named by its label in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeHeadButtonElement(doc, { name, text, icon, disabled = false } = {}) {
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

// generated:begin noticeHeadGear by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the settings gear of the head of the notice center, on the metrics of the title bar gear chromeAct in the document doc, drawing the declared icon icon with text as its name and tooltip, exposed as the element name. */
export function noticeHeadGearElement(doc, { name, text, icon = "settings" } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-center__gear";
  el.type = "button";
  el.dataset.expose = name;
  el.title = text;
  el.setAttribute("aria-label", text);
  el.innerHTML = designIcon(icon, "act");
  return el;
}
// generated:end noticeHeadGear

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the filter row of the notice center above a rule: its filters, a space, the quiet label and switch in the document doc and returns it. */
export function noticeFiltersElement(doc) {
  return noticeFiltersApply(doc.createElement("div"));
}

/** Sets the class and the attributes of noticeFilters on root, an element that the caller holds, and returns root. */
export function noticeFiltersApply(root) {
  root.className = "notice-center__filters";
  return root;
}
// generated:end noticeFilters

// generated:begin noticeFilter by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the filters of the notice center, a radio for each filter with the count of its entries in the document doc: a radio per choice {value, text, icon?, disabled?} of options, now checked. */
export function noticeFilterElement(doc, { name, choice, label, options, now, report }) {
  const box = doc.createElement("span");
  box.className = "notice-center__filter-group";
  box.setAttribute("role", "radiogroup");
  box.dataset.expose = name;
  if (typeof label === "string") box.setAttribute("aria-label", label);
  // A now that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "noticeFilter: the options are empty"
    : now !== undefined && !known ? `noticeFilter: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  const off = error !== null;
  // A choice of its own field disabled is drawn disabled and takes no stop of the keys (F1987-17.01).
  const stop = known && error === null ? now : options.find((choice) => choice.disabled !== true)?.value;
  const segments = options.map(({ value, text, icon, disabled }) => {
    const el = doc.createElement("button");
    el.type = "button";
    el.className = "notice-center__filter-group__b";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(error === null && value === now));
    el.tabIndex = value === stop ? 0 : -1;
    el.disabled = off || disabled === true;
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
    const live = segments.filter(({ el }) => !el.disabled);
    const at = live.findIndex(({ el }) => el === event.target);
    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    const next = live[(to + live.length) % live.length].el;
    for (const { el } of segments) el.tabIndex = el === next ? 0 : -1;
    next.focus();
    if (next.getAttribute("aria-checked") !== "true") next.click();
  });
  return { box, segments };
}
// generated:end noticeFilter

// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block
/** Creates the div of the status line of a card that shows its newest notice: its mark, its title, its text, its first action and its close control, tinted in the tone of a warning or an error, a group labelled by label in the document doc and returns it. */
export function noticeCardLineElement(doc, { name, label = "", tone = "plain" } = {}) {
  if (!["plain","warning","error"].includes(tone)) throw new Error(`noticeCardLine tone ${tone} is not one of plain, warning, error`);
  return noticeCardLineApply(doc.createElement("div"), { name, label, tone });
}

/** Sets the class and the attributes of noticeCardLine on root, an element that the caller holds, and returns root. */
export function noticeCardLineApply(root, { name, label = "", tone = "plain" } = {}) {
  root.className = "notice-line";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "status");
  if (label !== "") root.setAttribute("aria-label", label);
  root.dataset.tone = tone;
  return root;
}
// generated:end noticeCardLine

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

// generated:begin toastLineTitle by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block
/** Creates the title of a toast in the line form, one line that ends in an ellipsis in the document doc, showing text. */
export function toastLineTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "toast-line__title";
  el.textContent = text;
  return el;
}
// generated:end toastLineTitle

