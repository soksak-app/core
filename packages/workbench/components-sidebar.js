// The components of the sidebars of a window and of a card: the sections with their header, tabs, actions, body and divider, the
// warning line and chip of a missing plugin, and the edge button of a hidden side (docs/spec/external-sidebars.md). Each object of these
// modules is drawn here once, and the modules compose these components. A command is bound by the module that owns the object.
import { designIcon, icon } from "./icons.js";
import { button as componentButton } from "./settings-components.js";

/** Creates an element with a class and a text, in the document that owns the sidebar. */
function element(tag, className = "", text = null, doc = document) {
  const el = doc.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/**
 * The warning line of a missing plugin, the .miss-note of the settings design: the warn icon, its title and text, and the small
 * secondary Button of the component set when the warning has one. A set card draws it as one wrapping line; the sidebar form
 * (sidebar: true) stands the icon column beside the text and the button under the text (settings-36 11, .miss-note.sb).
 */
export function missingLine(doc, { plugin, title, text, button }, { sidebar = false } = {}) {
  const node = element("div", "missing-line missing-line--warn", null, doc);
  if (sidebar) node.classList.add("missing-line--sidebar");
  const glyph = element("span", "missing-line__icon", null, doc);
  glyph.setAttribute("aria-hidden", "true");
  glyph.innerHTML = designIcon("badge-warn");
  node.append(glyph);
  node.setAttribute("role", "status");
  node.dataset.expose = "core.sidebar.missing";
  node.dataset.plugin = plugin;
  const label = element("span", "missing-line__text", [title, text].filter(Boolean).join(" "), doc);
  node.title = label.textContent;
  node.append(label);
  if (button) {
    node.append(componentButton({ label: button.label, size: "sm", command: button.command, params: button.params, expose: "core.sidebar.missing" }));
  }
  return node;
}

/** The chip of a missing section: dashed and struck through, with the tooltip `<name>(<id>) plugin required`. */
export function missingChip(doc, { sectionId, name, pluginId }) {
  const chip = element("span", "set-chip set-chip--missing", sectionId, doc);
  chip.dataset.section = sectionId;
  chip.title = `${name}(${pluginId}) 플러그인 필요`;
  return chip;
}

/** The edge of a hidden side: a container that shows its + <side> button while the pointer is over the edge. */
export function sidebarEdge(side) {
  const edge = element("div", "sidebar-edge");
  edge.dataset.side = side;
  return edge;
}

/** The + <side> button of an edge. Its press runs the side switch, and the binder is set by the module that owns the edge. */
export function sidebarEdgeButton(label) {
  const button = element("button", "sidebar-edge__button", `+ ${label}`);
  button.type = "button";
  button.dataset.expose = "core.sidebar.edge";
  return button;
}

/** The bar of the actions of a section, at the right end of its header. The binder runs each action on the surface of the bar. */
export function sectionActionBar(surfaceId) {
  const bar = element("div", "set__actions");
  bar.dataset.surface = surfaceId;
  return bar;
}

/** One action of a section: a button with its declared icon, its label as title and as name. */
export function sectionAction({ label, iconName }) {
  const button = element("button", "set__action");
  button.type = "button";
  button.dataset.expose = "core.sidebar.section.action";
  button.title = label;
  button.setAttribute("aria-label", label);
  button.innerHTML = icon(iconName);
  return button;
}

/** The tab of a section that is missing its plugin: dimmed, struck through and disabled. */
export function setTabMissing(name) {
  const tab = element("button", "set__tab set__tab--missing", name);
  tab.type = "button";
  tab.setAttribute("role", "tab");
  tab.disabled = true;
  return tab;
}

/** The tab strip of a tabbed set. */
export function setTabStrip() {
  const strip = element("div", "set__tabs");
  strip.dataset.expose = "core.sidebar.tabs";
  strip.setAttribute("role", "tablist");
  return strip;
}

/** The section of a set, which holds its header or its tab, its actions and its body. */
export function setSection(sectionId) {
  const section = element("section", "set__section");
  section.dataset.expose = "core.sidebar.section";
  section.dataset.section = sectionId;
  return section;
}

/** The body of a section: the slot of its view surface, which the section surface fills. */
export function setBody({ surfaceId, plugin, name }) {
  const body = element("div", "set__body slot");
  body.dataset.nativeSurface = "view";
  body.dataset.nativeSurfaceId = surfaceId;
  body.dataset.nativeLayer = "10";
  body.dataset.nativePlugin = plugin;
  body.dataset.nativeTitle = name;
  body.dataset.nativeDim = "false";
  return body;
}

/** The tab of a section in a tabbed set, named by the section. */
export function setTab(name) {
  const tab = element("button", "set__tab", name);
  tab.type = "button";
  tab.setAttribute("role", "tab");
  tab.dataset.expose = "core.sidebar.section.tab";
  return tab;
}

/** The header of a section in a list set: its chevron and its name, which folds the section. */
export function setHeader(name) {
  const header = element("button", "set__head");
  header.type = "button";
  header.dataset.expose = "core.sidebar.section.header";
  header.innerHTML = `<span class="set__chevron" aria-hidden="true">${icon("chevron-down")}</span><span class="set__name" data-expose="core.sidebar.section.name"></span>`;
  header.querySelector(".set__name").textContent = name;
  return header;
}

/** The divider between two sections of a list set, which resizes the section above it. */
export function setDivider(sectionId) {
  const divider = element("div", "set__divider");
  divider.dataset.expose = "core.sidebar.section.divider";
  divider.dataset.section = sectionId;
  divider.setAttribute("role", "separator");
  divider.setAttribute("aria-orientation", "horizontal");
  return divider;
}
