// The plugin components of the settings tab: the rows, heads, actions, cards and account parts of the plugin pages
// (docs/spec/settings.md#plugins). Each draws the markup of the settings design with the classes of settings.css; the plugin pages
// compose these components and create no element of their own.
import { mark } from "./commands.js";
import { controlsChipElement, controlsChipTextElement, controlsHelpLineElement, controlsHelpTextElement, controlsRowNameElement, formHelp, formHelpText, formCaption } from "./components-form.js";
import { designIcon } from "./icons.js";
import { settingsAccountKeyElement, settingsAccountModelElement, settingsAccountModelsElement, settingsAccountButtonsElement, settingsAccountElement, settingsAccountHeadElement, settingsAccountKindBoxElement, settingsAccountKindElement,
  settingsAccountNameElement, settingsAccountNewElement, settingsPluginHeadElement, settingsPluginLabElement,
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

/** The key of a provider account, settingsAccountKey: its masked field and its buttons Set and Clear (docs/spec/plugins.md#custom-providers). */
export function plugAccountKey(children) {
  const el = settingsAccountKeyElement(document);
  el.append(...children);
  return el;
}

/** The model mapping of a provider account, settingsAccountModels: its rows and the add model button (docs/spec/plugins.md#model-mapping). */
export function plugAccountModels(children) {
  const el = settingsAccountModelsElement(document);
  el.append(...children);
  return el;
}

/** One row of a model mapping, settingsAccountModel, named by its row number from 1; its alias stands in settingsAccountKindBox. */
export function plugAccountModel({ row, alias, children }) {
  const el = settingsAccountModelElement(document, { name: "core.settings-tab.account-model", label: `${row}번 줄` });
  el.dataset.item = String(row);
  const box = settingsAccountKindBoxElement(document);
  box.append(alias);
  el.append(box, ...children);
  return el;
}

/** The new-account form of the group Accounts, settingsAccountNew, whose kind select stands in settingsAccountKindBox (docs/spec/settings.md#plugin-page). */
export function plugAccountNew([idField, kindSelect, ...rest]) {
  const kind = settingsAccountKindBoxElement(document);
  kind.append(kindSelect);
  const fresh = settingsAccountNewElement(document);
  // The key field of a provider stands between the kind select and the button Add (docs/spec/plugins.md#accounts).
  fresh.append(idField, kind, ...rest);
  return fresh;
}
