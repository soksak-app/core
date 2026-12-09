// The plugin components of the settings tab: the rows, heads, actions, cards and account parts of the plugin pages
// (docs/spec/settings.md#plugins). Each draws the markup of the settings design with the classes of settings.css; the plugin pages
// compose these components and create no element of their own.
import { mark } from "./commands.js";
import { controlsChipElement, controlsChipTextElement, controlsHelpLineElement, controlsHelpTextElement, controlsRowNameElement, formHelp, formHelpText } from "./components-form.js";
import { designIcon } from "./icons.js";
import { settingsAccountButtonsElement, settingsAccountElement, settingsAccountHeadElement, settingsAccountKindBoxElement, settingsAccountKindElement,
  settingsAccountNameElement, settingsAccountNewElement, settingsPluginHeadElement, settingsPluginLabElement } from "./settings-components.js";

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** PluginRow: one row of a plugin list. It names its plugin, and its expose name when the row has one (docs/spec/settings.md#plugins). */
export function plugRow({ plugin, expose = null, children }) {
  const el = element("div", "set-plugin-row");
  el.dataset.plugin = plugin;
  if (expose !== null) el.dataset.expose = expose;
  el.append(...children);
  return el;
}

/** The name of a plugin row, in its head. */
export function plugName(text) {
  // The name of a plugin row is the name of every settings row, controlsRowName of the spec.
  return controlsRowNameElement(document, { text });
}

/** The lead of a plugin row: the letter icon and the head, which the row sets in its first column (docs/spec/settings.md#plugins). */
export function plugLead(children) {
  const lead = element("div", "set-plugin-row__lead");
  lead.append(...children);
  return lead;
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

/** The core update row of Installed (docs/spec/settings.md#plugins). */
export function appUpdateRow(children) {
  const el = element("div", "set-plugin-row set-app-update");
  el.dataset.expose = "core.settings-tab.plugins.app";
  el.append(...children);
  return el;
}

/** The row of an outdated persistent service, which names its sidecar (docs/spec/settings.md#plugins). */
export function outdatedRow({ sidecar, children }) {
  const el = element("div", "set-plugin-row set-outdated");
  el.dataset.expose = "core.settings-tab.plugins.outdated";
  el.dataset.sidecar = sidecar;
  el.append(...children);
  return el;
}

/** One line of muted help text of a plugin page, with its expose name when it has one (docs/spec/settings.md#plugin-page). */
export function plugCaption(text, expose = null) {
  const el = element("p", "set-caption", text);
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

/** One account of a plugin, the generated settingsAccount of its expose name and its account id (docs/spec/settings.md#plugin-page). */
export function plugAccount({ id, children }) {
  const el = settingsAccountElement(document, { name: "core.settings-tab.account", label: id });
  el.dataset.account = id;
  el.append(...children);
  return el;
}

/** The head of an account row, settingsAccountHead: its name, its kind value and its login badge (docs/spec/settings.md#plugin-page). */
export function plugAccountHead(children) {
  const head = settingsAccountHeadElement(document);
  head.append(...children);
  return head;
}

/** The name of an account, settingsAccountName (docs/spec/settings.md#plugin-page). */
export function plugAccountName(text) {
  return settingsAccountNameElement(document, { text });
}

/** The kind value of an account, settingsAccountKind, whose tooltip is the label of the kind (docs/spec/settings.md#plugin-page). */
export function plugAccountKind(value, label) {
  const el = settingsAccountKindElement(document, { text: value });
  el.title = label;
  return el;
}

/** The error of a failed status run of an account, under its line (docs/spec/plugins.md#accounts). */
export function plugAccountError(text) {
  const line = controlsHelpLineElement(document, { shown: true });
  line.append(controlsHelpTextElement(document, { text }));
  return line;
}

/** The buttons of an account, settingsAccountButtons (docs/spec/settings.md#plugin-page). */
export function plugAccountButtons(children) {
  const buttons = settingsAccountButtonsElement(document);
  buttons.append(...children);
  return buttons;
}

/** The new-account form of the group Accounts, settingsAccountNew, whose kind select stands in settingsAccountKindBox (docs/spec/settings.md#plugin-page). */
export function plugAccountNew([idField, kindSelect, add]) {
  const kind = settingsAccountKindBoxElement(document);
  kind.append(kindSelect);
  const fresh = settingsAccountNewElement(document);
  fresh.append(idField, kind, add);
  return fresh;
}
