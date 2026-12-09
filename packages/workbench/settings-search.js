// The search of the settings tab (docs/spec/settings.md#search). The query is matched at each input event over the loaded data: the core rows,
// the plugin settings, the installed plugins and the catalog plugins that are not installed. The match is a case-insensitive substring.
import { ALL_ROWS, PAGES } from "./settings-rows.js";
import { matchSettings } from "./settings-match.js";
import { pluginUnits } from "./environment.js";
import { settingDefinitions } from "./settings.js";
import { pluginOperations } from "./installed-plugins.js";
import { badge, browseCard, caption, searchHead, section, settingsPluginListElement, settingsSearchCrumbElement } from "./settings-components.js";
import { coreRowFor, scopeSegment } from "./settings-pages.js";
import { projectSelected, global } from "./settings-state.js";
import { pluginRow } from "./settings-plugins.js";
import { declaredItemCommands, pluginKeyRow } from "./settings-declared.js";

/** The matches of the query over the loaded data, computed by the pure matcher (settings-match.js). */
function matchesOf(query) {
  return matchSettings({
    query,
    rows: ALL_ROWS,
    pluginUnits: pluginUnits(),
    settingDefs: settingDefinitions(),
    plugins: pluginOperations.status().plugins,
  });
}

/** The heading of a core page in the result. */
const pageName = (page) => PAGES.find((item) => item.id === page).name;

/** The element of the search result for the query (docs/spec/settings.md#search). */
export function searchPage(query) {
  const { core, pluginSettings: plugins, installed, catalog, settings: keys } = matchesOf(query.toLowerCase());
  const count = keys.length;
  // The scope control follows the rule of the page head: a setting that a project can override shows the segment while a project is selected.
  const scope = projectSelected() && keys.some((key) => !global(key)) ? scopeSegment(keys.filter((key) => !global(key))) : badge({ text: "전역 전용" });
  const head = searchHead({ query, countLine: `${count}개 설정${installed.length ? ` · 플러그인 ${installed.length}개` : ""}`, scope });
  const out = [head];
  if (count === 0 && installed.length === 0 && catalog.length === 0) {
    out.push(caption("일치하는 설정이 없다."));
    return out;
  }
  for (const page of PAGES.map((item) => item.id)) {
    const matches = core.filter((def) => def.page === page);
    if (matches.length === 0) continue;
    const rows = matches.flatMap((def) => [settingsSearchCrumbElement(document, { text: `${pageName(page)} · ${def.group}` }), coreRowFor(def)]);
    out.push(section({ label: pageName(page), rows }));
  }
  for (const [key, def] of plugins) {
    const unit = pluginUnits().find((item) => item.id === def.plugin);
    // default: a plugin that no unit names is labelled by its id.
    const label = `플러그인 › ${unit?.name ?? def.plugin}`;
    out.push(section({ label, rows: [settingsSearchCrumbElement(document, { text: label }), pluginKeyRow(key)] }));
  }
  if (installed.length) {
    const list = settingsPluginListElement(document.createElement("div"));
    list.append(...installed.map((item) => pluginRow(item, declaredItemCommands("installed", "InstalledList"))));
    out.push(section({ label: "설치된 플러그인", rows: [list] }));
  }
  if (catalog.length) {
    const names = catalog.slice(0, 4).map((item) => item.name).join(", ") + (catalog.length > 4 ? " …" : "");
    out.push(browseCard({ count: catalog.length, names, query }));
  }
  return out;
}

/** The matches of a query for the status core.settings-tab: the keys of the settings, the ids of the installed plugins, and the catalog count. */
export function searchResults(query) {
  const { settings, pluginIds, catalogCount } = matchesOf(query.toLowerCase());
  return { settings, plugins: pluginIds, catalog: catalogCount };
}
