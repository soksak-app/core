// The project list is stored in the shared store; the active project and the window ownership are stored in the running window.
import { issueId } from "./ids.js";
import { appendSpace, closingSpace, removeSpace, renameSpace as renameSpaceOf, spaceIn, spaceTabIds } from "./spaces.js";
import { forgetTabsLeft } from "./tab-reports.js";
import { recordStoredOrigins } from "./stored-layout.js";
import { beginOperation } from "./operations.js";
import { beginSettings, projectSidebars, selectProject, value, flushSettings } from "./settings.js";
import { flushEvents } from "./page-log.js";
import { windows } from "@soksak/runtime";
import { log, retainSidecarSessions, windowSidecar } from "./host.js";
import { comparePluginData, compareProjectData, configureData } from "./plugin-data.js";
import { openTabStates } from "./tab-state.js";
import { openNotices } from "./notices-file.js";
import { errorToasts, hideError } from "./shown-errors.js";
import { createTabSessions } from "./tab-session.js";
import { createTabFiles } from "./tab-files.js";
import { documentRegions } from "./document-regions.js";
import { sectionSurfacePlugin } from "./registry.js";
import { registry } from "./exposure.js";
import { spaceSectionSurfaces, storedSurfaceKept } from "./section-surfaces.js";
import { layoutTabs, stateCards, storedOverlaySurfaces } from "./layout-tree.js";

let store;
let projects = [];
let activeProjectId = null;
// The project that the project home address of a start names: the project that the window held when it showed the project home, which the
// project home returns to although the start does not draw it (docs/spec/installation.md#applying-a-change, F1149-1). A shown project
// replaces it.
let returnTo = null;
let browsing = true;
let openProjects = new Set();
const owned = new Set();
let listener;
let changed = () => {};
let savedLayout = "";
let writing = Promise.resolve();
let refreshing = Promise.resolve();
// The writes of project data of each project that the store has not answered, and the end of the last write: each write carries the
// data of the write before it, so the store takes them in order.
const dataWrites = new Map();
/* The plugin keys of the last snapshot, as the window holds them, and the error of a refused plugin-data.json, or null
   (docs/spec/plugins.md#plugin-data). */
let pluginEntries = {};
let pluginDataError = null;
/* The writes of plugin keys of this window that the store has not answered yet. */
let pluginWrites = 0;
let dataWriting = Promise.resolve();
/* Project that was drawn on the first screen and is not activated yet. The activation of initialise takes it over. */
let begun = null;
let initialContextPending = false;
let initialContextFailed = false;
let initialContextPromise = Promise.resolve({ ok: true });
let resolveInitialContext = null;
// The tab state store of the memory saver (docs/spec/projects.md#persistence), opened by initialise.
let tabStates = null;
let tabSessions = null;
// The tab files of the surfaces (tab-files.js), which live as long as the tab state of their surface.
let tabFiles = null;
// Resolves when initialise has tried to open the tab state store; the first plane is drawn before that, so a surface whose
// plugin declares surface.unload waits for it before its module mounts. A store that failed to open stays null, and the
// tab state of a surface then throws that the store is not open.
let triedTabStates;
const tabStatesTried = new Promise((resolve) => { triedTabStates = resolve; });
let openedTabStates;
const tabStatesOpenResult = new Promise((resolve) => { openedTabStates = resolve; });
let tabStatesOpenSettled = false;

export const all = () => projects;
/** The tab state store of the memory saver. */
export const tabStateStore = () => tabStates;
/** The tab sessions of this window (tab-session.js), or null before the start opened them. */
export const tabSessionStore = () => tabSessions;
/** The tab files of this window (tab-files.js), or null before the start opened them. */
export const tabFilesStore = () => tabFiles;
/** Resolves once initialise has tried to open the tab state store. */
export const tabStatesReady = () => tabStatesTried;
/** Resolves with whether the tab state store opened; callers that place startup views must reject a failed open. */
export const tabStatesOpened = () => tabStatesOpenResult;
/** Waits until the first project layout has committed its context or has been cleared back to the project home. */
export async function waitForInitialProjectContext() {
  const outcome = await initialContextPromise;
  if (!outcome.ok) throw outcome.reason;
}
export const initialProjectContextReady = () => !initialContextPending && !initialContextFailed;
export const initialProjectContextFailed = () => initialContextFailed;

function prepareInitialProjectContext(pending) {
  initialContextPending = pending;
  initialContextFailed = false;
  resolveInitialContext = null;
  if (!pending) {
    initialContextPromise = Promise.resolve({ ok: true });
    return;
  }
  initialContextPromise = new Promise((resolve) => {
    resolveInitialContext = resolve;
  });
}

function finishInitialProjectContext(error, rejected = false) {
  if (!initialContextPending) return;
  initialContextPending = false;
  initialContextFailed = rejected;
  const resolve = resolveInitialContext;
  resolveInitialContext = null;
  resolve(rejected ? { ok: false, reason: error } : { ok: true });
}

/** Whether a space of a known project holds the space id `id`. */
const spaceTaken = (id) => projects.some((project) => project.spaces.some((space) => space.id === id));

/** Whether a tab of a stored layout of a known project holds the tab id `id`; a persistent session belongs to such a tab. */
export const storedTabTaken = (id) => projects.some((project) => projectTabs(project).has(id));

/** Reads the role status of a tab through the host store. The store exists after initialise. */
export const roleOf = (tab) => {
  if (!store) throw new Error("projects.roleOf: the projects are not initialised");
  return store.role(tab);
};

/** Runs fn at each change of the stored workspace, which a role change of any window notifies; null before initialise. */
// default: before initialise no store exists, so no change can be followed.
export const onStoredWorkspaceChange = (fn) => store?.onChange(fn) ?? null;

/** Sets the agent role of a tab through the host store (docs/spec/agent-roles.md#tab-role-state). The store exists after initialise. */
export const rolePut = (tab, role) => {
  if (!store) throw new Error("projects.rolePut: the projects are not initialised");
  return store.rolePut(tab, role);
};

/** Confirms the fingerprint of the role of a tab through the host store. The store exists after initialise. */
export const roleConfirm = (tab, fingerprint) => {
  if (!store) throw new Error("projects.roleConfirm: the projects are not initialised");
  return store.roleConfirm(tab, fingerprint);
};

/** Reads the role definitions through the host store (docs/spec/agent-roles.md#role-status). The store exists after initialise. */
export const rolesStatus = () => {
  if (!store) throw new Error("projects.rolesStatus: the projects are not initialised");
  return store.rolesStatus();
};

/** Defines a role through the host store (docs/spec/agent-roles.md#commands). The store exists after initialise. */
export const roleDefine = (id, entry) => {
  if (!store) throw new Error("projects.roleDefine: the projects are not initialised");
  return store.roleDefine(id, entry);
};

/** Removes a role through the host store (docs/spec/agent-roles.md#commands). The store exists after initialise. */
export const roleDefinitionRemove = (id) => {
  if (!store) throw new Error("projects.roleDefinitionRemove: the projects are not initialised");
  return store.roleDefinitionRemove(id);
};

// The sequence of the last role status that a change of the stored workspace read, and the open listeners of the role status.
// The sequence starts absent, so the first read after a listener opens reports a change.
let rolesSeq = null;
const rolesListeners = new Set();

/**
 * Calls fn after a change of the role definitions, and returns the function that ends the listener. The host publishes a change of the
 * definitions with a new sequence of the role status (docs/spec/agent-roles.md#role-status), so a change of the stored workspace reads
 * the sequence only while a listener is open, and calls the listeners only when it rose.
 */
export function onRolesChange(fn) {
  rolesListeners.add(fn);
  return () => rolesListeners.delete(fn);
}

/** Reads the role sequence after a change of the stored workspace while a listener is open, and calls the listeners when it rose. */
async function rereadRoles() {
  if (rolesListeners.size === 0) return;
  const { seq } = await store.rolesStatus();
  if (seq === rolesSeq) return;
  rolesSeq = seq;
  for (const fn of rolesListeners) fn();
}

/** The tab ids of the layouts of all spaces of project. */
const projectTabs = (project) => new Set(spaceTabIds(project));

/**
 * Returns what the layouts of all spaces of all projects hold, as surfaces with their plugin and the root of their project: the tabs and
 * the section surfaces of the sidebars of each space (docs/spec/plugins.md#sections). A sidecar session of a surface that is not in this
 * list has nowhere to attach again, and the host keeps the service of a surface that is in it (docs/spec/persistent-services.md).
 */
export function layoutSurfaces() {
  return projects.flatMap((project) => {
    const { sets, links } = projectSidebars(project);
    return project.spaces.flatMap((space) => {
      if (!space.layout?.state?.root) throw new Error(`project ${project.id} space ${space.id} has no layout tree`);
      const cards = stateCards(space.layout.state);
      // The tabs of the cards and of the layers without a home (docs/spec/plugins.md#layers), each followed by the surfaces of the
      // overlays that it stores, which keep their sessions as long as the tab (F1798-455).
      const tabs = layoutTabs(space.layout).flatMap((tab) => [{ surface: tab.id, plugin: tab.plugin, root: project.root },
        ...storedOverlaySurfaces(tab).map(({ surface, plugin }) => ({ surface, plugin, root: project.root }))]);
      // The plugin is the one that declares the section. A section that no loaded plugin declares has no surface (docs/spec/plugins.md).
      const sections = spaceSectionSurfaces(space.id, cards, sets, links)
        .map((surface) => ({ surface, plugin: sectionSurfacePlugin(surface), root: project.root }))
        .filter((entry) => entry.plugin !== null);
      return [...tabs, ...sections];
    });
  });
}

/** The ids of the cards of the layouts of all spaces of all projects, which the stored section surface entries name. */
/** The card ids of the layout of each space of every project, by space id. */
function spaceCards() {
  return new Map(projects.flatMap((project) => project.spaces.map((space) => [space.id, new Set(stateCards(space.layout.state).map((card) => card.id))])));
}
// default: a window without an active project (the project home) has null.
export const active = () => projects.find((p) => p.id === activeProjectId) ?? null;
/** The project that the way back of the project home opens: the shown project, else the project that the project home address names. */
// default: a project home without a shown project and without a way back has null.
export const returnable = () => active() ?? projects.find((p) => p.id === returnTo) ?? null;
export const local = () => projects.filter((p) => owned.has(p.id));
export const inHome = () => browsing;
export const isOpen = (id) => openProjects.has(id) || owned.has(id);
/**
 * Finishes the transitions that change the plane (opening the project home, activating a project) in the order received.
 *
 * Opening the project home waits while the plane is emptied. If an activation started meanwhile filled the plane first, the emptying that finished later would erase the plane of the active project.
 */
/*
 * Runs an awaited step of a project operation. While diagnostics.fixture runs, the fixture records each step as the event
 * workbench.fixture.step (docs/spec/logging.md#bounds), so a step that does not end is named by its start without an end; otherwise the
 * step runs without a record. runSteps(null) restores that default.
 */
const runStep = (name, work) => work();
let stepRunner = runStep;
export function runSteps(runner) { stepRunner = runner ?? runStep; } // default: null restores the runner that records no step.
const awaited = (name, work) => stepRunner(name, work);

let switching = Promise.resolve();
function inTurn(run) {
  const turn = switching;
  const done = awaited("projects.turn", () => turn).then(run);
  // The caller that received done reports a failure (command, project home, window activation, start document). The next transition runs regardless of an earlier failure.
  switching = done.then(undefined, () => undefined);
  return done;
}

/*
 * The project home state and the screen change together in the drawing that empties the plane (showHomeScreen). That drawing is an animation frame, which runs before the observation round, so the emptied plane and the visible project home appear in one frame, and the transition that hides the work area does not run inside the round. Measured fact: previously this transition ran inside a callback slot of the files tree observer (F43). A path that started a transition in that slot is reported by the diagnostic recorder (resize-loop.js) through the stack of the body dataset write.
 */
function showHomeScreen() {
  browsing = true;
  changed();
}

/**
 * Empties the plane and shows the project home in that drawing. Even if the drawing fails, the transition ends at the project home. The layout queue
 * reported the failure. The address names no project, so a reload of the page, such as the apply of a plugin change, starts at the
 * project home (docs/spec/installation.md#applying-a-change).
 */
async function emptyToHome() {
  await awaited("projects.read.empty", () => listener.empty(showHomeScreen));
  browsing = true;
  // A new start of the page, such as the apply of a plugin change, starts at the project home and keeps the way back to the project that
  // the window holds, without drawing it (F1149, F1149-1).
  const held = returnable();
  history.replaceState(null, "", held === null ? location.pathname : `${location.pathname}?library=${encodeURIComponent(held.id)}`);
}

export function showHome() {
  return inTurn(async () => {
    await flush();
    const previous = { id: activeProjectId, browsing };
    try {
      await selectProject(null);
      await windows.projectShown(null);
    } catch (error) {
      try { await selectProject(previous.browsing ? null : previous.id); } catch (restoreError) { failed(restoreError); }
      throw error;
    }
    await emptyToHome();
    changed();
  });
}
export const newWindow = () => windows.newWindow(beginOperation("workbench.window.operation", { action: "new" }));
export const pin = (id, pinned) => store.patch(id, { pinned });
export function onSwitch(callbacks) { listener = callbacks; }
export function onChange(fn) { changed = fn; }
/* The listener of a stored change of the layout of the shown space: the sets page names the cards that chose each set from the stored layouts. */
let layoutStored = () => {};
export function onLayoutStored(fn) { layoutStored = fn; }
/* The receiver of the record of the project activities that the host sends (docs/spec/activity.md#activity-of-a-project). */
let projectActivity = () => {};
export function onProjectActivity(fn) { projectActivity = fn; }

/** Stores the plugin data key of plugin for project id with value (docs/spec/plugins.md#project-data). */
async function setPluginData(id, plugin, key, value) {
  const project = projects.find((p) => p.id === id);
  if (!project) throw new Error(`Unknown project: ${id}`);
  // default: a project that never stored plugin data has no plugins.
  const plugins = { ...(project.plugins ?? {}), [plugin]: { ...(project.plugins?.[plugin] ?? {}), [key]: value } };
  // The next write starts from this one, so the record takes it before the store confirms it. A store that refuses it takes it
  // back out, unless a later write stands on it.
  const before = project.plugins;
  project.plugins = plugins;
  // default: a project without a write that the store has not answered counts none.
  dataWrites.set(id, (dataWrites.get(id) ?? 0) + 1);
  const stored = dataWriting.then(() => store.patch(id, { plugins }));
  // The refusal reaches the caller through stored; the next write does not depend on it.
  dataWriting = stored.then(() => undefined, () => undefined);
  try {
    await stored;
  } catch (error) {
    const kept = projects.find((p) => p.id === id);
    if (kept?.plugins === plugins) kept.plugins = before;
    throw error;
  } finally {
    dataWrites.set(id, dataWrites.get(id) - 1);
  }
}

/**
 * Draws the first screen from the snapshot of the start document (docs/spec/native-host.md#page-start): the layout of
 * the active space of the project in the address when the plane can open it, or else the project home. The activation of
 * initialise then checks the folder, owns the window and reports its failures.
 */
/**
 * Clears the project list state of the window. A test reset equals a page that starts in a new window: the next read starts with the
 * project list, the open projects and the owned projects of a new window, which hold none. The listener and the change callback stay,
 * since the page registers them when it starts. A test calls it before each start that reads the store in the same process.
 */
export function resetProjectList() {
  projects = [];
  activeProjectId = null;
  returnTo = null;
  browsing = true;
  openProjects = new Set();
  owned.clear();
  savedLayout = "";
  dataWrites.clear();
  pluginEntries = {};
  pluginDataError = null;
}

export function begin(snapshot) {
  const shown = JSON.stringify([projects, [...openProjects]]);
  // default: the store of the browser example has no other window, so it carries no open.
  openProjects = new Set(snapshot.open ?? []);
  projects = snapshot.projects;
  const address = new URL(location.href).searchParams;
  // default: a window that names no project, or a project that is not in the registry, starts at the project home.
  const requested = projects.find((p) => p.id === address.get("project")) ?? null;
  // default: an address without a project home project, or one that no window holds open, gives the project home no way back.
  returnTo = projects.some((p) => p.id === address.get("library") && openProjects.has(p.id)) ? address.get("library") : null;
  const layout = requested?.spaces.find((s) => s.id === requested.activeSpaceId)?.layout;
  let opened = null;
  if (layout) {
    try {
      checkProject(requested);
      opened = requested;
    } catch {
      // silent: for a project that the window cannot open, the activation of initialise reports the error and the window stays at the project home.
    }
  }
  prepareInitialProjectContext(Boolean(opened));
  // default: when no project was opened, the settings have no project either.
  beginSettings(snapshot, opened?.id ?? null);
  if (!opened) {
    // The first screen is the project home, so no project is shown or resumed.
    activeProjectId = null;
    browsing = true;
    begun = null;
    changed();
    return;
  }
  activeProjectId = opened.id;
  browsing = false;
  begun = opened.id;
  // The work area screen gives the plane its size, so the screen changes first and then the plane is drawn. A plane drawn without a size is drawn again on the next frame.
  changed();
  listener.load(layout, opened.activeSpaceId);
  const recreated = opened.spaces.find((s) => s.id === opened.activeSpaceId);
  const previousRecreated = recreated.layout;
  recreated.layout = listener.save("recreate");
  forgetTabsLeft(layoutTabs(previousRecreated), layoutTabs(recreated.layout), `recreate of space ${recreated.id}, project ${opened.id}`);
  savedLayout = JSON.stringify({ spaces: opened.spaces, activeSpaceId: opened.activeSpaceId, named: opened.named });
}

/**
 * Stores one entry of a plugin key through the store, which decides a replace against the writes of every window, and takes a stored
 * entry into the plugin keys that the window holds (docs/spec/plugins.md#plugin-data). Resolves whether the store stored it.
 */
async function putPluginKey(plugin, key, entry, base, fallback) {
  pluginWrites += 1;
  try {
    const stored = await store.pluginData(plugin, key, entry, base, fallback);
    if (stored) pluginEntries = { ...pluginEntries, [plugin]: { ...pluginEntries[plugin], [key]: entry } };
    return stored;
  } finally {
    pluginWrites -= 1;
  }
}

/** Starts the project list of the window over storage; unloadOf(plugin) returns the surface.unload declaration of a plugin. */
export async function initialise(storage, unloadOf, startRead) {
  try {
    await initialiseWindow(storage, unloadOf, startRead);
  } catch (error) {
    finishInitialProjectContext(error, true);
    throw error;
  }
}

async function initialiseWindow(storage, unloadOf, startRead) {
  store = storage;
  configureData({
    sidecar: windowSidecar,
    data: {
      // default: a project without a record or without plugin data has no data of the plugin.
      get: (id, plugin) => projects.find((p) => p.id === id)?.plugins?.[plugin] ?? {},
      set: setPluginData,
      plugin: {
        get: (plugin) => {
          if (pluginDataError !== null) throw new Error(pluginDataError);
          return pluginEntries[plugin] ?? {}; // default: a plugin that stores no plugin key has no entries.
        },
        put: putPluginKey,
      },
    },
  });
  // The first read is the one that connectSettings took, so the start reads the store once (docs/spec/native-host.md#page-start).
  await refresh(startRead === undefined ? undefined : () => startRead.then((snapshot) => structuredClone(snapshot)));
  // The window holds the kind of each surface, so a dialog surface keeps no session whatever its id (docs/spec/projects.md#persistence).
  tabSessions = createTabSessions({ store, failed: writeFailed, stored: writeStored, interaction: (tab) => documentRegions.interaction(tab),
    tabs: () => documentRegions.tabs(), surfaceKind: (surface) => registry.surfaceKind(surface) });
  documentRegions.useSessions((tab) => tabSessions.read(tab));
  tabFiles = createTabFiles({ store });
  try {
    tabStates = await openTabStates({ store, failed: writeFailed, stored: writeStored, unloadOf });
    if (!tabStatesOpenSettled) {
      tabStatesOpenSettled = true;
      openedTabStates({ opened: true });
    }
  } catch (error) {
    if (!tabStatesOpenSettled) {
      tabStatesOpenSettled = true;
      openedTabStates({ opened: false, error });
    }
    throw error;
  } finally {
    triedTabStates();
  }
  // The notice center is read in the background: the first draw does not wait for the file, and the restored entries join when the
  // reply arrives. A failed read or write is shown through the error display (docs/spec/notifications.md#notice-center).
  // openNotices ends the writer of an earlier start, so each change of the notices is written once.
  openNotices({ host: store, failed: (error) => errorToasts(document).show(error.message, "", "notices file", "notices file") });
  // A stored layout that cannot be read leaves the tab ids unknown, so the store keeps every entry and the error is
  // shown; opening that project reports the same layout again.
  try {
    const kept = storedSurfaceKept(new Set(layoutSurfaces().map((item) => item.surface)), spaceCards());
    await Promise.all([tabStates.reconcile(kept), tabSessions.reconcile(kept), tabFiles.reconcile(kept)]);
  } catch (error) {
    failed(error);
  }
  store.onChange((read) => { rereadChange(read).catch(failed); });
  store.onChange(() => { rereadRoles().catch(failed); });
  await windows.onActivate((id) => activateHere(id).catch(failed));
  await windows.onCloseRequest(() => closeWindow().catch(failed));
  await windows.onRemoveProjectRequest((id) => answerRemoval(id).catch(failed));
  // The host sends the record at each change and when this window reports ready below.
  await windows.onProjectActivity((record) => projectActivity(record));
  const requested = new URL(location.href).searchParams.get("project");
  const first = requested ? projects.find((p) => p.id === requested) : null;
  if (first) {
    try { await activate(first.id); } catch (error) { failed(error); }
  }
  // When the project drawn on the first screen could not be activated, the window returns to the project home.
  if (begun !== null && !owned.has(begun)) await leaveBegun();
  begun = null;
  await windows.ready();
  changed();
}

/**
 * Answers the host's request that another window sends before it removes the project id: a window that shows the
 * project in its plane asks for each modified tab first (docs/spec/plugins.md#tab-reports).
 */
async function answerRemoval(id) {
  let allowed = false;
  try {
    allowed = !(id === activeProjectId && !browsing) || await listener.settleTabs();
  } finally {
    await windows.answerRemoveProject(id, allowed);
  }
}

function failed(error) { dispatchEvent(new ErrorEvent("error", { message: error.message })); }

// A failed write of a tab state or a tab session is an error of the workbench from its source, and a later write of the same source
// that succeeds withdraws it, because a display shows only the current state (docs/spec/exposure.md#error-presentation).
function writeFailed(source, error) { errorToasts(document).show(error.message, "", source); }
function writeStored(source) { hideError(document, source); }

/** Closes the project that was drawn on the first screen but could not be opened, and shows the project home. */
async function leaveBegun() {
  activeProjectId = null;
  savedLayout = "";
  await selectProject(null);
  await emptyToHome();
  finishInitialProjectContext();
}

/**
 * Reads the registry again, through read when a change of the store gave one. Resolves true when the active project of this window
 * disappeared from the registry.
 */
function refresh(read) {
  const next = () => readProjects(read);
  refreshing = refreshing.then(next, next);
  return refreshing;
}

/**
 * Reads the registry again, and when the active project of this window disappeared, opens the first remaining project of this window, as closing a project tab does. When no project remains, the window stays at the project home that readProjects showed (docs/spec/projects.md#settings). The activation waits for refresh, so it is not done inside readProjects.
 */
async function reread(read) {
  if (!(await refresh(read))) return;
  const next = local()[0];
  if (next) await activate(next.id);
}

// The reads of changes of the store that are in progress, and the waits of idle for the end of the last one.
let rereading = 0;
let idleWaits = [];

/** Runs reread for one change of the store, and resolves the waits of idle when the last read ends. */
function rereadChange(read) {
  rereading += 1;
  return reread(read).finally(() => {
    rereading -= 1;
    if (rereading > 0) return;
    const waits = idleWaits;
    idleWaits = [];
    for (const resolve of waits) resolve();
  });
}

/**
 * Resolves when no read of a change of the store is in progress, at once when none is. The read of a change ends after the
 * activation that it starts, so the resolution follows the opening of a project that another window opened.
 */
export const idle = () => (rereading === 0 ? Promise.resolve() : new Promise((resolve) => idleWaits.push(resolve)));

// default: a read that no change of the store gave reads the store itself.
async function readProjects(readSnapshot = () => store.snapshot()) {
  const snapshot = await awaited("projects.read.snapshot", readSnapshot);
  const listed = new Set(snapshot.projects.map((p) => p.id));
  const removedProjects = projects.some((p) => !listed.has(p.id));
  // The cleanup below keeps only the tabs of the stored layouts. If the plane of the remaining active project has tabs that are not stored yet, they are stored first so that their surfaces remain too. The removed project is not stored.
  if (removedProjects && listed.has(activeProjectId)) await awaited("projects.read.keep", () => keep("saved layout"));
  const shown = JSON.stringify([projects, [...openProjects]]);
  // default: the store of the browser example has no other window, so it carries no open.
  openProjects = new Set(snapshot.open ?? []);
  const previous = new Map(projects.map((p) => [p.id, p]));
  const read = projects;
  projects = snapshot.projects.map((p) => {
    const old = previous.get(p.id);
    const kept = owned.has(p.id) && old ? { ...p, spaces: old.spaces, activeSpaceId: old.activeSpaceId, named: old.named } : p;
    // The read stands before a write of this window that the record already holds. The host answers that write with a change again.
    return old && dataWrites.get(p.id) > 0 ? { ...kept, plugins: old.plugins } : kept;
  });
  compareProjectData(read, projects);
  // A read that started before a write of this window was stored keeps the plugin keys as the window holds them; the host answers that
  // write with a change again.
  if (pluginWrites === 0) {
    const before = pluginEntries;
    pluginDataError = snapshot.pluginDataError ?? null; // default: a snapshot of a plugin-data.json that is not refused has no error.
    pluginEntries = snapshot.pluginData ?? {}; // default: a refused plugin-data.json carries no plugin keys.
    comparePluginData(before, pluginEntries);
  }
  const removed = [...owned].filter(id => !projects.some(p => p.id === id));
  for (const id of removed) owned.delete(id);
  const ended = activeProjectId !== null && !active();
  if (ended) {
    activeProjectId = null;
    savedLayout = "";
    await awaited("projects.read.selectProject", () => selectProject(null));
    await inTurn(emptyToHome);
  } else if (removed.length && !browsing) listener?.update();
  if (removedProjects) {
    // The tabs of a removed project are in no layout. Whether this window removed the project or only showed it, this window first cleans up the surface modules of those surfaces and ends the sidecar sessions. If a module remains, it reopens the ended session, and when the folder of the removed project does not exist, that opening fails (F44). The host keeps the surface sessions of the remaining modules in retain (docs/spec/persistent-services.md).
    const remaining = layoutSurfaces();
    // default: a window whose project list never registered its switch callbacks mounted no surface (onSwitch registers the callbacks that mount them), so it retains none.
    await awaited("projects.read.retain", () => listener?.retain(new Set(remaining.map((item) => item.surface))));
    await awaited("projects.read.retainSidecarSessions", () => retainSidecarSessions(remaining));
  }
  // The host answers every write of this window with workspace-changed, so a read finds its own write. A read that found
  // nothing new draws nothing: a draw of the first rows between a press and its release does work for no change.
  if (JSON.stringify([projects, [...openProjects]]) !== shown) changed();
  return ended;
}

export function keep(path) {
  const project = active();
  if (!project || !listener || browsing) return writing;
  const before = projectTabs(project);
  const space = project.spaces.find((s) => s.id === project.activeSpaceId);
  const previous = space.layout;
  space.layout = listener.save(path);
  // The tabs that the previous stored layout of this space held and the saved one does not hold leave their origins (docs/spec/projects.md#tab-origin).
  // default: a keep without a writing path is the store of the drawn layout after a render.
  forgetTabsLeft(layoutTabs(previous), layoutTabs(space.layout), `${path ?? "drawn layout"} of space ${space.id}, project ${project.id}`);
  const patch = { spaces: project.spaces, activeSpaceId: project.activeSpaceId, named: project.named };
  const key = JSON.stringify(patch);
  if (key === savedLayout) return writing;
  savedLayout = key;
  layoutStored();
  const copy = structuredClone(patch);
  const stored = writing.then(() => store.patch(project.id, copy));
  // The refusal reaches the caller through stored; the next write does not depend on it, and the same layout is written again.
  writing = stored.then(() => undefined, () => { if (savedLayout === key) savedLayout = ""; });
  // The entries of the dropped tabs are removed only after the layout write is confirmed (docs/spec/projects.md#persistence).
  const after = projectTabs(project);
  const dropped = [...before].filter((tab) => !after.has(tab));
  if (dropped.length) {
    const removed = Promise.all([tabStates.removeAfter(stored, dropped), tabSessions.removeAfter(stored, dropped),
      tabFiles.removeAfter(stored, dropped)]);
    const retained = layoutSurfaces();
    const retainedWrite = removed.then(() => retainSidecarSessions(retained));
    writing = retainedWrite.then(() => undefined, failed);
    return retainedWrite;
  }
  return stored;
}

function activateHere(id) {
  return inTurn(() => showProject(id));
}

async function showProject(id, openedProject = null, stagedOwner = false) {
  if (id === activeProjectId && !browsing && owned.has(id)) {
    const previous = { id: activeProjectId, browsing };
    try {
      await selectProject(id);
      await windows.projectShown(active());
    } catch (error) {
      try { await selectProject(previous.browsing ? null : previous.id); } catch (restoreError) { failed(restoreError); }
      throw error;
    }
    return;
  }
  if (!openedProject) {
    await awaited("projects.show.keep", () => keep("library replacement"));
    await awaited("projects.show.refresh", refresh);
  }
  const project = openedProject ?? projects.find((p) => p.id === id); // default: when no opened record was supplied, resolve it from the refreshed project list.
  if (!project) throw new Error(`Unknown project: ${id}`);
  if (!openedProject) checkProject(project);
  const previous = { id: activeProjectId, browsing };
  try {
    await awaited("projects.show.selectProject", () => selectProject(id));
    await awaited("projects.show.projectShown", () => announceProject(project));
  } catch (error) {
    try { await selectProject(previous.browsing ? null : previous.id); } catch (restoreError) { failed(restoreError); }
    if (stagedOwner) {
      try { await windows.releaseProject(id); } catch (cleanupError) { failed(cleanupError); }
    }
    throw error;
  }
  // Dormant placement can start tabs outside the active layout as soon as this project is locally owned.
  for (const space of project.spaces) {
    for (const { text } of recordStoredOrigins(space.layout)) failed(new Error(text));
  }
  owned.add(id);
  activeProjectId = id;
  returnTo = null;
  browsing = false;
  history.replaceState(null, "", `${location.pathname}?project=${encodeURIComponent(id)}`);
  changed();
  savedLayout = "";
  listener.load(project.spaces.find((s) => s.id === project.activeSpaceId).layout, project.activeSpaceId);
  changed();
  // Replace the start-document preview synchronously before waking mounts that could declare native composition.
  // `presented` also waits for those declarations, so it cannot be the context barrier.
  if (begun === id) finishInitialProjectContext();
  // A project command completes only after the loaded layout has reached the native compositor.
  // If it returned earlier, the previous frame would be exposed to the caller, and a state with empty regions would be reported as a successful project restore.
  await awaited("projects.show.presented", () => listener.presented());
}

/** Reports the project that the window shows to the host, or null for the project home. */
function announceProject(project) {
  return windows.projectShown(project ? { id: project.id, root: project.root, title: project.title } : null);
}

export function activate(id) {
  return inTurn(() => activateInTurn(id));
}

/**
 * Checks whether the window can open the project: the host read its settings file, and the plane can open the layout of its active space. On failure it throws the error before it changes the project, the window or the stored records. A project whose settings file the host refused does not open, because no settings take the place of that file (docs/spec/projects.md#settings).
 */
function checkProject(project) {
  if (project.settingsError) throw new Error(project.settingsError);
  checkSpace(project, project.activeSpaceId);
}

/**
 * Returns the error of the stored layout of the active space of project, which the project home shows as its preview error, or null
 * when the plane can open that layout (docs/spec/projects.md#persistence).
 */
export function previewError(project) {
  try {
    checkSpace(project, project.activeSpaceId);
    return null;
  } catch (error) {
    return error.message;
  }
}

/** Checks that the plane can open the stored layout of a space; the error names projects.json and the space. */
function checkSpace(project, id) {
  try {
    listener.check(spaceIn(project, id).layout);
  } catch (error) {
    throw new Error(`projects.json: project ${project.root} space ${id}: ${error.message}`);
  }
}

async function activateInTurn(id) {
  const project = projects.find((p) => p.id === id);
  if (!project) throw new Error(`Unknown project: ${id}`);
  checkProject(project);
  // Replace mode opens the project in the window of the shown project, so the modified tabs of the shown project are asked first
  // (docs/spec/projects.md#settings).
  const replaced = value("projectOpening") === "replace" && active() && !browsing && activeProjectId !== id ? activeProjectId : null;
  if (replaced !== null && !await awaited("projects.activate.settleTabs", () => listener.settleTabs())) return;
  // Activating the project drawn on the first screen has no previous project, so the window position is not stored.
  const resumed = begun === id;
  await awaited("projects.activate.keep", () => keep("library replacement"));
  if (!resumed) await awaited("projects.activate.saveGeometry", saveGeometry);
  const folder = await awaited("projects.activate.folder", () => windows.folder(project.root));
  if (folder.identity !== project.identity) {
    throw new Error(`Project directory has changed: ${project.root}`);
  }
  const result = await awaited("projects.activate.openProject", () => windows.openProject({
    // default: a project whose window was never closed has no stored window position (null).
    id, root: project.root, geometry: project.geometry ?? null,
    separate: value("projectOpening") === "windows", current: active() && !owned.has(id) ? activeProjectId : null,
  }, beginOperation("workbench.project.operation", { action: "open", project: id })));
  if (!result.local) {
    if (active()) await showProject(activeProjectId);
    await store.patch(id, { lastOpened: Date.now() });
    return;
  }
  // The replaced project leaves this window and stays in the registry with its saved state (docs/spec/projects.md#settings).
  if (replaced !== null) {
    await awaited("projects.activate.releaseReplaced", () => windows.releaseProject(replaced, beginOperation("workbench.project.operation", { action: "open", project: id })));
    owned.delete(replaced);
  }
  await showProject(id, project, result.staged);
  await awaited("projects.activate.patch", () => store.patch(id, { lastOpened: Date.now() }));
}

export async function open({ root, color, layout }) {
  if (!root.trim()) throw new Error("Project directory is empty");
  const folder = await awaited("projects.open.folder", () => windows.folder(root));
  const space = { id: issueId("space", spaceTaken), title: "SPACE1", layout };
  const project = await awaited("projects.open.add", () => store.add({
    id: issueId("project", (id) => projects.some((known) => known.id === id)), ...folder, title: folder.root.split(/[\\/]/).filter(Boolean).at(-1), color,
    named: 1, spaces: [space], activeSpaceId: space.id, settings: {},
  }));
  await awaited("projects.open.refresh", refresh);
  await activate(project.id);
  return project;
}

/**
 * Removes the project id from the registry. The window that shows the project asks for each modified tab first
 * (docs/spec/plugins.md#tab-reports). Resolves false when a kept tab keeps the project.
 */
export async function close(id) {
  // The operation starts with the first host call that carries it out, so a removal that a kept tab refuses leaves no operation.
  let cids = null;
  const operation = () => {
    if (cids === null) cids = beginOperation("workbench.project.operation", { action: "remove", project: id });
    return cids;
  };
  // The window that shows the project asks here; another window shows it, the host asks that window.
  const asked = id === activeProjectId && !browsing ? await awaited("projects.close.settleTabs", () => listener.settleTabs())
    : await awaited("projects.close.askRemoveProject", () => windows.askRemoveProject(id, operation()));
  if (!asked) return false;
  // The cleanup below keeps the tabs of the stored layouts. If the plane of the active project has tabs that are not stored yet, they are stored first so that their surfaces remain too.
  await awaited("projects.close.keep", () => keep("saved layout"));
  await awaited("projects.close.releaseProject", () => windows.releaseProject(id, operation()));
  owned.delete(id);
  await awaited("projects.close.remove", () => store.remove(id));
  // Ending the removed project is done by the same readProjects as in other windows. If the change notification of the store read before this refresh, the reread of that notification opens the next project. That activation passes through the same transition order, so the activate below finishes after it.
  await awaited("projects.close.refresh", refresh);
  if (active() && !browsing) listener.update();
  if (!active()) {
    const next = local()[0];
    if (next) await activate(next.id);
  }
  return true;
}

export const rename = (id, title) => store.patch(id, { title });
export const move = (id, delta) => store.move(id, delta);

function restore(path) {
  const p = active();
  listener.load(p.spaces.find((s) => s.id === p.activeSpaceId).layout, p.activeSpaceId);
  changed();
  keep(path);
}

export function addSpace(layout) {
  const project = active();
  keep("add space");
  const space = appendSpace(project, issueId("space", spaceTaken), layout);
  restore("add space");
  return space;
}

export function activateSpace(id) {
  const project = active();
  if (id === project.activeSpaceId) return;
  const space = spaceIn(project, id);
  // If the plane cannot open the layout, it fails before the active space is changed.
  checkSpace(project, space.id);
  keep("saved layout");
  project.activeSpaceId = id;
  restore("saved layout");
}

export function closeSpace(id) {
  const project = active();
  const closing = closingSpace(project, id);
  if (!closing) return;
  // Closing the active space opens the next space. If the plane cannot open that layout, it fails before anything is removed.
  if (closing.next) checkSpace(project, closing.next.id);
  keep("saved layout");
  const removed = removeSpace(project, id);
  // The tabs of the removed space leave its stored layout, so their origins end (docs/spec/projects.md#tab-origin).
  forgetTabsLeft(layoutTabs(removed.layout), [], `close space ${removed.id}, project ${project.id}`);
  restore("saved layout");
  // The tabs of the closed space are in no layout, so their sidecar sessions end.
  retainSidecarSessions(layoutSurfaces()).catch(failed);
}

export function renameSpace(id, title) {
  renameSpaceOf(active(), id, title);
  keep("saved layout");
}

/** The geometry that this window last wrote per project: an unchanged geometry is no pending save. */
const savedGeometry = new Map();

export async function saveGeometry() {
  const id = activeProjectId;
  if (!id || browsing) return;
  const geometry = await windows.state();
  if (!geometry) return;
  const key = JSON.stringify(geometry);
  if (savedGeometry.get(id) === key) return;
  await store.patch(id, { geometry });
  savedGeometry.set(id, key);
}

/**
 * Saves the projects, the settings, the geometry, the tab sessions and the tab states. The stores exist only after
 * initialise, and the page follows plugin changes and page hiding only after it, so a flush before initialise is a
 * defect of the caller and fails.
 */
export async function flush() {
  if (!tabSessions) throw new Error("projects.flush: the projects are not initialised");
  await keep("saved layout");
  await flushSettings();
  await saveGeometry();
  await tabSessions.flush();
  await tabStates.flush();
}

/** The step that the close of the window waits for, or null while no close is pending (core.window.close, docs/spec/exposure.md). */
let closeStep = null;

/** The value of core.window.close. The page waits for no command before the close, so commands is empty. */
export const closeStatus = () => ({ step: closeStep, commands: [] });

async function closeWindow() {
  try {
    // The close follows the registry reads that this window started before the request: a project that another window
    // removed after this window answered for its tabs ends first, so its tabs are not asked about again (F292-50). A failed
    // read was reported by the reread that started it and does not keep the window, so the close waits for the read to
    // settle without taking its result.
    closeStep = "registry";
    await Promise.allSettled([refreshing]);
    // A modified tab that the person keeps keeps the window open (docs/spec/plugins.md#tab-reports).
    closeStep = "tabs";
    if (!(await listener.settleTabs())) {
      closeStep = "close";
      await windows.closeKept(beginOperation("workbench.window.operation", { action: "close_kept" }));
      return;
    }
    closeStep = "save";
    await flush();
    // The operation starts before the drain: its first event must be in the queue that the drain hands to the writer of the
    // host, because the call ends the page and the host refuses a batch of a window that is gone (F161.26).
    closeStep = "close";
    const cids = beginOperation("workbench.window.operation", { action: "close" });
    await flushEvents();
    await windows.close(cids);
  } finally {
    // A failed step ends the close as its answer does; the caller reports the failure.
    closeStep = null;
  }
}
