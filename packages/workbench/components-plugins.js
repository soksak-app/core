// The plugin components of the settings tab: the rows, heads, actions, cards and account parts of the plugin pages
// (docs/spec/settings.md#plugins). Each draws the markup of the settings design with the classes of settings.css; the plugin pages
// compose these components and create no element of their own.
import { mark } from "./commands.js";
import { controlsSectionDescriptionElement } from "./components-form.js";
import { designIcon } from "./icons.js";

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
  return element("span", "set-plugin-row__name", text);
}

/** The lead of a plugin row: the letter icon and the head, which the row sets in its first column (docs/spec/settings.md#plugins). */
export function plugLead(children) {
  const lead = element("div", "set-plugin-row__lead");
  lead.append(...children);
  return lead;
}

/** The name line of a plugin row: the name and its badges, on one line (docs/spec/settings.md#plugins). */
export function plugLab(children) {
  const lab = element("div", "set-plugin-row__lab");
  lab.append(...children);
  return lab;
}

/** The meta line of a plugin row: its category, its package or key and its version, in one line (docs/spec/settings.md#plugins). */
export function plugMeta(text) {
  return element("p", "set-plugin-meta", text);
}

/** The head of a plugin row: the name line, the meta line and the message of its operation (docs/spec/settings.md#plugins). */
export function plugHead(children) {
  const head = element("div", "set-plugin-row__head");
  head.append(...children);
  return head;
}

/** The actions of a plugin row (docs/spec/settings.md#plugins). */
export function plugActions(children) {
  const actions = element("div", "set-plugin-row__actions");
  actions.append(...children);
  return actions;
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

/** The toolbar of Installed: the search, the filter and, after the free room of the line, the trailing children, in one wrapping
 * line (docs/spec/settings.md#plugins). */
export function plugTool(children, trailing) {
  const tool = element("div", "set-tool");
  tool.append(...children, element("span", "set-tool__fill"), ...trailing);
  return tool;
}

/** The title and the text of the card of Installed that opens Browse: the bold title, then the text (docs/spec/settings.md#plugins). */
export function plugBrowseText(title, text) {
  const el = element("div", "set-browse-card__text");
  const name = element("strong", "set-browse-card__title", title);
  el.append(name, text);
  return el;
}

/** The warning line of a plugin row that lacks a dependency: the warn icon before its text, in the warn color (docs/spec/settings.md#plugin-page). */
export function plugWarn(text) {
  const el = element("div", "set-help set-help--warn", text);
  el.insertAdjacentHTML("afterbegin", designIcon("badge-warn"));
  return el;
}

/** The card of Installed that opens Browse (docs/spec/settings.md#plugins). */
export function plugBrowseCard(children) {
  const card = element("div", "set-browse-card");
  card.append(...children);
  return card;
}

/** The head of Browse: the search, the switch that hides the installed plugins and the count (docs/spec/settings.md#plugins). */
export function plugBrowseHead(children) {
  const head = element("div", "set-browse-head");
  head.append(...children);
  return head;
}

/** The control of the removal of a plugin, with its buttons (docs/spec/settings.md#plugin-page). */
export function plugRemoval(children) {
  const wrap = element("div", "set-removal");
  wrap.append(...children);
  return wrap;
}

/** One read-only chip of a plugin, such as a section name: the Chip of a section, in the text color of .c-chip (docs/spec/settings.md#plugin-page). */
export function plugChip(text) {
  return element("span", "set-chip", text);
}

/** The line of the plugins that a plugin before installation requires (docs/spec/settings.md#plugin-page). */
export function plugNeeds(children) {
  const needs = element("span", "set-needs");
  needs.append(...children);
  return needs;
}

/** One required plugin, named with its badge (docs/spec/settings.md#plugin-page). */
export function plugNeed(name, badge) {
  const el = element("span", "set-need", name);
  el.append(badge);
  return el;
}

/** The line under the box of a plugin before installation (docs/spec/settings.md#plugin-page). */
export function plugAfter(text) {
  // The line is the paragraph of a section description, controlsSectionDescription of the spec, that stands apart from the box above.
  const line = controlsSectionDescriptionElement(document, { text });
  line.classList.add("set-group__desc--after");
  return line;
}

/** One account of a plugin, with its expose name and its account id (docs/spec/settings.md#plugin-page). */
export function plugAccount({ id, children }) {
  const el = element("div", "set-account");
  el.dataset.expose = "core.settings-tab.account";
  el.dataset.account = id;
  el.append(...children);
  return el;
}

/** The line of an account: its identifier, its kind and its login state (docs/spec/settings.md#plugin-page). */
/** The head of an account row: its name, its kind value and its login badge (docs/spec/settings.md#plugin-page). */
export function plugAccountHead(children) {
  const head = element("div", "set-account__head");
  head.append(...children);
  return head;
}

/** The name of an account in the mono font (docs/spec/settings.md#plugin-page). */
export function plugAccountName(text) {
  return element("span", "set-account__name", text);
}

/** The kind value of an account in the mono font, whose tooltip is the label of the kind (docs/spec/settings.md#plugin-page). */
export function plugAccountKind(value, label) {
  const el = element("span", "set-account__kind", value);
  el.title = label;
  return el;
}

/** The error of a failed status run of an account, under its line (docs/spec/plugins.md#accounts). */
export function plugAccountError(text) {
  return element("p", "set-help set-help--err", text);
}

/** The buttons of an account (docs/spec/settings.md#plugin-page). */
export function plugAccountButtons(children) {
  const buttons = element("div", "set-account__buttons");
  buttons.append(...children);
  return buttons;
}

/** The new-account form of the group Accounts (docs/spec/settings.md#plugin-page). */
export function plugAccountNew(children) {
  const fresh = element("div", "set-account set-account--new");
  fresh.append(...children);
  return fresh;
}
