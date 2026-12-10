// The components of the sidebars of a window and of a card: the sections with their caption, tabs and body, the
// warning line and chip of a missing plugin, and the edge button of a hidden side (docs/spec/external-sidebars.md). Each object of these
// modules is drawn here once, and the modules compose these components. A command is bound by the module that owns the object.
import { controlsChipElement, controlsChipTextElement } from "./components-form.js";
import { designIcon } from "./icons.js";

/** Creates an element with a class and a text, in the document that owns the sidebar. */
function element(tag, className = "", text = null, doc = document) {
  const el = doc.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

// generated:begin sidebarHeadOrder by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the order badge of the head of a window sidebar, the place of its side in sidebarOrder counted from 1, in a box filled with acc-soft in the document doc, showing text. */
export function sidebarHeadOrderElement(doc, { text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "sidebar-head__order";
  el.textContent = text;
  return el;
}
// generated:end sidebarHeadOrder

// generated:begin sidebarHeadTitle by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the title of the head of a window sidebar, the title of its set or the name of its side, in one line that ends in an ellipsis where the head cuts it in the document doc, showing text. */
export function sidebarHeadTitleElement(doc, { text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "sidebar-head__name";
  el.textContent = text;
  return el;
}
// generated:end sidebarHeadTitle

// generated:begin sidebarHeadLayout by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the layout word of the head of a window sidebar, the tab or the list word for the layout of its set, in one line in the document doc, showing text, exposed when name is a string. */
export function sidebarHeadLayoutElement(doc, { name = null, text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "sidebar-head__layout";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end sidebarHeadLayout
// generated:begin sidebarFoldHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the span of the holder of the fold control of the head of a window sidebar, which takes no place until the pointer is over the sidebar card or the keyboard focus is in it, keyed by its side in the document doc and returns it. */
export function sidebarFoldHoldElement(doc) {
  return sidebarFoldHoldApply(doc.createElement("span"));
}

/** Sets the class and the attributes of sidebarFoldHold on root, an element that the caller holds, and returns root. */
export function sidebarFoldHoldApply(root) {
  root.className = "sidebar-head__fold-hold";
  return root;
}
// generated:end sidebarFoldHold
// generated:begin sidebarFold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the fold control of the head of a window sidebar, the × at the end of the head that turns its side off, keyed by its side in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function sidebarFoldElement(doc, { name, label, icon, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "sidebar-head__fold";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "icon");
  return el;
}
// generated:end sidebarFold

// generated:begin sidebarNoSet by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the text that a window sidebar of no set shows in place of its sections, which names where a set is chosen in the document doc, showing text. */
export function sidebarNoSetElement(doc, { text = "" } = {}) {
  const el = doc.createElement("div");
  el.className = "sidebar-none";
  el.textContent = text;
  return el;
}
// generated:end sidebarNoSet

// generated:begin sidebarSectionHeader by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the caption of a section in a list set, a list item named by its section: one line of its name between the margins of the caption, with no band and no rule, a group labelled by label in the document doc and returns it. */
export function sidebarSectionHeaderElement(doc, { name, label = "" } = {}) {
  return sidebarSectionHeaderApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of sidebarSectionHeader on root, an element that the caller holds, and returns root. */
export function sidebarSectionHeaderApply(root, { name, label = "" } = {}) {
  root.className = "set__head";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "listitem");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end sidebarSectionHeader

// generated:begin sidebarSectionName by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the name of a section in its caption, in one line that ends in an ellipsis where the caption cuts it in the document doc, showing text, exposed as the element name. */
export function sidebarSectionNameElement(doc, { name, text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "set__name";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end sidebarSectionName

// generated:begin sidebarStatus by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the footer of the status line at the bottom of a card sidebar, a status named by its sidebar: one line foot-h high under its top line that holds the status text of the sidebar or, in place of it, the sidebar notice, a group labelled by label in the document doc and returns it. */
export function sidebarStatusElement(doc, { name, label = "" } = {}) {
  return sidebarStatusApply(doc.createElement("footer"), { name, label });
}

/** Sets the class and the attributes of sidebarStatus on root, an element that the caller holds, and returns root. */
export function sidebarStatusApply(root, { name, label = "" } = {}) {
  root.className = "card-sidebar__status";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "status");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end sidebarStatus
// generated:begin sidebarTabStrip by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the strip of section chips of a tabs set, wrapping at the width in the document doc and returns it. */
export function sidebarTabStripElement(doc) {
  return sidebarTabStripApply(doc.createElement("div"));
}

/** Sets the class and the attributes of sidebarTabStrip on root, an element that the caller holds, and returns root. */
export function sidebarTabStripApply(root) {
  root.className = "set__tabs";
  root.setAttribute("role", "tablist");
  root.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const live = [...root.querySelectorAll("[role=tab]")].filter((tab) => !tab.disabled);
    const at = live.indexOf(event.target);
    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    const next = live[(to + live.length) % live.length];
    for (const tab of live) tab.tabIndex = tab === next ? 0 : -1;
    next.focus();
  });
  return root;
}
// generated:end sidebarTabStrip
// generated:begin sidebarTab by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates a tab of a set of the tab layout (.sb-tab): the name of its section in mono on bg4, on chip-on in fg with the rail ring while it is selected, and dimmed and struck through while its plugin is missing in the document doc, showing label, exposed as the element name. */
export function sidebarTabElement(doc, { name, label, item = "", selected = false, missing = false } = {}) {
  const el = doc.createElement("button");
  el.className = "set__tab";
  el.type = "button";
  el.setAttribute("role", "tab");
  el.setAttribute("aria-selected", String(selected));
  el.toggleAttribute("data-missing", missing);
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const labelEl = doc.createElement("span");
  labelEl.className = "set__tab__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end sidebarTab

/** The chip of a missing section: dashed and struck through, with the tooltip `<name>(<id>) plugin required`. */
export function missingChip(doc, { sectionId, name, pluginId }) {
  const chip = controlsChipElement(doc, { label: sectionId, tip: `${name}(${pluginId}) 플러그인 필요`, missing: true });
  chip.append(controlsChipTextElement(doc, { text: sectionId }));
  chip.dataset.section = sectionId;
  return chip;
}

/** The edge of a hidden side: a container that shows its + <side> button while the pointer is over the edge. */
export function sidebarEdge(side) {
  const edge = element("div", "sidebar-edge");
  edge.dataset.side = side;
  return edge;
}

/** The button of an edge: the plus icon, then the side name. Its press runs the side switch, and the binder is set by the module that owns
 * the edge. The name of a left or right side is stacked by the writing mode of the button (design: .edge.l and .edge.r). */
export function sidebarEdgeButton(label) {
  const button = element("button", "sidebar-edge__button");
  button.innerHTML = designIcon("plus");
  button.append(label);
  button.type = "button";
  button.dataset.expose = "core.sidebar.edge";
  return button;
}


/** The tab strip of a tabbed set, keyed by its sidebar, as mygo keys it and gpuikit records the item (F2117). */
export function setTabStrip(sidebar) {
  const strip = sidebarTabStripElement(document);
  strip.dataset.expose = "core.sidebar.tabs";
  strip.dataset.key = sidebar;
  return strip;
}

// generated:begin sidebarSection by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the section of one section of a set: a column of its element name, labelled by its name, that holds its caption and its body, at the size its layout measures, a group labelled by label in the document doc and returns it. */
export function sidebarSectionElement(doc, { name, label = "", size = null } = {}) {
  return sidebarSectionApply(doc.createElement("section"), { name, label, size });
}

/** Sets the class and the attributes of sidebarSection on root, an element that the caller holds, and returns root. */
export function sidebarSectionApply(root, { name, label = "", size = null } = {}) {
  root.className = "set__section";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  if (size !== null && size[0] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minWidth = "0";
  } else if (size !== null && size[0] !== null) root.style.width = `${size[0]}px`;
  if (size !== null && size[1] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minHeight = "0";
  } else if (size !== null && size[1] !== null) root.style.height = `${size[1]}px`;
  return root;
}
// generated:end sidebarSection

// generated:begin sidebarSectionBody by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the body of a section: the slot where the view of its section surface is placed, at the size its layout measures in the document doc and returns it. */
export function sidebarSectionBodyElement(doc, { size = null } = {}) {
  return sidebarSectionBodyApply(doc.createElement("div"), { size });
}

/** Sets the class and the attributes of sidebarSectionBody on root, an element that the caller holds, and returns root. */
export function sidebarSectionBodyApply(root, { size = null } = {}) {
  root.className = "set__body";
  if (size !== null && size[0] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minWidth = "0";
  } else if (size !== null && size[0] !== null) root.style.width = `${size[0]}px`;
  if (size !== null && size[1] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minHeight = "0";
  } else if (size !== null && size[1] !== null) root.style.height = `${size[1]}px`;
  return root;
}
// generated:end sidebarSectionBody

/** The body of a section: the slot of its view surface, which the section surface fills. */
export function setBody({ surfaceId, plugin, name }) {
  const body = sidebarSectionBodyElement(document, { size: null });
  body.dataset.nativeSurface = "view";
  body.dataset.nativeSurfaceId = surfaceId;
  body.dataset.nativeLayer = "10";
  body.dataset.nativePlugin = plugin;
  body.dataset.nativeTitle = name;
  body.dataset.nativeDim = "false";
  return body;
}


/** The caption of a section in a list set, the generated sidebarSectionHeader that holds the generated sidebarSectionName, both keyed by
 * item, the sidebar and the section, as mygo keys them and gpuikit records the item (F2117). A caption is not a control. */
export function setHeader(name, item) {
  const header = sidebarSectionHeaderElement(document);
  header.dataset.expose = "core.sidebar.section.header";
  header.dataset.key = item;
  const sectionName = sidebarSectionNameElement(document, { name: "core.sidebar.section.name", text: name });
  sectionName.dataset.key = item;
  header.append(sectionName);
  return header;
}

// generated:begin sidebarHead by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the head row of a window sidebar card, a row of head-h that holds the order badge, the title and the layout word of its set and the fold control in one line that is cut at its end, named by its side as <side> 창 사이드바 in every host, a group labelled by label in the document doc and returns it. */
export function sidebarHeadElement(doc, { name, label = "" } = {}) {
  return sidebarHeadApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of sidebarHead on root, an element that the caller holds, and returns root. */
export function sidebarHeadApply(root, { name, label = "" } = {}) {
  root.className = "sidebar-head";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "status");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end sidebarHead

// generated:begin sidebarLineHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the holder of the notice line of a sidebar, which grows across the free width and which the pointer or the keyboard focus holds in the document doc and returns it. */
export function sidebarLineHoldElement(doc) {
  return sidebarLineHoldApply(doc.createElement("div"));
}

/** Sets the class and the attributes of sidebarLineHold on root, an element that the caller holds, and returns root. */
export function sidebarLineHoldApply(root) {
  root.className = "sidebar__line-hold";
  return root;
}
// generated:end sidebarLineHold

// generated:begin sidebarTabsBox by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the box of the tab strip of a sidebar and the margin below it, at the measured height of the strip in the document doc and returns it. */
export function sidebarTabsBoxElement(doc, { size = null } = {}) {
  return sidebarTabsBoxApply(doc.createElement("div"), { size });
}

/** Sets the class and the attributes of sidebarTabsBox on root, an element that the caller holds, and returns root. */
export function sidebarTabsBoxApply(root, { size = null } = {}) {
  root.className = "sidebar-tabs-box";
  if (size !== null && size[0] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minWidth = "0";
  } else if (size !== null && size[0] !== null) root.style.width = `${size[0]}px`;
  if (size !== null && size[1] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minHeight = "0";
  } else if (size !== null && size[1] !== null) root.style.height = `${size[1]}px`;
  return root;
}
// generated:end sidebarTabsBox
// generated:begin sidebarSet by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block
/** Creates the div of the set of a sidebar, a column in its size: a tabs set holds its tab strip at the content height and then the section of the selected tab, which fills the rest, and a list set holds its sections in order in the document doc and returns it. */
export function sidebarSetElement(doc, { size = null } = {}) {
  return sidebarSetApply(doc.createElement("div"), { size });
}

/** Sets the class and the attributes of sidebarSet on root, an element that the caller holds, and returns root. */
export function sidebarSetApply(root, { size = null } = {}) {
  root.className = "set";
  if (size !== null && size[0] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minWidth = "0";
  } else if (size !== null && size[0] !== null) root.style.width = `${size[0]}px`;
  if (size !== null && size[1] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minHeight = "0";
  } else if (size !== null && size[1] !== null) root.style.height = `${size[1]}px`;
  return root;
}
// generated:end sidebarSet
