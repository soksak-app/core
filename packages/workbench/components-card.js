// The components of a card of the plane (docs/spec/example-model.md#example-model). Each object of a card is drawn here once, and plane.js composes
// these components. A component carries its element name and runs its declared command through the shared binder (commands.js).

import { mark } from "./commands.js";
import { designIcon } from "./icons.js";
import { CHROME } from "./chrome-metrics.js";
import { formOverlayToggle } from "./components-form.js";
import { keyText } from "./key-text.js";
import { statusSpacerElement } from "./components-bars.js";
import { sidebarHeadElement, sidebarHeadLayoutElement, sidebarHeadOrderElement, sidebarCardElement, sidebarHeadTitleElement, sidebarWindowElement, sidebarSetElement } from "./components-sidebar.js";

/** Creates an element with a class and a text. */
function element(tag, className = "", text = null) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** The article of a card: a window sidebar card (place) or a content card, with the parts of its kind. */
/**
 * Declares the text scale of the content of a card: a scale other than 1 sets the zoom of the card content (app.css .card[data-text-zoom]),
 * and a scale of 1 declares none, since a zoom declaration with the value 1 raised the cost of a redraw (docs/spec/text-size.md).
 */
export function drawCardTextZoom(el, textZoom) {
  if (textZoom === 1) {
    if (el.dataset.textZoom !== undefined) delete el.dataset.textZoom;
    if (el.style.getPropertyValue("--text-zoom") !== "") el.style.removeProperty("--text-zoom");
  } else {
    if (el.dataset.textZoom !== "") el.dataset.textZoom = "";
    const zoom = String(textZoom);
    if (el.style.getPropertyValue("--text-zoom") !== zoom) el.style.setProperty("--text-zoom", zoom);
  }
}

export function cardArticle(place) {
  // A window sidebar is the frame sidebarWindow of the spec, and a content card the frame cardFrame; plane.js sets its focus flag.
  const el = place ? sidebarWindowElement(document, { name: "core.card" }) : cardFrameElement(document);
  el.dataset.expose = "core.card";
  if (place) {
    // The head row is sidebarHead of the spec, which draws no line below it (docs/spec/external-sidebars.md#sidebar-head-and-edge).
    el.append(sidebarHeadElement(document, { name: "core.sidebar.head" }), cardSet());
    return el;
  }
  // The status line is cardStatus of the spec, named by its card.
  const status = cardStatusElement(document);
  status.dataset.expose = "core.card.status";
  el.append(cardHead(), cardBodyElement(document), status);
  return el;
}

/** The section of a card or sidebar: the holder of the set. */
export function cardSet() {
  return sidebarSetElement(document);
}

/** The head of a content card. */
export function cardHead() {
  // The row is cardHead of the spec, with its dot first.
  const head = cardHeadElement(document);
  head.dataset.expose = "core.card.header";
  return head;
}






/** One tab of the strip: its name and its close button. The press selects the tab by its command. */
export function chromeTab({ id, name }) {
  // The tab is cardTab of the spec; the plane binds it.
  const tab = cardTabElement(document, { name, title: name });
  tab.dataset.expose = "core.card.tab";
  tab.dataset.tabId = id;
  tab.draggable = false;
  mark(tab, "core.tab.select", { tab: id });
  return tab;
}

/** The row of the overlay toggles of a card head, between the tab strip and the card tools (docs/spec/plugins.md#tab-overlays). */
export function chromeOverlays() {
  // The row is cardOverlayRow of the spec; the head places it after the tab strip.
  const row = cardOverlayRowElement(document);
  row.hidden = true;
  return row;
}

/**
 * The toggle of the tab overlay label over the shown tab of a card (docs/spec/plugins.md#tab-overlays): the OverlayToggle of the view kit,
 * which the head of a layer draws too.
 */
export function overlayToggle(label, shown) {
  const button = formOverlayToggle(document, { label, pressed: shown });
  button.dataset.expose = "core.tab.overlay";
  return button;
}

/** The close button of a tab. */


/* The window sidebar that is kept while its side is not shown, and the cards of the plane. */

/** The holder of a kept window sidebar: hidden, naming its side, and holding the section of the side. */
export function keptSidebar(side) {
  const holder = element("div", "kept-sidebar");
  holder.dataset.sideOf = side;
  holder.hidden = true;
  holder.append(element("div", "set"));
  return holder;
}

/** The four parts of the head of a window sidebar: the order, the name, the layout badge and the spacer. */
export function sidebarHeadParts() {
  return [
    sidebarHeadOrderElement(document),
    sidebarHeadTitleElement(document),
    sidebarHeadLayoutElement(document),
    statusSpacerElement(document),
  ];
}

/** The body of a sidebar of a card: its set, which ends at the bottom edge of the card with no status line, as the members column of
 * the room board (Main.dc.html .members) does (docs/spec/example-model.md#example-model). */
export function cardSidebarBody(side) {
  // The body is the generated sidebarCard of the side (F1987-42.16).
  const body = sidebarCardElement(document, { side });
  body.append(cardSet());
  return body;
}

/* The fatal page of a version mismatch between the document and the soksak library: the title and the list of the missing members. */

/** The title and the note of the version mismatch page; the missing members are named in code elements. */
export function versionMismatch(missing) {
  const title = element("h1", "", "이 문서와 soksak 이 서로 다른 판이다");
  const note = element("p");
  note.setAttribute("style", "color:#ff7c7c;max-width:70ch");
  note.append(document.createTextNode("라이브러리에 "));
  missing.forEach((name, index) => {
    if (index > 0) note.append(document.createTextNode(", "));
    note.append(element("code", "", name));
  });
  // The forced reload of the browser is Shift with cmd and R, in the key text of the platform (docs/spec/exposure.md#keyboard-shortcuts).
  const reload = keyText("the forced reload of the browser", "shift+cmd+r");
  note.append(document.createTextNode(` 가 없다. 브라우저가 둘 중 하나만 새로 받아온 상태이고, 강제 새로고침(${reload})이면 사라진다. 그래도 남으면 라이브러리를 다시 빌드해야 한다.`));
  return [title, note];
}

/* The placeholder of a tab whose plugin is not loaded, or whose stored params do not match. */

/** The frame of the placeholder of a tab: its reason and its plugin, placed over the slot. */
export function placeholderFrame(reason, plugin) {
  const el = workPlaceholderApply(element("div"));
  el.dataset.pluginPlaceholder = reason;
  el.dataset.plugin = plugin;
  el.style.cssText = "position:absolute;inset:0";
  return el;
}

/** The line of text of a placeholder. */
export function placeholderLine() {
  return element("p");
}

/*
 * The empty state of the body of an empty card (docs/spec/example-model.md#empty-card): the line and the add button in the look of the
 * placeholder. The frame stacks its children from the bottom and wraps, and the box of the button comes first, so the line stands above the
 * button while both fit and a body too low for both wraps the line into a second column outside the frame, which clips it, and keeps the
 * button. The line wraps inside the width of the body; the label of the button stays on one line.
 */

// generated:begin workEmptyState by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of the empty state over the body of an empty card: a muted line above the add-tab button, the line wrapping out of view when the body is too low in the document doc and returns it. */
export function workEmptyStateElement(doc) {
  return workEmptyStateApply(doc.createElement("div"));
}

/** Sets the class and the attributes of workEmptyState on root, an element that the caller holds, and returns root. */
export function workEmptyStateApply(root) {
  root.className = "work-empty";
  return root;
}
// generated:end workEmptyState
// generated:begin workEmptyAction by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of the row across the body of an empty card that centers its add-tab button and keeps its height, so the button stays in the body when the line wraps out of it in the document doc and returns it. */
export function workEmptyActionElement(doc) {
  return workEmptyActionApply(doc.createElement("div"));
}

/** Sets the class and the attributes of workEmptyAction on root, an element that the caller holds, and returns root. */
export function workEmptyActionApply(root) {
  root.className = "work-empty__action";
  return root;
}
// generated:end workEmptyAction
// generated:begin workEmptyLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the line of the empty state of an empty card: a paragraph across the body that keeps its height, centered, u-6 in from both sides, at the size setting in the muted color, its line line-height, with the margin of one line under it in the document doc, showing text. */
export function workEmptyLineElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "work-empty__line";
  el.textContent = text;
  return el;
}
// generated:end workEmptyLine

/** The frame of the empty state, placed over the slot, with its line and its button. */
export function emptyCardFrame(line, label) {
  const el = workEmptyStateApply(element("div"));
  el.dataset.emptyCard = "";
  el.style.cssText = "position:absolute;inset:0";
  const action = element("div");
  action.style.cssText = "flex:none;width:100%;display:flex;justify-content:center";
  const button = cardButtonElement(document, { name: "core.card.empty-add", label });
  button.style.cssText = "flex:none;white-space:nowrap";
  action.append(button);
  const text = element("p", "", line);
  text.style.cssText = "flex:none;width:100%;box-sizing:border-box;margin:0 0 1em;padding:0 var(--u-6);text-align:center";
  el.append(action, text);
  return el;
}

// generated:begin workPlaceholder by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of the placeholder of a tab whose plugin is not loaded: its reason line and, under it, the install or enable button when there is one, stacked and centered in the slot the caller places in the document doc and returns it. */
export function workPlaceholderElement(doc) {
  return workPlaceholderApply(doc.createElement("div"));
}

/** Sets the class and the attributes of workPlaceholder on root, an element that the caller holds, and returns root. */
export function workPlaceholderApply(root) {
  root.className = "work-placeholder";
  return root;
}
// generated:end workPlaceholder
// generated:begin workPlaceholderLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the reason line of the placeholder of a tab whose plugin is not loaded: a paragraph at the size setting in the muted color, its line line-height, with the margin of one line under it in the document doc, showing text. */
export function workPlaceholderLineElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "work-placeholder__line";
  el.textContent = text;
  return el;
}
// generated:end workPlaceholderLine

/** The action button of a placeholder: install or enable, by its declared command in the plane. */
export function placeholderAction(label) {
  return cardButtonElement(document, { name: "core.card.placeholder-action", label });
}

// generated:begin cardHeadDot by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the accent dot at the start of a card head in the document doc. */
export function cardHeadDotElement(doc) {
  const el = doc.createElement("span");
  el.className = "chrome__dot";
  return el;
}
// generated:end cardHeadDot

// generated:begin cardBody by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Creates the body of a content card, which holds the surface of its active tab in the document doc, the box of the surface of the active
 * tab.
 */
export function cardBodyElement(doc) {
  const el = doc.createElement("div");
  el.className = "slot";
  return el;
}

/**
 * Creates the simulated native surface of the surface id in the document doc, which the compositor places at its frame.
 */
export function cardBodySurfaceElement(doc, { id }) {
  const el = doc.createElement("div");
  el.className = "surface";
  el.dataset.nativeSurfaceId = id;
  return el;
}

/**
 * Creates the stand-in of a surface in the document doc, which shows the markup html of the surface while it is hidden, in its look.
 */
export function cardBodyStandInElement(doc, { html }) {
  const el = doc.createElement("div");
  el.className = "standin";
  el.innerHTML = html;
  return el;
}
// generated:end cardBody
// generated:begin cardStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the status line of a content card under its top line in edge, rule at the seam in the document doc and returns it. */
export function cardStatusElement(doc) {
  return cardStatusApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardStatus on root, an element that the caller holds, and returns root. */
export function cardStatusApply(root) {
  root.className = "status";
  root.setAttribute("role", "status");
  return root;
}
// generated:end cardStatus
// generated:begin cardStatusText by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the text of the status line of a card, in one line at the caption size that ends in an ellipsis where the line cuts it in the document doc, showing text. */
export function cardStatusTextElement(doc, { text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "status__text";
  el.textContent = text;
  return el;
}
// generated:end cardStatusText
// generated:begin cardSurfaceStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the state of the shown surface at the start of the status line of a card: its mark, its label and, once it failed, its reload button in the document doc and returns it. */
export function cardSurfaceStatusElement(doc) {
  return cardSurfaceStatusApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardSurfaceStatus on root, an element that the caller holds, and returns root. */
export function cardSurfaceStatusApply(root) {
  root.className = "surface-status";
  return root;
}
// generated:end cardSurfaceStatus
// generated:begin cardSurfaceMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the mark of the state of the shown surface: a ring with its top quarter clear that turns while the surface loads, a dot once it failed in the document doc, drawing the declared icon icon in muted, which turns while turning is set. */
export function cardSurfaceMarkElement(doc, { icon, turning = false } = {}) {
  const el = doc.createElement("span");
  el.className = "surface-status__mark";
  if (turning) el.dataset.turning = "";
  el.innerHTML = designIcon(icon, "spinner");
  return el;
}
// generated:end cardSurfaceMark
// generated:begin tabRenameField by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Creates the rename field that replaces a space or project tab or a group name while it is renamed in the document doc: an input of the
 * element name name that shows value, which takes the focus with its whole text selected once it is in the document; Enter and the loss of
 * the focus run commit and Escape runs cancel. A field of grow takes the room of the name it replaces.
 */
export function tabRenameFieldElement(doc, { name, value, grow = false, commit, cancel }) {
  const el = doc.createElement("input");
  el.className = "bar-tab__root";
  if (grow) el.classList.add("group__rename");
  el.dataset.expose = name;
  el.value = value;
  el.addEventListener("keydown", (event) => {
    if (event.key === "Enter") commit();
    else if (event.key === "Escape") cancel();
  });
  el.addEventListener("focusout", () => commit());
  queueMicrotask(() => {
    if (el.isConnected) {
      el.focus();
      el.select();
    }
  });
  return el;
}
// generated:end tabRenameField
// generated:begin spaceTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Creates a space tab chip in the row of the spaces: its activity icon, its title and its close control in the document doc: a button
 * exposed as the element name, titled and showing text, on while on. Its caller adds the icon of its activity and its close control
 * (spaceTabClose).
 */
export function spaceTabElement(doc, { name, text, on = false }) {
  const el = doc.createElement("button");
  el.className = "bar-tab";
  el.type = "button";
  el.dataset.expose = name;
  el.dataset.on = String(on);
  el.title = text;
  const title = doc.createElement("span");
  title.className = "bar-tab__name";
  title.textContent = text;
  el.append(title);
  return el;
}
// generated:end spaceTab
// generated:begin spaceTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the close control of a space tab, shown while the project has more than one space in the document doc: a span of the role button with the mark ✕, exposed as the element name. */
export function spaceTabCloseElement(doc, { name }) {
  const el = doc.createElement("span");
  el.className = "bar-tab__x";
  el.setAttribute("role", "button");
  el.textContent = "✕";
  el.dataset.expose = name;
  return el;
}
// generated:end spaceTabClose
// generated:begin cardHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the header of the head row of a content card in the document doc and returns it. */
export function cardHeadElement(doc) {
  const root = doc.createElement("header");
  root.className = "chrome";
  root.append(cardHeadDotElement(doc));
  return root;
}

/** Sets the class of root to the head row of a content card, puts the dot cardHeadDot first in it, and returns root; its caller names it. */
export function cardHeadApply(root) {
  root.className = "chrome";
  root.append(cardHeadDotElement(root.ownerDocument));
  return root;
}
// generated:end cardHead

// generated:begin groupCard by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * one line (seam) and the chrome value group-fill-fade (fade): head is card; line is edge with a gap and rule at the seam;
 * body is bg mixed into card by fade to the power of level, each channel rounded; frame is rail for a group
 * that a plugin owns (owned) and edge otherwise (docs/spec/cases/group-look.json).
 */
export function groupLook(colors, level, { seam, fade, owned }) {
  const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  const [a, b] = [rgb(colors["bg"]), rgb(colors["card"])];
  const share = fade ** level;
  return {
    head: colors["card"],
    line: seam ? colors["rule"] : colors["edge"],
    body: `#${a.map((c, i) => Math.round(c * share + b[i] * (1 - share)).toString(16).padStart(2, "0")).join("")}`,
    frame: owned ? colors["rail"] : colors["edge"],
  };
}

/** Creates the section of the frame and the body of a group card in the document doc and returns it. */
export function groupCardElement(doc) {
  const root = doc.createElement("section");
  root.className = "group";
  return root;
}

/** Sets the class of root to the frame and the body of a group card, and returns root; its caller binds it and adds its header. */
export function groupCardApply(root) {
  root.className = "group";
  return root;
}

/** Places the group card el at its rectangle rect in the plane with the fill background, the body color of groupLook, as --group-body. */
export function placeGroupCard(el, rect, background) {
  Object.assign(el.style, { left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.w}px`, height: `${rect.h}px` });
  if (el.style.getPropertyValue("--group-body") !== background) el.style.setProperty("--group-body", background);
}

/** Sets the share of the focus fade of a group card, group-focus-fade to the power of the levels up to the focused card, or removes it for null. */
export function drawGroupFocus(el, share) {
  if (share === null) {
    if (el.style.getPropertyValue("--group-focus") !== "") el.style.removeProperty("--group-focus");
    return;
  }
  if (el.style.getPropertyValue("--group-focus") !== share) el.style.setProperty("--group-focus", share);
}
// generated:end groupCard

// generated:begin cardTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates a tab of a card head in the document doc: a span with its name name and the close mark cardTabClose; title is its tooltip. */
export function cardTabElement(doc, { name, title }) {
  const tab = doc.createElement("span");
  tab.className = "tab";
  const text = doc.createElement("span");
  text.className = "tab__name";
  text.textContent = name;
  tab.append(text, cardTabCloseElement(doc, { name: "core.card.tab-close" }));
  tab.title = title;
  return tab;
}
// generated:end cardTab

// generated:begin cardFrame by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the frame of a content card in the document doc and returns it. */
export function cardFrameElement(doc) {
  const root = doc.createElement("div");
  root.className = "card";
  return root;
}

/** Sets the class of root to the frame of a content card, and returns root; its caller sets data-focused while the card has the focus. */
export function cardFrameApply(root) {
  root.className = "card";
  return root;
}
// generated:end cardFrame

// generated:begin cardMiddle by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the room of a card under its head: the side at the left, the column of the content and the side at the right in the document doc and returns it. */
export function cardMiddleElement(doc) {
  return cardMiddleApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardMiddle on root, an element that the caller holds, and returns root. */
export function cardMiddleApply(root) {
  root.className = "card-middle";
  return root;
}
// generated:end cardMiddle

// generated:begin cardColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the column of the content of a card between its sides: the side at the top, the body, the side at the bottom and the status line in the document doc and returns it. */
export function cardColumnElement(doc) {
  return cardColumnApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardColumn on root, an element that the caller holds, and returns root. */
export function cardColumnApply(root) {
  root.className = "card-column";
  return root;
}
// generated:end cardColumn

// generated:begin cardSideColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the place of a side at the left or the right of a card, in the width that the host gives in the document doc and returns it. */
export function cardSideColumnElement(doc) {
  return cardSideColumnApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardSideColumn on root, an element that the caller holds, and returns root. */
export function cardSideColumnApply(root) {
  root.className = "card-side-column";
  return root;
}
/** Places el, an element of cardSideColumn, at the lengths width in px, and returns el. */
export function cardSideColumnPlace(el, { width } = {}) {
  el.style.width = `${typeof width === "number" ? `${width}px` : width}`;
  return el;
}
// generated:end cardSideColumn

// generated:begin cardSideRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the place of a side at the top or the bottom of a card, in the height that the host gives in the document doc and returns it. */
export function cardSideRowElement(doc) {
  return cardSideRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardSideRow on root, an element that the caller holds, and returns root. */
export function cardSideRowApply(root) {
  root.className = "card-side-row";
  return root;
}
/** Places el, an element of cardSideRow, at the lengths height in px, and returns el. */
export function cardSideRowPlace(el, { height } = {}) {
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end cardSideRow

// generated:begin planeGutter by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Sets the class of root to the plane of the gutter of the stage around the plane, and returns root. */
export function planeGutterElement(root) {
  root.className = "plane";
  return root;
}
// generated:end planeGutter

// generated:begin planeSeat by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the place of one part of the plane at the rect that the card grid gives: a card, a group card, a window sidebar, a rule, a divider, the rail or the drop preview, which fills it in the document doc and returns it. */
export function planeSeatElement(doc) {
  return planeSeatApply(doc.createElement("div"));
}

/** Sets the class and the attributes of planeSeat on root, an element that the caller holds, and returns root. */
export function planeSeatApply(root) {
  root.className = "plane-seat";
  return root;
}
/** Places el, an element of planeSeat, at the lengths left, top, width, height in px, and returns el. */
export function planeSeatPlace(el, { left, top, width, height } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  el.style.width = `${typeof width === "number" ? `${width}px` : width}`;
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end planeSeat

// generated:begin cardButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the workbench button of a card body, of the status of a surface and of the debug view, its label in an edged box in the document doc, showing label, exposed as the element name. */
export function cardButtonElement(doc, { name, label, item = "", title = null, accessible = null, disabled = false, fill = false } = {}) {
  const el = doc.createElement("button");
  el.className = "ui-button";
  el.type = "button";
  el.disabled = disabled;
  el.classList.toggle("ui-button--fill", fill);
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  if (title !== null) el.title = title;
  if (accessible !== null) el.setAttribute("aria-label", accessible);
  const labelEl = doc.createElement("span");
  labelEl.className = "ui-button__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end cardButton

// generated:begin cardToolPair by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the span of the rounded frame around the two group split buttons inside the tool row of a card or group head, a group named label, in the document doc and returns it. */
export function cardToolPairElement(doc, { label = "" } = {}) {
  return cardToolPairApply(doc.createElement("span"), { label });
}

/** Sets the class and the attributes of cardToolPair on root, an element that the caller holds, and returns root. */
export function cardToolPairApply(root, { label = "" } = {}) {
  root.className = "chrome__pair";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end cardToolPair

// generated:begin cardOverlayRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the row of the toggles of the tab overlays in a card head, between the tab strip and the tools, which keeps its width and takes the free room of the head before it in the document doc and returns it. */
export function cardOverlayRowElement(doc) {
  return cardOverlayRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardOverlayRow on root, an element that the caller holds, and returns root. */
export function cardOverlayRowApply(root) {
  root.className = "chrome__overlays";
  return root;
}
// generated:end cardOverlayRow

// generated:begin planeRail by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Creates the rail outline that joins the focused card with its window sidebars in the document doc: an svg over the plane with one path,
 * whose d its caller sets.
 */
export function planeRailElement(doc) {
  const el = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  el.setAttribute("class", "rail");
  el.append(doc.createElementNS("http://www.w3.org/2000/svg", "path"));
  return el;
}
// generated:end planeRail
// generated:begin planeRailBox by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Sets the class of root to the box that places the rail of the plane at its inset, in its size and returns root; its caller appends the children to it. */
export function planeRailBoxApply(root) {
  root.className = "plane-rail-box";
  return root;
}
// generated:end planeRailBox
// generated:begin planeFocusMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Sets the class of root to the focus mark at the four corners of the focused card body, and returns root; its caller places root over the
 * rectangle that it marks.
 */
export function planeFocusMarkElement(root) {
  root.className = "focus-mark";
  return root;
}
// generated:end planeFocusMark

// generated:begin planeRule by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Sets the class of root to a stretch of a boundary line of the plane, solid where cards meet and faded where a card crosses the line, and
 * returns root; its caller places root over its rectangle.
 */
export function planeRuleElement(root, { virtual = false } = {}) {
  root.className = "sp-rule";
  root.dataset.virtual = String(virtual);
  return root;
}
// generated:end planeRule

// generated:begin planeDropPreview by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Sets the class of root to the drop preview where a dragged tab or group card lands, which takes no pointer so the drag goes on over it,
 * and returns root; its caller places root over its rectangle. root is the element name of the role group and the label label. The host
 * repeats root over the surfaces as the shape drop.
 */
export function planeDropPreviewElement(root, { name, label } = {}) {
  root.className = "drop";
  root.setAttribute("role", "group");
  root.setAttribute("aria-label", label);
  root.dataset.expose = name;
  root.dataset.shape = "drop";
  return root;
}
// generated:end planeDropPreview

// generated:begin layerDropTarget by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the drop target of a drag of the chip of a layer: a dashed line of rail around the body of the card under the point on acc-soft, which holds the label at its centre and takes no pointer, a group labelled by label in the document doc and returns it. */
export function layerDropTargetElement(doc, { name, label = "" } = {}) {
  return layerDropTargetApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of layerDropTarget on root, an element that the caller holds, and returns root. */
export function layerDropTargetApply(root, { name, label = "" } = {}) {
  root.className = "layer-drop";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
/** Places el, an element of layerDropTarget, at the lengths left, top, width, height in px, and returns el. */
export function layerDropTargetPlace(el, { left, top, width, height } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  el.style.width = `${typeof width === "number" ? `${width}px` : width}`;
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end layerDropTarget

// generated:begin planeDropLabel by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the label at the centre of the drop target of a drag of the chip of a layer: its text in rail on bg in a box of a line of rail in the document doc, showing text. */
export function planeDropLabelElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "drop__label";
  el.textContent = text;
  return el;
}
// generated:end planeDropLabel

// generated:begin layerChipGhost by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the chip ghost of a drag of the chip of a layer: a copy of the chip, its grip and the title of the layer, at the point of the drag, which takes no pointer, a group labelled by label in the document doc and returns it. */
export function layerChipGhostElement(doc, { title, grip = "settings-grip", children = [], name, label = "", lifted = false } = {}) {
  return layerChipGhostApply(doc.createElement("div"), { title, grip, children, name, label, lifted });
}

/** Sets the class and the attributes of layerChipGhost on root, an element that the caller holds, and returns root. */
export function layerChipGhostApply(root, { title, grip = "settings-grip", children = [], name, label = "", lifted = false } = {}) {
  root.className = "layer-ghost";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.classList.toggle("layer-ghost--lifted", lifted);
  const doc = root.ownerDocument;
  root.insertAdjacentHTML("beforeend", designIcon(grip, "design"));
  const titleEl = doc.createElement("span");
  titleEl.className = "layer-ghost__title";
  titleEl.textContent = title;
  root.append(titleEl);
  root.append(...children);
  return root;
}
/** Places el, an element of layerChipGhost, at the lengths left, top in px, and returns el. */
export function layerChipGhostPlace(el, { left, top } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  return el;
}
// generated:end layerChipGhost

// generated:begin planeDivider by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Sets the element name name and the flag grip of root, the grab area of a boundary of the plane over the edges of the cards beside it,
 * with its grip at its center, and returns root. The layout library makes root with the class sp-divider, the role separator, its axis and
 * its gestures: a double press centers the boundary and a drag moves it.
 */
export function planeDividerElement(root, { name, grip = false } = {}) {
  if (root.dataset.expose !== name) root.dataset.expose = name;
  if (root.dataset.grip !== String(grip)) root.dataset.grip = String(grip);
  return root;
}
// generated:end planeDivider

// generated:begin planeStage by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Sets the class of root to the edge of the stage around the plane, and returns root; its caller places root and fills it.
 */
export function planeStageElement(root) {
  root.className = "stage";
  return root;
}
// generated:end planeStage

// generated:begin groupHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the header of the header band of a group card in the head color of its group with the line under it in the document doc and returns it. */
export function groupHeadElement(doc, { head = "", line = "" } = {}) {
  return groupHeadApply(doc.createElement("header"), { head, line });
}

/** Sets the class and the attributes of groupHead on root, an element that the caller holds, and returns root. */
export function groupHeadApply(root, { head = "", line = "" } = {}) {
  root.className = "group__head";
  if (head !== "") {
    root.style.setProperty("--group__head-head", head);
  } else {
    root.style.removeProperty("--group__head-head");
  }
  if (line !== "") {
    root.style.setProperty("--group__head-line", line);
  } else {
    root.style.removeProperty("--group__head-line");
  }
  return root;
}
// generated:end groupHead
// generated:begin groupName by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/**
 * Creates the name of a group card in its header, which fills the room of the header outside its controls: a press clears the focus, a
 * double press renames the group card and a drag moves it in the document doc, showing text, exposed as the element name, a button that
 * drops its start padding while lead is set and both its paddings while fold is set.
 */
export function groupNameElement(doc, { name, text = "", lead = false, fold = false } = {}) {
  const el = doc.createElement("span");
  el.className = "group__name";
  el.setAttribute("role", "button");
  el.dataset.expose = name;
  return groupNameDraw(el, { text, lead, fold });
}

/**
 * Shows text in el, the name of a group card in its header, which fills the room of the header outside its controls: a press clears the
 * focus, a double press renames the group card and a drag moves it, as its text and its title, and marks its lead and its fold; an option
 * that is absent keeps what el shows. It returns el.
 */
export function groupNameDraw(el, { text, lead, fold } = {}) {
  if (text !== undefined && el.textContent !== text) {
    el.textContent = text;
    el.title = text;
  }
  if (lead !== undefined) el.classList.toggle("group__name--lead", lead);
  if (fold !== undefined) el.classList.toggle("group__name--fold", fold);
  return el;
}
// generated:end groupName

/** Sets the height of the header band of a group card on root, the height parameter of groupHead (docs/spec/groups.md#headers). */
export function groupHeadHeight(root, height) {
  root.style.height = `${height}px`;
  return root;
}

/**
 * Measures the width of the name of a group card in el at the width of its text: the name takes its own width while it is measured, and
 * its growth is removed after the read, so no render happens between the writes (docs/spec/groups.md#headers).
 */
export function groupNameWidth(el) {
  el.style.flex = "0 0 auto";
  const width = el.getBoundingClientRect().width;
  el.style.removeProperty("flex");
  return width;
}

// generated:begin cardToolRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the span of the framed row of the tools of a card or group head, which keeps its width at the end of the head in the document doc and returns it. */
export function cardToolRowElement(doc) {
  return cardToolRowApply(doc.createElement("span"));
}

/** Sets the class and the attributes of cardToolRow on root, an element that the caller holds, and returns root. */
export function cardToolRowApply(root) {
  root.className = "chrome__acts";
  return root;
}
// generated:end cardToolRow

// generated:begin cardTabStrip by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the strip of the tabs of a card head, which takes the room that the head leaves and scrolls its tabs along its line with no bar in the document doc and returns it. */
export function cardTabStripElement(doc) {
  return cardTabStripApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardTabStrip on root, an element that the caller holds, and returns root. */
export function cardTabStripApply(root) {
  root.className = "chrome__tabs";
  return root;
}
// generated:end cardTabStrip

// generated:begin spaceRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the row of the space tabs above the plane, a band of bg1 with the line under it in the document doc and returns it. */
export function spaceRowElement(doc) {
  return spaceRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of spaceRow on root, an element that the caller holds, and returns root. */
export function spaceRowApply(root) {
  root.className = "tabs--space";
  return root;
}
// generated:end spaceRow

// generated:begin cardHeadButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates a button of a card or group head, the declared icon in the box of card-button in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function cardHeadButtonElement(doc, { name, label, tip, icon, item = "", pressed = false, disabled = false } = {}) {
  const el = doc.createElement("button");
  el.className = "chrome__act";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.disabled = disabled;
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  // default: a button without its own tooltip shows its label.
  el.title = tip || label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end cardHeadButton

// generated:begin cardTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the ✕ close mark of a card tab: a button of the small text in the color of the tab, faint at rest and opaque under the pointer in the document doc, showing label, exposed as the element name. */
export function cardTabCloseElement(doc, { name, label = "✕", item = "", title = "닫기", accessible = "닫기" } = {}) {
  const el = doc.createElement("button");
  el.className = "tab__x";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = title;
  el.setAttribute("aria-label", accessible);
  const labelEl = doc.createElement("span");
  labelEl.className = "tab__x__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end cardTabClose

// generated:begin cardLineHold by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the holder of the notice line of a card status line across its width, which the pointer or the keyboard focus holds in the document doc and returns it. */
export function cardLineHoldElement(doc) {
  return cardLineHoldApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardLineHold on root, an element that the caller holds, and returns root. */
export function cardLineHoldApply(root) {
  root.className = "card__line-hold";
  return root;
}
// generated:end cardLineHold

// generated:begin cardSpecSurface by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block
/** Creates the div of the root of a spec surface of a plugin in its slot, which fills the slot and holds the tree that the renderer draws, so a Column of fill in it takes the height left by its siblings in the document doc and returns it. */
export function cardSpecSurfaceElement(doc) {
  return cardSpecSurfaceApply(doc.createElement("div"));
}

/** Sets the class and the attributes of cardSpecSurface on root, an element that the caller holds, and returns root. */
export function cardSpecSurfaceApply(root) {
  root.className = "spec-surface";
  return root;
}
// generated:end cardSpecSurface
