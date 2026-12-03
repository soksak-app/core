// Operations on installed plugins and the core.plugins status (Plugin screen in docs/spec/installation.md and plugin
// operations inside the application). The host provides pluginsState and pluginsRun;
// without a host, only the plugins that the window loaded are shown and there are no operations.

import { beginOperation } from "./operations.js";
import { errorText } from "./error-text.js";
import { compareVersions, rangeContains } from "@soksak/plugin-api";

export const PLUGIN_ACTIONS = ["install", "update", "remove", "enable", "disable"];

/**
 * Builds the sidecars that a plugin names as {name, range, version} in name order. For an installed plugin it uses the range of the installed.json
 * entry and the installed sidecar version; otherwise the range of the version that installation selects for the running core; otherwise the
 * dependencies of the loaded manifest. A plugin without any of them, an incompatible plugin that is neither installed nor loaded, has no
 * sidecars to name: the result is null.
 */
function sidecarsOf(record, selected, unit, state) {
  let ranges;
  if (record) ranges = Object.entries(record.sidecars);
  else if (selected) ranges = Object.entries(selected.sidecars);
  else if (unit) ranges = Object.entries(unit.dependencies);
  else return null;
  return ranges.sort(([a], [b]) => a.localeCompare(b)).map(([name, range]) => ({
    name, range,
    // default: a sidecar without host state or not installed has an unknown version (null).
    version: state?.installed.sidecars[name]?.version ?? null,
  }));
}

/** The registry index lists a version of the installed plugin of row that is newer than the installed version. */
export function hasUpdate(row) {
  return row.installed !== null && row.latest !== null && compareVersions(row.latest, row.installed.version) > 0;
}

// The fields of a plugin entry of the registry index of format 4 that a row shows, each with its form: maker is the maker of plugin.json,
// 1 to 100 characters, categories its plugin categories, updated a UTC date and installs a non-negative count (docs/spec/installation.md#registry-index).
const LISTING = {
  maker: (value) => typeof value === "string" && [...value].length >= 1 && [...value].length <= 100,
  categories: (value) => Array.isArray(value) && value.every((category) => typeof category === "string"),
  updated: (value) => typeof value === "string" && /^\d{4}-\d{2}-\d{2}$/.test(value),
  installs: (value) => Number.isInteger(value) && value >= 0,
};

/** The maker, the categories and the update date of a registry entry; an entry without one of them in its form is refused by name. */
function listingOf(entry) {
  for (const [field, valid] of Object.entries(LISTING)) {
    if (!valid(entry[field])) throw new Error(`registry index: plugin ${entry.id} has no ${field} of the index form, it has ${String(JSON.stringify(entry[field]))}`);
  }
  return { maker: entry.maker, categories: entry.categories, updated: entry.updated, installs: entry.installs };
}

/** The plugin ids that a registry version names in plugins, the map of its plugin dependencies (docs/spec/installation.md#registry-index). */
function pluginDependencies(id, version, plugins) {
  const map = version.plugins;
  if (map === null || typeof map !== "object" || Array.isArray(map)) {
    throw new Error(`registry index: plugin ${id} ${version.version} has no plugins map of its plugin dependencies, it has ${String(JSON.stringify(map))}`);
  }
  // The map names each dependency by its package; the status names it by the id of the plugin of the index with that package.
  const ids = Object.keys(map).map((name) => {
    const provider = plugins.find((entry) => entry.package === name);
    if (!provider) throw new Error(`registry index: plugin ${id} ${version.version} depends on the package ${name}, which no plugin of the index has`);
    return provider.id;
  });
  // default: the ids are listed in id order, as the mygo host lists them (docs/spec/installation.md#plugin-operations-in-the-application).
  return ids.toSorted();
}

/**
 * Builds the list rows in id order. loaded holds the manifests of the plugins that the window loaded; state is the result
 * of pluginsState of the host, and null if there is no host; refused holds the ids of the installed plugins whose entry or
 * manifest the window refused (docs/spec/installation.md#serving-installed-plugins).
 */
export function pluginRows(loaded, state, refused, unmet = new Map()) {
  const byId = new Map(loaded.map((unit) => [unit.id, unit]));
  if (!state) {
    return [...byId.values()].sort((a, b) => a.id.localeCompare(b.id)).map((unit) => ({
      id: unit.id, name: unit.name, description: unit.description, state: "loaded", installed: null, latest: null, incompatible: false,
      // default: a loaded plugin without a composition declaration has no composition (null).
      composition: unit.composition ?? null,
      sidecars: sidecarsOf(null, null, unit, null),
      // The fields that need the plugin state are null until the state is read (docs/spec/installation.md#plugin-states).
      package: null, dependencies: null, needs: null, maker: null, categories: null, updated: null, installs: null,
    }));
  }
  const installed = state.installed.plugins;
  // If the index is absent or could not be read, there are no registry plugins. A revoked version is withdrawn, so the
  // entry keeps only the versions that are not revoked (docs/spec/installation.md#version-selection).
  const listed = Array.isArray(state.index?.plugins);
  const revoked = listed ? state.index.revoked.plugins : [];
  const indexed = new Map(listed ? state.index.plugins.map((entry) => [entry.id, {
    ...entry, versions: entry.versions.filter((item) => !revoked.some((r) => r.id === entry.id && r.version === item.version)),
  }]) : []);
  // A plugin without a usable version is not offered; an installed or loaded one keeps its row.
  const ids = [...new Set([...byId.keys(), ...Object.keys(installed), ...[...indexed.values()].filter((entry) => entry.versions.length).map((entry) => entry.id)])].sort();
  return ids.map((id) => {
    const unit = byId.get(id);
    const entry = indexed.get(id);
    const record = Object.hasOwn(installed, id) ? installed[id] : null;
    let status;
    if (unit && record && record.enabled && record.version === unit.version) status = "loaded";
    else if (!unit && record && !record.enabled) status = "disabled";
    else if (!unit && !record) status = "available";
    // A refused plugin is not loaded by a reload either, so it does not wait for one.
    else if (!unit && record.enabled && refused.has(id)) status = "refused";
    // An enabled plugin that requires a plugin category which no loaded plugin serves is not loaded, and a page reload does not load it
    // (docs/spec/plugins.md#plugin-categories).
    else if (!unit && record.enabled && unmet.has(id)) status = "requires";
    else status = "reload";
    // The latest version is the one that installation selects: the newest whose range contains the running core
    // (docs/spec/installation.md#version-selection).
    const selected = entry?.versions.filter((item) => rangeContains(item.engines.soksak, state.core))
      .toSorted((a, b) => compareVersions(a.version, b.version)).at(-1);
    const latest = selected ? selected.version : null;
    // default: name and description are decided in the order of the loaded manifest, the registry entry, and the plugin id (docs/spec/installation.md).
    const about = unit ?? entry ?? { name: id, description: "" };
    const dependencies = selected ? pluginDependencies(id, selected, state.index.plugins) : null;
    return {
      id, name: about.name, description: about.description, state: status,
      // default: the package of the registry entry; a plugin that the registry does not list has none (docs/spec/settings.md#browse).
      package: entry?.package ?? null,
      // default: an unloaded plugin or a loaded plugin without a composition declaration exposes null.
      composition: unit?.composition ?? null,
      installed: record ? { version: record.version, enabled: record.enabled } : null, latest,
      incompatible: Boolean(entry?.versions.length) && !selected,
      // A plugin that exists only in installed.json also has sidecars in that entry.
      sidecars: sidecarsOf(record, selected, unit, state),
      // The plugin dependencies of the version that installation selects, or null without a selected version.
      dependencies,
      // The dependencies that no installed entry names, in the order of dependencies, or null without dependencies.
      needs: dependencies && dependencies.filter((dependency) => !Object.hasOwn(installed, dependency)),
      // The maker, the categories and the update date of the registry entry; a plugin that the registry does not list has none.
      ...(entry ? listingOf(entry) : { maker: null, categories: null, updated: null, installs: null }),
    };
  });
}

/**
 * Plugin operation state. If host is null, it reports only the loaded plugins, without operations. changed is called
 * whenever the state changes.
 */
/**
 * Checks the reply of sidecarsOutdated against the entries of host.sidecars `outdated` (docs/spec/persistent-services.md#updates): each entry
 * names its sidecar, and its surfaces are a list of identifiers whose length is its sessions. An entry of another shape is refused by name.
 */
function outdatedOf(list) {
  if (!Array.isArray(list)) throw new TypeError("sidecarsOutdated must reply with a list of outdated sidecars");
  for (const entry of list) {
    if (typeof entry?.sidecar !== "string") throw new TypeError("sidecarsOutdated entry has no sidecar name");
    if (!Array.isArray(entry.surfaces) || !entry.surfaces.every((surface) => typeof surface === "string")) {
      throw new TypeError(`sidecarsOutdated entry ${entry.sidecar} has no surfaces list`);
    }
    if (entry.sessions !== entry.surfaces.length) {
      throw new TypeError(`sidecarsOutdated entry ${entry.sidecar} counts ${entry.sessions} sessions but lists ${entry.surfaces.length} surfaces`);
    }
  }
  return list;
}

export function createPluginOperations({ host, loaded, refused, unmet = () => new Map(), changed }) {
  let state = null;
  // A read failure is {kind, message}. kind is index if the registry index could not be read, or state if the plugin state could not be read.
  let failure = null;
  let operation = null;
  // The outdated persistent services that the host reports: `[{sidecar, running, installed, sessions}]`.
  let outdated = [];
  // The failures of the update at start that the last state read reported.
  let startUpdate = [];
  // The number of the last started read of the plugin state.
  let lastRead = 0;
  // What the listeners last heard. The host answers an activation and every plugin event with a read, and a read that
  // finds what the page holds calls no listener: each of them draws the bars and the exposure again.
  let reported = null;

  function report() {
    const now = JSON.stringify([state, failure, operation, outdated, loaded(), [...refused()]]);
    if (now === reported) return;
    reported = now;
    changed();
  }

  /** Reads the outdated sidecars of the host again. A read that fails, or an entry that breaks the contract, is reported as the error of the state. */
  async function refreshOutdated() {
    if (!host) return;
    try {
      outdated = outdatedOf(await host.call("sidecarsOutdated"));
    } catch (error) {
      outdated = [];
      // default: an error that is not an Error carries its value as the text.
      failure = { kind: "state", message: String(error?.message ?? error) };
    } finally {
      report();
    }
  }

  /** Replaces the outdated service of a sidecar, then reads the outdated sidecars again, also after a failure. */
  async function replace(sidecar) {
    if (!host) throw new Error("plugin operations need a native host");
    try {
      await host.call("sidecarsReplace", { sidecar });
    } finally {
      await refreshOutdated();
    }
  }

  /**
   * Reads the state of the host again. If it cannot be read, that error is reported as failure. A read over the network can end after a
   * read that started later, and the state of the later read stands: the earlier read describes a registry that may have changed since.
   */
  async function refresh() {
    if (!host) return;
    const read = ++lastRead;
    try {
      const value = await host.call("pluginsState");
      if (read !== lastRead) return;
      // A state without the folder count of plugins/ is refused, with the same text as the mygo workbench
      // (docs/spec/installation.md#plugin-operations-in-the-application).
      if (!Number.isInteger(value.folders) || value.folders < 0) {
        throw new Error(`plugin state: folders is not a count of plugin folders, it has ${String(JSON.stringify(value.folders))}`);
      }
      // A registry entry without its maker, categories or update date, or a version without its plugin dependencies, is refused here, so the
      // failure of the state names it and no drawing reads it.
      if (Array.isArray(value.index?.plugins)) {
        for (const entry of value.index.plugins) {
          listingOf(entry);
          for (const version of entry.versions) pluginDependencies(entry.id, version, value.index.plugins);
        }
      }
      state = value;
      // The failures of the update at start that the host keeps; a state without the member has none (docs/spec/installation.md#update-at-start).
      startUpdate = Array.isArray(value.startUpdate) ? value.startUpdate : [];
      failure = state.index && typeof state.index.error === "string" ? { kind: "index", message: state.index.error } : null;
      report();
    } catch (error) {
      if (read !== lastRead) return;
      state = null;
      // default: an error that is not an Error carries its value as the text.
      failure = { kind: "state", message: String(error?.message ?? error) };
      report();
    }
  }

  /**
   * Runs one operation. It records running before the run and done or failed after it ends. end runs a held install, update or enable
   * and ends the services that hold it (docs/spec/persistent-services.md#updates).
   */
  async function runAction(action, plugin, end = false) {
    if (!PLUGIN_ACTIONS.includes(action)) throw new Error(`unknown plugin action ${action}`);
    if (!host) throw new Error("plugin operations need a native host");
    operation = { action, plugin, state: "running", error: null };
    report();
    const cids = beginOperation("workbench.plugin.operation", { action, plugin });
    try {
      await host.call("pluginsRun", end ? { action, plugin, end: true } : { action, plugin }, { cids });
      operation = { action, plugin, state: "done", error: null };
    } catch (error) {
      operation = { action, plugin, state: "failed", error: errorText(error) };
      throw error;
    } finally {
      await refresh();
    }
  }

  /** Updates the plugins of `updates` one after the other and stops at the first failure (docs/spec/installation.md). */
  async function updateAll() {
    if (!host) throw new Error("plugin operations need a native host");
    for (const update of status().updates) await runAction("update", update.id);
  }

  /** Sets the registry index and reads the state again (docs/spec/installation.md). */
  async function useRegistry(index) {
    if (!host) throw new Error("plugin operations need a native host");
    await host.call("pluginsUseRegistry", { index });
    await refresh();
  }

  /** Value of the core.plugins status. */
  function status() {
    // A state that could not be read lists no plugin; a state that is not read yet lists the loaded plugins (docs/spec/installation.md#plugin-states).
    const rows = failure?.kind === "state" ? [] : pluginRows(loaded(), state, refused(), unmet());
    return {
      // default: before the state is read, if it could not be read, or without a host, the running core is unknown (null).
      core: state?.core ?? null,
      // default: before the state is read or if it could not be read, there is no registry address (null).
      registry: state?.registry ?? null,
      // default: if there is no read failure, error is null (core.plugins).
      error: failure?.message ?? null,
      plugins: rows,
      operation,
      reload: rows.some((row) => row.state === "reload"),
      updates: rows.filter(hasUpdate).map((row) => ({ id: row.id, installed: row.installed.version, latest: row.latest })),
      outdated,
      // default: before the state is read, if it could not be read, or without a host, no operation is held ([]).
      held: state?.held ?? [],
    };
  }

  /**
   * Starts a durable starter job on the first run or resumes its saved plugin list after an interrupted install. A completed job is not
   * enforced again, so later user removals remain unchanged. The caller reloads the page only when this call installed a plugin.
   */
  async function installStarter(pack, defaultRegistry, log, show) {
    if (!host) return false;
    let job = state?.starter ?? null; // default: no persisted starter job means this is a first-run candidate.
    if (job?.state === "complete") return false;
    if (!job && (pack === null || !state?.firstRun)) return false;
    try {
      if (!job && state.registry === null && defaultRegistry !== null) {
        await useRegistry(defaultRegistry);
        if (state === null) throw new Error(failure.message);
      }
      if (!job && state.registry === null) {
        log(`first run: no registry is set; the starter pack ${pack} was not installed`);
        show(`플러그인 레지스트리가 없어 시작 플러그인 묶음 ${pack}을 설치하지 못했습니다. sok registry use 로 레지스트리를 정한 뒤 다시 시작하세요.`);
        return false;
      }
      if (typeof state.index?.error === "string") throw new Error(state.index.error);
      if (!job) {
        const entry = state.index.packs.find((item) => item.name === pack);
        if (!entry) throw new Error(`the registry has no pack ${pack}`);
        job = { format: 1, state: "pending", pack, registry: state.registry, plugins: [...entry.plugins] };
        await host.call("pluginsStarter", { state: "pending", pack: job.pack, registry: job.registry, plugins: job.plugins });
        await refresh();
        if (state === null) throw new Error(failure.message);
        job = state.starter;
      } else {
        if (job.state !== "pending") throw new Error(`starter job has unknown state ${String(job.state)}`);
        if (state.registry !== job.registry) {
          throw new Error(`starter job registry ${job.registry} differs from current registry ${state.registry}`);
        }
      }
      if (!job || job.state !== "pending") throw new Error("starter job was not recorded as pending");
      let installedAny = false;
      for (const id of job.plugins) {
        if (state.installed?.plugins?.[id]) continue;
        await runAction("install", id);
        installedAny = true;
        if (state === null) throw new Error(failure.message);
        if (!state.installed?.plugins?.[id]) throw new Error(`starter plugin ${id} was not recorded as installed`);
      }
      await host.call("pluginsStarter", { state: "complete", pack: job.pack, registry: job.registry, plugins: job.plugins });
      await refresh();
      if (state === null) throw new Error(failure.message);
      if (state.starter?.state !== "complete") throw new Error("starter job was not recorded as complete");
      return installedAny;
    } catch (error) {
      const failedPack = job?.pack ?? pack; // default: before the pending job is persisted, report the requested pack.
      log(`first run: the starter pack ${failedPack} was not installed: ${errorText(error)}`);
      show(`시작 플러그인 묶음 ${failedPack}을 설치하지 못했습니다 · ${errorText(error)}.`);
      return false;
    }
  }

  return { state: () => state, startFailures: () => startUpdate, refresh, refreshOutdated, replace, run: runAction, updateAll, useRegistry, status, installStarter, failure: () => failure, hosted: Boolean(host) };
}
