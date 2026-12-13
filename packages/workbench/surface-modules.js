import { createSurfaceContext, releaseSurfaceReady } from "@soksak/plugin-api";
import { dataFileCall, native, nativeModal, onSurfacePrepared, surfaces as hostSurfaces, surfaceContextRuntime, sendViewSidecar } from "./host.js";
import { closeDialog, openDialog } from "./dialogs.js";
import { surfaceErrorText } from "./surface-status.js";
import { markViewSurface, registry } from "./exposure.js";
import { attach } from "./commands.js";
import { surfaceKindOf } from "./surface-listing.js";
import { shownSectionSurfaces } from "./section-surfaces.js";
import { onDataChange, viewDataOf } from "./plugin-data.js";
import { answerViewCall, isServiceSurface, pluginNativeGate, viewStopState } from "@soksak/plugin-api/view-answer";
import { createSpecHost } from "./spec-host.js";
import { showError } from "./shown-errors.js";
import { createViewSubscriptions } from "@soksak/plugin-api/view-events";
import { createViewCommands } from "@soksak/plugin-api/view-commands";
import { onSourceOriginEnded, onSourceOriginRegistered, sourceOrigin } from "./source-origins.js";
import { callReporter } from "./plugin-processes.js";
import { dependencies, plugin } from "./registry.js";
import { pageIdentity } from "./page-identity.js";
import { pluginDiagnostics } from "./environment.js";
import { onPluginSettingsChange, pluginSettings, settingNamesPlugin, value as settingValue } from "./settings.js";
import { onTextSize, surfaceTextSize } from "./text-size.js";
import { forgetTab, reportDirectory, reportError, reportFooter, reportKeep, reportDone, reportModified, reportNotice, reportPageNotice, reportProgress, reportTitle, originHistory, tabOrigin,
  unloadTab, viewRefusal } from "./tab-reports.js";
import { icon } from "./icons.js";
import { active, tabFilesStore, tabStateStore, tabStatesReady, waitForInitialProjectContext } from "./projects.js";
import { forgetView, presentationAbandoned, viewResponsiveness } from "./plugin-processes.js";
import { createDataFiles } from "./data-files.js";
import { createProgramRuns } from "./program-runs.js";
import { onGroupChoice } from "./group-choices.js";
import { pluginRecords } from "./plugin-records.js";
import { logGate } from "./log-gate.js";
import { emitEvent } from "./page-log.js";
import shortcutTable from "./shortcuts.json" with { type: "json" };
import { documentRegions } from "./document-regions.js";
import { forgetViewFocus, setViewFocus } from "./view-focus.js";
import { trace, traceEnabled } from "./performance.js";
import { onRunEnd, onRunStart, runActive } from "./run-state.js";
import { watchOwnedScreen } from "./owned-sessions.js";
import * as parts from "./components-shell.js";

/** The owner of a status name, the text before its first dot; view-answer.js of @soksak/plugin-api refuses a name without one. */
const ownerOfStatus = (name) => name.slice(0, name.indexOf("."));

const mounted = new Map();
let placementTail = Promise.resolve();
const mounting = new Map();
let nextMountAttempt = 0;
/* Placeholder of a surface that is not mounted in a document without a host: one element for each surface id. */
const placeholders = new Map();
/* The places in flight that left a surface out of the host request, by surface id (holdCompositionDeclarations). */
const declarationHolds = new Map();

const authorization = new Map();
// The project of the start values that the host holds for each view, by surface id. The view calls of a view answer for that project,
// which may be a project that the window no longer shows (docs/spec/native-surfaces.md#view-surfaces, view calls).
const viewStartProjects = new Map();
// The listeners (surfaceId, error) of the end of each mount; error is null for a mount that ended.
const mountListeners = new Set();
// The view calls that run from their receipt to their reply or to their cancellation (viewCallsIdle).
const runningViewCalls = new Set();

/**
 * Resolves when every view call that the page received before this call has ended: each call is answered with a reply, or is
 * cancelled without one. A call received after this call is not waited for.
 */
export function viewCallsIdle() {
  return Promise.all([...runningViewCalls]);
}

/** Adds a listener of the end of each mount, which the memory saver reads for a restore; returns its removal. */
export function onSurfaceMounted(listener) {
  mountListeners.add(listener);
  return () => mountListeners.delete(listener);
}

// The listeners of each change of the mounted surfaces: a mount starts, its status changes, or a mounted surface is disposed.
const mountedChangeListeners = new Set();

/** Adds a listener of each change of the mounted surfaces, which the core state reads again; returns its removal. */
export function onMountedChange(listener) {
  mountedChangeListeners.add(listener);
  return () => mountedChangeListeners.delete(listener);
}

function mountedChanged() {
  for (const listener of mountedChangeListeners) listener();
}

/**
 * The mounted surfaces that are not disposed, each with its plugin and its status `{phase, error}`. The compositor record of the
 * workbench decides which of them are placed; the rest are retained views (docs/spec/native-surfaces.md).
 */
export function liveMounts() {
  return [...mounted.values()].filter((entry) => !entry.disposed).map((entry) => {
    const state = entry.context.status.read();
    return {
      surface: entry.surfaceId, plugin: entry.pluginId, descriptor: entry.descriptor,
      status: { phase: state.phase, error: state.phase === "error" ? surfaceErrorText(state) : null },
    };
  });
}

function createMountRegistration() {
  let announce;
  let announced = false;
  const registered = new Promise((resolve) => { announce = resolve; });
  const record = {
    attempt: null, state: "reserved", entry: null, phase: null, reason: null, registered,
    announce(outcome) {
      if (announced) return;
      announced = true;
      record.registered = null;
      announce(outcome);
    },
  };
  return record;
}

function recordMountFailure(entry, phase, error) {
  const record = entry.mountRegistration;
  if (!record || record.attempt === null || record.state === "failed") return;
  const reason = String(error?.message ?? error); // default: a thrown non-Error value is retained as the failure text.
  record.state = "failed";
  record.phase = phase;
  record.reason = reason;
  emitEvent("error", "workbench.surface.mount.failed", {
    plugin: entry.pluginId, surface: entry.surfaceId, attempt: record.attempt, phase, reason,
  });
}

function traceComposition(entry, action, field, value) {
  if (!traceEnabled()) return;
  trace("surface.composition", {
    page: pageIdentity,
    surface: entry.surfaceId,
    attempt: entry.mountRegistration?.attempt ?? null, // default: a surface without an active mount attempt has no attempt number.
    action,
    [field]: value,
  });
}

function mountFailureError(surfaceId, record) {
  return new Error(`surface ${surfaceId} mount attempt ${record.attempt} failed during ${record.phase}: ${record.reason}`);
}

function viewCallCancellationFields(plugin, surface, event, generation = event?.generation) {
  const fields = { plugin, surface, id: event?.id, command: String(event?.command ?? "") }; // default: cancellation records retain the available id and use empty command text when absent.
  if (Number.isSafeInteger(generation) && generation > 0) fields.generation = generation;
  return fields;
}

function authorizationFor(id) {
  let gate = authorization.get(id);
  if (!gate) {
    let resolve;
    gate = { promise: new Promise((done) => { resolve = done; }), resolve };
    authorization.set(id, gate);
  }
  return gate.promise;
}

export function authorizeSurface(id) {
  const gate = authorization.get(id);
  if (gate) gate.resolve();
  else authorization.set(id, { promise: Promise.resolve(), resolve() {} });
}

// Authorizes the workbench context of a view to install its listeners and declare composition. The plugin page itself remains
// host-created by syncSurfaces after that declaration. A prepared placement also authorizes its surface for later remounts.
if (native) {
  onSurfacePrepared((placements) => {
    for (const placement of placements) authorizeSurface(placement.id);
  });
}

// The last composition revision that this document sent to the host. The host requires the revision of each surface to increase, and it clears the value only when the surface is destroyed or
// the document changes. The new composition of a surface mounted again in the same document counts from 1, so every layout of the document
// is sent with one increasing number (docs/spec/surface-composition.md).
let compositionRevision = 0;

/*
 * A place that leaves a surface out closes the document and image regions of that surface in the host
 * (docs/spec/native-surfaces.md#region-lifetime). After it, a detach or an unsubscribe of the release drops only the
 * page-side handle and does not call the host; a region that the page detaches while the surface stays placed calls it.
 */
/**
 * Admits one sidecar send of a surface with lifetime. A place that leaves the surface out ends its sidecar sessions in the host, so a
 * send after the release, such as the end of the session that the dispose of the module sends, has no session and is not sent; a host
 * send would open a session without a project root. A send while that place runs waits for its outcome (placeSurfaces).
 */
function admitSidecarSend(lifetime, run) {
  // default: the released surface has no sidecar session, and the reply of a send without a session is null (placeSurfaces).
  if (lifetime.released) return Promise.resolve(null);
  if (lifetime.suspended) return new Promise((resolve, reject) => lifetime.held.push({ run, resolve, reject }));
  return run();
}

function pageRuntime(surface, scoped, compositionReady, lifetime) {
  const invoke = (name, payload) => scoped.native.call(name, payload);
  const hostClose = (name, payload) => (lifetime.released ? Promise.resolve(null) : invoke(name, payload));
  // While a place that leaves the surface out runs, the host removes its composition, so a placement that the view sends
  // meanwhile is not sent (placeSurfaces).
  const composed = (name, payload) => (lifetime.suspended ? Promise.resolve(null) : invoke(name, payload));
  return {
    surfaces: { report: (message) => invoke("report", message) },
    document: {
      attach: (name) => documentRegions.attach(surface.surfaceId, surface.pluginId, name, (request) => invoke("documentAttach", request)),
      load: (name, url) => invoke("documentLoad", { document: name, url }),
      zoom: (name, zoom) => invoke("documentZoom", { document: name, zoom }),
      go: (name, action, offset) => invoke("documentGo", offset === undefined ? { document: name, action } : { document: name, action, offset }),
      detach: async (name) => {
        const reply = await hostClose("documentDetach", { document: name });
        documentRegions.detached(surface.surfaceId, name);
        return reply;
      },
      subscribe: (name, stream) => invoke("documentSubscribe", { document: name, stream }),
      unsubscribe: (name, handle) => hostClose("documentUnsubscribe", { document: name, handle }),
      onStream: (listener) => scoped.native.on("document-stream", (event) => listener(event.document, event.handle, event.message)),
      onCaptured: (listener) => scoped.native.on("document-capture", (event) => listener(event.document, event.id, event)),
      post: (name, message) => invoke("documentPost", { document: name, message }),
      boxes: (name, selector, properties) => invoke("documentBoxes", { document: name, selector, properties }),
      capture: (name, options) => invoke("documentCapture", { document: name, options }),
      onState: (listener) => scoped.native.on("document-state", (event) => listener(event.document, event.state)),
      onMessage: (listener) => scoped.native.on("document-message", (event) => listener(event.document, event.message)),
    },
    image: {
      attach: (name, sidecar) => invoke("imageAttach", { name, sidecar }),
      focus: (name) => invoke("imageFocus", { name }),
      caret: (name, x, y, width, height) => invoke("imageCaret", { name, x, y, width, height }),
      text: (name, text) => invoke("imageText", { name, text }),
      detach: (name) => hostClose("imageDetach", { name }),
      on: (listener) => scoped.native.on("image-event", (event) => listener(event.name, event.event)),
    },
    composition: {
      // A refused declaration leaves the composition wait pending; the wait ends with the mount error (waitSurfaceCompositionDeclared).
      declare: async (declaration) => {
        const result = await invoke("compositionDeclare", { plugin: surface.pluginId, composition: declaration });
        compositionReady.resolve();
        return result;
      },
      // The order inside a composition equals the call order, so the next number of the document is sent instead of the revision of the composition.
      place: (_revision, regions, overlays) => {
        const revision = ++compositionRevision;
        return composed("compositionPlace", { revision, regions, overlays });
      },
    },
    sidecar: (...args) => {
      const port = scoped.sidecar(...args);
      return { ...port, send: (id, body, cids) => admitSidecarSend(lifetime, () => port.send(id, body, cids)) };
    },
    // The send of a view call passes the same admission as the send of the page (admitSidecarSend).
    admitSidecarSend: (run) => admitSidecarSend(lifetime, run),
  };
}

/**
 * Puts the placeholder of a plugin tab that is not loaded in the slot (docs/spec/plugins.md). A mounted surface in the same slot
 * is moved to the holding place, as when another surface is mounted. disposeSurface removes the placeholder when the tab is closed.
 */
export function placePluginPlaceholder(slot, surfaceId, element) {
  for (const other of mounted.values()) {
    if (other.slot === slot) {
      other.host.dataset.surfaceSuspended = "true";
      other.host.remove();
    }
  }
  clearSlotPlaceholders(slot, surfaceId);
  placeholders.get(surfaceId)?.remove();
  element.classList.add("surface-placeholder");
  element.dataset.surfaceId = surfaceId;
  slot.append(element);
  placeholders.set(surfaceId, element);
}

/**
 * Empties the slot of an empty card: a mounted surface in the slot is moved to the holding place, as when another surface is mounted,
 * and a placeholder in the slot is removed (docs/spec/projects.md#persistence).
 */
export function emptySlot(slot) {
  for (const other of mounted.values()) {
    if (other.slot === slot) {
      other.host.dataset.surfaceSuspended = "true";
      other.host.remove();
    }
  }
  clearSlotPlaceholders(slot, null);
}

/** Removes the placeholder of another tab left in the slot. If another tab of the same card is visible, the placeholder of that tab does not remain. */
function clearSlotPlaceholders(slot, surfaceId) {
  for (const [id, element] of placeholders) {
    if (id !== surfaceId && element.parentNode === slot) {
      element.remove();
      placeholders.delete(id);
    }
  }
}

/** The store of the tab state store; the page opens it before it mounts a surface. */
function tabStates() {
  const store = tabStateStore();
  if (!store) throw new Error("the tab state store is not open");
  return store;
}

/**
 * The origin of a surface. A tab without one is named with its plugin, space, project and history, so the refusal shows where the tab
 * was created (docs/spec/projects.md#tab-origin).
 */
function originOf(surface) {
  try {
    return tabOrigin(surface.surfaceId);
  } catch (error) {
    const project = active();
    // default: the refusal record names an absent project, space or plugin as none, because a window without them also refuses.
    const space = project?.spaces.find((s) => s.id === project.activeSpaceId) ?? null;
    // default: as above, each absent member of the record is written as none.
    throw new TypeError(`${error.message}: plugin ${surface.pluginId ?? "none"}, space ${space?.id ?? "none"}, project ${project?.id ?? "none"}, ${originHistory(surface.surfaceId)}`);
  }
}

/**
 * The origin of the context and the start values of surface. A section surface has no opening tab, so its origin records no
 * directory (docs/spec/native-surfaces.md#view-surfaces).
 */
// A section surface, a dialog surface and a service were opened by no tab, so their origin records no directory
// (docs/spec/native-surfaces.md#view-surfaces).
function surfaceOrigin(surface) {
  // A tab overlay has the origin of the tab that it covers (docs/spec/plugins.md#tab-overlays).
  if (surface.overlay) return originOf({ ...surface, surfaceId: surface.overlay.tab });
  return surface.section != null || surface.dialog != null || surface.service === true ? { directory: null } : originOf(surface);
}

function viewStartOrigin(surface) {
  if (surface.section || surface.dialog || surface.service === true || surface.overlay) return surfaceOrigin(surface);
  // The layout read refuses a view tab first and the place leaves it out; a refusal that reaches this point is a defect, so it throws.
  const refusal = viewRefusal(surface.surfaceId);
  if (refusal !== null) throw new TypeError(refusal);
  return originOf(surface);
}

/** Whether surface is the view of a tab: no section, no dialog, no service and no tab overlay. */
const isTabView = (surface) => surface.section == null && surface.dialog == null && surface.service !== true && !surface.overlay;

function viewStartValuesFromDeclarations(surface, project, origin, declarations) {
  return {
    // default: a tab without parameters gives null, as tab.params does (docs/spec/plugins.md).
    params: surface.params ?? null,
    origin,
    project: project === null ? null : { id: project.id, root: project.root },
    declarations: Object.fromEntries(["status", "commands", "element"].map((kind) =>
      [kind, [...declarations[kind], ...(surface.declarations[kind] ?? [])]])), // default: a surface without plugin declarations contributes none beyond core declarations.
    // The surface of each plugin carries its diagnostic declaration, which is null without one (docs/spec/native-surfaces.md#view-surfaces).
    diagnostics: surface.diagnostics,
    // default: the surface of a tab has no section, so its start value section is null (docs/spec/native-surfaces.md#view-surfaces).
    section: surface.section ?? null,
    // default: only a dialog surface has a dialog, so the start value dialog of a tab or a section is null (docs/spec/plugins.md#dialogs).
    dialog: surface.dialog ?? null,
    // Only the view of a tab carries the icon of its plugin, which the head of a layer draws; a section, a dialog, a modal included,
    // a service and a tab overlay carry null (docs/spec/native-surfaces.md#view-surfaces).
    // default: a tab of a plugin without an icon carries null.
    icon: isTabView(surface) ? surface.icon ?? null : null,
    // The setting viewProcess at the creation of the view decides whether it shares the process of its plugin
    // (docs/spec/plugin-processes.md#view-processes).
    process: settingValue("viewProcess"),
  };
}

/**
 * The start values of the view of surface (docs/spec/native-surfaces.md#view-surfaces): the members of the surface context that
 * the page receives at start, which the host injects as window.sokSurface before the page of the view runs. project is the
 * project that the window shows, or null in a window without one.
 */
export function viewStartValues(surface, project) {
  const origin = viewStartOrigin(surface);
  return viewStartValuesFromDeclarations(surface, project, origin, registry.surfaceDeclarations());
}

/**
 * The project of the start values that the host holds for the view of surfaceId: the last one the workbench placed for the view, or null
 * when that project is none or no start values were placed (docs/spec/native-surfaces.md#view-surfaces, view calls).
 */
export function viewStartProjectOf(surfaceId) {
  // default: a surface without a recorded start project is a view that started with no project.
  return viewStartProjects.get(surfaceId) ?? null;
}

/** Builds the canonical surface descriptor from the tab, including its stored start parameters. */
export function surfaceForTab(tab) {
  return { ...plugin(tab.plugin).surface(tab.id), surfaceId: tab.id, pluginId: tab.plugin, params: tab.params ?? null }; // default: a tab without stored params starts with null params.
}

/**
 * Adds the document-start values to each view using the descriptor supplied by its slot or stored tab. holderOf(entry) names the
 * layout that made the entry a candidate, which the refusal of a view without an origin states (docs/spec/projects.md#tab-origin).
 */
export function surfacePlacementsForHost(surfaces, project, holderOf) {
  if (typeof holderOf !== "function") throw new TypeError("surfacePlacementsForHost requires holderOf(entry)");
  // A spec surface starts with the project of the window as a view does; the project data calls of its service read it
  // (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
  for (const entry of surfaces) {
    if (entry.surface.composition?.kind === "spec") viewStartProjects.set(entry.surface.surfaceId, project === null ? null : { id: project.id, root: project.root });
  }
  const origins = surfaces.map((entry) => {
    if (!native || entry.surface.composition?.kind !== "view") return null;
    try {
      return viewStartOrigin(entry.surface);
    } catch (error) {
      throw new TypeError(`${error.message}, a commit candidate of ${holderOf(entry)}`);
    }
  });
  const declarations = origins.some((origin) => origin !== null) ? registry.surfaceDeclarations() : null;
  return surfaces.map((entry, index) => {
    if (origins[index] === null) return entry;
    const start = viewStartValuesFromDeclarations(entry.surface, project, origins[index], declarations);
    viewStartProjects.set(entry.surface.surfaceId, start.project);
    return { ...entry, start };
  });
}

/**
 * context.tab.state of a surface whose plugin declares surface.unload as {format, maxBytes} (docs/spec/plugins.md#memory-saver).
 * isDisposed tells whether the surface of this context was disposed; a write after it is refused and reported once.
 */
const tabState = (surface, isDisposed) => storedState(surface.surfaceId, `tab ${surface.surfaceId}`, surface.unload, isDisposed);

/**
 * The overlay state of a tab overlay that declares state as {format, maxBytes}, which the view calls overlay.state.read and
 * overlay.state.write use (docs/spec/plugins.md#overlay-state); its entry of the tab state store is keyed by the overlay surface id.
 */
const overlayState = (surface, isDisposed) =>
  storedState(surface.surfaceId, `tab overlay ${surface.surfaceId}`, surface.overlay.state, isDisposed);

/**
 * The read and write of the entry id of the tab state store under the declaration {format, maxBytes}; owner names the surface in the
 * errors. A write after the surface was disposed is refused and reported once.
 */
function storedState(id, owner, { format, maxBytes }, isDisposed) {
  let refused = false;
  return {
    read() {
      // default: a surface without an entry or without a state reads null (docs/spec/plugins.md#memory-saver).
      const stored = tabStates().entry(id)?.state ?? null;
      if (stored === null) return null;
      if (stored.format !== format) throw new Error(`${owner} state format ${JSON.stringify(stored.format)} is not ${format}`);
      return stored.value;
    },
    write(value) {
      if (isDisposed()) {
        if (!refused) {
          refused = true;
          dispatchEvent(new ErrorEvent("error", { message: `${owner} state write refused: disposed` }));
        }
        return;
      }
      let text;
      try {
        text = JSON.stringify(value);
      } catch (error) {
        throw new TypeError(`${owner} state is not JSON: ${error.message}`);
      }
      if (text === undefined) throw new TypeError(`${owner} state is not JSON: ${typeof value}`);
      const bytes = new TextEncoder().encode(text).length;
      if (bytes > maxBytes) throw new RangeError(`${owner} state of ${bytes} bytes exceeds ${maxBytes}`);
      tabStates().write(id, { format, value: JSON.parse(text) });
    },
  };
}

/** Whether a surface reads a state of the tab state store: its tab state or its overlay state, which waits for the store to open. */
const readsStoredState = (surface) => Boolean(surface.unload || surface.overlay?.state);

/**
 * Answers the call requests and the cancels of the view of surface with the handlers of its context, and sends each reply to the view
 * (docs/spec/native-surfaces.md#view-surfaces). It returns a cleanup function and adds listener registrations to registrations.
 * page is the runtime of the surface, whose sidecar send ends with its place. closing is the signal of the mount, which removes the
 * exposure port at its dispose.
 */
function collectNativeListeners(registrations) {
  let active = true;
  let removed = false;
  const offFunctions = [];
  const release = (off) => {
    try {
      off();
    } catch (error) {
      dispatchEvent(new ErrorEvent("error", { message: `native listener cleanup: ${error?.message ?? error}` })); // default: thrown non-Error values are retained as failure text.
    }
  };
  const remove = () => {
    if (removed) return;
    removed = true;
    active = false;
    for (const off of offFunctions.splice(0).reverse()) release(off);
  };
  const ready = Promise.all(registrations.map((registration) => Promise.resolve(registration).then((off) => {
    if (typeof off !== "function") throw new TypeError("native listener registration did not return a cleanup function");
    if (active) offFunctions.push(off);
    else release(off);
  })));
  const settled = ready.then(() => null, (error) => {
    remove();
    throw error;
  });
  return { settled, remove };
}

/* The replacement of the params of a tab, which the plane registers: the view call tab.params of a tab view runs it
   (docs/spec/plugins.md#pluginjson). */
/**
 * The tab of the mounted spec surface id of plugin, its tab state when its plugin declares surface.unload and the replacement of its
 * params, and null for any other surface (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
 */
function specTabOf(plugin, id) {
  const entry = mounted.get(id);
  if (!entry || entry.disposed || entry.pluginId !== plugin || entry.descriptor?.composition?.kind !== "spec") return null;
  return {
    ...(entry.descriptor.unload ? { state: tabState(entry.descriptor, () => entry.disposed) } : {}),
    replaceParams: (params) => tabParamsReplacer(id, params),
    // The title and the keep of the spec tab, which its service sets as a view sets those of its tab (docs/spec/plugins.md#tab-reports).
    title: (text) => {
      reportTitle(id, text);
      if (entry.descriptor.unload) tabStates().cacheLabel(id, plugin, text);
    },
    keep: (reason, on) => reportKeep(id, reason, on),
    // The error and the notices of the spec tab, which its service shows as a view shows those of its tab (docs/spec/plugins.md#tab-reports).
    error: (text) => reportError(id, text),
    notify: (fields) => reportNotice(id, fields, plugin),
    project: () => viewStartProjectOf(id),
  };
}

let specs = null;
const specLoadListeners = new Set();
/** The value of core.ui.load: the load of the plugins of the spec surfaces of the window, read at the last frame of the spec host. */
export function specLoadState() {
  return { plugins: specs ? specs.load() : [] };
}
/** The value of core.ui.layout: the last placement of each drawn spec surface of the window (docs/spec/spec-layout.md). */
export function specLayoutState() {
  return { surfaces: specs ? specs.layout() : [] };
}
/** Runs listener after each frame of the spec host, which reads core.ui.load again; returns its removal. */
export function onSpecLoad(listener) {
  specLoadListeners.add(listener);
  return () => specLoadListeners.delete(listener);
}
/**
 * The drawn elements of the element name on the spec surface surface of the window, or on the first that declares it: {surface, plugin,
 * inert, elements}, or null (spec-host.js elementsOf). A window that mounted no spec surface has none.
 */
export function specElements(name, surface) {
  return specs === null ? null : specs.elementsOf(name, surface);
}

/** Runs core.ui.field.set on the spec surfaces of the window: null, or the refusal {inert, message} (spec-host.js fieldSet). */
export function specFieldSet({ surface, name, item = "", value }) {
  return specHost().fieldSet(surface, name, item, value);
}

/** The root of the region name of the workbench under id, drawn from state (spec-host.js region). */
export const workbenchRegion = (id, name, state) => specHost().region(document, id, name, state);

/**
 * The host of the spec surfaces of the window (spec-host.js): the page draws a spec surface in its slot with the generated factories,
 * answers the calls ui.* of the services at the next animation frame and runs the events of the trees on the services
 * (docs/spec/spec-renderer.md).
 */
function specHost() {
  // default: the spec host is created once, on the first spec surface.
  specs ??= createSpecHost({
    requestFrame: (run) => requestAnimationFrame(run),
    emit: (level, event, fields) => emitEvent(level, event, fields),
    report: (text) => dispatchEvent(new ErrorEvent("error", { message: text })),
    showError: (place, text) => showError(document, place, text),
    runUI: (command, params, owner, caller, marks) => registry.runUI(command, params, owner, caller, marks),
    runCore: (command, params) => registry.run(command, params),
    attach,
    loaded: () => {
      for (const listener of specLoadListeners) listener();
    },
  });
  return specs;
}

/**
 * Mounts the spec surface into slot: reads its spec from the release of its plugin, mounts it in the spec host, which sends ui.mounted to
 * a subscribed service, and holds it as a mounted surface, whose dispose unmounts it. A spec that cannot be read or that the renderer
 * refuses is the error of the mount.
 */
async function mountSpecSurface(slot, surface, onState, registered) {
  const id = surface.surfaceId;
  // A spec tab that is mounted again while its dispose runs mounts a new surface after that dispose ends, as a view does.
  const leaving = mounted.get(id)?.disposing;
  if (leaving) await leaving;
  const held = mounted.get(id);
  if (held && !held.disposed) {
    if (held.host.parentNode !== slot) slot.append(held.host);
    followSurfaceState(held, onState);
    registered();
    return null;
  }
  // The status of the mount {phase, error}, as a view mount reports it: loading while its spec loads, ready once the spec host mounted
  // its tree, and error with the reason when the spec does not load or the renderer refuses it (docs/spec/plugin-ui.md#surface-spec).
  const status = specMountStatus();
  let entry = null;
  // Each state goes to the drawing that holds the surface now: a drawing that mounts it again takes it over (followSurfaceState).
  status.subscribe((value) => {
    if (entry === null) onState(value);
    else {
      entry.lastState = value;
      entry.stateListener(value);
    }
  });
  // The drawing first receives the loading state, as a view mount reports the state that its context starts with.
  onState(status.read());
  let spec;
  let maxBytes;
  try {
    if (typeof surface.spec !== "function") throw new Error(`ui ${id}: plugin ${surface.pluginId} declares no ui`);
    let address;
    ({ address, maxBytes } = surface.spec(surface.composition.ui));
    const response = await fetch(address);
    if (!response.ok) throw new Error(`ui ${id}: spec ${address} of ${surface.pluginId}: ${response.status}`);
    spec = await response.json();
  } catch (error) {
    status.report("error", error);
    throw error;
  }
  const project = active();
  // default: a surface opened without params or section starts with null.
  const start = { params: surface.params ?? null, origin: viewStartOrigin(surface), project: project === null ? null : { id: project.id, root: project.root },
    // default: a surface opened without a section starts with null.
    section: surface.section ?? null, dialog: null };
  let host;
  try {
    host = specHost().mount(slot, { surfaceId: id, pluginId: surface.pluginId, ui: surface.composition.ui, spec, start, maxBytes });
  } catch (error) {
    status.report("error", error);
    throw error;
  }
  entry = { surfaceId: id, pluginId: surface.pluginId, descriptor: surface, surface, slot, host, disposed: false, disposing: null,
    lifetime: { released: false, suspended: false, held: [] }, compositionDeclared: true, resolveCompositionDisposed: () => {},
    exposure: null, context: { exposure: { dispose: async () => {} }, status }, state: () => specHost().unmount(id), closing: new AbortController(),
    // default: a surface mounted without a pending registration has none, null.
    mountRegistration: mounting.get(id) ?? null, ready: Promise.resolve(null), lastState: status.read(), stateListener: onState };
  // core.surfaces reads each change of the status.
  status.subscribe(mountedChanged);
  mounted.set(id, entry);
  mountedChanged();
  status.report("ready");
  registered();
  return null;
}

/** The status {phase, error} of a spec mount, with read, subscribe and report as the status of a surface context (plugin-api surface.js). */
function specMountStatus() {
  const listeners = new Set();
  let state = { phase: "loading", error: null };
  return {
    read: () => ({ ...state }),
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    report(phase, error = null) {
      if (!["loading", "ready", "error"].includes(phase)) throw new Error(`invalid surface phase: ${phase}`);
      if (phase === "error" && (error === null || error === undefined)) throw new Error("a surface error state carries no error");
      if (state.phase === phase && state.error === error) return;
      state = { phase, error };
      for (const listener of [...listeners]) listener({ ...state });
    },
  };
}

let tabParamsReplacer = () => { throw new Error("the params of a tab are replaced by the plane, which registered no replacement"); };
export function onTabParams(replace) { tabParamsReplacer = replace; }

function answerViewCalls(surface, scoped, page, context, closing, registrations) {
  // context.tab holds the tab state only when the plugin declares surface.unload, so a view call reads the same handlers.
  const { tab } = context;
  // The plugin-facing native handle of the view: its region calls and view bridge calls are refused here (view-answer.js of @soksak/plugin-api).
  const gate = pluginNativeGate(scoped.native);
  // The program runs of the view: programRun and programCancel go to the host with the surface of the view (program-runs.js).
  const programRuns = createProgramRuns(surface.surfaceId, (name, payload) => scoped.native.call(name, payload));
  // The data files of the plugin of the view: dataFileAppend, dataFileRead and dataFileRemove go to the host with the surface of the view
  // (data-files.js, docs/spec/native-surfaces.md#data-files). A surface that keeps an entry in the tab state store keeps tab files too: a tab,
  // a modal or a section whose declaration holds unload, and a tab overlay that declares state; a dialog and a service keep neither.
  // The files of the view itself go through its scoped call; the tab files of a spec surface that its service names go with the surface of
  // that spec surface, which the scoped call would replace with the service.
  const filesOf = (id, keeps) => createDataFiles(id, (name, payload) => (id === surface.surfaceId ? scoped.native.call(name, payload) : dataFileCall(name, payload)), keeps,
    // default: a page whose tab files are not open has no move of a folder to wait for.
    () => tabFilesStore()?.ready(id) ?? Promise.resolve());
  // A service names the tab files of a spec surface of its plugin, which keeps them while its tab state lives
  // (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface); specTabOf answers a mounted spec surface only.
  const dataFiles = { ...filesOf(surface.surfaceId, readsStoredState(surface)),
    of: (id) => filesOf(id, Boolean(specTabOf(surface.pluginId, id)?.state)) };
  // The pending calls of this view, by id. A cancel ends the pending call that it names.
  let pending = new Map();
  let documentGeneration = 0;
  // The event subscriptions of the view. Each event is pushed to the view as viewEvent, and the subscriptions end with the answers.
  const subscriptions = createViewSubscriptions({
    // The exposure requests belong to the actual view document, including its core entries, except the runs of the commands that
    // the page answers for the view.
    // The page sends group-choice itself, a press of the header of a group that the tab owns (docs/spec/groups.md#owned-groups), so
    // that subscription listens to the page and not to the host.
    native: (name, listener) => (name === "group-choice"
      ? Promise.resolve(onGroupChoice(surface.surfaceId, listener))
      : gate.on(name, name === "exposure-request"
        ? (request) => { if (!pageAnswers(request)) listener(request); }
        : listener)),
    sidecar: {
      // The host posts each message of the session to the view (docs/spec/native-surfaces.md#view-surfaces). The route names the
      // source generation of the subscribing view document, so the host delivers nothing to a later document through it.
      route: (id, name) => {
        const generation = viewGeneration;
        const set = (on) => scoped.native.call("viewSidecarRoute", { generation, sidecar: name, id, on });
        return set(true).then(() => () => set(false));
      },
      // The declared sidecar is read at each subscription, because a view without a declared sidecar subscribes to none.
      onFailure: (id, listener) => page.sidecar().onFailure(id, listener),
    },
    // The surface runtime returns the off function at once; the view subscriptions take a promise of it (@soksak/plugin-api view-events.js).
    textSize: (listener) => Promise.resolve(context.runtime.textSize.on(listener)),
    settings: (listener) => Promise.resolve(context.runtime.settings.on(listener)),
    // The changes of the project data of the plugin for the start project of the view: of the plugin of the view when owner is undefined, and
    // of a dependency of the plugin otherwise (docs/spec/plugins.md#project-data).
    // A service follows the project data of a spec surface of its plugin, whose start project it names with spec.
    data: (owner, listener, spec) => Promise.resolve(onDataChange((project, plugin, key) => {
      // default: a listener without an owner follows the data of its own plugin.
      // A plugin key names no project and reaches the views of every window (docs/spec/plugins.md#plugin-data).
      if (plugin === (owner ?? surface.pluginId) && (project === null || project === viewStartProjectOf(spec ?? surface.surfaceId)?.id)) listener(key);
    })),
    // The value of a status of the view: the registry follows the status and reports each value to the listener. A status that the
    // exposure declares names no status of the view, so the declaration is checked before the observation (view-answer.js of @soksak/plugin-api).
    // A watch without a surface of a status of another plugin, a dependency or the plugin that a category setting names, follows a section
    // surface of that plugin when no tab surface of it registered the status (docs/spec/exposure.md#choosing-a-surface).
    status: (name, watched, listener) => registry.observe(name, watched, (value) => listener(value), {
      exact: watched !== undefined, sections: watched === undefined && ownerOfStatus(name) !== surface.pluginId ? ownerOfStatus(name) : null,
    }),
    // The stored level of each class, read again at each change of the policy of the page gate.
    logLevels: {
      read: () => logGate.classes(),
      on: (listener) => Promise.resolve(logGate.onChange(listener)),
    },
    // The screen of an owned session that the surface owns (docs/spec/plugins.md#owned-sessions).
    session: (id, notify, ended) => watchOwnedScreen(id, surface.surfaceId, notify, ended),
    run: { active: runActive, onStart: onRunStart, onEnd: onRunEnd },
    push: (event, data) => scoped.native.call("viewEvent", { generation: viewGeneration, event, data }),
    closing,
    leftOut: () => surfaceLeftOut(surface.surfaceId),
    cancel: (event) => emitEvent("debug", "workbench.view.event.cancel", {
      plugin: surface.pluginId, surface: surface.surfaceId, event,
    }),
    report: (text) => dispatchEvent(new ErrorEvent("error", { message: text })),
  });
  // The commands of the view. A command is declared through the exposure of the surface, and each request of it runs in the view.
  // The native view is created by declaring the composition below, so its first source generation may not exist yet.
  // Listener installation is synchronous; the ordered registration event makes the generation available before calls arrive.
  let viewGeneration = sourceOrigin(surface.pluginId, surface.surfaceId);
  const registeredViewCommands = new Map();
  // A command that the view registered with runtime.command.register is answered by its forwarding handler on the surface port, which
  // sends it to the view as a command request; its forwarded run is not an exposure request of the view.
  const pageAnswers = (request) => request?.method === "command.run" && registeredViewCommands.has(request.params?.name);
  let viewCommands;
  const installViewCommands = (generation) => {
    const commands = createViewCommands({
      plugin: surface.pluginId,
      generation,
      post: (message) => scoped.native.call("viewRequest", message),
      report: callReporter(surface.pluginId),
    });
    viewCommands = commands;
  };
  if (Number.isSafeInteger(viewGeneration) && viewGeneration > 0) installViewCommands(viewGeneration);
  const refreshViewCommands = (generation = sourceOrigin(surface.pluginId, surface.surfaceId)) => {
    if (!Number.isSafeInteger(generation) || generation < 1 || (generation === viewGeneration && viewCommands)) return false;
    if (viewCommands) viewCommands.close();
    viewGeneration = generation;
    installViewCommands(generation);
    return true;
  };
  const stopObservingSource = onSourceOriginRegistered(surface.pluginId, surface.surfaceId, (generation) => {
    if (sourceOrigin(surface.pluginId, surface.surfaceId) === generation) refreshViewCommands(generation);
  });
  const stopObservingSourceEnd = onSourceOriginEnded(({ plugin, surface: endedSurface, generation }) => {
    if (plugin === surface.pluginId && endedSurface === surface.surfaceId && viewGeneration === generation) {
      registry.unregisterSurface(surface.surfaceId);
    }
  });
  const currentSourceGeneration = () => sourceOrigin(surface.pluginId, surface.surfaceId);
  // The exposure of the view. A forwarded exposure request of the view reaches the view through its exposure-request subscription and is
  // answered through exposureReply of the surface (docs/spec/native-surfaces.md#view-surfaces, view exposure), so the page does not
  // forward it again (docs/spec/exposure.md#relay). The mark is set here and not through a main-page placeholder.
  const unmarkView = markViewSurface(surface.surfaceId, pageAnswers);
  // The mark ends at the dispose of the mount, which is synchronous. The listener registrations below settle later, so their teardown
  // is not the end of the mark: a mount of the same surface that follows the dispose marks it again.
  closing.addEventListener("abort", unmarkView, { once: true });
  const options = {
    plugin: surface.pluginId,
    surface: surface.surfaceId,
    pending,
    // The focus of the view is recorded for its surface (view-focus.js), which validates the value of the call tab.focus.
    tab: { ...tab, focus: (value) => setViewFocus(surface.surfaceId, value),
      replaceParams: (params) => tabParamsReplacer(surface.surfaceId, params) },
    // The tab of a spec surface of the plugin, which only its service is served (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
    specTab: (id) => specTabOf(surface.pluginId, id),
    // The overlay state of a tab overlay that declares state (docs/spec/plugins.md#overlay-state).
    overlay: surface.overlay?.state ? { state: overlayState(surface, () => closing.aborted) } : {},
    // Page notices belong to no card, so their source is the plugin (docs/spec/notifications.md#plugin-notices).
    page: { notify: (fields) => reportPageNotice(fields, surface.pluginId), progress: reportProgress, done: reportDone },
    contributions: context.contributions,
    shortcuts: shortcutTable.shortcuts,
    emitEvent,
    runCore: (name, params, cids) => scoped.call(name, params, cids),
    runOwned: (name, params, owner, cids, surface, caller) => registry.runOwned(name, params, owner, cids, surface, caller),
    startProject: () => viewStartProjectOf(surface.surfaceId),
    runtime: {
      native: gate,
      // Whether a surface is a surface of the plugin in the window, which a status watch with surface checks (view-answer.js of @soksak/plugin-api).
      holdsSurface: (plugin, watched) => registry.holdsSurface(plugin, watched),
      // Whether the plugin of the view lists the package of the other plugin in its dependencies, which lets the view follow the statuses that
      // the other plugin declares; the environment resolves each package to the id of its plugin (view-answer.js of @soksak/plugin-api,
      // docs/spec/plugins.md#pluginjson).
      // Every loaded plugin registers its dependencies, so the view of a plugin without a tab surface, such as an overlay or a service, is
      // answered too (F1969).
      dependsOn: (viewPlugin, dependency) => viewPlugin === surface.pluginId && dependencies(viewPlugin).includes(dependency),
      // Whether a category setting of the plugin of the view names the other plugin as its value now, which lets the view follow the
      // statuses and run the commands that the other plugin declares as those of a dependency (view-answer.js of @soksak/plugin-api,
      // docs/spec/plugins.md#plugin-categories).
      chosen: (viewPlugin, owner) => viewPlugin === surface.pluginId && settingNamesPlugin(viewPlugin, owner),
      // Whether the exposure of the window declares the entry: a view runs only the declared commands of a dependency (view-answer.js of
      // @soksak/plugin-api, docs/spec/native-surfaces.md#view-surfaces).
      declared: (kind, name) => registry.declared(kind, name),
      // The dialogs of the plugin (docs/spec/plugins.md#dialogs): the view opens a declared dialog over the window, and the dialog view
      // closes itself; the signal of the open call removes the dialog at every end of the call other than its reply.
      dialog: {
        open: (name, params, signal) => openDialog({ plugin: surface.pluginId, name, params, opener: surface.surfaceId, signal, modal: nativeModal() }),
        close: (result) => closeDialog(surface.surfaceId, result),
      },
      // The surface menu of a right click in the view (view-answer.js of @soksak/plugin-api): a section declares no menu, and the frame moves the point into the window.
      menu: {
        // Only a tab surface has the menu of surface.menu; a section and a dialog surface have a "/" in their id.
        declared: () => !surface.surfaceId.includes("/") && plugin(surface.pluginId).menu !== null,
        frame: () => registry.surfaceFrame(surface.surfaceId),
      },
      // The project data of the plugin for a project, which the data calls of the view read and write (view-answer.js of @soksak/plugin-api).
      data: { of: viewDataOf },
      // The clipboard of the view (view-answer.js of @soksak/plugin-api): text and file URLs as the surface context reads them, and a PNG through the binary
      // store of the view.
      clipboard: {
        read: scoped.clipboard.read,
        writeText: scoped.clipboard.writeText,
        readPNG: scoped.viewClipboard.readPNG,
        persistPNG: scoped.viewClipboard.persistPNG,
      },
      links: scoped.links,
      // The record path of the error display: the host call report of the surface writes the error line to the application log.
      report: (line) => scoped.native.call("report", line),
      textSize: context.runtime.textSize,
      settings: context.runtime.settings,
      subscribe: {
        native: (name) => subscriptions.native(name),
        // A view names the sidecar of its subscription; the name must be one that the surface declares.
        sidecarMessage: (id, name) => {
          if (!surface.sidecars.includes(name)) throw new Error(`view call runtime.sidecar.on: ${surface.pluginId} declares no sidecar ${name}`);
          return subscriptions.sidecarMessage(id, name);
        },
        sidecarFailure: (id) => subscriptions.sidecarFailure(id),
        textSize: () => subscriptions.textSize(),
        settings: () => subscriptions.settings(),
        data: (plugin, spec) => subscriptions.data(plugin, spec),
        logLevels: () => subscriptions.logLevels(),
        statusWatch: (name, watched) => {
          if (!registry.declared("status", name)) throw new Error(`view call runtime.status.watch ${name} is not a declared status`);
          return subscriptions.statusWatch(name, watched);
        },
        statusUnwatch: (name, watched) => subscriptions.statusUnwatch(name, watched),
        sessionWatch: (session) => subscriptions.sessionWatch(session),
        sessionUnwatch: (session) => subscriptions.sessionUnwatch(session),
      },
      command: {
        // The command is declared through the exposure of the surface, so the registry checks its declaration and owner.
        register: async (name) => {
          const generation = viewGeneration;
          const previous = registeredViewCommands.get(name);
          if (previous === generation) throw new Error(`command ${name} is already registered`);
          registeredViewCommands.set(name, generation);
          try {
            // The surface keeps its forwarding handler; each replacement restores its public registration.
            if (previous === undefined) {
              await context.exposure.command(name, (params, cause) => viewCommands.run(name, params, cause.cids, cause.caller));
            } else registry.registered({ surface: surface.surfaceId, kind: "command", name });
          } catch (error) {
            if (registeredViewCommands.get(name) === generation) {
              if (previous === undefined) registeredViewCommands.delete(name);
              else registeredViewCommands.set(name, previous);
            }
            throw error;
          }
        },
      },
      exposure: {
        // A status or element registration of the view: the registry validates the declaration and applies it, then the host
        // records it, so a reloaded main page receives it again (docs/spec/exposure.md#relay).
        // A status of a spec surface that the service registers is registered on that surface with served; the host records it
        // with the service, which has the view, and announces it with served, so a reloaded main page registers it on the spec
        // surface again (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
        registered: async ({ kind, name, surface: specSurface }) => {
          const served = specSurface === undefined ? {} : { served: specSurface };
          registry.registered({ surface: surface.surfaceId, kind, name, ...served });
          await scoped.native.call("exposureRegister", { kind, name, ...served });
          return null;
        },
        // A value of a watched status of the view goes to the watches of this surface, and a value of a service for a spec surface
        // of its plugin to the watches of that surface (docs/spec/exposure.md#relay).
        changed: ({ name, value, version, surface: specSurface }) => {
          // default: a surface that is no spec surface changes under its own id.
          registry.changed({ surface: specSurface ?? surface.surfaceId, name, value, version });
          return null;
        },
      },
    },
    // The composition of the view runs the page operations of its surface: the revision of the
    // document, the region lifetime of a place and the region record (docs/spec/native-surfaces.md#view-surfaces, regions).
    composition: {
      // default: a view without regions or overlays declares none of them.
      declaration: () => ({ kind: surface.composition.kind, regions: surface.composition.regions ?? [], overlays: surface.composition.overlays ?? [] }),
      place: (regions, overlays) => page.composition.place(0, regions, overlays),
      report: (text) => page.surfaces.report(text),
      document: page.document,
      image: page.image,
    },
  };
  const answering = scoped.native.on("view-call", (event) => {
    const currentSource = currentSourceGeneration();
    if (!Number.isSafeInteger(event?.generation) || event.generation < 1 || event.generation !== currentSource) {
      emitEvent("debug", "workbench.view.call.cancel", viewCallCancellationFields(surface.pluginId, surface.surfaceId, event));
      return;
    }
    refreshViewCommands(currentSource);
    if (event?.cancel === true) {
      // A cancel of an open program run ends the run in the host (docs/spec/native-surfaces.md#program-runs).
      programRuns.cancel(event.id).catch((error) => {
        dispatchEvent(new ErrorEvent("error", { message: `view call ${event.id} program cancel: ${error.message}` }));
      });
      // A cancel has no reply: the call that it ends replies cancelled.
      answerViewCall(event, { ...options, pending }).catch((error) => {
        dispatchEvent(new ErrorEvent("error", { message: `view call ${event.id} cancel: ${error.message}` }));
      });
      return;
    }
    if (closing.aborted) {
      emitEvent("debug", "workbench.view.call.cancel", viewCallCancellationFields(surface.pluginId, surface.surfaceId, event));
      return;
    }
    // The receipt, reply and cancellation records identify the view incarnation at the debug level (docs/spec/logging.md#policy).
    emitEvent("debug", "workbench.view.call", {
      plugin: surface.pluginId, surface: surface.surfaceId, generation: event.generation,
      id: event.id, command: String(event.command),
    });
    // A surface that declares surface.unload or a tab overlay that declares state reads its state from the store, which the page opens
    // during its start (projects.js).
    // Its call waits until the store has been tried, as the mount does, so a call during the start is not answered before the store.
    const receivedGeneration = documentGeneration;
    const receivedSourceGeneration = event.generation;
    const receivedPending = pending;
    const receivedOptions = { ...options, pending: receivedPending, runtime: { ...options.runtime,
      program: { run: (name, args) => programRuns.run(event.id, name, args) },
      dataFile: dataFiles,
      // The file watches of the view document of the call (docs/spec/native-surfaces.md#file-watches): the host watches for the source
      // generation of the call and posts each change to that document itself.
      files: {
        watch: (paths, recursive) => scoped.native.call("filesWatch", { generation: receivedSourceGeneration, paths, recursive }),
        unwatch: (watch) => scoped.native.call("filesUnwatch", { generation: receivedSourceGeneration, watch }),
      },
      sidecar: { send: (id, body, cids, name, grant) => {
        if (!surface.sidecars.includes(name)) throw new Error(`surface ${surface.surfaceId} cannot send to sidecar ${name}`);
        if (id !== surface.surfaceId) throw new Error(`surface ${surface.surfaceId} cannot send to sidecar surface ${id}`);
        // A grant names the folder setting that the request reads through (docs/spec/sidecars.md#folder-grant); none is a project request.
        return page.admitSidecarSend(() => sendViewSidecar({ source: surface.surfaceId, generation: receivedSourceGeneration,
          sidecar: name, surface: id, body, cids, ...(grant === undefined ? {} : { grant }) }));
      } },
    } };
    const runCall = () => {
      if (closing.aborted || receivedGeneration !== documentGeneration ||
          receivedSourceGeneration !== viewGeneration || receivedSourceGeneration !== currentSourceGeneration()) {
        return Promise.reject(new Error("cancelled"));
      }
      // The calls of the plugin UI protocol go to the host of the spec surfaces (docs/spec/plugin-ui.md#messages), which the router
      // reaches through specCall.
      const push = (name, data) => scoped.native.call("viewEvent", { generation: viewGeneration, event: name, data });
      const specCall = (command, params) => specHost().call(command, params, surface.pluginId, isServiceSurface(surface.surfaceId), push);
      return answerViewCall(event, { ...receivedOptions, specCall });
    };
    const answered = (readsStoredState(surface) ? tabStatesReady().then(runCall) : runCall()).then(
      // default: a handler that returns no value replies with null, which is the result of a call without a value.
      (result) => ({ id: event.id, result: result ?? null }),
      // default: a rejection that is not an Error replies with its text.
      (error) => ({ id: event.id, error: { code: -32000, message: String(error?.message ?? error) } }),
    ).then((reply) => {
      if (closing.aborted || receivedGeneration !== documentGeneration ||
          receivedSourceGeneration !== viewGeneration || receivedSourceGeneration !== currentSourceGeneration()) {
        emitEvent("debug", "workbench.view.call.cancel",
          viewCallCancellationFields(surface.pluginId, surface.surfaceId, event, receivedSourceGeneration));
        return null;
      }
      return scoped.native.call("viewReply", {
        ...reply, page: pageIdentity, generation: receivedSourceGeneration,
      }).then(() => {
        emitEvent("debug", "workbench.view.reply", {
          plugin: surface.pluginId, surface: surface.surfaceId, generation: receivedSourceGeneration,
          id: event.id, outcome: "error" in reply ? "error" : "result",
        });
      });
    }).catch((error) => {
      if (closing.aborted || receivedGeneration !== documentGeneration ||
          receivedSourceGeneration !== viewGeneration || receivedSourceGeneration !== currentSourceGeneration()) {
        emitEvent("debug", "workbench.view.call.cancel",
          viewCallCancellationFields(surface.pluginId, surface.surfaceId, event, receivedSourceGeneration));
        return;
      }
      // default: a refusal that is not an Error carries its value as the text.
      dispatchEvent(new ErrorEvent("error", { message: `view call ${event.id} reply: ${error?.message ?? error}` }));
    });
    runningViewCalls.add(answered);
    answered.then(() => runningViewCalls.delete(answered));
  });
  registrations.push(answering);
  const ending = scoped.native.on("view-process-ended", (event) => {
    if (event?.generation !== viewGeneration) return;
    // The spec surfaces that the ended service served stay drawn and become inert (docs/spec/plugin-ui.md#service-end).
    if (isServiceSurface(surface.surfaceId)) specHost().serviceEnded(surface.pluginId);
    forgetViewFocus(surface.surfaceId);
    registry.unregisterSurface(surface.surfaceId);
    documentRegions.released(surface.surfaceId);
    documentGeneration += 1;
    for (const controller of pending.values()) controller.abort();
    pending.clear();
    pending = new Map();
    if (viewCommands) {
      viewCommands.close();
      viewCommands = undefined;
    }
    viewGeneration = undefined;
    subscriptions.restart().catch((error) => {
      dispatchEvent(new ErrorEvent("error", { message: `view subscriptions restart: ${error.message}` }));
    });
  });
  registrations.push(ending);
  closing.addEventListener("abort", () => {
    forgetViewFocus(surface.surfaceId);
    for (const controller of pending.values()) controller.abort();
  }, { once: true });
  // The replies of the view to the commands of the page.
  const replies = scoped.native.on("view-reply", (event) => {
    const currentSource = currentSourceGeneration();
    if (!Number.isSafeInteger(event?.generation) || event.generation !== currentSource) return;
    refreshViewCommands(currentSource);
    try {
      viewCommands.receive(event);
    } catch (error) {
      // default: a failure that is not an Error carries its value as the text.
      dispatchEvent(new ErrorEvent("error", { message: `view command reply ${event?.id}: ${error?.message ?? error}` }));
    }
  });
  registrations.push(replies);
  // The answers end with the view: the listeners are removed, the open command runs end, and each page subscription is ended.
  let closed = false;
  return async () => {
    if (closed) return;
    closed = true;
    stopObservingSource();
    stopObservingSourceEnd();
    unmarkView();
    viewCommands?.close();
    await subscriptions.close();
  };
}

export function mountSurface(slot, surface, options = {}) {
  const surfaceId = surface?.surfaceId;
  let registration = null;
  if (typeof surfaceId === "string" && surfaceId) {
    const entry = mounted.get(surfaceId);
    const current = mounting.get(surfaceId);
    if (entry && !entry.disposed && entry.mountRegistration === current && current?.state !== "failed") registration = current;
    else if (current?.state === "reserved" && current.entry === null) registration = current;
    else {
      registration = createMountRegistration();
      mounting.set(surfaceId, registration);
    }
  }
  const pending = mountSurfaceNow(slot, surface, options, registration, () => registration?.announce({ ok: true }));
  if (registration) pending.then(() => {
    if (registration.state === "pending" && registration.entry && !registration.entry.disposed) registration.state = "mounted";
    if (registration.state === "reserved" && registration.attempt === null && mounting.get(surfaceId) === registration) {
      registration.state = "resolved";
      registration.announce({ ok: true });
      mounting.delete(surfaceId);
    }
  }, (error) => {
    if (registration.entry && registration.attempt !== null) recordMountFailure(registration.entry, "mount", error);
    registration.announce({ ok: false, error });
    if (registration.attempt === null && mounting.get(surfaceId) === registration) mounting.delete(surfaceId);
  });
  return pending;
}

/** A drawing that mounts a mounted surface again receives its current state and the states after it. */
function followSurfaceState(entry, onState) {
  entry.stateListener = onState;
  onState(entry.lastState);
}

async function mountSurfaceNow(slot, surface, { onState = () => {}, retainedTextSize } = {}, registration, registered) {
  // A view surface has no module: its page is loaded by the host into the view (docs/spec/plugins.md#view-surfaces).
  // A surface is a view: its page runs in its view, and the workbench mounts no module (docs/spec/plugins.md#surface-ownership).
  if (!slot) throw new TypeError("surface mount requires a slot");
  if (surface?.composition?.kind === "spec") return mountSpecSurface(slot, surface, onState, registered);
  if (surface?.composition?.kind !== "view") throw new TypeError(`surface ${surface?.surfaceId} requires a view composition`);
  if (retainedTextSize !== undefined && typeof retainedTextSize !== "function") {
    throw new TypeError(`surface ${surface.surfaceId} retained text size requires a resolver`);
  }
  // A tab that is restored while its unload still disposes it mounts a new surface after that dispose ends.
  const leaving = mounted.get(surface.surfaceId)?.disposing;
  if (leaving) await leaving;
  clearSlotPlaceholders(slot, surface.surfaceId);
  // Without a host there are no native regions, so a view is not mounted and a placeholder is drawn (docs/spec/plugins.md#runtime-module).
  if (!native) {
    // A tab overlay names its plugin itself, because a plugin whose only views are tab overlays registers no tab plugin.
    const placeholder = parts.surfacePlaceholder(surface.surfaceId, surface.overlay ? surface.overlay.pluginName : plugin(surface.pluginId).name);
    placeholders.get(surface.surfaceId)?.remove();
    slot.querySelector(":scope > .surface-placeholder")?.remove();
    slot.append(placeholder);
    placeholders.set(surface.surfaceId, placeholder);
    try {
      onState({ phase: "ready" });
    } catch (error) {
      placeholder.remove();
      if (placeholders.get(surface.surfaceId) === placeholder) placeholders.delete(surface.surfaceId);
      throw error;
    }
    registered();
    return null;
  }
  // A view tab whose stored origin is refused does not start its view; the refusal is already shown on the tab by the layout read
  // (docs/spec/projects.md#tab-origin), so mounting it is not an error.
  if (viewRefusal(surface.surfaceId) !== null) return null;
  const view = slot.ownerDocument.defaultView;
  let entry = mounted.get(surface.surfaceId);
  if (entry && entry.slot === slot) {
    if (entry.host.parentNode !== slot) slot.appendChild(entry.host);
    entry.host.removeAttribute("data-surface-suspended");
    followSurfaceState(entry, onState);
    registered();
    return entry.ready;
  }
  if (!entry) {
    // A mounted view keeps its last scale after leaving the plane. A cold retained view seeds that value from its owning card
    // once; the live plane scale takes over when the view enters it (docs/spec/text-size.md).
    const initialTextSize = surfaceTextSize(surface.surfaceId);
    let factor = initialTextSize;
    if (factor === null && retainedTextSize !== undefined) {
      const retained = retainedTextSize();
      if (!Number.isFinite(retained) || retained <= 0) {
        throw new TypeError(`surface ${surface.surfaceId} retained text size ${retained} is invalid`);
      }
      factor = retained;
    }
    for (const other of mounted.values()) {
      if (other.slot === slot && other.surfaceId !== surface.surfaceId) {
        other.host.dataset.surfaceSuspended = "true";
        other.host.remove();
      }
    }
    const host = parts.surfaceModuleHostElement(document, { surface: surface.surfaceId });
    slot.append(host);
    const shadow = host.attachShadow({ mode: "open" });
    const scoped = surfaceContextRuntime(surface, surface.declarations);
    let resolveComposition;
    const compositionReady = {
      promise: new Promise((resolve) => { resolveComposition = resolve; }),
      resolve: resolveComposition,
    };
    if (!native) compositionReady.resolve();
    // released becomes true when a place left the surface out; the host then owns the end of its regions.
    const lifetime = { released: false, suspended: false, held: [] };
    const page = pageRuntime(surface, scoped, compositionReady, lifetime);
    let viewport = slot;
    const eventListeners = new Map();
    const emit = (type, detail) => {
      // default: an event kind that nothing listens to has no receiver to notify.
      for (const listener of eventListeners.get(type) ?? []) listener(detail);
    };
    const on = (type, listener) => {
      if (!eventListeners.has(type)) eventListeners.set(type, new Set());
      eventListeners.get(type).add(listener);
      return () => eventListeners.get(type)?.delete(listener);
    };
    // Diagnostic module. It is filled before the module is loaded.
    let diagnostics = null;
    const closing = new AbortController();
    const context = createSurfaceContext({
      root: shadow, closing: closing.signal, surfaceId: surface.surfaceId, pluginId: surface.pluginId,
      declarations: surface.declarations, diagnostics: () => diagnostics, contributions: surface.contributions,
      tab: { title: (text) => {
        reportTitle(surface.surfaceId, text);
        if (surface.unload) tabStates().cacheLabel(surface.surfaceId, surface.pluginId, text);
      },
        footer: (text) => reportFooter(surface.surfaceId, text),
        directory: (path) => reportDirectory(surface.surfaceId, path),
        notify: (fields) => reportNotice(surface.surfaceId, fields, surface.pluginId),
        progress: (id, progress) => reportProgress(id, progress),
        done: (id, kind, title) => reportDone(id, kind, title),
        modified: (value) => reportModified(surface.surfaceId, value), error: (text) => reportError(surface.surfaceId, text),
        keep: (reason, on) => reportKeep(surface.surfaceId, reason, on),
        ...(surface.unload ? { state: tabState(surface, () => entry.disposed) } : {}),
        params: surface.params },
      page: { notify: (fields) => reportPageNotice(fields, surface.pluginId), progress: reportProgress, done: reportDone },
      origin: surfaceOrigin(surface),
      // Canonical root of the project that the surface window shows (docs/spec/plugins.md#tab-reports). A project home window has none.
      project: active() ? { root: active().root } : null,
      icon,
      runtime: { sidecar: page.sidecar, native: pluginNativeGate(scoped.native), exposure: scoped.exposure, emit, on,
        clipboard: scoped.clipboard,
        links: scoped.links,
        theme: scoped.theme,
        // Actual text scale of this surface (docs/spec/text-size.md). It is read again at each notification and only a changed value is delivered.
        textSize: { read: () => {
          factor = surfaceTextSize(surface.surfaceId) ?? factor; // default: without a surface override, keep the current layout scale.
          if (factor === null) throw new Error(`surface ${surface.surfaceId} is not in the layout`);
          return factor;
        }, on: (listener) => {
          let last = surfaceTextSize(surface.surfaceId) ?? factor; // default: without a surface override, start from the current layout scale.
          return onTextSize(() => {
            const next = surfaceTextSize(surface.surfaceId);
            if (next === null || next === last) return;
            last = next;
            factor = next;
            listener(next);
          });
        } },
        settings: { read: () => pluginSettings(surface.pluginId), on: (listener) => onPluginSettingsChange(surface.pluginId, listener) },
        // A command that core declares, run for this surface (docs/spec/native-surfaces.md#view-surfaces). A command of a
        // plugin is refused: a plugin connects its own commands through its exposure.
        command: (name, params) => (typeof name === "string" && name.startsWith("core.")
          ? scoped.call(name, params)
          : Promise.reject(new Error(`runtime.command: ${name} is not a command of core`))),
        // The event log and the performance trace of the page, with their gates (docs/spec/plugins.md#tracing, #logging).
        ...pluginRecords,
      },
    });
    const reportState = (value) => {
      entry.lastState = value;
      entry.stateListener(value);
    };
    const state = context.status.subscribe(reportState);
    // A status change of a mounted view changes its entry in core.surfaces.
    context.status.subscribe(mountedChanged);
    let resolveCompositionDisposed;
    const compositionDisposed = new Promise((resolve) => { resolveCompositionDisposed = resolve; });
    entry = { slot, host, shadow, context, closing, lifetime, state, stateListener: onState, lastState: null, exposure: null, composition: compositionReady.promise,
      compositionDisposed, resolveCompositionDisposed,
      mounted: null, ready: null, authorized: false, disposed: false, compositionDeclared: false, compositionDeclaring: null,
      surfaceId: surface.surfaceId, pluginId: surface.pluginId, descriptor: surface, mountRegistration: registration,
      setViewport: (next) => { viewport = next; } };
    if (registration) {
      registration.attempt = ++nextMountAttempt;
      registration.entry = entry;
      registration.state = "pending";
    }
    mounted.set(surface.surfaceId, entry);
    mountedChanged();
    try {
      reportState(context.status.read());
      const registrations = [];
      const closeView = answerViewCalls(surface, scoped, page, context, closing.signal, registrations);
      // A view that stopped its restarts shows its reason as the error of the surface (docs/spec/native-surfaces.md#view-surfaces).
      const stopping = scoped.native.on("view-stopped", (event) => reportState(viewStopState(event)));
      registrations.push(stopping);
      // The responsiveness of the view is the state of its surface in core.plugin.views, and the surface keeps no state after its dispose.
      const responding = scoped.native.on("view-responsiveness", (event) => {
        if (!Number.isSafeInteger(event?.generation) || event.generation !== sourceOrigin(surface.pluginId, surface.surfaceId)) {
          emitEvent("debug", "workbench.view.event.cancel", {
            plugin: surface.pluginId, surface: surface.surfaceId, event: "view-responsiveness",
          });
          return;
        }
        viewResponsiveness(surface.pluginId, surface.surfaceId, event.responsive);
      });
      registrations.push(responding);
      // A presentation wait that ended without the presentation of the view counts losses.abandoned of the plugin.
      const abandoning = scoped.native.on("view-presentation-abandoned", () => presentationAbandoned(surface.pluginId));
      registrations.push(abandoning);
      const listenerCollection = collectNativeListeners(registrations);
      const listenerSetup = listenerCollection.settled.then(async () => {
        let closed = false;
        return async () => {
          if (closed) return;
          closed = true;
          listenerCollection.remove();
          await closeView();
        };
      }, async (error) => {
        const cleanup = closeView().catch((cleanupError) => {
          dispatchEvent(new ErrorEvent("error", { message: `view listener cleanup after registration failure: ${cleanupError?.message ?? cleanupError}` })); // default: thrown non-Error values are retained as failure text.
        });
        if (entry.disposed) {
          await cleanup;
          dispatchEvent(new ErrorEvent("error", { message: `view listener registration after dispose: ${error?.message ?? error}` })); // default: thrown non-Error values are retained as failure text.
        } else if (entry.compositionDeclared) {
          recordMountFailure(entry, "listener-registration", error);
          const releasing = releaseFailedMount(entry, { present: true, value: error }, cleanup);
          context.status.report("error", error);
          for (const listener of mountListeners) listener(surface.surfaceId, error);
          await releasing.catch((releaseError) => {
            dispatchEvent(new ErrorEvent("error", { message: `surface ${surface.surfaceId} release after listener registration failure: ${releaseError?.message ?? releaseError}` })); // default: thrown non-Error values are retained as failure text.
          });
        } else await cleanup;
        return null;
      });
      const listenerFailure = listenerCollection.settled.then(
        () => new Promise(() => {}),
        (error) => Promise.reject(error),
      );
      // The host closed the document and image regions of the surface with the ended view, so the region record forgets them
      // until the restarted view attaches them again (docs/spec/native-surfaces.md#view-surfaces).
      closing.signal.addEventListener("abort", () => {
        listenerCollection.remove();
        closeView().catch((error) => {
          dispatchEvent(new ErrorEvent("error", { message: `view listener cleanup: ${error?.message ?? error}` })); // default: thrown non-Error values are retained as failure text.
        });
        listenerSetup.then((cleanup) => cleanup?.().catch((error) => { // default: registration failure already ran cleanup and resolves this setup with null.
          dispatchEvent(new ErrorEvent("error", { message: `view listener cleanup: ${error?.message ?? error}` })); // default: thrown non-Error values are retained as failure text.
        }), () => {});
        forgetView(surface.surfaceId);
      }, { once: true });
      // A dispose before the authorization ends the wait, because the dispose drops the authorization gate of the surface.
      const mountReadiness = (native ? Promise.race([authorizationFor(surface.surfaceId), entry.compositionDisposed]) : Promise.resolve())
        .then(async () => {
          // begin() may draw a project preview before initialise publishes its root to the native host.
          // Keep that preview from starting a native view until the owning project context is committed.
          await waitForInitialProjectContext();
          // Does not start the registration of a surface that was removed while waiting for approval.
          if (entry.disposed) return null;
          entry.authorized = true;
          // The native view registers its own core document entries after its page starts.
          diagnostics = await pluginDiagnostics(surface.pluginId);
          // The tab state of a declaring surface is read after it opens, which the page does after the first plane.
          if (readsStoredState(surface)) await tabStatesReady();
          if (entry.disposed) return null;
          // The host creates the native view when it receives the composition. Wait until the page has installed the listeners
          // that answer the first view-call and receive its reply; otherwise the new view can call an event with no subscriber.
          const listenersReady = await Promise.race([
            listenerSetup.then((cleanup) => typeof cleanup === "function"),
            entry.compositionDisposed.then(() => false),
          ]);
          if (!listenersReady || entry.disposed) return null;
          // A place that left the surface out removes its declaration in the host, so the view declares after every such place
          // ends; a place that starts while the hold lasts leaves it out again and adds its own hold.
          while (declarationHolds.has(surface.surfaceId)) await declarationHolds.get(surface.surfaceId);
          if (entry.disposed) return null;
          // The view declares its composition, which resolves the composition wait of the surface. The surface is ready from that
          // declaration, as a module surface is ready after its module mounts: a view has no module whose mount releases it.
          // The declaration in flight is marked in the same step that sends it, so a place that starts during it waits for its
          // answer and sends the view instead of leaving it out (compositionState).
          entry.compositionDeclaring = page.composition.declare(surface.composition);
          try {
            await entry.compositionDeclaring;
            traceComposition(entry, "declare", "outcome", "accepted");
          } catch (error) {
            traceComposition(entry, "declare", "outcome", "rejected");
            throw error;
          } finally {
            entry.compositionDeclaring = null;
          }
          entry.compositionDeclared = true;
          context.status.report("ready");
          releaseSurfaceReady(context);
          for (const listener of mountListeners) listener(surface.surfaceId, null);
          return null;
        });
      entry.mounted = Promise.race([mountReadiness, listenerFailure]);
      entry.ready = entry.mounted.catch(async (error) => {
          if (entry.disposed) return null;
          recordMountFailure(entry, "mount", error);
          const releasing = releaseFailedMount(entry, { present: true, value: error });
          context.status.report("error", error);
          for (const listener of mountListeners) listener(surface.surfaceId, error);
          await releasing.catch((releaseError) => {
            dispatchEvent(new ErrorEvent("error", { message: `surface ${surface.surfaceId} release after a failed mount: ${releaseError.message}` }));
          });
          throw error;
        });
      registered();
    } catch (error) {
      recordMountFailure(entry, "mount", error);
      await releaseFailedMount(entry, { present: true, value: error }).catch((releaseError) => {
        dispatchEvent(new ErrorEvent("error", { message: `surface ${surface.surfaceId} release after a failed mount: ${releaseError.message}` }));
      });
      throw error;
    }
  } else {
    for (const other of mounted.values()) {
      if (other.slot === slot && other.surfaceId !== surface.surfaceId) {
        other.host.dataset.surfaceSuspended = "true";
        other.host.remove();
      }
    }
    entry.slot = slot;
    entry.setViewport(slot);
    if (entry.host.parentNode !== slot) slot.appendChild(entry.host);
    entry.host.removeAttribute("data-surface-suspended");
    followSurfaceState(entry, onState);
    registered();
  }
  return entry.ready;
}

/**
 * Waits until a native surface declares its composition; a dom surface has declared it when it mounts. A module that
 * fails to mount declares nothing, so the wait also ends with that mount error.
 */
export async function waitSurfaceCompositionDeclared(surfaceId) {
  let entry = mounted.get(surfaceId);
  if (entry && !entry.disposed && entry.ready) {
    if (entry.mountRegistration?.state === "failed") throw mountFailureError(surfaceId, entry.mountRegistration);
    await waitForCompositionEntry(entry);
    return;
  }
  const pending = mounting.get(surfaceId);
  if (pending?.registered) {
    const outcome = await pending.registered;
    if (!outcome.ok) throw outcome.error;
  }
  if (placeholders.has(surfaceId)) return;
  entry = mounted.get(surfaceId);
  if (!entry || entry.disposed) {
    const failed = mounting.get(surfaceId);
    if (failed?.state === "failed") throw mountFailureError(surfaceId, failed);
    throw new Error(`surface ${surfaceId} is not mounted`);
  }
  if (entry.mountRegistration?.state === "failed") throw mountFailureError(surfaceId, entry.mountRegistration);
  await waitForCompositionEntry(entry);
}

/**
 * Waits until the composition of a surface that a drawn layout names is answered for a core command (docs/spec/exposure.md#registration):
 * a view that has declared is answered, and so is a view that has not declared, whose place the drawn layout leaves empty
 * (docs/spec/native-surfaces.md#view-surfaces); a declaration in flight waits for the host answer, whose refusal is the error. A
 * surface of another composition declares in its module mount, so it waits for that declaration. A failed mount throws its failure, and
 * a surface that is not mounted throws.
 */
export async function waitSurfaceCompositionAnswered(surfaceId) {
  let entry = mounted.get(surfaceId);
  if (!entry || entry.disposed || !entry.ready) {
    const pending = mounting.get(surfaceId);
    if (pending?.registered) {
      const outcome = await pending.registered;
      if (!outcome.ok) throw outcome.error;
    }
    if (placeholders.has(surfaceId)) return;
    entry = mounted.get(surfaceId);
    if (!entry || entry.disposed) {
      const failed = mounting.get(surfaceId);
      if (failed?.state === "failed") throw mountFailureError(surfaceId, failed);
      throw new Error(`surface ${surfaceId} is not mounted`);
    }
  }
  if (entry.mountRegistration?.state === "failed") throw mountFailureError(surfaceId, entry.mountRegistration);
  if (entry.descriptor?.composition?.kind !== "view") {
    await waitForCompositionEntry(entry);
    return;
  }
  if (entry.compositionDeclaring) await entry.compositionDeclaring;
}

async function waitForCompositionEntry(entry) {
  const result = await Promise.race([
    entry.composition,
    entry.ready.then(() => entry.composition),
    entry.compositionDisposed,
  ]);
  if (result?.disposed) {
    if (result.failure?.present) throw result.failure.value;
    throw new Error(`surface ${entry.surfaceId} was disposed before declaring composition`);
  }
}

export function suspendSurface(surfaceId) {
  const entry = mounted.get(surfaceId);
  if (entry) entry.host.dataset.surfaceSuspended = "true";
}

/**
 * Releases what a failed mount registered: the view mark and the exposure of the page end with the mount, and the entry leaves the
 * mounted surfaces, so the next mount of the surface starts a new mount instead of returning this failed one. The approval of the
 * surface stays, because the host still holds the surface, and the tab reports and the error stay for the display.
 */
function releaseFailedMount(entry, failure, beforeRelease = Promise.resolve()) {
  if (entry.disposing) return entry.disposing;
  entry.disposed = true;
  mountedChanged();
  traceComposition(entry, "dispose", "reason", "mount-failure");
  if (!entry.compositionDeclared) entry.resolveCompositionDisposed({ disposed: true, failure });
  const disposing = Promise.resolve().then(async () => {
    await beforeRelease;
    if (entry.exposure) entry.exposure.dispose();
    await entry.context.exposure.dispose();
    entry.state();
    entry.host.remove();
    if (mounted.get(entry.surfaceId) === entry) mounted.delete(entry.surfaceId);
  });
  entry.disposing = disposing;
  entry.closing.abort();
  return disposing;
}

/**
 * Releases the surface of a tab. The close (no mode) forgets the tab reports; the mode "unload" keeps them and clears only
 * the error, because the tab stays in the layout (docs/spec/plugins.md#memory-saver). released states that a place already
 * left the surface out, so the host closed its regions and the release drops only the page-side handles.
 */
export async function disposeSurface(surfaceId, { mode, released = false } = {}) {
  if (mode !== undefined && mode !== "unload") throw new TypeError(`unknown dispose mode: ${String(mode)}`);
  placeholders.get(surfaceId)?.remove();
  placeholders.delete(surfaceId);
  const entry = mounted.get(surfaceId);
  if (!entry) {
    if (mounting.get(surfaceId)?.state === "failed") mounting.delete(surfaceId);
    return;
  }
  if (released) entry.lifetime.released = true;
  if (entry.disposing) return entry.disposing;
  entry.disposed = true;
  mountedChanged();
  traceComposition(entry, "dispose", "reason", mode === "unload" ? "unload" : released ? "released" : "close");
  if (!entry.compositionDeclared) entry.resolveCompositionDisposed({ disposed: true, failure: null });
  if (mounting.get(surfaceId) === entry.mountRegistration) mounting.delete(surfaceId);
  // The host closes the document regions of a released surface, so a session write that starts during the disposal does
  // not ask them for their state.
  documentRegions.released(surfaceId);
  // A spec surface leaves the spec host in the turn of its dispose, so its service hears ui.unmounted before the ui.mounted of a mount
  // that follows, and the end of this dispose cannot remove the tree of that mount (docs/spec/plugin-ui.md#messages).
  const spec = entry.descriptor?.composition?.kind === "spec";
  if (spec) entry.state();
  entry.disposing = Promise.resolve().then(async () => {
    // It does not wait for approval here. A removed tab must not keep a layout commit alive only because
    // the view was never permitted to mount.
    if (entry.exposure) entry.exposure.dispose();
    await entry.context.exposure.dispose();
    if (!spec) entry.state();
    entry.host.removeAttribute("data-surface-suspended");
    entry.host.remove();
    if (mode === "unload") unloadTab(surfaceId);
    else forgetTab(surfaceId);
    authorization.delete(surfaceId);
    if (mounted.get(surfaceId) === entry) mounted.delete(surfaceId);
  });
  entry.closing.abort();
  return entry.disposing;
}

// default: a surface that is not mounted is null.
export const mountedSurface = (surfaceId) => mounted.get(surfaceId) ?? null;

/**
 * The kind of a mounted surface from its descriptor, as core.surfaces reports it, with a modal as the dialog surface that it is, or null
 * for a surface that is not mounted. The window holds the surface, so its id does not decide its kind (docs/spec/exposure.md#surface-ids).
 */
export function mountedSurfaceKind(surfaceId) {
  const entry = mounted.get(surfaceId);
  if (entry === undefined) return null;
  const { kind } = surfaceKindOf(entry.descriptor);
  return kind === "modal" ? "dialog" : kind;
}

/**
 * The composition declaration of a view surface for a place (docs/spec/native-surfaces.md#view-surfaces): {state: "declared"} once
 * the host accepted it, {state: "declaring", answered} while it is in flight, where answered ends with the host answer, and
 * {state: "pending"} before it is sent or after it was refused. A place sends a declared view, waits for the answer of a declaring
 * one, and leaves a pending one out.
 */
export function compositionState(surfaceId) {
  const entry = mounted.get(surfaceId);
  if (entry && !entry.disposed && entry.compositionDeclared) return { state: "declared" };
  if (entry && !entry.disposed && entry.compositionDeclaring) {
    return { state: "declaring", answered: entry.compositionDeclaring.then(() => undefined, () => undefined) };
  }
  return { state: "pending" }; // default: an absent, disposed or undeclared view has no declaration in the host.
}

/**
 * Holds the composition declaration of each surface until place has its reply. A place that leaves a surface out of the host request
 * removes that surface in the host with its declaration (docs/spec/native-surfaces.md#view-surfaces), so a declaration sent while that
 * place is in flight can be removed by it. A refused place removes nothing, so its end also releases the hold.
 */
export function holdCompositionDeclarations(surfaceIds, place) {
  const ended = place.then(() => undefined, () => undefined);
  for (const surfaceId of surfaceIds) {
    const held = Promise.all([declarationHolds.get(surfaceId), ended]).then(() => {
      if (declarationHolds.get(surfaceId) === held) declarationHolds.delete(surfaceId);
    });
    declarationHolds.set(surfaceId, held);
  }
}

/**
 * Whether a drawing or a place left the surface out (docs/spec/plugins.md#sections): a place has left it out of the host, or it is a
 * section surface whose section no drawn sidebar holds. Such a surface exists until its release, and the main page neither chooses it
 * for a forward nor pushes events to its view, because the host has closed or will close its view.
 */
export function surfaceLeftOut(surfaceId) {
  const lifetime = mounted.get(surfaceId)?.lifetime;
  if (lifetime?.suspended || lifetime?.released) return true;
  return mountedSurfaceKind(surfaceId) === "section" && !shownSectionSurfaces().includes(surfaceId);
}

/** Disposes the modules of the tabs that the current workspace no longer declares. */
export async function disposeSurfacesExcept(surfaceIds, { released = false } = {}) {
  for (const [id, placeholder] of placeholders) {
    if (surfaceIds.has(id)) continue;
    placeholder.remove();
    placeholders.delete(id);
  }
  for (const [id, registration] of mounting) {
    if (!surfaceIds.has(id) && registration.state === "failed") mounting.delete(id);
  }
  const stale = [...mounted.keys()].filter((id) => !surfaceIds.has(id));
  await Promise.all(stale.map((id) => disposeSurface(id, { released })));
}

/**
 * Runs a place, and only after it succeeds releases the surfaces it left out: the ids of unload in the unload mode and
 * every other surface outside retain. The place closed their regions in the host (docs/spec/native-surfaces.md#region-lifetime),
 * so the release drops only the page-side handles. A failed place releases nothing, so its surfaces stay mounted.
 * Resolves the reply of the place.
 */
export function placeSurfaces(place, options) {
  const result = placementTail.then(() => applySurfacePlacement(place, options));
  // The caller reports a rejected placement; the lifecycle lane remains available to the next request.
  placementTail = result.then(() => undefined, () => undefined);
  return result;
}

async function applySurfacePlacement(place, { retain, unload = [] }) {
  // The place leaves the regions of the surfaces it leaves out to the host, which closes them before the reply.
  const left = new Set(unload);
  for (const id of mounted.keys()) if (!retain.has(id)) left.add(id);
  const leftIds = [...left].filter((id) => mounted.has(id));
  const leftOut = leftIds.map((id) => mounted.get(id));
  for (const entry of leftOut) entry.lifetime.suspended = true;
  const settleRegions = leftIds.map((id) => documentRegions.leave(id));
  let answer;
  try {
    answer = await place();
  } catch (error) {
    // A failed place keeps the surfaces mounted and resumes their held requests.
    for (const settle of settleRegions) settle(false);
    for (const entry of leftOut) {
      entry.lifetime.suspended = false;
      for (const held of entry.lifetime.held.splice(0)) held.run().then(held.resolve, held.reject);
    }
    throw error;
  }
  for (const settle of settleRegions) settle(true);
  for (const entry of leftOut) {
    entry.lifetime.released = true;
    for (const held of entry.lifetime.held.splice(0)) held.resolve(null);
  }
  await Promise.all(unload.map((id) => disposeSurface(id, { mode: "unload", released: true })));
  await disposeSurfacesExcept(retain, { released: true });
  return answer;
}
