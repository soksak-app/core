// The components of the sidebars of a window and of a card: the sections with their caption, tabs and body, the
// warning line and chip of a missing plugin, and the edge button of a hidden side (docs/spec/external-sidebars.md). Each object of these
// modules is drawn here once, and the modules compose these components. A command is bound by the module that owns the object.
import { designIcon } from "./icons.js";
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

/** The caption of a section in a list set: its name. A caption is not a control. */
export function setHeader(name) {
  const header = element("div", "set__head");
  header.dataset.expose = "core.sidebar.section.header";
  header.innerHTML = `<span class="set__name" data-expose="core.sidebar.section.name"></span>`;
  header.querySelector(".set__name").textContent = name;
  return header;
}

