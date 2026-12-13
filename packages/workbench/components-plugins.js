// The plugin components of the settings tab: the rows, heads, actions and cards of the plugin pages
// (docs/spec/settings.md#plugins). Each draws the markup of the settings design with the classes of settings.css; the plugin pages
// compose these components and create no element of their own.
import { mark } from "./commands.js";
import { controlsChipElement, controlsChipTextElement, controlsHelpLineElement, controlsHelpTextElement, controlsRowNameElement, formHelp, formHelpText, formCaption } from "./components-form.js";
import { designIcon } from "./icons.js";
import { settingsPluginHeadElement, settingsPluginLabElement,
  settingsPluginRowElement } from "./settings-components.js";

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/**
 * PluginRow: one row of a plugin list, settingsPluginRow of the spec named by label: its lead, the Mark and the head, and its children, the
 * actions. It names its plugin, and its expose name when the row has one (docs/spec/settings.md#plugins).
 */
export function plugRow({ plugin, expose = null, label, lead, children }) {
  const el = settingsPluginRowElement(document, { label, lead, children });
  el.dataset.plugin = plugin;
  if (expose !== null) el.dataset.expose = expose;
  return el;
}

/** The name of a plugin row, in its head. */
export function plugName(text) {
  // The name of a plugin row is the name of every settings row, controlsRowName of the spec.
  return controlsRowNameElement(document, { text });
}

/** The name line of a plugin row: the name and its badges, on one line (docs/spec/settings.md#plugins). */
export function plugLab(children) {
  const lab = settingsPluginLabElement(document);
  lab.append(...children);
  return lab;
}

/** The head of a plugin row: the name line, the meta line and the message of its operation (docs/spec/settings.md#plugins). */
export function plugHead(children) {
  const head = settingsPluginHeadElement(document);
  head.append(...children);
  return head;
}

/** The core update row of Installed, a plugin row named core (docs/spec/settings.md#plugins). */
export function appUpdateRow({ lead, children }) {
  const el = settingsPluginRowElement(document, { label: "core", lead, children });
  el.classList.add("set-app-update");
  el.dataset.expose = "core.settings-tab.plugins.app";
  return el;
}

/** The row of an outdated persistent service, a plugin row that names its sidecar (docs/spec/settings.md#plugins). */
export function outdatedRow({ sidecar, lead, children }) {
  const el = settingsPluginRowElement(document, { label: sidecar, lead, children });
  el.classList.add("set-outdated");
  el.dataset.expose = "core.settings-tab.plugins.outdated";
  el.dataset.sidecar = sidecar;
  return el;
}

/** One line of muted help text of a plugin page, with its expose name when it has one (docs/spec/settings.md#plugin-page). */
export function plugCaption(text, expose = null) {
  const el = formCaption(document, { text });
  if (expose !== null) el.dataset.expose = expose;
  return el;
}

/** The warning line of a plugin row that lacks a dependency: the warn icon before its text, in the warn color (docs/spec/settings.md#plugin-page). */
export function plugWarn(text) {
  const line = formHelp(document);
  formHelpText(line, designIcon("badge-warn"), text, true);
  return line;
}

/** The head of Browse: the search, the switch that hides the installed plugins and the count (docs/spec/settings.md#plugins). */
/** One read-only chip of a plugin, such as a section name: the Chip of a section, in the text color of .c-chip (docs/spec/settings.md#plugin-page). */
export function plugChip(text) {
  const chip = controlsChipElement(document, { label: text });
  chip.append(controlsChipTextElement(document, { text }));
  return chip;
}
