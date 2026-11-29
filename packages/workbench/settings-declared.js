// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component (settings-components.js).
import { THEMES, debugOn, missingPluginValue, pluginsOfCategory, schemeOf } from "./settings.js";
import declaration from "./workbench.json" with { type: "json" };
import * as set from "./settings-components.js";
import { badge, button, editable, row, scopeMarks, toggle as controlToggle } from "./settings-controls.js";
import { lookPreviewBox, setupActions, setupControl, themeGridOf } from "./components-pages.js";
import { plugWarn } from "./components-plugins.js";
import { hideTabError, recordTabError, showTabError } from "./settings-errors.js";
import { folderControl } from "./settings-pages.js";
import { ruleAfter } from "./settings-rules.js";
import { setsList } from "./settings-sets.js";
import { setupParts } from "./setup-exposure.js";
import { missingKinds } from "./setup-parts.js";
import { setupStateBadge } from "./setup-badge.js";
import { accounts } from "./accounts-exposure.js";
import { accountPluginRow, browseHeadRows, browseListRows, installedListRows, pluginHeadRows } from "./settings-plugins.js";
import { declaredOrderRows, workspaceSideSection } from "./settings-sides.js";
import { SIDE_NAMES } from "./window-sidebars.js";
import { pluginUnits } from "./environment.js";
import { registry } from "./exposure.js";
import { secretStateOf, shownValue, writeScope } from "./settings-state.js";

/** The options of a choice item, [value, label] in the declared order. */
const optionsOf = (item) => item.values.map(({ value, label }) => [value, label]);

/** The labels of the values of a choice item, by value, for the scope marks of its row. */
const labelsOf = (item) => Object.fromEntries(optionsOf(item));

/** The names of the sides of an Order item (docs/spec/settings.md#dependency-and-validation-rules). */

/**
 * The followed sources of the data components, by status name. A source is a status of core or of a plugin, read through the one path
 * that every status reader uses (registry.observe): the first read starts to follow the status, and each later value redraws the tab.
 * A source that no surface publishes yet has the value null and draws no entry.
 */
const followed = new Map();

/**
 * The last value of each status that the shown plugin page reads, by status name: the statuses that the plugin declares, which its
 * surfaces send. A status that no surface sent has no value here.
 */
const pluginValues = new Map();
let watchedPlugin = null;
let stopWatches = [];

/**
 * Follows the statuses that the data items of the declared pages of plugin read, while its plugin page is shown, and calls changed after
 * each value that a surface sends; plugin null ends the watches. Showing the same plugin again keeps its watches.
 */
export function showPluginSources(plugin, changed) {
  if (plugin === watchedPlugin) return;
  for (const stop of stopWatches) stop();
  stopWatches = [];
  pluginValues.clear();
  watchedPlugin = plugin;
  if (plugin === null) return;
  // default: a plugin that is not loaded has no unit and so no data item to follow.
  const pages = pluginUnits().find((unit) => unit.id === plugin)?.settings ?? [];
  const names = new Set(pages.flatMap((page) => page.sections.flatMap((section) => section.items.flatMap((item) =>
    item.source === undefined ? [] : [item.source]))));
  for (const name of names) {
    stopWatches.push(registry.observe(name, undefined, (value) => {
      // The observation starts with null while no surface sends the status, which the page already draws as no value.
      if (value === null && !pluginValues.has(name)) return;
      pluginValues.set(name, value);
      changed();
    }));
  }
}

const isText = (value) => typeof value === "string";
// An entry with a member that the form does not name is outside the form (docs/spec/settings.md#declarations).
const isList = (value, members, row) => Array.isArray(value) && value.every((entry) => entry !== null && typeof entry === "object"
  && Object.keys(entry).every((name) => members.includes(name)) && row(entry));

/** The value form of a plugin status for each data component (docs/spec/settings.md#controls), as the text of its form. */
const PLUGIN_FORMS = {
  Badge: ["[{label, tone}] with a tone of ok, warn, acc or neutral",
    (value) => isList(value, ["label", "tone"], (entry) => isText(entry.label) && ["ok", "warn", "acc", "neutral"].includes(entry.tone))],
  Chip: ["[{value, label}] with a text or number value and a text label",
    (value) => isList(value, ["value", "label"], (entry) => (isText(entry.value) || Number.isFinite(entry.value)) && isText(entry.label))],
  Status: ["[{id, label, path, state}] of texts with a state of ok, diff, missing or error",
    (value) => isList(value, ["id", "label", "path", "state"], (entry) => isText(entry.id) && isText(entry.label) && isText(entry.path) && Object.hasOwn(PLUGIN_STATE_BADGES, entry.state))],
};

/**
 * The current value of the source of an item; null when the source gives no value. A plugin item reads the status of its plugin, which a
 * surface sends: a value outside the form of the component shows its error through the error display path and draws as no value, until a
 * value of the form withdraws the error.
 */
function sourceOf(item) {
  if (item.plugin !== undefined) {
    // default: a status that no surface of the plugin sent gives no value.
    const value = pluginValues.get(item.source) ?? null;
    const where = `settings-source:${item.source}`;
    const [form, valid] = PLUGIN_FORMS[item.component];
    if (value !== null && !valid(value)) {
      showTabError(where, `plugin ${item.plugin} status ${item.source}: the ${item.component} reads ${form}, it has ${JSON.stringify(value)}`);
      return null;
    }
    hideTabError(where);
    return value;
  }
  const read = sources.get(item.source);
  if (!read) throw new Error(`settings source ${item.source} has no reader`);
  return read();
}

// The host status core.setup: its value is {parts, running}, and the status of the setup parts is the parts list of that value.
registerSource("core.setup", () => setupParts.status());

/** The state badges of a source: each value is {label, tone}. A source that gives null draws no badge. */
// default: a source whose status is not loaded yet has no rows.
const badges = (item) => set.chipRow((sourceOf(item) ?? []).map(({ label, tone }) => set.badge({ text: label, tone })));

/** The state badges of a row of a plugin status, by its state (docs/spec/settings.md#controls). */
const PLUGIN_STATE_BADGES = {
  ok: { text: "설치됨", tone: "ok", icon: "badge-ok" },
  diff: { text: "다름", tone: "warn", icon: "badge-warn" },
  missing: { text: "없음", tone: "warn", icon: "badge-warn" },
  error: { text: "오류", tone: "warn", icon: "badge-warn" },
};

/** The row of a plugin status: its label, its path, its state badge, and the item command button with its id while the state is not ok. */
function pluginStatusRow(source, row, command) {
  const badge = PLUGIN_STATE_BADGES[row.state];
  const key = `${source}:${row.id}`;
  return { key, badge, title: row.label, path: row.path, action: row.state === "ok" ? undefined : { label: "고치기", command, params: { id: row.id } } };
}

/** The row of a setup part: its name, its file, its state badge, and the action that installs it when it is missing. */
function partRow(part, command) {
  const name = SETUP_NAMES[part.part];
  if (name === undefined) throw new Error(`setup part ${part.part} has no name`);
  const where = `setup:${part.part}:${part.file}`;
  if (part.state === "error") showTabError(where, part.error);
  else hideTabError(where);
  return {
    key: where, badge: setupStateBadge(part), title: name, path: part.file,
    action: part.state === "missing" ? { label: "고치기", command, params: { parts: [part.part] }, expose: "core.settings-tab.setup-install" } : undefined,
  };
}

/** The name of a setup part (docs/spec/settings.md#agents). */
const SETUP_NAMES = { path: "명령 경로", skill: "스킬", mcp: "MCP 등록", hook: "훅" };

/** Whether a part differs: the producer reports a missing part whose reason is differs or `<kind> differs` (docs/spec/cli.md#setup-parts). */
const differs = (part) => part.state === "missing" && part.reason?.endsWith("differs") === true;

/**
 * Whether a part is missing and shows the error None: a missing part that is not a differing file and whose path is not disabled
 * (docs/spec/settings.md#agents). Its badge has the error tone, and its error goes through the error display path.
 */
const isMissingError = (part) => part.state === "missing" && !differs(part) && !(part.part === "path" && part.enabled === false);

/** The row of one setup part: its state, its file, and its action, which runs the install or change command of the item (docs/spec/settings.md#agents). */
function setupRow(part, { install, change }) {
  const where = `setup:${part.part}:${part.file}`;
  // The label and the tone come from the one table of setupStateBadge (docs/spec/settings.md#agents).
  const { text, tone, icon } = setupStateBadge(part);
  if (part.state === "error") showTabError(where, part.error);
  else if (isMissingError(part)) recordTabError(where, `${SETUP_NAMES[part.part]} 없음`);
  else hideTabError(where);
  const state = badge(text, tone, { iconName: icon });
  const actions = [];
  if (part.part === "path" && typeof part.enabled === "boolean") {
    actions.push(button(part.enabled ? "끄기" : "켜기", {
      expose: "core.settings-tab.setup-change", command: change, params: { part: "path", enabled: !part.enabled }, key: where, variant: "sm",
    }));
  } else if ((part.part === "skill" || part.part === "mcp") && part.state === "missing") {
    actions.push(button(differs(part) ? "고치기" : "설치", {
      expose: "core.settings-tab.setup-install", command: install, params: { parts: [part.part] }, key: where, variant: "sm",
    }));
  }
  const control = setupControl([state, set.caption(part.file)]);
  const el = row({ label: SETUP_NAMES[part.part], control, key: where, extras: actions });
  el.dataset.expose = "core.settings-tab.setup";
  return el;
}

/** The name of a setup part, and the state label of its state (docs/spec/settings.md#agents). */
const SETUP_NAMES = { path: "명령 경로", skill: "스킬", mcp: "MCP 등록", hook: "훅" };
const SETUP_STATES = { ok: ["설치됨", "ok"], missing: ["없음", "warn"] };

/** Whether a part differs: the producer reports a missing part whose reason is differs or `<kind> differs` (docs/spec/cli.md#setup-parts). */
const differs = (part) => part.state === "missing" && part.reason?.endsWith("differs") === true;

/** The row of one setup part: its state, its file, and its action, which runs the install or change command of the item (docs/spec/settings.md#agents). */
function setupRow(part, { install, change }) {
  const where = `setup:${part.part}:${part.file}`;
  let state;
  if (part.state === "error") {
    state = statusBadge("오류", "warn");
    showTabError(where, part.error);
  } else {
    hideTabError(where);
    if (part.part === "path" && part.enabled === false) state = statusBadge("사용 안 함", "neutral");
    else if (differs(part)) state = statusBadge("다름", "warn");
    else state = statusBadge(...SETUP_STATES[part.state]);
  }
  const actions = [];
  if (part.part === "path" && typeof part.enabled === "boolean") {
    actions.push(actionButton(part.enabled ? "끄기" : "켜기", {
      expose: "core.settings-tab.setup-change", command: change, params: { part: "path", enabled: !part.enabled }, key: where, variant: "sm",
    }));
  } else if ((part.part === "skill" || part.part === "mcp") && part.state === "missing") {
    actions.push(actionButton(differs(part) ? "고치기" : "설치", {
      expose: "core.settings-tab.setup-install", command: install, params: { parts: [part.part] }, key: where, variant: "sm",
    }));
  }
  const control = element("span", "set-setup");
  control.append(state, element("span", "set-caption", part.file));
  const el = row({ label: SETUP_NAMES[part.part], control, key: where, extras: actions });
  el.dataset.expose = "core.settings-tab.setup";
  return el;
}

/**
 * The components of the set, each returning the control of the row, whether it takes the whole row, and the labels of its values for the
 * scope marks. A component of a stored setting (`key`) runs `core.settings.change {key, value, scope}`, or `core.settings.theme` for Theme.
 */
/** The warning line under a choice whose value equals its warnIf, which names the value that warns (docs/spec/settings.md#declarations). */
function warnMarks(item) {
  if (item.warnIf === undefined || item.key === undefined || shownValue(item.key) !== item.warnIf) return [];
  return [plugWarn(item.warn)];
}

// A secret key names its plugin before the first dot; the command key is the rest (docs/spec/settings.md#secret-settings).
function secretControl(item, disabled) {
  const plugin = item.key.slice(0, item.key.indexOf("."));
  return set.secretField({ key: item.key.slice(plugin.length + 1), plugin, state: secretStateOf(item.key), label: item.label, disabled });
}

const COMPONENTS = {
  // A Toggle with a command and no key is the debug switch: it shows the performance trace and runs its declared command, and its row is the key debug
  // (docs/spec/settings.md#pages).
  Toggle: (item, disabled) => (item.command !== undefined
    ? { control: controlToggle("debug", debugOn(), { command: item.command, params: {}, valueName: "on", label: item.label, expose: "core.settings-tab.debug" }), rowKey: "debug" }
    : { control: set.toggle({ key: item.key, now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }) }),
  Segmented: (item, disabled) => ({
    control: set.segmented({ key: item.key, options: optionsOf(item), now: shownValue(item.key), icons: item.icons, disabled, scope: writeScope() }),
    labels: labelsOf(item),
    marks: warnMarks(item),
  }),
  Select: (item, disabled) => (item.category === undefined ? {
    control: set.select({ key: item.key, options: optionsOf(item), now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }),
    labels: labelsOf(item),
    marks: warnMarks(item),
  } : categorySelect(item, disabled)),
  Text: (item, disabled) => (item.kind === "secret" ? { control: secretControl(item, disabled) } : {
    control: set.text({ key: item.key, now: String(shownValue(item.key)), kind: item.kind, placeholder: item.placeholder,
      // default: an address item has no maximum length.
      maxLength: item.maxLength ?? null, label: item.label, disabled, scope: writeScope() }),
  }),
  Number: (item, disabled) => ({
    control: set.number({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step, unit: item.unit,
      label: item.label, disabled, scope: writeScope() }),
  }),
  Slider: (item, disabled) => ({
    control: set.slider({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step, unit: item.unit, label: item.label,
      disabled, scope: writeScope() }),
  }),
  // default: a Search without a shortcut shows no hint (docs/spec/settings.md#controls).
  // A Search of a plugin page is its own field, keyed by its command; the menu search field core.settings-tab.find is the core one.
  Search: (item) => ({ control: set.search({ placeholder: item.placeholder ?? item.label, command: item.command,
    expose: item.plugin === undefined ? "core.settings-tab.find" : "core.settings-tab.item-search", key: item.plugin === undefined ? null : item.command,
    kbd: item.shortcut === undefined ? null : set.shortcutText(item.shortcut) }) }),
  Badge: (item) => ({ control: badges(item) }),
  Chip: (item) => {
    // default: a Chip without remove has no × on its chips; remove is a boolean, and × runs the item command with the value of the chip.
    const removable = item.remove === true;
    // A Chip with source takes its {value, label} list from the source; a source that gives null draws no chip.
    // default: a source whose status is not loaded yet has no rows.
    const options = item.source === undefined ? optionsOf(item) : (sourceOf(item) ?? []).map(({ value, label }) => [value, label]);
    // The chips take the whole row under the label, as the chips of the design (.c-row.wide .c-chips).
    return { control: set.chipRow(options.map(([value, label]) => set.chip({ text: label, key: String(value),
      remove: removable ? { command: item.command, params: { value } } : null }))), wide: true };
  },
  // An Order with row controls is the side list of the design, whose rows stand directly in the card of the section and are drawn again
  // for a change of its key; an Order without them is the .c-order box in a wide row (docs/spec/settings.md#order-rows).
  Order: (item, disabled) => {
    const args = { key: item.key, now: shownValue(item.key), labels: SIDE_NAMES, disabled, scope: writeScope() };
    if (item.rowControls === undefined) return { control: set.order(args), wide: true };
    const list = set.sideList({ ...args, ...declaredOrderRows(item) });
    list.dataset.row = item.key;
    return { rows: [list] };
  },
  Folder: (item, disabled) => ({ control: folderControl(item.key, disabled, item.command) }),
  Theme: () => ({ control: themeGridOf(THEMES, { mode: schemeOf(shownValue("mode")), now: shownValue("theme"), scope: writeScope() }), wide: true }),
  Button: (item) => ({
    control: set.button({ label: item.label, variant: item.variant, size: item.size, icon: item.icon,
      iconOnly: item.icon !== undefined && item.iconOnly === true, disabled: item.disabled === true, command: item.command }),
  }),
  Status: (item) => {
    const [command] = item.commands;
    if (item.plugin !== undefined) {
      // A plugin status is a list of {id, label, path, state}; a status that gives null has no rows.
      // default: a source whose status is not loaded yet has no rows.
      const rows = (sourceOf(item) ?? []).map((row) => pluginStatusRow(item.source, row, command));
      // A Status without rows draws no list: the bordered box of the design holds rows, and an empty box is a line the design does not show.
      return { control: rows.length === 0 ? null : set.status({ rows, expose: "core.settings-tab.status-row" }), wide: true };
    }
    // The parts of the value of core.setup; a source that gives null has no parts.
    // default: a source whose status is not loaded yet has no parts.
    const parts = sourceOf(item)?.parts ?? [];
    return { control: set.status({ rows: parts.map((part) => partRow(part, command)) }), wide: true };
  },
  // The agent setup status: the parts of the machine, one row each, and the summary with the check and install-all buttons. The commands of
  // the item are check, install and change, by position (docs/spec/settings.md#agents).
  SetupStatus: (item) => {
    const [check, install, change] = item.commands;
    // The value of core.setup holds the parts; a source that gives null has no parts.
    // default: a source whose status is not loaded yet has no parts.
    const parts = sourceOf(item)?.parts ?? [];
    const warn = parts.filter((part) => part.state !== "ok").length;
    const summary = warn ? badge(`${parts.length}개 중 ${warn}개가 다름`, "warn", { iconName: "badge-warn" }) : badge("모두 설치됨", "ok");
    const rows = parts.map((part) => setupRow(part, { install, change }));
    if (rows.length === 0) rows.push(set.caption("이 컴퓨터에서 설정할 에이전트 항목이 없습니다."));
    const kinds = missingKinds(parts);
    const actions = setupActions([
      summary,
      button("다시 확인", { expose: "core.settings-tab.setup-check", command: check, params: {}, variant: "sm" }),
      button("모두 설치", { expose: "core.settings-tab.setup-install-all", command: install, params: { parts: kinds }, disabled: kinds.length === 0, variant: "primary" }),
    ]);
    return { control: set.setupList([...rows, actions]), wide: true };
  },
  // The head and the list of the page Installed draw their own rows, as the design draws them without a row of the item.
  PluginHead: (item) => ({ rows: pluginHeadRows(item.commands) }),
  // The sets page: the list with the editor of the edited set under its row, the button New set and the override chip (docs/spec/settings.md#sidebar-sets).
  SetList: () => ({ rows: [setsList()] }),
  InstalledList: (item) => ({ rows: installedListRows(item.commands) }),
  // The head and the rows of the page Browse draw their own rows, and run the commands of their items by position.
  BrowseHead: (item) => ({ rows: browseHeadRows(item.commands) }),
  BrowseRow: (item) => ({ rows: browseListRows(item.commands) }),
  // The accounts of every shown plugin that declares them, one AccountList for each plugin (docs/spec/settings.md#agents).
  AccountList: (item) => {
    const status = sourceOf(item);
    // default: a status that is not loaded yet lists no plugin.
    const rows = (status?.plugins ?? []).map((entry) => accountPluginRow(entry.plugin, entry.accounts, item.commands));
    return { control: set.accountsList(rows), wide: true };
  },
  // The agent setup status: the parts of the machine, one row each, and the summary with the check and install-all buttons. The commands of
  // the item are check, install and change, by position (docs/spec/settings.md#agents).
  SetupStatus: (item) => {
    const [check, install, change] = item.commands;
    const parts = sourceOf(item);
    const warn = parts.filter((part) => part.state !== "ok").length;
    const summary = warn ? statusBadge(`${parts.length}개 중 ${warn}개가 다름`, "warn", { iconName: "badge-warn" }) : statusBadge("모두 설치됨", "ok");
    const rows = parts.map((part) => setupRow(part, { install, change }));
    if (rows.length === 0) rows.push(element("p", "set-caption", "이 컴퓨터에서 설정할 에이전트 항목이 없습니다."));
    const kinds = missingKinds(parts);
    const actions = element("div", "set-actions");
    actions.append(
      summary,
      actionButton("다시 확인", { expose: "core.settings-tab.setup-check", command: check, params: {}, variant: "sm" }),
      actionButton("모두 설치", { expose: "core.settings-tab.setup-install-all", command: install, params: { parts: kinds }, disabled: kinds.length === 0, variant: "primary" }),
    );
    const control = element("div", "set-setups");
    control.append(...rows, actions);
    return { control, wide: true };
  },
  // The accounts of every shown plugin that declares them, one AccountList for each plugin (docs/spec/settings.md#agents).
  AccountList: (item) => {
    const status = sourceOf(item);
    const control = element("div", "set-accounts-list");
    for (const entry of status?.plugins ?? []) control.append(accountPluginRow(entry.plugin, entry.accounts, item.commands));
    return { control, wide: true };
  },
};

/**
 * A category select: the loaded and enabled plugins of the category by name, and the empty choice while the setting has no value. A
 * value that names no plugin of the category shows the badge that names the value as required (docs/spec/settings.md#plugins).
 */
function categorySelect(item, disabled) {
  const now = shownValue(item.key);
  const plugins = pluginsOfCategory(item.category).map(({ id, name }) => [id, name]);
  // default: docs/spec/settings.md#plugins, a plugin setting without a value shows the empty choice.
  const options = now === undefined ? [["", "선택"], ...plugins] : plugins;
  const missing = missingPluginValue(item.key);
  return {
    // default: a select without a stored value shows an empty value.
    control: set.select({ key: item.key, options, now: now ?? "", label: item.label, disabled, scope: writeScope() }),
    labels: Object.fromEntries(plugins),
    marks: missing === undefined ? [] : [set.badge({ text: `${missing} 필요`, tone: "warn" })],
  };
}

/** The item of a plugin page with its key and its dependency under the plugin id, as the store keeps the plugin settings. */
function pluginItem(item, plugin) {
  const named = { ...item };
  if (item.key !== undefined) named.key = `${plugin}.${item.key}`;
  if (item.dependsOn !== undefined) named.dependsOn = `${plugin}.${item.dependsOn}`;
  named.plugin = plugin;
  return named;
}

/**
 * The rows of one item, drawn with its component: the one row of its control, or the rows that a component draws itself, as the head and
 * the list of Installed do. A dependent item is indented and disabled while its parent is off.
 */
function itemRows(item) {
  const draw = COMPONENTS[item.component];
  if (!draw) throw new Error(`component ${item.component} is not in the component set`);
  const stored = item.key !== undefined;
  // default: an item without dependsOn has no parent, and the declaration omits the member, so it reads as null.
  const depends = item.dependsOn ?? null;
  const disabled = (stored && !editable(item.key)) || (depends !== null && shownValue(depends) === false);
  // default: a component without marks of its own adds none to the scope marks of its row.
  const drawn = draw(item, disabled);
  if (drawn.rows !== undefined) {
    for (const el of drawn.rows) el.dataset.component = item.component;
    return drawn.rows;
  }
  const { control, wide = false, labels = null, marks = [] } = drawn;
  // default: an item without a key keeps no key on its row and has no scope marks; a component may name the row key of its item.
  const key = drawn.rowKey ?? (stored ? item.key : null);
  const el = row({
    label: item.label, description: item.description, control, key, wide, indent: depends !== null,
    extras: [...(stored ? scopeMarks(item.key, item.label, labels, item.unit) : []), ...marks],
  });
  el.dataset.component = item.component;
  return [el];
}

/** The row of the stored setting `local` of a plugin, drawn from the first item of its settings pages that declares the key. */
export function pluginItemRow(plugin, pages, local) {
  for (const page of pages) {
    for (const section of page.sections) {
      const found = section.items.find((item) => item.key === local);
      if (found) return itemRow(found, plugin);
    }
  }
  throw new Error(`plugin ${plugin} declares no settings item of the key ${local}`);
}

/** The sections of a declared page, each a group of its rows. An item that its component refuses refuses the whole page, and the error
 * names the page, the section, the item and the reason. The page of a plugin names its keys without the plugin id, and plugin is that
 * id; a core page has none. */
export function declaredPage(page, { plugin = null } = {}) {
  return page.sections.map((section) => {
    // The core sidebar order is the side list of the design with its caption line of shortcuts under the card (docs/spec/settings.md#order-rows).
    if (plugin === null && section.items.some((item) => item.component === "Order" && item.shortcuts === true)) return workspaceSideSection(section);
    if (section.items.some((item) => item.component === "LookPreview")) return set.section({ id: section.id, card: lookPreviewBox() });
    // A section whose item is a LookPreview is the preview card of the design, which replaces its rows (docs/spec/settings.md#pages).
    const rows = section.items.flatMap((item, index) => {
      try {
        return itemRows(plugin === null ? item : pluginItem(item, plugin));
      } catch (error) {
        throw new Error(`settings page ${page.id}, section ${section.id}, item ${index}: ${error.message}`, { cause: error });
      }
    });
    // default: a section without a description draws none (docs/spec/settings.md#declarations).
    // A section with rules draws the line of its violated rule and the fix button of the rule, as the core pages do (docs/spec/settings.md#controls).
    return set.section({ id: section.id, label: section.label, description: section.description ?? null, rows, after: section.rules === undefined ? [] : ruleAfter(section) });
  });
}

/** The items of the declared pages of the loaded plugins, each with its key and its dependency under its plugin id. */
const pluginItems = () => pluginUnits().flatMap((unit) => unit.settings.flatMap((page) => page.sections.flatMap((section) =>
  section.items.map((item) => pluginItem(item, unit.id)))));

/**
 * The row of the plugin item that stores key, drawn as its plugin page draws it, for the redraw of a changed key and for a search result
 * (docs/spec/settings.md#performance); null when no declared page of a loaded plugin stores key.
 */
export function pluginKeyRow(key) {
  const item = pluginItems().find((candidate) => candidate.key === key);
  return item === undefined ? null : itemRows(item)[0];
}

/** The keys of the plugin items that depend on one of keys: their rows show the state of that setting, so a change draws them again. */
export const pluginDependents = (keys) => pluginItems().filter((item) => item.dependsOn !== undefined && keys.includes(item.dependsOn)).map((item) => item.key);

/** The declared page of the id in workbench.json, drawn by declaredPage (docs/spec/settings.md#declarations). */
/** The declared commands of the first item of the component on the core page with the id, which a row outside the page runs as well. */
export function declaredItemCommands(id, component) {
  const page = declaration.settingsPages.find((item) => item.id === id);
  const item = page?.sections.flatMap((section) => section.items).find((entry) => entry.component === component);
  if (!item) throw new Error(`settings page ${id} declares no ${component}`);
  return item.commands;
}

export function declaredPageOf(id) {
  const page = declaration.settingsPages.find((item) => item.id === id);
  if (!page) throw new Error(`settings page ${id} is not declared`);
  return declaredPage(page);
}

// The sources of the declared agents page: the setup parts and the accounts that the page shows (docs/spec/settings.md#agents).
registerSource("core.accounts", () => accounts.status());
