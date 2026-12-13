// The settings tab of the window (docs/spec/settings.md). The tab is a tab of the main window: mountSettingsTab draws its content into the
// container that the tab strip gives it, and the tab keeps its page, its search, its plugin and its edited set while the window lives.
//
// The modules: settings-state.js (the state of the tab), settings-rows.js (the core rows), settings-controls.js (the standard controls and
// the scope marks), settings-pages.js, settings-sides.js, settings-sets.js and settings-plugins.js (the pages), settings-search.js (the
// search) and settings-toast.js (the undo toast). This module draws the menu, the page head, the pane and the foot, registers the commands
// of the commands core.settings-tab.*; core.settings.open, core.settings.close and the status core.settings-tab are in core-exposure.js.
//
// The event of the tab is the publication of its state: onSettingsTabFront calls fn(front) when the tab opens, closes or comes to the front,
// and the status core.settings-tab changes with it.
import { registry } from "./exposure.js";
import { commandOf, delegate, mark, run } from "./commands.js";
import { EXPOSURE_ERRORS, ExposureError } from "@soksak/plugin-api";
import { ALL_ROWS, CHOICE_KEYS, MENU, ORDER_KEYS, SIDE_KEYS, STORED_KEYS, THEME_KEYS, choicesOf, pageOf, ruledSections, sectionsOf } from "./settings-rows.js";
import { editable } from "./settings-controls.js";
import { badge, backLink, foot, mainColumn, menu, menuGroup, navButton, pageHead, pane, search as searchField, settingsMenuCountElement, settingsMenuDotElement, shortcutText } from "./settings-components.js";
import { state, setScope, projectSelected, projectTitle, projectFolder, shownValue, BROWSE_CATEGORIES } from "./settings-state.js";
import { headScope, scopeSegment, setupWarnings } from "./settings-pages.js";
import { setRowOf } from "./settings-sets.js";
import { accountsRegion, installedBadge, pluginMenuItems, pluginPage } from "./settings-plugins.js";
import { searchPage, searchResults } from "./settings-search.js";
import { tabErrors } from "./settings-errors.js";
import { dismissUndo, onUndoChange, showUndo, undoAction, undoElement, undoState } from "./settings-toast.js";
import { DEBUG_KEYS, ORDERS, defaults, missingPluginKeys, onSettingsChange, overridden, pluginsOfCategory, scopedValue, settingDefinitions } from "./settings.js";
import { setupParts } from "./setup-exposure.js";
import { accounts } from "./accounts-exposure.js";
import { pluginOperations } from "./installed-plugins.js";
import { pluginAccounts, pluginUnits } from "./environment.js";
import { restoreScroll, scrollPositions } from "./scroll-keep.js";
import { coreRowFor, ruledSection, workspaceSidebarSection } from "./settings-pages.js";
import { pluginDependents, pluginKeyRow, showPluginSources, declaredPageOf } from "./settings-declared.js";
import { pluginSideSection, workspaceSideRow, workspaceSideSection } from "./settings-sides.js";
import { SIDE_NAMES } from "./window-sidebars.js";
import { showTabError } from "./settings-errors.js";

/** The pages that the menu shows, in order, and the two plugin pages that are not core pages. */
const PLUGIN_LIST_PAGES = ["installed", "browse"];
/** The filters of Installed (docs/spec/settings.md#plugins). */
const FILTERS = ["all", "active", "disabled", "updates", "problems"];
const BROWSE_MAKERS = ["all", "official", "community"];
const BROWSE_SORTS = ["installs", "updated", "name"];
/** The rows that one press of More adds to Browse (docs/spec/settings.md#plugins). */
const BROWSE_PAGE = 30;

/** The element of the tab, or null while the tab is not mounted. */
let root = null;
/** Whether the settings tab is in front. */
let front = false;
/** Whether the window has its settings tab: the tab stays open while the work screen is in front (docs/spec/settings.md#opening-and-closing). */
let open = false;
/** The values of the settings at the last draw, which tell the changed setting and its old value for the undo toast. */
let snapshot = null;
/** Whether a change that this tab makes by the undo button runs, so that it shows no toast of its own. */
let reverting = false;
const frontListeners = new Set();
/** Receives the status of the tab at each publication, given by installSettingsTab. */
let statusSink = null;
let installed = false;

/** Whether the settings tab is in front (docs/spec/settings.md#opening-and-closing). */
/** The front of the tab last published to the front listeners. */
let publishedFront = false;

export const settingsTabFront = () => front;

/** Whether the window has its settings tab, in front or behind the work screen. */
export const settingsTabOpen = () => open;

/** Calls fn(front) when the tab opens, closes or comes to the front. It returns the function that removes fn. */
export function onSettingsTabFront(fn) {
  if (typeof fn !== "function") throw new TypeError("settings tab listener must be a function");
  frontListeners.add(fn);
  return () => frontListeners.delete(fn);
}

/** Publishes the state of the tab to the status listeners, and the front to the front listeners when it changed. */
function publish() {
  if (statusSink !== null) statusSink(statusOf());
  if (front !== publishedFront) {
    publishedFront = front;
    for (const fn of frontListeners) fn(front);
  }
}

/** Draws the tab again when it is mounted. */
export function redrawSettingsTab() {
  if (root !== null) draw();
}

/** Opens the tab, or brings it to the front (docs/spec/settings.md#opening-and-closing). */
export function openSettingsTab() {
  open = true;
  front = true;
  draw();
}

/** Closes the tab. The tab strip brings the work screen to the front (docs/spec/settings.md#opening-and-closing). */
export function closeSettingsTab() {
  open = false;
  front = false;
  syncReads();
  publish();
}

/** Brings the work screen to the front while the settings tab stays open behind it. A press on a project tab does this. */
export function sendSettingsTabBack() {
  if (!open || !front) return;
  front = false;
  syncReads();
  publish();
}

/**
 * Draws the content of the tab into container. The container is kept, so the tab draws again when the state changes.
 * The page is built here, when the tab is shown, and not when the window is created (docs/spec/settings.md#performance).
 */
export function mountSettingsTab(container) {
  if (!(container instanceof Element)) throw new TypeError("mountSettingsTab needs an element");
  if (root !== null && root !== container) throw new Error("the settings tab is already mounted in another element");
  // A failed command is shown through the one error display path, and the tab shows the text of the refusal.
  if (root === null) delegate(container, { failed: (error) => showTabError("settings-tab", error.message) });
  root = container;
  draw();
}

/** Takes the values of the settings for the undo toast: each key with the value the tab shows and whether the project overrides it. */
function takeSnapshot() {
  const values = {};
  for (const key of Object.keys(defaults)) values[key] = { shown: scopedValue(key, state.scope), overridden: overridden(key) };
  return values;
}

/** The title of the selected plugin page: the name and the description from the manifest, or from the state when no manifest is loaded. */
function pluginAbout(id) {
  const unit = pluginUnits().find((item) => item.id === id);
  if (unit) return { name: unit.name, description: unit.description };
  const row = pluginOperations.status().plugins.find((item) => item.id === id);
  if (!row) return null;
  return { name: row.name, description: row.description };
}

/** The keys of a plugin page that a project can override: the settings of the plugin and its sidebar links. */
const pluginKeys = (id) => [...Object.entries(settingDefinitions()).filter(([, def]) => def.plugin === id).map(([key]) => key), "links"];

/** The page head: the back link, the title, the description, the scope control and the folder caption (docs/spec/settings.md#page-head). */
function headEl() {
  let title;
  let description;
  let scope = null;
  let back = null;
  if (state.page === "plugin") {
    const about = pluginAbout(state.plugin);
    title = about.name;
    description = about.description;
    back = backLink({ label: state.back === "browse" ? "찾아보기" : "설치된 플러그인", command: "core.settings-tab.back" });
    if (projectSelected()) scope = scopeSegment(pluginKeys(state.plugin));
  } else {
    // The title and the description of a core page are its declaration; <N> in a description is the catalog count (docs/spec/settings.md#page-head).
    const page = pageOf(state.page);
    title = page.title;
    description = page.description.replace("<N>", String(pluginOperations.status().plugins.length));
    scope = headScope(state.page);
  }
  const folder = state.scope === "project" && projectSelected() ? projectFolder() : null;
  const descriptionExpose = state.page === "plugin" ? "core.settings-tab.plugins.about" : null;
  return pageHead({ back, title, description, descriptionExpose, scope, folder });
}

/** The content of the pane: the page in front, or the result of the search (docs/spec/settings.md#pages). */
function paneContent() {
  if (state.page === "look") return declaredPageOf("look");
  if (state.page === "workspace") return declaredPageOf("workspace");
  if (state.page === "sets") return declaredPageOf("sets");
  if (state.page === "behavior") return declaredPageOf("behavior");
  if (state.page === "agents") return declaredPageOf("agents");
  if (state.page === "diag") return declaredPageOf("diag");
  if (state.page === "installed") return declaredPageOf("installed");
  if (state.page === "browse") return declaredPageOf("browse");
  if (state.page === "plugin") {
    if (pluginAbout(state.plugin) !== null) return pluginPage(state.plugin);
    // A plugin page whose plugin left the state shows the list that holds it, and the refusal is shown through the error display.
    showTabError("settings plugin", `plugin ${state.plugin} is not in the plugin state`);
    state.page = "installed";
    state.plugin = null;
    return declaredPageOf("installed");
  }
  throw new Error(`unknown settings page ${state.page}`);
}

/** The menu item of a core or list page: its icon, its name and its badge or count at the end (docs/spec/settings.md#menu). */
function navItem(page, label, iconName, badgeEl, selected) {
  return navButton({
    label, iconName, expose: "core.settings-tab.nav", command: "core.settings-tab.nav", params: { page }, key: `nav:${page}`, selected,
    trailing: badgeEl ? [badgeEl] : [],
  });
}

/** The badge of the menu item of agents: the count of setup parts that are not ok, in warn (docs/spec/settings.md#menu). */
function agentsBadge() {
  const count = setupWarnings();
  return count ? badge({ text: String(count), tone: "warn", title: `${count}개가 다름` }) : null;
}

/** The menu: the search field, the group Settings, the group plugin, and every installed plugin (docs/spec/settings.md#menu). */
function menuEl() {
  const searching = state.find !== "";
  const groups = [];
  const inst = installedBadge();
  const catalog = pluginOperations.status().plugins.length;
  // The end of an item: the setup count of agents, the state of Installed and the catalog count of Browse; the other pages show none.
  const trailing = {
    agents: () => agentsBadge(),
    installed: () => (inst.tone ? badge({ text: inst.text, tone: inst.tone, title: inst.title }) : inst.text === null ? null : settingsMenuCountElement(document, { text: inst.text })),
    browse: () => settingsMenuCountElement(document, { text: String(catalog) }),
  };
  // The groups and their pages are the declared menu (docs/spec/settings.md#menu).
  for (const group of MENU) {
    // default: a page without a trailing control has none.
    groups.push(menuGroup(group.label, group.pages.map((page) => navItem(page.id, page.name, page.icon, trailing[page.id]?.() ?? null, !searching && state.page === page.id))));
  }
  const items = pluginMenuItems();
  if (items.length) {
    // The chevron comes before the name; an enabled plugin shows the dot at the end, a disabled one the badge Off (docs/spec/settings.md#menu).
    groups.push(menuGroup("설정이 있는 플러그인", items.map((row) => navButton({
      label: row.name, iconName: "chevron", expose: "core.settings-tab.plugin-item", command: "core.settings-tab.plugin", params: { plugin: row.id },
      key: `plugin:${row.id}`, selected: !searching && state.page === "plugin" && state.plugin === row.id,
      // default: a loaded plugin that installed.json does not list is enabled.
      trailing: [row.installed?.enabled ?? true ? settingsMenuDotElement(document, { name: "core.settings-tab.dot", label: "사용 중", item: `plugin:${row.id}` }) : badge({ text: "꺼짐" })],
    }))));
  }
  // The search field is the Search of the design, with the search icon at its start (docs/spec/settings.md#menu).
  return menu(searchField({ placeholder: "설정 찾기", now: state.find, kbd: shortcutText("core.settings-tab.find.focus"), command: "core.settings-tab.find", expose: "core.settings-tab.find" }), groups);
}

/** The foot: the line of saving and the undo toast (docs/spec/settings.md#saving-and-undo). */
function footEl() {
  return foot("바꾼 값은 바로 저장된다", undoElement());
}

/** The key of the visible content: a change of the page, the scope, the plugin, the edited set or the search starts at the top. */
const scrollKey = () => JSON.stringify([state.page, state.scope, state.plugin, state.editing, state.find]);

/** The main column: the page head and the pane, or the search result in place of the head and the pane (docs/spec/settings.md#search). */
function mainEl() {
  const key = scrollKey();
  const query = state.find.trim();
  if (query !== "") return mainColumn(null, pane(key, searchPage(query)), footEl());
  const head = headEl();
  return mainColumn(head, pane(key, paneContent()), footEl());
}

/** Starts or stops the reads of the pages that show them, and only while the tab is in front (docs/spec/settings.md#pages). */
function syncReads() {
  const shown = front && state.find.trim() === "";
  setupParts.show(shown && state.page === "agents");
  // The agents page reads the accounts of every loaded plugin that declares them; a plugin page reads the accounts of its plugin.
  accounts.show(shown ? accountPlugins() : []);
  // A plugin page follows the statuses that its data items read, and another page ends the observations (docs/spec/settings.md#declarations).
  showPluginSources(shown && state.page === "plugin" ? state.plugin : null, drawMain);
}

/** Draws the whole tab again, keeping the scroll position of the same content (docs/spec/settings.md#page-head). */
function draw() {
  if (root === null) {
    publish();
    return;
  }
  if (!projectSelected()) setScope("common");
  const positions = scrollPositions(root);
  root.replaceChildren(menuEl(), mainEl());
  snapshot = takeSnapshot();
  syncReads();
  restoreScroll(root, positions);
  publish();
}

/** Reads the state of the tab for the status core.settings-tab (docs/spec/settings.md#status). */
function statusOf() {
  // null while the window has no settings tab (docs/spec/settings.md#status): before the first mount and after the tab closes.
  if (root === null || !open) return null;
  const mounted = true;
  const search = state.find.trim() !== "";
  const controls = mounted ? [...root.querySelectorAll("[data-expose]")].map(controlOf(root)) : [];
  const rows = mounted && state.page === "plugin" ? [...root.querySelectorAll(":is(.set-row, .set-row-wide)[data-row]")]
    .filter((el) => Object.hasOwn(settingDefinitions(), el.dataset.row))
    .map((el) => ({ key: el.dataset.row, name: el.querySelector(".set-row__name").textContent, description: el.querySelector(".set-caption")?.textContent ?? null })) : []; // default: a row without a caption has no description.
  const actions = mounted ? [...root.querySelectorAll('[data-expose="core.settings-tab.plugins.action"]')].map((el) => {
    const [plugin, action] = el.dataset.key.split(":");
    return { plugin, action, disabled: el.disabled };
  }) : [];
  const listed = mounted && !search && PLUGIN_LIST_PAGES.includes(state.page)
    ? [...root.querySelectorAll(".set-plugin-row[data-plugin]")].map((el) => el.dataset.plugin) : [];
  const shown = mounted && state.page === "browse" && !search ? root.querySelectorAll('[data-expose="core.settings-tab.browse-row"]').length : 0;
  return {
    page: state.page,
    scope: state.scope,
    find: state.find,
    query: state.query,
    filter: state.filter,
    browse: { query: state.browse.query, hideInstalled: state.browse.hideInstalled, maker: state.browse.maker, category: state.browse.category, sort: state.browse.sort, shown },
    listed,
    actions,
    plugin: state.page === "plugin" ? state.plugin : null,
    back: state.back,
    editing: state.editing,
    rows,
    controls,
    // default: a pane that is not mounted has scroll position 0.
    scroll: scrollPosition(mounted ? root.querySelector('[data-expose="core.settings-tab.pane"]')?.scrollTop ?? 0 : 0),
    undo: undoState(),
    confirm: state.confirm,
    errors: tabErrors(),
    results: search ? searchResults(state.find.trim()) : null,
    missing: missingSettings(),
  };
}

/** The keys of the plugin settings whose value names no loaded plugin (docs/spec/settings.md#status). */
function missingSettings() { return missingPluginKeys(); }

/** Describes one control of the tab for the status: its element name, key, command, value, state and select options. */
/**
 * Whether a control is disabled (docs/spec/settings.md#status): a setting is disabled while its parent is off, and a global setting
 * in the project scope. A control of no setting reports its own disabled state.
 */
function disabledOf(el, key) {
  const row = key === null ? undefined : ALL_ROWS.find((item) => item.key === key);
  if (row === undefined) return el.disabled === true;
  const parentOff = row.depends !== null && shownValue(row.depends) === false;
  return parentOff || !editable(key);
}

function controlOf() {
  const counts = new Map();
  return (el) => {
    const name = el.dataset.expose;
    // default: the first element with a name has the index 0.
    const index = counts.get(name) ?? 0;
    counts.set(name, index + 1);
    // A select is the native box of a page or the Select of the component set, which lists its option values in data-options.
    const isSelect = el.tagName === "SELECT" || el.classList.contains("set-select");
    // The Select of the component set reports the command of its options with their shared params; a reader adds the value.
    const command = el.dataset.selectCommand === undefined ? commandOf(el) : { name: el.dataset.selectCommand, params: JSON.parse(el.dataset.selectParams) };
    // default: an element without a row key or a set key has no key.
    const key = el.dataset.key ?? el.dataset.set ?? null;
    return {
      name,
      index,
      key,
      disabled: disabledOf(el, key),
      label: isSelect ? "" : el.textContent.trim(),
      // The primary button of its group, such as the button that installs all, has the variant primary (docs/spec/settings.md#status).
      primary: el.dataset.variant === "primary",
      // The command of the control with its params, so a reader of the status knows the setting and the scope that it writes.
      command,
      // A masked field reports no typed text, since the status holds no secret.
      value: el.type === "password" ? "" : "value" in el && (el.tagName !== "BUTTON" || isSelect) && el.type !== "checkbox" ? String(el.value) : null,
      // A switch and a radio report their state; the Toggle and the Segmented hold it in aria-checked (docs/spec/settings.md#controls).
      on: ["switch", "radio"].includes(el.getAttribute("role")) ? el.getAttribute("aria-checked") === "true" : el.dataset.on === undefined ? null : el.dataset.on === "true",
      options: !isSelect ? null : el.tagName === "SELECT" ? [...el.querySelectorAll("option")].map((option) => option.value) : JSON.parse(el.dataset.options),
    };
  };
}

/**
 * Refuses a command of the content of the tab while the window has no settings tab, so a closed tab keeps no state that nobody sees
 * (docs/spec/settings.md#opening-and-closing). The params check of the registry refuses before it.
 */
function requireOpen() {
  if (!open) throw new ExposureError(EXPOSURE_ERRORS.failed, "the settings tab is not open");
}

/** Refuses a command parameter with the error of invalid params (docs/spec/settings.md#status). */
function invalid(message) {
  return new ExposureError(EXPOSURE_ERRORS.invalidParams, message);
}

/** Refuses a value that is not one of the given choices (docs/spec/settings.md#settings-tab). */
function oneOf(name, value, choices) {
  if (!choices.includes(value)) throw invalid(`${name} must be one of ${choices.join(", ")}`);
  return value;
}

/** The plugin ids that the status rows list (docs/spec/settings.md#plugins). */
const listedPlugin = (id) => {
  if (typeof id !== "string" || id === "") throw invalid("plugin must be a non-empty string");
  if (!pluginOperations.status().plugins.some((row) => row.id === id)) throw invalid(`plugin ${id} is not listed`);
  return id;
};

/** The label of a setting for the toast: the label of its row, or of its plugin declaration (docs/spec/settings.md#saving-and-undo). */
function labelOf(key) {
  const row = ALL_ROWS.find((item) => item.key === key);
  if (row) return row.label;
  const definition = settingDefinitions()[key];
  return definition ? definition.label : key;
}

/** The text of a value in a toast: a switch shows on or off, a choice shows its label, and a number shows its unit. */
function textOf(key, value) {
  if (typeof value === "boolean") return value ? "켬" : "끔";
  const choices = CHOICE_KEYS.includes(key) ? Object.fromEntries(choicesOf(key)) : null;
  if (choices && Object.hasOwn(choices, value)) return choices[value];
  return String(value);
}

/** The name of the declared side order that holds a side key (docs/spec/settings.md#order-rows). */
// default: a key that no order holds is its own order name.
const orderNameOf = (key) => ORDER_KEYS.find((name) => ORDERS[name].includes(key)) ?? key;

/**
 * The toast of a change, or null when the change shows none (docs/spec/settings.md#saving-and-undo). A change of one setting shows
 * `<label>: <old> → <new>`; a side switch, a sidebar order and a plugin order have their own texts, and a theme names the theme. A change
 * of the sets or of the links shows no toast, because it has no value to show in one line.
 */
function toastOf(keys, before, after) {
  const quiet = keys.filter((key) => !(STORED_KEYS.SetList.includes(key) || DEBUG_KEYS.includes(key)));
  if (quiet.includes("theme")) {
    return {
      text: `테마: ${before.theme.shown} → ${after.theme.shown}`,
      command: "core.settings.theme",
      params: { name: before.theme.shown, mode: before.mode.shown, scope: state.scope },
      detail: { key: "theme", label: "테마", old: before.theme.shown, new: after.theme.shown },
    };
  }
  if (quiet.length !== 1) return null;
  const [key] = quiet;
  // A plugin order is a visible change that the person can undo, so it shows its toast like any setting (docs/spec/settings.md#saving-and-undo).
  const pluginOrder = PLUGIN_ORDER_KEY.exec(key);
  const sides = () => after[key].shown.map((side) => SIDE_NAMES[side]).join(" → ");
  let text;
  let label = labelOf(key);
  if (SIDE_KEYS.includes(key)) {
    label = `${SIDE_NAMES[key]} 사이드바 보이기`;
    text = `${label}: ${textOf(key, before[key].shown)} → ${textOf(key, after[key].shown)}`;
  } else if (ORDER_KEYS.includes(key)) text = `배치 순서: ${sides()}`;
  else if (pluginOrder !== null) {
    label = `${pluginOrder[2] === "win" ? "창" : "카드"} 사이드바 배치 순서`;
    text = `${label}: ${sides()}`;
  } else text = `${label}: ${textOf(key, before[key].shown)} → ${textOf(key, after[key].shown)}`;
  // The undo of a project value that did not exist before removes it; every other undo writes the old value to the scope the tab shows.
  const detail = { key, label, old: before[key].shown, new: after[key].shown };
  if (state.scope === "project" && !before[key].overridden) return { text, command: "core.settings.reset", params: { keys: [key], scope: "project" }, detail };
  return { text, command: "core.settings.change", params: { key, value: before[key].shown, scope: state.scope }, detail };
}

/** A plugin order key: <plugin>.win.order or <plugin>.card.order. */
const PLUGIN_ORDER_KEY = /^([^.]+)\.(win|card)\.order$/;

/**
 * The elements that replace shown, the element that shows key, as the page of the key draws it, or null when no row of a core or plugin
 * page shows the key. A side list on a page is its whole section, so the line after its box follows the change; in a search result it is
 * one row.
 */
function rowsFor(key, shown) {
  if (ORDER_KEYS.includes(key)) return [shown.matches("section") ? workspaceSideSection(workspaceSidebarSection()) : workspaceSideRow(workspaceSidebarSection().label)];
  const order = PLUGIN_ORDER_KEY.exec(key);
  if (order !== null) {
    const [, plugin, kind] = order;
    return [pluginSideSection(plugin, kind)];
  }
  const def = ALL_ROWS.find((item) => item.key === key);
  if (def) return [coreRowFor(def)];
  const row = pluginKeyRow(key);
  return row === null ? null : [row];
}

/**
 * Draws again only the rows that show the changed keys, and keeps the rest of the tab (docs/spec/settings.md#performance). A row that is
 * not shown is not drawn. The rows that show a link are drawn again for a change of the links or of the sets, since their select lists the
 * sets. It returns false when a key needs the whole pane, and the caller draws the pane.
 */
/**
 * The sets whose value changed, as the values after the change, or null when the list changed its members or their order, which
 * the sets page draws with its pane (docs/spec/settings.md#performance).
 */
function changedSets(previous, next) {
  if (previous === null || previous.sets === undefined || next.sets === undefined) return null;
  const before = previous.sets.shown;
  const after = next.sets.shown;
  if (before.length !== after.length || before.some((set, index) => set.id !== after[index].id)) return null;
  return after.filter((set, index) => JSON.stringify(set) !== JSON.stringify(before[index]));
}

function patchRows(keys, changed) {
  if (keys.includes("sets") && state.page === "sets") {
    // The row of a changed set is drawn alone; the editor of the edited set belongs to the pane, so its change draws the pane.
    if (changed === null || changed.some((set) => set.id === state.editing)) return false;
    for (const set of changed) {
      const shown = root.querySelector(`.set-set[data-set="${CSS.escape(set.id)}"]`);
      if (shown === null) return false;
      shown.replaceWith(setRowOf(set));
    }
  }
  // A key of a Theme section redraws the swatch grid with its own row; a side key redraws the order row that holds its switch.
  const names = new Set(keys.flatMap((key) => {
    if (THEME_KEYS.includes(key)) return ["theme", key];
    if (DEBUG_KEYS.includes(key)) return ["debug"];
    return [SIDE_KEYS.includes(key) ? orderNameOf(key) : key];
  }));
  // A row whose setting depends on a changed setting shows that setting's state (disabled while the parent is off), so it is drawn again too.
  for (const def of ALL_ROWS) if (def.depends !== null && keys.includes(def.depends)) names.add(def.key);
  for (const key of pluginDependents(keys)) names.add(key);
  if (keys.includes("links") || keys.includes("sets")) {
    for (const row of root.querySelectorAll("[data-row]")) {
      if (row.querySelector('[data-set^="link:"]') !== null) names.add(row.dataset.row);
    }
  }
  // The focus note of a window side follows the workspace switch of the side, so the card of each plugin order is drawn again for it.
  if (keys.some((key) => SIDE_KEYS.includes(key))) for (const card of root.querySelectorAll('[data-row$=".win.order"]')) names.add(card.dataset.row);
  const ruled = ruledSections();
  const ruledKeys = ruled.flatMap(({ section }) => section.items.map((def) => def.key));
  const ruledDrawn = new Set();
  for (const name of names) {
    if (ruledKeys.includes(name)) {
      // The keys of a section with rules share its group, which is drawn once for all of them.
      const group = root.querySelector(`:is(.set-row, .set-row-wide)[data-row="${CSS.escape(name)}"]`)?.closest(".set-group");
      if (group !== undefined && group !== null && !ruledDrawn.has(group.dataset.group)) {
        const found = ruled.find(({ section }) => section.id === group.dataset.group);
        if (found === undefined) throw new Error(`settings group ${group.dataset.group} is drawn with rules but no declared section has them`);
        group.replaceWith(ruledSection(found.page, found.section));
        ruledDrawn.add(found.section.id);
      }
      continue;
    }
    for (const shown of [...root.querySelectorAll(`[data-row="${CSS.escape(name)}"]`)]) {
      const next = rowsFor(name, shown);
      if (next === null) return false;
      // The key of a sub row names its grid row inside the line settingsRowBranch, which the new rows replace as a whole.
      (shown.parentElement?.classList.contains("set-row-branch") ? shown.parentElement : shown).replaceWith(...next);
    }
  }
  // The scope control counts the overrides of the page, so its segment is drawn again (docs/spec/settings.md#page-head).
  const scope = root.querySelector(".set-head__scope");
  if (scope !== null && state.page !== "plugin" && state.page !== "installed" && state.page !== "browse") {
    scope.replaceChildren(...(headScope(state.page) === null ? [] : [headScope(state.page)]));
  }
  return true;
}

/** Replaces the head, the pane and the foot of the tab; the menu and the scroll position of the same content stay. */
function drawMain() {
  const positions = scrollPositions(root);
  const main = root.querySelector(".set-main");
  main.replaceWith(mainEl());
  restoreScroll(root, positions);
}

/** Replaces the foot, when the toast changes. */
function drawFoot() {
  const foot = root.querySelector(".set-foot");
  if (foot !== null) foot.replaceWith(footEl());
}

/**
 * Runs when a setting changes. A change made while the tab is in front shows the undo toast. Only the rows of the changed keys are drawn
 * again, so a value change moves no other row and redraws no page (docs/spec/settings.md#performance).
 */
function settingsChanged() {
  const previous = snapshot;
  const next = takeSnapshot();
  const keys = snapshot === null ? Object.keys(next) : Object.keys(next).filter((key) => JSON.stringify(next[key]) !== JSON.stringify(snapshot[key]));
  if (snapshot !== null && front && !reverting) {
    const toast = toastOf(keys, snapshot, next);
    if (toast !== null) showUndo(toast.text, toast.command, toast.params, toast.detail);
  }
  snapshot = next;
  if (root === null || keys.length === 0) {
    publish();
    return;
  }
  if (!patchRows(keys, changedSets(previous, next))) drawMain();
  publish();
}

/**
 * The scroll position of the status, in points from the top; a negative position is kept, since the native host reports one while the
 * content is pulled past its start. A value that is not a finite number is refused (docs/spec/settings.md#status).
 */
export function scrollPosition(value) {
  if (typeof value !== "number" || !Number.isFinite(value)) throw new TypeError(`settings scroll position is not a number: ${String(value)}`);
  return value;
}

/** The status core.settings-tab of the tab, or null while the window has no settings tab. */
export const settingsTabStatus = () => statusOf();

/**
 * Registers the commands core.settings-tab.* and follows the changes of the settings. core-exposure.js calls it once, when the first
 * command of the tab loads this module. sink(status) receives the status at each publication of the tab.
 */
export function installSettingsTab(sink) {
  if (installed) return;
  installed = true;
  statusSink = sink;
  registry.command("core.settings-tab.nav", ({ page, group }) => {
    // The page is a page of the declared menu (docs/spec/settings.md#menu).
    oneOf("page", page, MENU.flatMap((item) => item.pages.map((entry) => entry.id)));
    // A group is the id of a declared section of the page (docs/spec/settings.md#rows).
    if (group !== undefined && !sectionsOf(page).some((item) => item.id === group)) throw invalid(`unknown group "${group}" of page "${page}"`);
    state.page = page;
    state.plugin = null;
    state.find = "";
    open = true;
    front = true;
    draw();
    // A named group is scrolled to the top of the pane; the group keeps its id as data-group (docs/spec/settings.md#rows).
    if (group !== undefined) root?.querySelector(`[data-group="${group}"]`)?.scrollIntoView({ block: "start" });
  });
  registry.command("core.settings-tab.scope", ({ scope }) => {
    requireOpen();
    oneOf("scope", scope, ["common", "project"]);
    if (scope === "project" && !projectSelected()) throw invalid("no project is selected");
    setScope(scope);
    draw();
  });
  registry.command("core.settings-tab.find", ({ query }) => {
    requireOpen();
    if (typeof query !== "string") throw invalid("query must be a string");
    state.find = query.trim();
    draw();
  });
  // Cmd+F focuses the menu search field (docs/spec/exposure.md#keyboard-shortcuts). The field is drawn only while the tab is shown.
  registry.command("core.settings-tab.find.focus", () => {
    const field = document.querySelector('[data-expose="core.settings-tab.find"]');
    if (field === null) throw new Error("the settings tab is not shown");
    field.focus();
  });
  registry.command("core.settings-tab.plugin", ({ plugin }) => {
    requireOpen();
    const id = listedPlugin(plugin);
    state.back = state.page === "browse" ? "browse" : "installed";
    state.page = "plugin";
    state.plugin = id;
    state.find = "";
    draw();
  });
  registry.command("core.settings-tab.back", () => {
    requireOpen();
    state.page = state.back;
    state.plugin = null;
    draw();
  });
  registry.command("core.settings-tab.browse", ({ query, hideInstalled, maker, category, sort, more }) => {
    requireOpen();
    if (query !== undefined) {
      if (typeof query !== "string") throw invalid("query must be a string");
      state.browse.query = query;
      state.browse.shown = BROWSE_PAGE;
    }
    if (hideInstalled !== undefined) {
      if (typeof hideInstalled !== "boolean") throw invalid("hideInstalled must be a boolean");
      state.browse.hideInstalled = hideInstalled;
      state.browse.shown = BROWSE_PAGE;
    }
    if (maker !== undefined) {
      state.browse.maker = oneOf("maker", maker, BROWSE_MAKERS);
      state.browse.shown = BROWSE_PAGE;
    }
    if (category !== undefined) {
      state.browse.category = oneOf("category", category, BROWSE_CATEGORIES);
      state.browse.shown = BROWSE_PAGE;
    }
    if (sort !== undefined) {
      state.browse.sort = oneOf("sort", sort, BROWSE_SORTS);
      state.browse.shown = BROWSE_PAGE;
    }
    if (more !== undefined) {
      if (more !== true) throw invalid("more must be true");
      state.browse.shown += BROWSE_PAGE;
    }
    state.page = "browse";
    state.plugin = null;
    state.find = "";
    draw();
  });
  registry.command("core.settings-tab.search", ({ query }) => {
    requireOpen();
    if (typeof query !== "string") throw invalid("query must be a string");
    state.query = query;
    draw();
  });
  registry.command("core.settings-tab.filter", ({ filter }) => {
    requireOpen();
    state.filter = oneOf("filter", filter, FILTERS);
    draw();
  });
  registry.command("core.settings-tab.edit", ({ set = null }) => {
    requireOpen();
    if (set !== null && !(typeof set === "string" && set !== "")) throw invalid("set must be a set id or null");
    state.editing = set;
    draw();
  });
  registry.command("core.settings-tab.confirm", async ({ kind, id, answer }) => {
    requireOpen();
    oneOf("kind", kind, ["set", "plugin"]);
    oneOf("answer", answer, ["ask", "no", "yes"]);
    if (kind === "plugin") listedPlugin(id);
    if (answer === "ask") state.confirm = { kind, id };
    else {
      state.confirm = null;
      if (answer === "yes" && kind === "set") await run("core.settings.sets.delete", { id, scope: state.scope });
      if (answer === "yes" && kind === "plugin") {
        await run("core.plugins.remove", { plugin: id });
        state.page = "installed";
        state.plugin = null;
      }
    }
    draw();
  });
  registry.command("core.settings-tab.undo", async () => {
    requireOpen();
    const action = undoAction();
    if (action === null) return;
    dismissUndo();
    reverting = true;
    try {
      await run(action.command, action.params);
    } finally {
      reverting = false;
    }
  });
  registry.command("core.settings-tab.account-id", ({ plugin, id }) => {
    requireOpen();
    accountPlugin(plugin);
    if (typeof id !== "string") throw invalid("id must be a string");
    setDraft(plugin, { id });
    drawAccounts(plugin);
  });
  registry.command("core.settings-tab.account-kind", ({ plugin, kind }) => {
    requireOpen();
    accountPlugin(plugin);
    const { kinds, providers = [] } = pluginAccounts(plugin).accounts;
    // The select lists the kinds and then the providers (docs/spec/plugins.md#accounts).
    if (!kinds.some((item) => item.value === kind) && !providers.some((item) => item.id === kind)) throw invalid(`account kind ${kind} is not declared`);
    setDraft(plugin, { kind });
    drawAccounts(plugin);
  });
  // A finished add clears the identifier of the new account row (docs/spec/settings.md#plugin-page).
  accounts.onFinished((command, plugin) => {
    if (!accountPlugins().includes(plugin)) return;
    setDraft(plugin, { id: "" });
    draw();
  });
  onSettingsChange(settingsChanged);
  onUndoChange(() => { if (root !== null) drawFoot(); publish(); });
}

/** The fields of the accounts group of one plugin, or the empty fields (docs/spec/settings.md#plugin-page). */
function draftOf(plugin) {
  // default: a plugin without accounts state has no accounts.
  return state.accounts[plugin] ?? { id: "", kind: null };
}

/** Draws the accounts of plugin again alone: the person types in the region, which a new page would take the focus from. */
function drawAccounts(plugin) {
  accountsRegion(plugin);
  publish();
}

/** Keeps the fields of the accounts group of one plugin in the state of the tab. */
function setDraft(plugin, fields) {
  state.accounts = { ...state.accounts, [plugin]: { ...draftOf(plugin), ...fields } };
}

/** The plugins whose accounts the shown page lists: every declaring plugin on the agents page, and the plugin of a plugin page that declares them (docs/spec/settings.md#pages). */
function accountPlugins() {
  const declaring = pluginUnits().map((unit) => unit.id).filter((id) => pluginAccounts(id)?.accounts);
  if (state.page === "agents") return declaring;
  return state.page === "plugin" && declaring.includes(state.plugin) ? [state.plugin] : [];
}

/** Refuses an account command for a plugin whose accounts no shown page lists. */
function accountPlugin(plugin) {
  if (!accountPlugins().includes(plugin)) throw invalid(`no shown page lists the accounts of ${String(plugin)}`);
}
