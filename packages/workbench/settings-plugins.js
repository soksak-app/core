// The plugin pages of the settings tab: Installed, Browse and one page for each plugin (docs/spec/settings.md#plugins). The state of the
// plugins comes from the plugin operations of installed-plugins.js, and every action runs a declared plugin command.
import { appUpdate, pluginOperations } from "./installed-plugins.js";
import { pluginAccounts, pluginCategories, pluginUnits } from "./environment.js";
import { CATEGORY_LABELS, settingDefinitions } from "./settings.js";
import { ACCOUNTS_DESCRIPTION } from "./settings-rows.js";
import { badge, button as componentButton, caption, letterMark, section, settingsAccountListElement, settingsPluginActionsElement, settingsPluginListElement, settingsPluginMetaElement, settingsPluginNeedElement, settingsPluginNeedNameElement, settingsPluginNeedsElement, settingsPluginRemovalElement, settingsSectionNoteElement, toggle } from "./settings-components.js";
import { settingsPluginNameElement, settingsPluginPreviewRowElement, settingsBrowseBoxElement, settingsBrowseCardElement, settingsBrowseTextElement, settingsBrowseTitleElement, settingsPluginSectionsElement, settingsPluginToolElement, settingsPluginWarnElement, settingsPluginWarnMarkElement, settingsPluginWarnTextElement, settingsToolFillElement, settingsToolSearchElement } from "./settings-components.js";
import { plugCaption, plugChip, plugHead, plugLab, plugName, plugRow, appUpdateRow, outdatedRow } from "./components-plugins.js";
import { accounts } from "./accounts-exposure.js";
import { mark } from "./commands.js";
import { showError } from "./shown-errors.js";
import { iconButton, row } from "./settings-controls.js";
import { pluginSideSection } from "./settings-sides.js";
import { declaredItemCommands, declaredPage } from "./settings-declared.js";
import { state, BROWSE_CATEGORIES } from "./settings-state.js";
import { accountList } from "./settings-account-list.js";
import { byPluginName } from "./plugin-name-order.js";

/** The commands of an AccountList by position: add, remove, login, login-cancel, logout (docs/spec/settings.md#plugin-page). */
const ACCOUNT_COMMANDS = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];
import { hasUpdate } from "./plugin-operations.js";
import { contributionsState } from "./contributions.js";
import { sectionNames } from "./registry.js";
import { hideTabError, recordTabError, showTabError } from "./settings-errors.js";
import { APP_UPDATE_PLACE, appUpdateError, heldError, heldPlace } from "./settings-error-places.js";
import { search as searchField, segmented, select, settingsBrowseCategoryElement, settingsBrowseCountElement, settingsBrowseHeadElement, settingsBrowseSearchElement,
  settingsBrowseSortElement, settingsBrowseSubElement, settingsBrowseTopElement } from "./settings-components.js";
import { compareVersions } from "@soksak/plugin-api";
import { dayLabel } from "./day-label.js";

/** The members of a plugin row that the state gives as null (docs/spec/installation.md#plugin-states): the lists and the texts of a row
 * are read as values by the page, so each row is normalized once here, where it leaves the state. */
function readRow(row) {
  // default: a null member is not read yet, or the registry lists no such plugin, and the page shows no item or text for it.
  return { ...row, needs: row.needs ?? [], categories: row.categories ?? [], maker: row.maker ?? "", updated: row.updated ?? "" };
}

/** The rows of the plugin state, in the order the page shows them: installed and loaded plugins only, for Installed (docs/spec/settings.md#plugins). */
const statusRows = () => pluginOperations.status().plugins.map(readRow);
const installedRows = () => statusRows().filter((row) => row.state !== "available");
const catalogRows = () => statusRows();

/** Whether a row has a problem: a missing dependency, the state requires, or the state refused (docs/spec/settings.md#plugins). */
function problemOf(row) {
  return row.state === "requires" || row.state === "refused" || row.needs.length > 0;
}

/** Whether the installed version is newer than the newest published version (docs/spec/settings.md#plugins). */
const developmentBuild = (row) => row.installed !== null && row.latest !== null && compareVersions(row.installed.version, row.latest) > 0;

/** The badges of a row in their order (docs/spec/settings.md#plugins). */
function badgesOf(row) {
  const out = [];
  if (row.installed && !row.installed.enabled) out.push(badge({ text: "꺼짐" }));
  if (hasUpdate(row)) out.push(badge({ text: `업데이트 ${row.latest}`, tone: "acc" }));
  if (developmentBuild(row)) out.push(badge({ text: "개발 빌드", tone: "warn", title: `설치 ${row.installed.version} > 배포 ${row.latest}` }));
  for (const id of row.needs) out.push(badge({ text: `${id} 필요`, tone: "warn" }));
  if (row.state === "requires") out.push(badge({ text: "필요한 플러그인 없음", tone: "warn" }));
  if (row.state === "reload") out.push(badge({ text: "창을 다시 불러오면 적용", tone: "warn" }));
  if (row.state === "refused") out.push(badge({ text: "불러오지 못함", tone: "warn" }));
  return out;
}


/** The sidecars of a plugin as their names and ranges, or none without a sidecar (docs/spec/settings.md#plugin-page). */
/** The actions of a plugin row, the line settingsPluginActions of the spec in the action column of the row (docs/spec/settings.md#installed). */
function pluginActionsOf(actions) {
  const line = settingsPluginActionsElement(document);
  line.append(...actions);
  return line;
}

/** The list of plugin rows rows, the column settingsPluginList of the spec (docs/spec/settings.md#installed). */
function pluginListOf(rows) {
  const list = settingsPluginListElement(document);
  list.append(...rows);
  return list;
}

export function sidecarText(sidecars) {
  if (sidecars.length === 0) return "없음";
  return sidecars.map((sidecar) => (sidecar.range === null ? sidecar.name : `${sidecar.name} ${sidecar.range}`)).join(", ");
}

/** The name of a plugin in the state, which the row Required and its install button name; an id that the state does not list is its own name. */
export function nameOfPlugin(id) {
  return statusRows().find((item) => item.id === id)?.name ?? id; // default: a plugin that is not installed has no name in the state, so its id is its name, as docs/spec/settings.md states for the row Required of a plugin named in dependencies that is not installed.
}

/** The meta line of the row Use of a plugin page: its categories, its id, its installed version and the latest or published version, then its
 * sidecars (docs/spec/settings.md#plugin-page). */
export function useMetaOf(item) {
  const categories = Object.entries(pluginCategories()).filter(([, plugins]) => plugins.some((plugin) => plugin.id === item.id)).map(([name]) => categoryLabel(name)).join(", ");
  const version = `설치 ${item.installed.version}${hasUpdate(item) ? ` · 배포 ${item.latest}` : " · 최신"}`;
  // default: a plugin without a registry package shows its id (docs/spec/settings.md#plugin-page).
  return [categories, item.package ?? item.id, version, item.sidecars.length > 0 ? `사이드카 ${sidecarText(item.sidecars)}` : "", ...contributionSummary(item.id)].filter(Boolean).join(" · ");
}

/** The contributions of a plugin for the meta line of its Use row: <point> <n> · <state label> for each (docs/spec/settings.md#plugin-page). */
function contributionSummary(id) {
  return contributionsState().filter((entry) => entry.plugin === id).map((entry) => {
    if (!Object.hasOwn(CONTRIBUTION_STATES, entry.state)) throw new Error(`contribution of ${id} has an unknown state ${entry.state}`);
    return `${entry.point} ${entry.index + 1} · ${CONTRIBUTION_STATES[entry.state]}`;
  });
}

/** The label of a plugin category: its value in categoryLabels of workbench.json, or its name when the declaration gives none (docs/spec/settings.md#plugins). */
export function categoryLabel(name) {
  return Object.hasOwn(CATEGORY_LABELS, name) ? CATEGORY_LABELS[name] : name;
}

/** The plugin categories of a plugin that the window loads in them, by their names. */
function categoriesOf(id) {
  return Object.entries(pluginCategories()).filter(([, plugins]) => plugins.some((plugin) => plugin.id === id)).map(([name]) => name);
}

/** The meta line of a plugin: its plugin categories, its key and its version (docs/spec/settings.md#plugins). A category is listed when the window loads the plugin in it. */
function metaOf(row) {
  const version = row.installed ? `v${row.installed.version}` : row.latest ? `v${row.latest}` : "";
  // The maker follows the version when it is not soksak (docs/spec/settings.md#installed).
  const maker = row.maker && row.maker !== "soksak" ? row.maker : "";
  // default: a plugin without a registry entry has no package, so its key is shown (docs/spec/settings.md#plugins).
  return [categoriesOf(row.id).map(categoryLabel).join(", "), row.package ?? row.id, version, maker].filter(Boolean).join(" · ");
}

/** Whether a row matches the query: its name, id, description or one of its categories contains it, without regard to case (docs/spec/settings.md#plugins). */
function matchesQuery(row, query) {
  if (query === "") return true;
  return [row.name, row.id, row.description, ...categoriesOf(row.id)].filter((text) => typeof text === "string")
    .some((text) => text.toLowerCase().includes(query));
}

/** InstalledList: the rows that pass the filter and the query, or one line when none passes (docs/spec/settings.md#plugins). The query is lowercased. */
export function installedList(rows, filter, query, commands) {
  const shownRows = rows.map(readRow).filter(FILTERS[filter]).filter((row) => matchesQuery(row, query));
  const items = shownRows.map((row) => pluginRow(row, commands));
  if (shownRows.length === 0) items.push(caption("맞는 플러그인이 없다."));
  return pluginListOf(items);
}

/** The disabled state of every plugin action while an operation runs (docs/spec/settings.md#plugins). */
const busy = () => pluginOperations.status().operation?.state === "running";

/** One action button of a plugin row. Its key names the plugin and the action, and it is in the status actions list. */
// look is the small secondary Button or the primary Button of the component set.
function action(plugin, name, label, command, params, look = "sm", icon = null) {
  const { variant, size } = { sm: { variant: "secondary", size: "sm" }, primary: { variant: "primary", size: "md" } }[look];
  return componentButton({ label, expose: "core.settings-tab.plugins.action", command, params, key: `${plugin}:${name}`, disabled: busy(), variant, size, icon });
}

/** The labels of the actions that a held operation runs (docs/spec/settings.md#plugins). */
const HELD_ACTIONS = { install: "설치", update: "업데이트", enable: "사용" };

/** The held operation of a plugin, or null; it shows its error through the error display and its action (docs/spec/settings.md#plugins). */
function heldOf(id) {
  // default: a plugin with no held operation has no held entry.
  const held = pluginOperations.status().held.find((entry) => entry.plugin === id) ?? null;
  if (held === null) hideTabError(heldPlace(id));
  else showTabError(heldError(held).key, heldError(held).text);
  return held;
}

/** The action that ends the sessions of a held operation and runs it with end, through the row command of the held action; absent while a
 * sessions count is unknown (docs/spec/settings.md#plugins). */
function heldAction(id, commands) {
  const held = heldOf(id);
  if (held === null || held.sidecars.some((sidecar) => sidecar.sessions === null)) return null;
  if (!Object.hasOwn(HELD_ACTIONS, held.action)) throw new Error(`plugin ${id} holds an unknown action ${held.action}`);
  const sessions = held.sidecars.reduce((sum, sidecar) => sum + sidecar.sessions, 0);
  return componentButton({ label: `세션 ${sessions}개를 끝내고 ${HELD_ACTIONS[held.action]}`,
    expose: "core.settings-tab.plugins.end", command: commands[held.action], params: { plugin: id, end: true }, key: `${id}:end`, disabled: busy(), variant: "secondary", size: "sm",
  });
}

/** PluginHead: the name, the badges and the meta line of a plugin row, and the message of its running operation (docs/spec/settings.md#plugins). */
export function pluginHead(input) {
  const row = readRow(input);
  const children = [plugLab([plugName(row.name), ...badgesOf(row)]), settingsPluginMetaElement(document, { text: metaOf(row) })];
  const operation = pluginOperation(row.id);
  if (operation) children.push(caption(operation));
  return plugHead(children);
}

/** The row commands of a plugin row by role, from the declared commands of InstalledList by position: 1 install, 2 update, 3 enable,
 * 4 disable and 5 open (docs/spec/settings.md#special-components). */
function rowCommands([install, update, enable, disable, open]) {
  return { install, update, enable, disable, open };
}

/** The actions of a plugin row: the dependency installs, the update, the held operation, the switch and the card that opens its page. */
function pluginActions(row, commands) {
  const actions = [];
  for (const id of row.needs) actions.push(action(row.id, "install-dependency", `${id} 설치`, commands.install, { plugin: id }));
  if (hasUpdate(row)) actions.push(action(row.id, "update", "업데이트", commands.update, { plugin: row.id }));
  const ending = heldAction(row.id, commands);
  if (ending) actions.push(ending);
  if (row.installed) actions.push(enableSwitch(row, commands));
  actions.push(iconButton("settings-right", `${row.name} 정보와 설정`, { expose: "core.settings-tab.plugin", command: commands.open, params: { plugin: row.id }, key: `plugin:${row.id}` }));
  return pluginActionsOf(actions);
}

/** PluginRow: one row of Installed (docs/spec/settings.md#plugins), the letter, the head and the actions, which run the declared commands of
 * InstalledList by position. */
export function pluginRow(input, commands) {
  const row = readRow(input);
  return plugRow({ plugin: row.id, expose: "core.settings-tab.plugin-row", label: row.name, lead: [letterMark(row), pluginHead(row)],
    children: [pluginActions(row, rowCommands(commands))] });
}

/** The switch of a plugin: on runs the disable command and off the enable command of the row (docs/spec/settings.md#plugins). */
function enableSwitch(item, commands) {
  const el = toggle({ key: `plugin:${item.id}`, now: item.installed.enabled, expose: "core.settings-tab.plugins.switch", command: item.installed.enabled ? commands.disable : commands.enable,
    params: { plugin: item.id }, valueName: "on", disabled: busy(), label: `${item.name} 사용` });
  return el;
}

/** The message of the operation of a plugin, which shows its running action or its failure through the error display. */
function pluginOperation(id) {
  const operation = pluginOperations.status().operation;
  if (!operation || operation.plugin !== id) return null;
  if (operation.state === "running") return `${id} ${operation.action} 진행 중`;
  if (operation.state === "failed") {
    showTabError(`plugin ${id}`, operation.error);
    return null;
  }
  hideTabError(`plugin ${id}`);
  return null;
}

/** The sort of the rows: a problem first, then an update, then the rest, each group by name in the order of the locale ko. */
const rank = (row) => (problemOf(row) ? 0 : hasUpdate(row) ? 1 : 2);
const byRank = (a, b) => (rank(a) !== rank(b) ? rank(a) - rank(b) : byPluginName(a, b));

/** The filter of Installed that a row passes (docs/spec/settings.md#plugins). */
const FILTERS = {
  all: () => true,
  active: (row) => row.state === "loaded",
  disabled: (row) => row.installed !== null && !row.installed.enabled,
  updates: (row) => hasUpdate(row),
  problems: (row) => problemOf(row),
};

/** The core update row of Installed with its notices, drawn above the other lines when a newer core release is listed (docs/spec/settings.md#plugins). */
function appRows(release, update) {
  const app = appUpdate.status();
  if (app.available === null) return [];
  const busyUpdate = app.operation !== null && (app.operation.state === "staging" || app.operation.state === "applying");
  if (app.operation?.state === "failed") showTabError(appUpdateError(app.operation).key, appUpdateError(app.operation).text);
  else hideTabError(APP_UPDATE_PLACE);
  // The core row is a plugin row with the same parts: the lead, the name with its badge, the meta line and the actions (docs/spec/settings.md#plugins).
  const head = [plugLab([plugName("core"), badge({ text: `업데이트 ${app.available.version}`, tone: "acc" })]), settingsPluginMetaElement(document, { text: `core · v${app.version}` })];
  if (busyUpdate) head.push(caption(`${app.available.version} 업데이트 진행 중`));
  const actions = [];
  if (app.available.release !== null) {
    actions.push(componentButton({ label: "릴리스 페이지", expose: "core.settings-tab.plugins.app-release", command: release, params: {}, variant: "ghost", size: "md" }));
  }
  actions.push(componentButton({ label: "업데이트", expose: "core.settings-tab.plugins.app-update", command: update, params: {}, disabled: busyUpdate || busy(), variant: "secondary", size: "sm" }));
  const row = { lead: [letterMark({ name: "core", id: "core" }), plugHead(head)], children: [pluginActionsOf(actions)] };
  const notices = app.incompatible.map((item) => plugCaption(`${item.id} ${item.installed} (${item.range}): ${app.available.version}에 맞는 ${item.compatible ? `최신 버전 ${item.compatible}` : "버전 없음"}`, "core.settings-tab.plugins.incompatible"));
  return [appUpdateRow(row), ...notices];
}

/** The rows of the outdated persistent services, in sidecar order: the versions, and the action that ends their sessions and replaces the service,
 * or ends it when the sidecar is no longer declared (docs/spec/settings.md#plugins). */
function outdatedRows(replace) {
  return pluginOperations.status().outdated.map((item) => {
    const declared = item.installed !== null;
    // default: docs/spec/settings.md#plugins, a running side that the service did not report shows the label previous version.
    // The sidecar row is a plugin row: its name is the sidecar id, since the outdated status names no package (docs/spec/settings.md#plugins).
    const running = item.running ? `v${item.running}` : "이전 버전";
    const head = [plugLab([plugName(item.sidecar), badge({ text: `업데이트 ${declared ? item.installed : "선언 없음"}`, tone: "acc" })]), settingsPluginMetaElement(document, { text: `사이드카 · ${item.sidecar} · ${running}` })];
    const action = componentButton({ label: `세션 ${item.sessions}개를 끝내고 ${declared ? "적용" : "종료"}`,
      expose: "core.settings-tab.plugins.replace", command: replace, params: { sidecar: item.sidecar }, key: item.sidecar, disabled: busy(), variant: "secondary", size: "sm",
    });
    return outdatedRow({ sidecar: item.sidecar, lead: [letterMark({ name: item.sidecar, id: item.sidecar }), plugHead(head)], children: [pluginActionsOf([action])] });
  });
}

/** The installed rows in the order of the page: a problem first, then an update, then the rest (docs/spec/settings.md#plugins). */
const sortedInstalled = () => installedRows().toSorted(byRank);

/**
 * PluginHead of the page Installed: the update lines of the core and of the outdated sidecars, and the toolbar with the search, the
 * filter with its counts and the update of all. Its declared commands are, by position, 1 search, 2 filter, 3 update-all, 4 release, 5 app-update
 * and 6 replace (docs/spec/settings.md#special-components).
 */
export function pluginHeadRows([search, filter, updateAll, release, appUpdate, replace]) {
  const rows = sortedInstalled();
  const counts = Object.fromEntries(Object.keys(FILTERS).map((name) => [name, rows.filter(FILTERS[name]).length]));
  const updates = rows.filter(hasUpdate);
  const searchEl = searchField({ placeholder: "설치된 플러그인 찾기", now: state.query, command: search, expose: "core.settings-tab.search" });
  const filterEl = segmented({
    key: "filter", label: "거르기", now: state.filter, command: filter, expose: "core.settings-tab.filter", params: (filter) => ({ filter }),
    options: [["all", `전체 ${counts.all}`], ["active", `사용 중 ${counts.active}`], ["disabled", `꺼짐 ${counts.disabled}`], ["updates", `업데이트 ${counts.updates}`], ["problems", `문제 ${counts.problems}`]],
  });
  const updateAllEl = updates.length ? [componentButton({ label: `모두 업데이트 (${updates.length})`, expose: "core.settings-tab.plugins.update-all", command: updateAll, params: {}, disabled: busy(), variant: "secondary", size: "sm" })] : [];
  return { before: [pluginTool(searchEl, filterEl, updateAllEl)], rows: [...appRows(release, appUpdate), ...outdatedRows(replace)] };
}

/** InstalledList of the page Installed: the rows that the filter and the search keep, and the card that opens Browse. Its declared commands
 * are, by position, 1 install, 2 update, 3 enable, 4 disable, 5 open and 6 browse (docs/spec/settings.md#special-components). */
export function installedListRows(commands) {
  const browse = commands[5];
  const list = installedList(sortedInstalled(), state.filter, state.query.trim().toLowerCase(), commands);
  const card = browseCard([browseText("플러그인 찾아보기", plugCaption(`카탈로그 ${catalogRows().length}개 중 ${catalogRows().filter((r) => r.state === "available").length}개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다.`)),
    componentButton({ label: "찾아보기", expose: "core.settings-tab.nav", command: browse, params: { page: "browse" }, variant: "primary", size: "md", icon: "search" })]);
  return { rows: [list], after: [card] };
}

/**
 * The count of the menu badge of Installed: a problem count (warn), else an update count (acc), else the folder count of the plugin state
 * (plain), which counts the plugin folders of plugins/ (docs/spec/settings.md#menu). Before the state is read there is no folder count, and
 * the text is null.
 */
export function installedBadge() {
  const rows = installedRows();
  const problems = rows.filter(problemOf).length;
  if (problems) return { text: String(problems), tone: "warn", title: `문제 ${problems}` };
  const updates = rows.filter(hasUpdate).length;
  if (updates) return { text: String(updates), tone: "acc", title: `업데이트 ${updates}` };
  const state = pluginOperations.state();
  return { text: state ? String(state.folders) : null, tone: null, title: null };
}

/** The catalog rows of Browse in the chosen order, the rows that the query, the maker and the switch keep, the count of the rows of each
 * category chip, and the rows that the category keeps and that show (docs/spec/settings.md#browse). */
function browseRows() {
  const all = catalogRows().toSorted(browseOrder(state.browse.sort));
  const query = state.browse.query.trim().toLowerCase();
  const hide = state.browse.hideInstalled;
  const maker = state.browse.maker;
  const base = all.filter((row) => (!hide || row.installed === null)
    && (maker === "all" || (maker === "official") === (row.maker === "soksak"))
    // default: a row field without text contributes no text to the search.
    && (query === "" || [row.name, row.id, row.package, row.description, row.maker].some((text) => typeof text === "string" && text.toLowerCase().includes(query))));
  // A chip counts the rows of its category among the rows that the other filters keep; All counts all of them.
  const inCategory = (row, category) => category === "all" || row.categories.includes(category);
  const counts = Object.fromEntries(BROWSE_CATEGORIES.map((category) => [category, base.filter((row) => inCategory(row, category)).length]));
  const matched = base.filter((row) => inCategory(row, state.browse.category));
  return { all, base, matched, counts, shown: matched.slice(0, state.browse.shown) };
}

/**
 * BrowseHead of the page Browse: the search, the segment of the maker, the sort, the switch and the count line. Its one declared
 * command is the command of the head (docs/spec/settings.md#special-components).
 */
export function browseHeadRows([browse]) {
  const { all, matched, counts } = browseRows();
  return [browseHead(all, matched, counts, browse)];
}

/**
 * BrowseRow of the page Browse: the catalog rows that show, the line when no row matches, and the button of the next rows. Its declared
 * commands are the install, the plugin page and the next rows, by position (docs/spec/settings.md#special-components).
 */
export function browseListRows([install, open, more]) {
  const { matched, shown } = browseRows();
  const items = shown.map((row) => browseRow(row, [install, open]));
  if (shown.length === 0) items.push(caption("맞는 플러그인이 없다."));
  const rows = [pluginListOf(items)];
  if (matched.length > shown.length) {
    const next = Math.min(30, matched.length - shown.length);
    rows.push(componentButton({ label: `${next}개 더 보기`, expose: "core.settings-tab.browse-more", command: more, params: { more: true }, variant: "secondary", size: "sm" }));
  }
  return rows;
}

/** The local midnight of an update date of the index, which has the form YYYY-MM-DD (docs/spec/installation.md#registry-index). */
function updateDay(text) {
  const [year, month, day] = text.split("-").map(Number);
  return new Date(year, month - 1, day).getTime();
}

/** The comparison of the rows of Browse: updated puts the newest update date first, a row without a date last; name orders by name in the order of the locale ko. A tie is ordered by name. */
function browseOrder(sort) {
  const byName = byPluginName;
  if (sort === "installs") {
    return (a, b) => {
      // A row without a count of installs is listed last (docs/spec/settings.md#browse).
      if (a.installs === null || b.installs === null) return a.installs === b.installs ? byName(a, b) : a.installs === null ? 1 : -1;
      const difference = b.installs - a.installs;
      return difference !== 0 ? difference : byName(a, b);
    };
  }
  if (sort !== "updated") return byName;
  return (a, b) => {
    const left = a.updated;
    const right = b.updated;
    if (left !== right) return left < right ? 1 : -1;
    return byName(a, b);
  };
}

/** The count of installs of a catalog row in the form of the design: the plain count below 1000, else thousands with one decimal below
 * 10000 and none from 10000 on (docs/spec/settings.md#browse). */
function installsLabel(count) {
  if (count < 1000) return String(count);
  return `${(count / 1000).toFixed(count >= 10000 ? 0 : 1)}k`;
}

/** The count line of Browse: the catalog count, or while a filter applies, the rows that the filter keeps over the catalog count, as the
 * design draws it (docs/spec/settings.md#browse). */
export function browseCountLine(matched, total, filtered) {
  return filtered ? `${matched}개 / ${total}` : `${total}개`;
}

/** BrowseHead: the search and the select Sort, the chips of the categories with their counts, and the segment of the maker, the switch and
 * the count line (docs/spec/settings.md#browse). */
function browseHead(all, matched, counts, command) {
  const hide = state.browse.hideInstalled;
  const query = state.browse.query.trim().toLowerCase();
  const maker = state.browse.maker;
  const category = state.browse.category;
  const search = searchField({ placeholder: "이름, 기능, 만든 이로 찾기", now: state.browse.query, command, params: { hideInstalled: hide, maker, category }, expose: "core.settings-tab.browse-search" });
  const order = select({
    key: "browse-sort", options: [["installs", "설치 많은 순"], ["updated", "최근 업데이트 순"], ["name", "이름 순"]], now: state.browse.sort, label: "정렬",
    command, params: {}, valueName: "sort", expose: "core.settings-tab.browse-sort",
  });
  // The chips are the radios settingsBrowseCategory: each shows its count, a category without a row is disabled except All, and the press of
  // a chip runs the command with its category (docs/spec/settings.md#browse).
  const { box: chips, segments: chipSegments } = settingsBrowseCategoryElement(document, {
    name: "core.settings-tab.browse-categories", choice: "core.settings-tab.browse-category", label: "분류", now: category,
    options: BROWSE_CATEGORIES.map((value) => ({ value, text: value === "all" ? "전체" : categoryLabel(value), count: counts[value], disabled: value !== "all" && counts[value] === 0 })),
    report: (text) => showError(document, "workbench", text),
  });
  for (const { value, el } of chipSegments) {
    el.dataset.value = value;
    mark(el, command, { category: value });
  }
  const makers = segmented({
    key: "browse-maker", label: "만든 이", now: maker, command, expose: "core.settings-tab.browse-maker",
    options: [["all", "모두"], ["official", "공식"], ["community", "커뮤니티"]], params: (value) => ({ maker: value }),
  });
  const switchEl = toggle({ key: "hideInstalled", now: hide, expose: "core.settings-tab.browse-hide", command, params: { query: state.browse.query, maker, category }, valueName: "hideInstalled", label: "설치한 것 숨기기" });
  const filtered = query !== "" || hide || maker !== "all" || category !== "all";
  const count = caption(browseCountLine(matched.length, all.length, filtered));
  // The lines of Browse: the search, which grows, with the select Sort; the category chips; and the segment of the maker with the switch
  // and the count at the end of the line (docs/spec/settings.md#browse).
  const top = settingsBrowseTopElement(document);
  top.append(settingsBrowseSearchElement(document), settingsBrowseSortElement(document));
  top.children[0].append(search);
  top.children[1].append(order);
  const end = settingsBrowseCountElement(document);
  end.append(count);
  const sub = settingsBrowseSubElement(document);
  sub.append(makers, switchEl, end);
  const head = settingsBrowseHeadElement(document);
  head.append(row({ label: "", control: top, key: "browse-top" }), row({ label: "", control: chips, key: "browse-category" }), row({ label: "", control: sub, key: "browse-sub" }));
  return head;
}

/** The description line of a plugin, a named element of the plugin pages (docs/spec/settings.md#plugin-page). */
function descriptionLine(text) {
  return plugCaption(text, "core.settings-tab.plugins.about");
}

/** The version text of a catalog plugin: its latest version, or the line that no version fits the running core (docs/spec/installation.md#plugin-states). */
export function versionText(item) {
  if (item.latest !== null) return `v${item.latest}`;
  if (item.incompatible) return `core ${pluginOperations.status().core}에 맞는 버전 없음`;
  // A version that is not known is left out (docs/spec/settings.md#plugins).
  return item.installed === null ? "" : `v${item.installed.version}`;
}

/** BrowseRow: one row of Browse (docs/spec/settings.md#plugins), the letter, the name, the description and the meta line, and the install state. */
/** The meta line of a row of Browse: the category labels of the registry entry, its maker and its update date; a part without a value is left out
 * (docs/spec/settings.md#browse). */
function browseMetaOf(item) {
  // The category labels show only while the chip All is chosen (docs/spec/settings.md#browse).
  const categories = state.browse.category === "all" ? item.categories.map(categoryLabel).join(", ") : "";
  const installs = item.installs === null || item.installs === undefined ? "" : `설치 ${installsLabel(item.installs)}`;
  const updated = item.updated ? `업데이트 ${dayLabel(updateDay(item.updated), Date.now())}` : "";
  const incompatible = item.incompatible && item.latest === null ? `core ${pluginOperations.status().core}에 맞는 버전 없음` : "";
  return [categories, item.maker, installs, updated, incompatible].filter(Boolean).join(" · ");
}

export function browseRow(input, [install, open]) {
  const item = readRow(input);
  // The name is settingsPluginName of the spec, on the name line with the badges, as the other plugin rows hold them.
  const name = settingsPluginNameElement(document, { name: "core.settings-tab.browse-row", label: item.name, item: `plugin:${item.id}` });
  mark(name, open, { plugin: item.id });
  const lab = [name];
  if (item.maker === "soksak") lab.push(badge({ text: "공식" }));
  for (const id of item.needs) lab.push(badge({ text: `${id} 필요`, tone: "warn" }));
  const head = [plugLab(lab)];
  if (item.description) head.push(descriptionLine(item.description));
  head.push(caption(browseMetaOf(item)));
  const actions = [];
  if (item.installed === null) actions.push(action(item.id, "install", "설치", install, { plugin: item.id }, "primary", "settings-plus"));
  else if (item.installed.enabled) actions.push(badge({ text: "설치됨", tone: "ok" }));
  else actions.push(badge({ text: "설치됨 · 꺼짐" }));
  return plugRow({ plugin: item.id, label: item.name, lead: [letterMark(item), plugHead(head)], children: [pluginActionsOf(actions)] });
}

/** The page of one plugin: its info card, then the groups Accounts, Settings, Sections, window sidebar and card sidebar (docs/spec/settings.md#plugin-page). */
export function pluginPage(id) {
  const item = statusRows().find((row) => row.id === id);
  if (!item) throw new Error(`plugin ${id} is not in the plugin state`);
  // default: a plugin that is not loaded has no unit.
  const unit = pluginUnits().find((u) => u.id === id) ?? null;
  const body = [];
  body.push(infoCard(item, unit));
  if (unit && pluginAccounts(id)?.accounts) body.push(...accountsGroup([id]));
  body.push(...settingsGroups(unit));
  // The group of a plugin without sections is not drawn (docs/spec/settings.md#plugin-page).
  if (unit && unit.sections.length > 0) body.push(section({ label: "섹션", description: "이 플러그인이 사이드바에 제공하는 섹션.", rows: [sectionChips(unit)] }));
  // The window selectors come from the loaded manifest; a plugin that is not loaded declares none, so its group does not show.
  if (unit) body.push(pluginSideSection(id, "win"));
  if (unit?.surface) body.push(pluginSideSection(id, "card"));
  return body;
}

/** The labels of the states of a contribution to an extension point (docs/spec/plugins.md#extension-points). */
const CONTRIBUTION_STATES = { connected: "연결됨", "provider-missing": "제공자 없음", "version-mismatch": "version 불일치", invalid: "오류" };

/** One line for each contribution of the plugin: its point, its number and its state; an invalid contribution shows its error through the error display. */
function contributionLines(id) {
  return contributionsState().filter((entry) => entry.plugin === id).map((entry) => {
    if (!Object.hasOwn(CONTRIBUTION_STATES, entry.state)) throw new Error(`contribution of ${id} has an unknown state ${entry.state}`);
    const where = `plugin ${id} contribution ${entry.point} ${entry.index + 1}`;
    // An invalid contribution shows its reason in place of the state label, and the error display marks it as an error.
    const text = entry.state === "invalid" ? `${entry.point} 기여 ${entry.index + 1}: ${entry.reason}` : `${entry.point} 기여 ${entry.index + 1}: ${CONTRIBUTION_STATES[entry.state]}`;
    if (entry.state === "invalid") showTabError(where, text);
    else hideTabError(where);
    const el = plugCaption(text, "core.settings-tab.plugins.contribution");
    el.dataset.state = entry.state;
    return el;
  });
}

/**
 * The plugin page before installation (pluginPreviewC of the settings design): the card row with the letter icon, the name, the meta line and
 * the install button, which names the required plugins that install with it; the rows requires, sidecars and contributes; and the line under the box
 * (docs/spec/settings.md#plugin-page).
 */
/**
 * The first row of the page of an uninstalled plugin, settingsPluginPreviewRow of the spec: the Mark, the head with the name and its badge
 * and the meta line, and the install button in the actions (docs/spec/settings.md#plugin-page).
 */
function previewRow(item, meta, install) {
  const lab = [plugName(item.name), ...(item.maker === "soksak" ? [badge({ text: "공식" })] : [])];
  const head = plugHead([plugLab(lab), settingsPluginMetaElement(document, { text: meta })]);
  const el = settingsPluginPreviewRowElement(document, { label: item.name, lead: [letterMark(item), head], children: [pluginActionsOf([install])] });
  el.dataset.row = "install";
  return el;
}

function previewSection(item, lines) {
  // default: a plugin without a version that installation selects names no dependency.
  const needs = (item.dependencies ?? []).map((id) => ({ name: nameOfPlugin(id), installed: statusRows().find((other) => other.id === id)?.installed != null }));
  const missing = needs.filter((need) => !need.installed);
  const install = componentButton({
    label: missing.length ? `${missing.map((need) => need.name).join(", ")}와 함께 설치` : "설치", variant: "primary", icon: "settings-plus",
    command: "core.plugins.install", params: { plugin: item.id }, expose: "core.settings-tab.plugins.action", key: `${item.id}:install`, disabled: busy(),
  });
  // default: a plugin that the registry index does not list is named by its key, and one without a selected version shows no version.
  const meta = [item.package ?? item.id, item.latest === null ? null : `v${item.latest}`].filter(Boolean).join(" · ");
  // The row Requires is the line settingsPluginNeeds of the spec: each required plugin is settingsPluginNeed, its name and its badge, and a
  // plugin without dependencies shows the name None (docs/spec/settings.md#plugin-page).
  const required = settingsPluginNeedsElement(document);
  required.append(...(needs.length === 0 ? [settingsPluginNeedNameElement(document, { text: "없음" })] : needs.map((need) => {
    const line = settingsPluginNeedElement(document);
    line.append(settingsPluginNeedNameElement(document, { text: need.name }), need.installed ? badge({ text: "있음", tone: "ok" }) : badge({ text: "함께 설치됨", tone: "warn" }));
    return line;
  })));
  // default: a registry entry without a category, maker or update date shows a dash (docs/spec/settings.md#plugin-page).
  const categories = (item.categories ?? []).map(categoryLabel).join(", ") || "—";
  const maker = item.maker ? (item.maker === "soksak" ? "soksak (공식)" : item.maker) : "—";
  // The line under the box is the paragraph settingsSectionNote of the spec (docs/spec/settings.md#plugin-page).
  const after = settingsSectionNoteElement(document, { text: "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다." });
  return section({ rows: [...lines,
    previewRow(item, meta, install),
    row({ label: "분류", description: categories, key: "category" }),
    row({ label: "만든 이", description: maker, key: "maker" }),
    // The listing refuses a registry entry without installs (docs/spec/settings.md#browse), so the count is always present.
    row({ label: "설치 수", description: installsLabel(item.installs), key: "installs" }),
    row({ label: "업데이트", description: item.updated ? dayLabel(updateDay(item.updated), Date.now()) : "—", key: "updated" }),
    row({ label: "필요", control: required, key: "requires" }),
    row({ label: "사이드카", description: sidecarText(item.sidecars), key: "sidecars" }),
    // An uninstalled plugin has no loaded manifest, so the row Contributes is the dash (docs/spec/settings.md#plugin-page).
    row({ label: "더하는 것", description: "—", key: "contributes" })], after: [after] });
}

/** The info card of a plugin: before installation the install line, after it the switch, the dependency line and the removal (docs/spec/settings.md#plugin-page). */
export function infoCard(input, unit) {
  const item = readRow(input);
  // The page head draws the name and the description once, so the section has no title and holds only the rows, in the box of the
  // design (pluginInfoC, docs/spec/settings.md#plugin-page).
  const lines = contributionLines(item.id);
  if (item.installed === null) return previewSection(item, lines);
  const controls = [];
  if (developmentBuild(item)) controls.push(badge({ text: "개발 빌드", tone: "warn", title: `설치 ${item.installed.version} > 배포 ${item.latest}` }));
  // The page runs the row commands of the declared InstalledList, as its use row holds the actions of the plugin row.
  const commands = rowCommands(declaredItemCommands("installed", "InstalledList"));
  controls.push(enableSwitch(item, commands));
  if (hasUpdate(item)) controls.push(action(item.id, "update", `${item.latest} 로 업데이트`, commands.update, { plugin: item.id }));
  const ending = heldAction(item.id, commands);
  if (ending) controls.push(ending);
  // The rows enable, requires and remove.
  const rows = [...lines, row({ label: "사용", description: useMetaOf(item), key: "enable", extras: controls })];
  for (const id of item.needs) {
    const name = nameOfPlugin(id);
    rows.push(row({ label: "필요", description: needWarn(`필요한 ${name}(${id}) 플러그인이 설치되어 있지 않다.`), control: action(item.id, "install-dependency", `${name} 설치`, commands.install, { plugin: id }, "primary"), key: "requires" }));
  }
  rows.push(row({ label: "제거", description: "설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.", control: removal(item), key: "remove" }));
  return section({ rows });
}

/** The removal control of the row remove: the remove button, and after it the cancel and confirm buttons, all small (docs/spec/settings.md#plugin-page). */
function removal(item) {
  const asked = state.confirm !== null && state.confirm.kind === "plugin" && state.confirm.id === item.id;
  const params = (answer) => ({ kind: "plugin", id: item.id, answer });
  // The removal control is the line settingsPluginRemoval of the spec (docs/spec/settings.md#plugin-page).
  const line = settingsPluginRemovalElement(document);
  if (!asked) {
    line.append(componentButton({ label: "제거…", variant: "danger", size: "sm", expose: "core.settings-tab.delete", command: "core.settings-tab.confirm", params: params("ask") }));
    return line;
  }
  line.append(
    componentButton({ label: "취소", variant: "ghost", size: "sm", expose: "core.settings-tab.confirm-no", command: "core.settings-tab.confirm", params: params("no") }),
    componentButton({ label: "제거", variant: "danger", size: "sm", expose: "core.settings-tab.confirm-yes", command: "core.settings-tab.confirm", params: params("yes") }),
  );
  return line;
}

/** The sections of a plugin as read-only chips. */
function sectionChips(unit) {
  // The chips stand in settingsPluginSections of the spec (docs/spec/settings.md#plugin-page).
  const chips = settingsPluginSectionsElement(document);
  chips.append(...sectionNames(unit.sections).map((name) => plugChip(name)));
  return chips;
}

/** The warning of the row Requires of an installed plugin, settingsPluginWarn of the spec: the warn mark and its text (docs/spec/settings.md#plugin-page). */
function needWarn(text) {
  const warn = settingsPluginWarnElement(document);
  warn.append(settingsPluginWarnMarkElement(document, { icon: "badge-warn" }), settingsPluginWarnTextElement(document, { text }));
  return warn;
}

/** The toolbar of Installed, settingsPluginTool of the spec: the search in its place settingsToolSearch, the filter, the free room
 * settingsToolFill and the trailing buttons, in one wrapping line (docs/spec/settings.md#plugins). */
function pluginTool(search, filter, trailing) {
  const tool = settingsPluginToolElement(document);
  const place = settingsToolSearchElement(document);
  place.append(search);
  tool.append(place, filter, settingsToolFillElement(document), ...trailing);
  return tool;
}

/** The text of the card that opens Browse, settingsBrowseText of the spec: the title settingsBrowseTitle over the caption. */
function browseText(title, caption) {
  const text = settingsBrowseTextElement(document);
  text.append(settingsBrowseTitleElement(document, { text: title }), caption);
  return text;
}

/** The card of Installed that opens Browse, settingsBrowseCard of the spec around its dashed box settingsBrowseBox (docs/spec/settings.md#plugins). */
function browseCard(items) {
  const box = settingsBrowseBoxElement(document);
  box.append(...items);
  const card = settingsBrowseCardElement(document);
  card.append(box);
  return card;
}

/**
 * The sections of the settings pages that the plugin declares, drawn by the renderer of declared pages; a plugin that declares no page, or
 * that is not loaded, shows the settings group with its empty line (docs/spec/settings.md#plugin-page).
 */
function settingsGroups(unit) {
  // default: a plugin that is not loaded has no unit and so no declared page.
  const pages = unit?.settings ?? [];
  if (pages.length === 0) return [section({ label: "설정", description: "플러그인이 선언한 설정.", rows: [caption("이 플러그인에는 설정이 없다.")] })];
  return pages.flatMap((page) => declaredPage(page, { plugin: unit.id }));
}

/** The rows of the group Account of one plugin: a row for each account, and the row of the new account (docs/spec/settings.md#plugin-page). */
function accountRows(plugin, listed, commands) {
  // default: a plugin without an account draft starts with an empty draft (docs/spec/plugins.md#accounts).
  const draft = state.accounts[plugin] ?? { id: "", kind: null };
  const declared = pluginAccounts(plugin).accounts;
  // A failed status run shows its error inline in the row and is recorded once; no toast is shown for it (docs/spec/plugins.md#accounts).
  for (const account of listed) {
    const where = `account:${plugin}:${account.id}`;
    if (account.error !== null) recordTabError(where, account.error);
    else hideTabError(where);
  }
  const { rows, fresh, error, help } = accountList({
    plugin, accounts: listed, kinds: declared.kinds, providers: declared.providers ?? [], commands, params: (account) => ({ plugin, id: account.id }), draft: { id: draft.id, kind: draft.kind }, // default: a declaration without providers has none to display.
  });
  // The error of the identifier goes through the error display path, which records it once when it appears (docs/spec/settings.md#controls).
  if (error !== null) showTabError(`settings account-id:${plugin}`, error);
  else hideTabError(`settings account-id:${plugin}`);
  return [...rows, row({ label: "새 계정", control: fresh, extras: [help], key: "account-new", wide: true })];
}

/** The row of one plugin's AccountList in the agent page, named by the plugin, with the accounts it lists (docs/spec/settings.md#agents). */
export function accountPluginRow(plugin, listed, commands) {
  const list = settingsAccountListElement(document);
  list.append(...accountRows(plugin, listed, commands));
  // default: a plugin that is not loaded in this window is named by its id (docs/spec/settings.md#agents).
  const name = pluginUnits().find((unit) => unit.id === plugin)?.name ?? plugin;
  return row({ label: name, control: list, wide: true, key: `account-list:${plugin}` });
}

/** The groups Account of the plugin page, one per plugin, each with its AccountList and the new account row (docs/spec/settings.md#plugin-page). */
export function accountsGroup(plugins) {
  return plugins.map((plugin) => section({ label: "계정", description: ACCOUNTS_DESCRIPTION, rows: accountRows(plugin, accounts.list(plugin), ACCOUNT_COMMANDS) }));
}

/** The items of the group Plugins with settings: every installed plugin by id, whether or not it declares settings (docs/spec/settings.md#menu). */
export function pluginMenuItems() {
  return menuItemsOf(statusRows()).filter(menuPlugin);
}

/** A plugin of the group of plugins with settings: loaded and enabled, and it declares a setting or an account (docs/spec/settings.md#menu). */
function menuPlugin(row) {
  if (!row.installed.enabled || !pluginUnits().some((unit) => unit.id === row.id)) return false;
  return Object.values(settingDefinitions()).some((def) => def.plugin === row.id) || Boolean(pluginAccounts(row.id)?.accounts);
}

/** The installed rows of the state, by id; a plugin that is not installed has no item. */
export function menuItemsOf(rows) {
  return rows.filter((row) => row.installed !== null).toSorted((a, b) => a.id.localeCompare(b.id));
}
