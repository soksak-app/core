// The call route of a view (docs/spec/native-surfaces.md#view-surfaces). The host forwards each call request and each cancel of a view as
// the view-call event of the main page; answerViewCall answers it with the handlers that a DOM surface context uses.
import { causeCids } from "./calls.js";
import { runCommandCall } from "./command-route.js";
import { shellQuotePath } from "./clipboard.js";
import { surfaceDocumentEntry } from "./surface-document.js";
import { checkNotice, checkNoticeDone, checkNoticeProgress } from "./tab-notice.js";

/** A binary id of the binary store of a view: 32 lowercase hexadecimal characters (docs/spec/plugin-processes.md#binary-path). */
const BINARY_ID = /^[0-9a-f]{32}$/;

/**
 * Answers one event of a view and resolves with its result. A call request {id, command, params} resolves with the result of its
 * handler and rejects with the reason of a refusal; it runs nothing that the request does not name. A cancel {id, cancel: true}
 * ends the pending call with that id, which then rejects with cancelled, and resolves with undefined: a cancel has no reply of its own.
 *
 *     event     {id, command, params} of a call request, or {id, cancel: true} of a cancel
 *     options   plugin: the plugin id of the view
 *               surface: the surface id of the view, which names the place of the error lines of the view
 *               pending: Map of the pending calls of the view, from id to AbortController; the caller keeps one Map for each view
 *               runCore(name, params): runs a core command, as runtime.command does
 *               runOwned(name, params, owner, cids, surface, caller): runs a command that the plugin registered, as the exposure owner
 *                 check does; surface names the surface that runs it, or undefined to choose it, and caller is the surface of the view
 *               shortcuts: the rows of the shortcut table of the workbench
 *               startProject(): the project {id, root} of the start values of the view, or null when they carry none
 *               emitEvent(level, event, fields): the event writer of the page, which stores the shortcut records of the view
 *               contributions(point): the connected items of the point, as contributions of the surface context returns them
 *               page: the page notice handlers notify(fields) which returns the notice id, progress(id, progress) and done(id, kind, title)
 *               tab: the tab handlers of the surface context, as context.tab has: the reports title(text), footer(text),
 *                 directory(path), notify(fields) which returns the notice id, progress(id, progress), done(id, kind, title), modified(value), error(text), keep(reason, on), focus(value), and state with
 *                 {read, write} only when the plugin declares surface.unload. focus(value) receives the value of the view call
 *                 tab.focus, {name, index} or null, and records it for the surface; the caller validates it and its errors reject the call.
 *               overlay: the handlers of a tab overlay, {state: {read, write}} only when the overlay declares state
 *                 (docs/spec/plugins.md#overlay-state), and absent or {} otherwise
 *               runtime: the handlers of the runtime entries of the DOM surface context
 *                 native.call(name, payload): the host call of the surface, as runtime.native.call
 *                 sidecar.send(id, body, cids, name): the send to the declared sidecar name, as runtime.sidecar(name).send
 *                 clipboard: the clipboard of the view, {read(type), writeText(text), readPNG(), persistPNG(binary)}; read takes
 *                   text or fileURLs as the clipboard bridge of the surface context does. A PNG travels through the binary store of
 *                   the view (docs/spec/plugin-processes.md#binary-path): readPNG puts the PNG of the clipboard into the store and
 *                   returns the host reply {present: true, type: "png", binary} or {present: false, type: "png"}, and persistPNG takes
 *                   the binary id of a PNG in the store and returns the host reply {path}
 *                 links.open(url): opens a link, as runtime.links.open
 *                 program.run(name, args): runs the program that the plugin declares as name, and resolves with the host reply
 *                   {code, stdout, stderr, truncated} (docs/spec/native-surfaces.md#program-runs); args is an array of texts
 *                 files.watch(paths, recursive): watches the absolute paths for the view document of the call and resolves with the host
 *                   reply {watch} after the system holds every path, and files.unwatch(watch) releases one reference of the watch
 *                   (docs/spec/native-surfaces.md#file-watches)
 *                 report(line): writes the error line `<where>: <text>` to the application log, the record path of the error
 *                   display of the page
 *                 textSize: {read(), on(listener)} of the surface, as runtime.textSize of the surface context has
 *                 settings: {read(), on(listener)} of the plugin, as runtime.settings of the surface context has
 *                 subscribe.native(name), subscribe.sidecarMessage(id, sidecar), subscribe.sidecarFailure(id), subscribe.textSize(),
 *                   subscribe.settings(), subscribe.logLevels(): register the page subscriptions of the view (view-events.js of this package); each resolves when it is
 *                   registered
 *                 holdsSurface(plugin, surface): whether the surface is a surface of the plugin in the window
 *                 dependsOn(plugin, owner): whether the plugin lists the owner, a plugin, in its dependencies, which lets a view of the
 *                   plugin follow the statuses and run the commands that the owner declares (docs/spec/plugins.md#pluginjson)
 *                 chosen(plugin, owner): whether a category setting of the plugin names the owner, a plugin, as its value, which lets
 *                   a view of the plugin follow the statuses and run the commands that the owner declares, as of a dependency
 *                   (docs/spec/plugins.md#plugin-categories); it gives no project data of the owner
 *                 declared(kind, name): whether the exposure of the window declares the entry, which a command of a dependency needs
 *                 menu: {declared(), frame()} of the surface: whether its plugin declares surface.menu for it, and its applied frame
 *                   {x, y} in the window or null
 *                 data.of(project, plugin): the project data of the plugin for the project, which the data calls read and write
 *                 subscribe.statusWatch(name, surface), subscribe.statusUnwatch(name, surface): follow the value of a status of the view on
 *                   the surface, or on the workbench when surface is undefined, and end it (view-events.js of this package); the names are checked by
 *                   statusNameOf, the surface by holdsSurface, and the declaration is checked by the page subscription
 *                 subscribe.sessionWatch(session), subscribe.sessionUnwatch(session): follow the screen of an owned session of the
 *                   surface and end it (view-events.js of this package); the page refuses a session that it does not hold or that another
 *                   surface owns
 *                 command.register(name): declares the command of the view on the page through the exposure registry, so a command of
 *                   another plugin or an undeclared name is refused (view-commands.js of this package)
 *                 exposure.registered({kind, name}): applies the status or element registration of the view through the exposure registry
 *                   and relays it to the host
 *               composition: the page operations of the surface view
 *                 declaration(): the declared {kind, regions, overlays} of the surface
 *                 place(regions, overlays): places one complete snapshot with the composition revision of the document
 *                 report(text): reports a failure of the composition through the report host call of the surface
 *                 document: {attach, load, zoom, go, capture, post, subscribe, unsubscribe, detach} of the surface; attach goes through the
 *                   region record of the memory saver
 *                 image: {attach, focus, caret, text, detach} of the surface
 */
export async function answerViewCall(event, options) {
  if (event === null || typeof event !== "object") throw new TypeError("view call event is not an object");
  const { id, cancel, command, params, cids } = event;
  if (!Number.isInteger(id)) throw new TypeError("view call event has no integer id");
  // The identifiers of the cause of the call; a list that a line cannot hold is refused before any command runs.
  const carried = causeCids(cids);
  const { pending } = options;
  if (cancel === true) {
    // default: a cancel of a call that has no pending call ends nothing, because that call has already replied.
    pending.get(id)?.abort();
    return undefined;
  }
  if (typeof command !== "string" || command === "") throw new Error(`view call ${id} has an empty command`);
  if (pending.has(id)) throw new Error(`view call ${id} is already pending`);
  const controller = new AbortController();
  pending.set(id, controller);
  try {
    // A command of the plugin and a core command receive the identifiers of the call: the exposure registry takes them as the cids of
    // its run, and a core command passes them on the host calls that it makes (docs/spec/native-surfaces.md#view-surfaces).
    const withCause = {
      ...options,
      runOwned: (name, value, owner, surface) => options.runOwned(name, value, owner, carried, surface, options.surface),
      runCore: (name, value) => options.runCore(name, value, carried),
      signal: controller.signal,
    };
    return await untilCancelled(run(command, params, withCause), controller.signal);
  } finally {
    pending.delete(id);
  }
}

/** Whether value names a watch of the file watches of a view: a positive integer (docs/spec/native-surfaces.md#file-watches). */
function isWatch(value) {
  return Number.isSafeInteger(value) && value > 0;
}

/**
 * Settles as promise does, unless signal aborts first. An abort rejects with cancelled. The work of promise continues, and its
 * result is discarded, because the call that it answers has already replied.
 */
function untilCancelled(promise, signal) {
  if (signal.aborted) return Promise.reject(new Error("cancelled"));
  return new Promise((resolve, reject) => {
    const onAbort = () => reject(new Error("cancelled"));
    signal.addEventListener("abort", onAbort, { once: true });
    promise.then(resolve, reject).finally(() => signal.removeEventListener("abort", onAbort));
  });
}


// The place of an error line has no control character and no ": ", because the record splits the line at its first ": ".
const ERROR_PLACE = /^(?!.*: )[^\u0000-\u001f\u007f]+$/;

// The core root of a view, from which it imports the module of a contribution item (docs/spec/plugin-processes.md, rule 4).
const CORE_ROOT = "soksak://core";

/**
 * The rows of the shortcut table that hold while a view has keyboard focus (docs/spec/native-surfaces.md#view-surfaces): a row of
 * any focus and a row whose owner is the view. A workbench row of another context holds only while the page has the focus.
 */
function viewShortcuts(shortcuts) {
  return shortcuts.filter((row) => row.owner === "workbench" || row.owner === "view")
    .map(({ key, owner, command }) => ({ key, owner, command }));
}


// The host calls of the composition and the regions. A view operates its regions only through the composition calls, because a
// host call from the view would skip the revision of the document, the region lifetime and the region record
// (docs/spec/native-surfaces.md#view-surfaces, regions).
export const REGION_HOST_CALLS = new Set([
  // generated:begin hostCalls region
  "imageAttach",
  "compositionDeclare",
  "compositionPlace",
  "imageFocus",
  "imageCaret",
  "imageText",
  "imageDetach",
  "documentAttach",
  "documentLoad",
  "documentZoom",
  "documentGo",
  "documentQuery",
  "documentBoxes",
  "documentInteractionState",
  "documentPost",
  "documentCapture",
  "documentDetach",
  "documentSubscribe",
  "documentUnsubscribe",
  // generated:end hostCalls region
]);

// The host calls of the view bridge (docs/spec/native-surfaces.md#view-surfaces, view channel). The page sends them itself, so a
// plugin never reaches them.
export const VIEW_BRIDGE_CALLS = new Set([
  // generated:begin hostCalls bridge
  "viewRequest",
  "viewEvent",
  "viewSidecarRoute",
  "viewSidecarSend",
  "viewReply",
  // generated:end hostCalls bridge
]);

// The host commands that plugin code may send through its native handle (docs/spec/native-surfaces.md#view-surfaces). A plugin
// reaches a host command only through this allowlist: a command that is not listed is refused, so a command added to the host
// stays closed to plugins until it is listed here.
export const PLUGIN_HOST_CALLS = new Set([
  // generated:begin hostCalls plugin
  "exposureReply",
  // generated:end hostCalls plugin
]);

// The native events of the region record that a view subscribes to (docs/spec/native-surfaces.md#view-surfaces, regions). The other
// events are internal to the view bridge.
export const REGION_EVENTS = new Set(["document-stream", "document-state", "document-message", "image-event"]);

// The native events that plugin code may subscribe to through its native handle (docs/spec/native-surfaces.md#view-surfaces, docs/spec/exposure.md#relay).
// The four region events, document-capture, the event that settles a region capture of the calling surface, exposure-request, the
// declared route of view exposure: the forwarded exposure request reaches the view through this subscription, and group-choice, the
// choice that the person pressed in the header of a group that the tab of the view owns (docs/spec/groups.md#owned-groups). Every other
// event name is refused.
export const PLUGIN_NATIVE_EVENTS = new Set([...REGION_EVENTS, "document-capture", "exposure-request", "group-choice"]);

/**
 * The plugin-facing native handle of a surface: the host calls and the native events that plugin code reaches through runtime.native.
 * call refuses the region calls and the view bridge calls, so a plugin reaches a region only through its composition. The refusal
 * is in this handle, not in each caller, so every plugin-facing path passes it.
 */
export function pluginNativeGate(native) {
  return {
    call(name, payload) {
      if (REGION_HOST_CALLS.has(name)) {
        return Promise.reject(new Error(`host call ${name} is not served: a view operates its regions through its composition`));
      }
      if (VIEW_BRIDGE_CALLS.has(name)) return Promise.reject(new Error(`host call ${name} is not served: the view bridge is internal`));
      if (!PLUGIN_HOST_CALLS.has(name)) return Promise.reject(new Error(`host call ${name} is not served to plugins`));
      return native.call(name, payload);
    },
    on(name, listener) {
      if (!PLUGIN_NATIVE_EVENTS.has(name)) return Promise.reject(new Error(`native event ${name} is not served: the view bridge is internal`));
      return native.on(name, listener);
    },
  };
}

/** The named fields of a region call, whose name is the region name. Any other value is refused. */
function regionOf(command, params) {
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty region name`);
  return fields;
}

/** Whether a surface id names the service of a plugin, `service/<window>/<plugin>` (docs/spec/plugins.md#services). */
export const isServiceSurface = (surface) => typeof surface === "string" && surface.startsWith("service/");

/** Whether a surface id names a tab overlay, `overlay/<tab id>/<plugin>.<id>` (docs/spec/plugins.md#tab-overlays). */
export const isOverlaySurface = (surface) => typeof surface === "string" && surface.startsWith("overlay/");

// The view calls that present, which a service is not served (docs/spec/plugins.md#services); a tab overlay draws over a tab and is not
// served the calls of a tab, its menu and its dialogs either (docs/spec/plugins.md#tab-overlays).
const presents = (command) => command.startsWith("tab.") || command === "surface.menu" || command === "runtime.dialog.open";

async function run(command, params, context) {
  const { plugin, surface, shortcuts, emitEvent, runCore, runOwned, runtime } = context;
  if (isServiceSurface(surface) && presents(command)) throw new Error(`view call ${command} is not served to a service`);
  if (isOverlaySurface(surface) && presents(command)) throw new Error(`view call ${command} is not served to a tab overlay`);

  // generated:begin viewCalls by scripts/generate-contract.mjs from docs/spec/native-surfaces.md; edit the spec, not this block
  switch (command) {
    case "tab.state.read":
      return answerTabStateRead(command, params, context);
    case "tab.state.write":
      return answerTabStateWrite(command, params, context);
    case "overlay.state.read":
      return answerOverlayStateRead(command, params, context);
    case "overlay.state.write":
      return answerOverlayStateWrite(command, params, context);
    case "runtime.native.call":
      return answerRuntimeNativeCall(command, params, context);
    case "runtime.sidecar.send":
      return answerRuntimeSidecarSend(command, params, context);
    case "runtime.clipboard.read":
      return answerRuntimeClipboardRead(command, params, context);
    case "runtime.clipboard.persistPNG":
      return answerRuntimeClipboardPersistPNG(command, params, context);
    case "runtime.clipboard.writeText":
      return answerRuntimeClipboardWriteText(command, params, context);
    case "runtime.native.on":
      return answerRuntimeNativeOn(command, params, context);
    case "runtime.sidecar.on":
      return answerRuntimeSidecarOn(command, params, context);
    case "runtime.sidecar.onFailure":
      return answerRuntimeSidecarOnFailure(command, params, context);
    case "runtime.command.register":
      return answerRuntimeCommandRegister(command, params, context);
    case "runtime.status.watch":
      return answerRuntimeStatusWatch(command, params, context);
    case "runtime.status.unwatch":
      return answerRuntimeStatusUnwatch(command, params, context);
    case "runtime.session.watch":
      return answerRuntimeSessionWatch(command, params, context);
    case "runtime.session.unwatch":
      return answerRuntimeSessionUnwatch(command, params, context);
    case "runtime.files.watch":
      return answerRuntimeFilesWatch(command, params, context);
    case "runtime.files.unwatch":
      return answerRuntimeFilesUnwatch(command, params, context);
    case "runtime.command.run":
      return answerRuntimeCommandRun(command, params, context);
    case "runtime.data.get":
      return answerRuntimeDataGet(command, params, context);
    case "runtime.data.set":
      return answerRuntimeDataSet(command, params, context);
    case "runtime.data.replace":
      return answerRuntimeDataReplace(command, params, context);
    case "runtime.data.on":
      return answerRuntimeDataOn(command, params, context);
    case "runtime.links.open":
      return answerRuntimeLinksOpen(command, params, context);
    case "runtime.program.run":
      return answerRuntimeProgramRun(command, params, context);
    case "runtime.dialog.open":
      return answerRuntimeDialogOpen(command, params, context);
    case "runtime.dialog.close":
      return answerRuntimeDialogClose(command, params, context);
    case "tab.title":
      return answerTabTitle(command, params, context);
    case "tab.focus":
      return answerTabFocus(command, params, context);
    case "tab.params":
      return answerTabParams(command, params, context);
    case "tab.footer":
      return answerTabFooter(command, params, context);
    case "surface.menu":
      return answerSurfaceMenu(command, params, context);
    case "tab.directory":
      return answerTabDirectory(command, params, context);
    case "tab.modified":
      return answerTabModified(command, params, context);
    case "tab.error":
      return answerTabError(command, params, context);
    case "tab.notify":
      return answerTabNotify(command, params, context);
    case "tab.progress":
      return answerTabProgress(command, params, context);
    case "tab.done":
      return answerTabDone(command, params, context);
    case "page.notify":
      return answerPageNotify(command, params, context);
    case "page.progress":
      return answerPageProgress(command, params, context);
    case "page.done":
      return answerPageDone(command, params, context);
    case "tab.keep":
      return answerTabKeep(command, params, context);
    case "runtime.error":
      return answerRuntimeError(command, params, context);
    case "runtime.shortcuts.read":
      return answerRuntimeShortcutsRead(command, params, context);
    case "runtime.contributions":
      return answerRuntimeContributions(command, params, context);
    case "runtime.contributions.fail":
      return answerRuntimeContributionsFail(command, params, context);
    case "runtime.textSize.read":
      return answerRuntimeTextSizeRead(command, params, context);
    case "runtime.textSize.on":
      return answerRuntimeTextSizeOn(command, params, context);
    case "runtime.log.levels.on":
      return answerRuntimeLogLevelsOn(command, params, context);
    case "runtime.settings.read":
      return answerRuntimeSettingsRead(command, params, context);
    case "runtime.settings.on":
      return answerRuntimeSettingsOn(command, params, context);
    case "composition.declaration":
      return answerCompositionDeclaration(command, params, context);
    case "composition.place":
      return answerCompositionPlace(command, params, context);
    case "composition.report":
      return answerCompositionReport(command, params, context);
    case "document.attach":
      return answerDocumentAttach(command, params, context);
    case "document.load":
      return answerDocumentLoad(command, params, context);
    case "document.zoom":
      return answerDocumentZoom(command, params, context);
    case "document.go":
      return answerDocumentGo(command, params, context);
    case "document.capture":
      return answerDocumentCapture(command, params, context);
    case "document.boxes":
      return answerDocumentBoxes(command, params, context);
    case "document.post":
      return answerDocumentPost(command, params, context);
    case "document.subscribe":
      return answerDocumentSubscribe(command, params, context);
    case "document.unsubscribe":
      return answerDocumentUnsubscribe(command, params, context);
    case "document.detach":
      return answerDocumentDetach(command, params, context);
    case "image.attach":
      return answerImageAttach(command, params, context);
    case "image.focus":
      return answerImageFocus(command, params, context);
    case "image.caret":
      return answerImageCaret(command, params, context);
    case "image.text":
      return answerImageText(command, params, context);
    case "image.detach":
      return answerImageDetach(command, params, context);
    case "runtime.theme":
    case "runtime.log.levels":
      throw new Error(`view call ${command} is not served`);
    default:
      break;
  }
  // generated:end viewCalls
  // A core command that the view runs through runtime.command. A failure is recorded only for the command of a workbench shortcut row,
  // which the view ran for its own forwarded key (docs/spec/native-surfaces.md#view-surfaces); any other failure is only replied.
  const runForwarded = async (name, args) => {
    try {
      return await runCore(name, args);
    } catch (error) {
      if (shortcuts.some((row) => row.owner === "workbench" && row.command === name)) {
        emitEvent("error", "workbench.input.shortcut.failed", { plugin, command: name });
      }
      throw error;
    }
  };
  return runCommandCall(command, params, {
    call: "view call", plugin, runCore: runForwarded, runOwned,
    dependsOn: (owner) => runtime.dependsOn(plugin, owner), chosen: (owner) => runtime.chosen(plugin, owner),
    declared: (name) => runtime.declared("command", name),
  });
}

// The view call tab.state.read (docs/spec/native-surfaces.md#view-call-names).
function answerTabStateRead(command, params, context) {
  const { tab } = context;
  if (!tab?.state) throw new Error(`view call ${command}: the tab state is not declared`);
  return tab.state.read();
}

// The view call tab.state.write (docs/spec/native-surfaces.md#view-call-names).
function answerTabStateWrite(command, params, context) {
  const { tab } = context;
  if (!tab?.state) throw new Error(`view call ${command}: the tab state is not declared`);
  tab.state.write(params);
  return null;
}

// The view calls overlay.state.read, overlay.state.write (docs/spec/native-surfaces.md#view-call-names).
// The overlay state of a tab overlay, which keeps its own entry beside the tab state of its tab (docs/spec/plugins.md#overlay-state).
function answerOverlayStateRead(command, params, context) {
  const { surface, tab, overlay } = context;
  if (!isOverlaySurface(surface)) throw new Error(`view call ${command} is served to a tab overlay only`);
  if (!overlay?.state) throw new Error(`view call ${command}: the overlay state is not declared`);
  if (command === "overlay.state.read") return overlay.state.read();
  overlay.state.write(params);
  return null;
}

function answerOverlayStateWrite(command, params, context) {
  return answerOverlayStateRead(command, params, context);
}

// The view call runtime.native.call (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeNativeCall(command, params, context) {
  const { plugin, surface, page, runtime, composition } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  // The status and element registration of the view page (docs/spec/native-surfaces.md#view-surfaces, view exposure).
  if (fields.name === "registered") {
    const payload = objectOf(fields.name, fields.payload);
    if (typeof payload.kind !== "string" || payload.kind === "") throw new TypeError(`view call ${fields.name} requires a non-empty kind`);
    if (typeof payload.name !== "string" || payload.name === "") throw new TypeError(`view call ${fields.name} requires a non-empty name`);
    // A plugin command keeps the forwarding handler of runtime.command.register; a registration here would route its requests
    // to the exposure-request listeners of the view instead.
    if (payload.kind === "element" && isServiceSurface(surface)) {
      throw new Error(`view call ${fields.name} element ${payload.name} is not served to a service`);
    }
    if (payload.kind === "command" && !surfaceDocumentEntry(payload.name, "command")) {
      throw new Error(`view call ${fields.name}: command ${payload.name} is registered through runtime.command.register`);
    }
    return runtime.exposure.registered(payload);
  }
  // A value of a watched status of the view page (docs/spec/exposure.md#relay).
  if (fields.name === "changed") {
    const payload = objectOf(fields.name, fields.payload);
    if (typeof payload.name !== "string" || payload.name === "" || !("value" in payload)
      || !Number.isSafeInteger(payload.version) || payload.version < 1) {
      throw new TypeError(`view call ${fields.name} requires a non-empty name, a value and a positive integer version`);
    }
    return runtime.exposure.changed(payload);
  }
  if (REGION_HOST_CALLS.has(fields.name)) {
    throw new Error(`view call ${command} ${fields.name} is not served: a view operates its regions through its composition`);
  }
  return runtime.native.call(fields.name, fields.payload);
}

// The view call runtime.sidecar.send (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeSidecarSend(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.sidecar !== "string" || fields.sidecar === "") throw new TypeError(`view call ${command} requires a non-empty sidecar`);
  // The grant of a call is the non-empty setting key of the folder grant: an absent grant is no grant, and any other value is refused
  // before the send (docs/spec/native-surfaces.md#view-surfaces).
  if (fields.grant !== undefined && (typeof fields.grant !== "string" || fields.grant === "")) {
    throw new TypeError(`view call ${command} grant must be a non-empty setting key`);
  }
  return runtime.sidecar.send(fields.id, fields.body, fields.cids, fields.sidecar, fields.grant);
}

// The view call runtime.clipboard.read (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeClipboardRead(command, params, context) {
  const { plugin, runtime } = context;
  // contract: docs/spec/native-surfaces.md#view-surfaces, view calls. A binary payload of a call uses the binary path
  // (docs/spec/plugin-processes.md#binary-path), so a png read replies the id under which the host put the PNG into the binary
  // store of the view, which the view downloads, and an absent payload replies null.
  if (params === "png") {
    const png = await runtime.clipboard.readPNG();
    if (png?.type === "png" && png.present === false) return null;
    if (png?.type !== "png" || png.present !== true || !BINARY_ID.test(png.binary)) {
      throw new Error(`view call ${command} png: the clipboard png reply of the host is invalid: ${JSON.stringify(png)}`);
    }
    return { present: true, type: "png", binary: png.binary };
  }
  if (params !== "text" && params !== "fileURLs") throw new Error(`view call ${command} ${String(params)} is not served`);
  return runtime.clipboard.read(params);
}

// The view call runtime.clipboard.persistPNG (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeClipboardPersistPNG(command, params, context) {
  const { plugin, runtime } = context;
  // The PNG arrives as the id of an upload of the view to its binary path (docs/spec/plugin-processes.md#binary-path).
  const fields = objectOf(command, params);
  if ("data" in fields) throw new TypeError(`view call ${command} takes the binary id of an upload, not base64 data`);
  if (!BINARY_ID.test(fields.binary)) {
    throw new TypeError(`view call ${command} requires binary, the id of an upload to the binary path of the view`);
  }
  const persisted = await runtime.clipboard.persistPNG(fields.binary);
  if (typeof persisted?.path !== "string" || persisted.path === "") {
    throw new Error(`view call ${command}: the clipboard PNG persistence reply of the host is invalid: ${JSON.stringify(persisted)}`);
  }
  return { path: persisted.path, shellQuotedPath: shellQuotePath(persisted.path) };
}

// The view call runtime.clipboard.writeText (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeClipboardWriteText(command, params, context) {
  const { runtime } = context;
  if (typeof params !== "string") throw new TypeError(`view call ${command} requires a string`);
  await runtime.clipboard.writeText(params);
  return null;
}

// The view call runtime.native.on (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeNativeOn(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  await runtime.subscribe.native(fields.name);
  return null;
}

// The view calls runtime.sidecar.on, runtime.sidecar.onFailure (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeSidecarOn(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.id !== "string" || fields.id === "") throw new TypeError(`view call ${command} requires a non-empty id`);
  if (command === "runtime.sidecar.on") await runtime.subscribe.sidecarMessage(fields.id, fields.sidecar);
  else await runtime.subscribe.sidecarFailure(fields.id);
  return null;
}

function answerRuntimeSidecarOnFailure(command, params, context) {
  return answerRuntimeSidecarOn(command, params, context);
}

// The view call runtime.command.register (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeCommandRegister(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  await runtime.command.register(fields.name);
  return null;
}

// The view calls runtime.status.watch, runtime.status.unwatch (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeStatusWatch(command, params, context) {
  const { plugin, surface, runtime } = context;
  const reaches = (viewPlugin, owner) => [runtime.dependsOn, runtime.chosen].some((reach) => reach(viewPlugin, owner));
  const watch = statusWatchOf(command, params, plugin, runtime.holdsSurface, reaches);
  if (command === "runtime.status.watch") await runtime.subscribe.statusWatch(watch.name, watch.surface);
  else await runtime.subscribe.statusUnwatch(watch.name, watch.surface);
  return null;
}

function answerRuntimeStatusUnwatch(command, params, context) {
  return answerRuntimeStatusWatch(command, params, context);
}

// The view calls runtime.session.watch, runtime.session.unwatch (docs/spec/native-surfaces.md#view-call-names).
// The screen of an owned session of the surface (docs/spec/plugins.md#owned-sessions): the page refuses a session that the window
// does not hold and a session of another owner before any sidecar request.
async function answerRuntimeSessionWatch(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.session !== "string" || fields.session === "") throw new TypeError(`view call ${command} requires a non-empty session`);
  if (command === "runtime.session.watch") await runtime.subscribe.sessionWatch(fields.session);
  else await runtime.subscribe.sessionUnwatch(fields.session);
  return null;
}

function answerRuntimeSessionUnwatch(command, params, context) {
  return answerRuntimeSessionWatch(command, params, context);
}

// The view call runtime.files.watch (docs/spec/native-surfaces.md#view-call-names).
// The file watches of the view (docs/spec/native-surfaces.md#file-watches): the page checks the form of the call, and the host checks
// the paths and watches them for the view document of the call.
async function answerRuntimeFilesWatch(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (!Array.isArray(fields.paths) || fields.paths.length === 0 || !fields.paths.every((path) => typeof path === "string")) {
    throw new TypeError(`view call ${command} requires paths as a non-empty array of texts`);
  }
  if (fields.recursive !== undefined && typeof fields.recursive !== "boolean") {
    throw new TypeError(`view call ${command} requires recursive as a boolean`);
  }
  // default: a watch without recursive watches the paths alone.
  const reply = await runtime.files.watch(fields.paths, fields.recursive ?? false);
  if (!isWatch(reply?.watch)) throw new Error(`view call ${command}: the reply of the host is invalid: ${JSON.stringify(reply)}`);
  return { watch: reply.watch };
}

// The view call runtime.files.unwatch (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeFilesUnwatch(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (!isWatch(fields.watch)) throw new TypeError(`view call ${command} requires watch as a positive integer`);
  await runtime.files.unwatch(fields.watch);
  return null;
}

// The view call runtime.command.run (docs/spec/native-surfaces.md#view-call-names).
// A command on a named surface of its owner (docs/spec/native-surfaces.md#view-surfaces, view calls): a command of the plugin, which a
// section view runs on the surface that it follows, or a declared command of a dependency or of the plugin that a category setting
// names, on a surface of that plugin. The surface is checked as a status watch checks it.
function answerRuntimeCommandRun(command, params, context) {
  const { plugin, surface, runOwned, runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  const owner = fields.name.slice(0, fields.name.indexOf("."));
  const other = owner !== plugin && owner !== "" && [runtime.dependsOn, runtime.chosen].some((test) => test(plugin, owner));
  if (owner !== plugin && !other) throw new Error(`view call ${command} ${fields.name} is not a command of ${plugin}`);
  if (other && !runtime.declared("command", fields.name)) throw new Error(`view call ${command} ${fields.name} is not a declared command`);
  if (typeof fields.surface !== "string" || fields.surface === "") throw new TypeError(`view call ${command} requires a non-empty surface`);
  if (!runtime.holdsSurface(owner, fields.surface)) throw new Error(`view call ${command} surface ${fields.surface} is not a surface of ${owner}`);
  // default: a command without parameters runs with null, as runtime.command sends it.
  return runOwned(fields.name, fields.params ?? null, owner, fields.surface);
}

// The view calls runtime.data.get, runtime.data.set, runtime.data.replace (docs/spec/native-surfaces.md#view-call-names).
// The project data of the plugin for the project of the start values of the view (docs/spec/plugins.md#project-data). A view of a
// project that the window does not show reads and writes that project, so the project is not the shown one.
async function answerRuntimeDataGet(command, params, context) {
  const { plugin, startProject, runtime } = context;
  const fields = objectOf(command, params);
  const project = startProject();
  if (typeof fields.key !== "string" || fields.key === "") throw new TypeError(`view call ${command} requires a non-empty key`);
  // A write names no plugin, whatever the plugin is: a view changes the project data of its own plugin only.
  if (command !== "runtime.data.get" && Object.hasOwn(fields, "plugin")) {
    throw new Error(`view call ${command} ${fields.plugin} is read-only for ${plugin}: a view changes only the project data of its own plugin`);
  }
  const owner = dataOwnerOf(command, fields.plugin, plugin, runtime.dependsOn);
  const data = runtime.data.of(project, owner);
  if (!data.declares(fields.key)) throw new Error(`view call ${command} ${fields.key} is not a data key of ${owner}`);
  // A plugin key belongs to no project, and a project key needs the project of the view (docs/spec/plugins.md#plugin-data).
  if (project === null && data.scope(fields.key) === "project") throw new Error(`view call ${command} requires a project`);
  if (command === "runtime.data.get") return data.get(fields.key);
  if (command === "runtime.data.replace") {
    if (!Object.hasOwn(fields, "base")) throw new TypeError(`view call ${command} requires base`);
    return data.replace(fields.key, fields.base, fields.value);
  }
  await data.set(fields.key, fields.value);
  return null;
}

function answerRuntimeDataSet(command, params, context) {
  return answerRuntimeDataGet(command, params, context);
}

function answerRuntimeDataReplace(command, params, context) {
  return answerRuntimeDataGet(command, params, context);
}

// The view call runtime.data.on (docs/spec/native-surfaces.md#view-call-names).
// A subscription to the project data of the plugin, or of a dependency that the call names (docs/spec/plugins.md#project-data).
async function answerRuntimeDataOn(command, params, context) {
  const { plugin, runtime } = context;
  // A view without a project follows the plugin keys only, since no project key of it changes (docs/spec/plugins.md#plugin-data).
  // default: a subscription without params, or with null as runtime.data.on sends it, names no plugin.
  const named = params === null || params === undefined ? undefined : objectOf(command, params).plugin;
  const owner = dataOwnerOf(command, named, plugin, runtime.dependsOn);
  await runtime.subscribe.data(owner === plugin ? undefined : owner);
  return null;
}

// The view call runtime.links.open (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeLinksOpen(command, params, context) {
  const { runtime } = context;
  if (typeof params !== "string" || params === "") throw new TypeError(`view call ${command} requires a non-empty URL`);
  await runtime.links.open(params);
  return null;
}

// The view call runtime.program.run (docs/spec/native-surfaces.md#view-call-names).
// A program that the plugin declares runs with the argument texts; an absent args is an empty list (docs/spec/native-surfaces.md#program-runs).
function answerRuntimeProgramRun(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  const args = Object.hasOwn(fields, "args") ? fields.args : [];
  if (!Array.isArray(args) || !args.every((arg) => typeof arg === "string")) {
    throw new TypeError(`view call ${command} args must be an array of texts`);
  }
  return runtime.program.run(fields.name, args);
}

// The view call runtime.dialog.open (docs/spec/native-surfaces.md#view-call-names).
// The open call of a dialog lasts until the dialog closes; the runtime receives the signal of the call, which aborts at every
// end of the call other than its reply, and removes the dialog then (docs/spec/plugins.md#dialogs).
function answerRuntimeDialogOpen(command, params, context) {
  const { runtime, signal } = context;
  const fields = objectOf(command, params);
  if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  if (Object.keys(fields).some((key) => key !== "name" && key !== "params")) throw new TypeError(`view call ${command} takes only name and params`);
  return runtime.dialog.open(fields.name, Object.hasOwn(fields, "params") ? fields.params : null, signal);
}

// The view call runtime.dialog.close (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeDialogClose(command, params, context) {
  const { runtime } = context;
  const fields = objectOf(command, params);
  if (Object.keys(fields).some((key) => key !== "result")) throw new TypeError(`view call ${command} takes only result`);
  await runtime.dialog.close(Object.hasOwn(fields, "result") ? fields.result : null);
  return null;
}

// The view call tab.title (docs/spec/native-surfaces.md#view-call-names).
function answerTabTitle(command, params, context) {
  const { tab } = context;
  tab.title(params);
  return null;
}

// The view call tab.focus (docs/spec/native-surfaces.md#view-call-names).
function answerTabFocus(command, params, context) {
  const { tab } = context;
  tab.focus(params);
  return null;
}

// The view call tab.params (docs/spec/native-surfaces.md#view-call-names).
// A view of a tab replaces the parameters of its own tab; the workbench checks them against surface.params and stores them with the
// tab, and a section or a dialog has no tab whose parameters it could replace (docs/spec/plugins.md#pluginjson).
async function answerTabParams(command, params, context) {
  const { surface, tab } = context;
  const fields = params !== null && typeof params === "object" && !Array.isArray(params) ? params : null;
  if (fields === null || !Object.hasOwn(fields, "params") || Object.keys(fields).length !== 1) {
    throw new TypeError(`view call ${command} takes only params`);
  }
  if (surface.includes("/") || typeof tab?.replaceParams !== "function") throw new Error(`view call ${command} is served to a tab only`);
  await tab.replaceParams(fields.params);
  return null;
}

// The view call tab.footer (docs/spec/native-surfaces.md#view-call-names).
function answerTabFooter(command, params, context) {
  const { tab } = context;
  tab.footer(params);
  return null;
}

// The view call surface.menu (docs/spec/native-surfaces.md#view-call-names).
// A right click in the view opens the surface menu at its point in the window (docs/spec/native-surfaces.md#view-surfaces).
async function answerSurfaceMenu(command, params, context) {
  const { surface, runCore, runtime } = context;
  const fields = objectOf(command, params);
  if (!Number.isFinite(fields.x) || !Number.isFinite(fields.y)) throw new TypeError(`view call ${command} requires x and y as finite numbers`);
  if (!runtime.menu.declared()) return false;
  const frame = runtime.menu.frame();
  if (frame === null) throw new Error(`view call ${command} surface ${surface} has no applied frame`);
  await runCore("core.surface.menu", { surface, x: frame.x + fields.x, y: frame.y + fields.y });
  return true;
}

// The view call tab.directory (docs/spec/native-surfaces.md#view-call-names).
function answerTabDirectory(command, params, context) {
  const { tab } = context;
  tab.directory(params);
  return null;
}

// The view call tab.modified (docs/spec/native-surfaces.md#view-call-names).
function answerTabModified(command, params, context) {
  const { tab } = context;
  tab.modified(params);
  return null;
}

// The view call tab.error (docs/spec/native-surfaces.md#view-call-names).
function answerTabError(command, params, context) {
  const { tab } = context;
  tab.error(params);
  return null;
}

// The view call tab.notify (docs/spec/native-surfaces.md#view-call-names).
// A notice is checked before the tab receives it; the reply is the id that the workbench assigned to the notice.
function answerTabNotify(command, params, context) {
  const { tab } = context;
  return tab.notify(checkNotice(objectOf(command, params)));
}

// The view call tab.progress (docs/spec/native-surfaces.md#view-call-names).
function answerTabProgress(command, params, context) {
  const { tab } = context;
  const fields = checkNoticeProgress(objectOf(command, params));
  tab.progress(fields.id, fields.progress);
  return null;
}

// The view call tab.done (docs/spec/native-surfaces.md#view-call-names).
function answerTabDone(command, params, context) {
  const { tab } = context;
  const fields = checkNoticeDone(objectOf(command, params));
  tab.done(fields.id, fields.kind, fields.title);
  return null;
}

// The view call page.notify (docs/spec/native-surfaces.md#view-call-names).
// The page notices of a view belong to no card (docs/spec/notifications.md#plugin-notices); they take the checks of the tab notices.
function answerPageNotify(command, params, context) {
  const { page } = context;
  return page.notify(checkNotice(objectOf(command, params)));
}

// The view call page.progress (docs/spec/native-surfaces.md#view-call-names).
function answerPageProgress(command, params, context) {
  const { page } = context;
  const fields = checkNoticeProgress(objectOf(command, params));
  page.progress(fields.id, fields.progress);
  return null;
}

// The view call page.done (docs/spec/native-surfaces.md#view-call-names).
function answerPageDone(command, params, context) {
  const { page } = context;
  const fields = checkNoticeDone(objectOf(command, params));
  page.done(fields.id, fields.kind, fields.title);
  return null;
}

// The view call tab.keep (docs/spec/native-surfaces.md#view-call-names).
function answerTabKeep(command, params, context) {
  const { tab } = context;
  const fields = objectOf(command, params);
  tab.keep(fields.reason, fields.on);
  return null;
}

// The view call runtime.error (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeError(command, params, context) {
  const { surface, page, runtime } = context;
  // An error that the view shows on its own page is recorded at the moment it appears, as the error display of the page
  // records its errors (docs/spec/native-surfaces.md#view-surfaces).
  const fields = objectOf(command, params);
  if (typeof fields.where !== "string" || !ERROR_PLACE.test(fields.where)) {
    throw new TypeError(`view call ${command} requires a non-empty where without a control character or ": "`);
  }
  if (typeof fields.text !== "string" || fields.text === "") throw new TypeError(`view call ${command} requires a non-empty text`);
  await runtime.report(`surface ${surface} ${fields.where}: ${fields.text}`);
  return null;
}

// The view call runtime.shortcuts.read (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeShortcutsRead(command, params, context) {
  const { shortcuts } = context;
  return viewShortcuts(shortcuts);
}

// The view call runtime.contributions (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeContributions(command, params, context) {
  const { plugin, page, contributions } = context;
  // The module of an item is a path of the main page; a view imports it from the core root. folder is the installed folder of the
  // contributor, which a provider names to a program that it runs (docs/spec/plugins.md, provider interface).
  const fields = objectOf(command, params);
  return contributions(fields.point).map(({ plugin: owner, index, item, module, folder }) => ({ plugin: owner, index, item, module: `${CORE_ROOT}${module}`, folder }));
}

// The view call runtime.contributions.fail (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeContributionsFail(command, params, context) {
  const { plugin, contributions } = context;
  const fields = objectOf(command, params);
  if (typeof fields.reason !== "string" || fields.reason === "") throw new TypeError(`view call ${command} requires a non-empty reason`);
  const entry = contributions(fields.point).find((item) => item.plugin === fields.plugin && item.index === fields.index);
  if (!entry) throw new Error(`view call ${command}: ${fields.point} has no connected item ${fields.index} of ${fields.plugin}`);
  entry.fail(fields.reason);
  return null;
}

// The view call runtime.textSize.read (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeTextSizeRead(command, params, context) {
  const { runtime } = context;
  return runtime.textSize.read();
}

// The view call runtime.textSize.on (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeTextSizeOn(command, params, context) {
  const { runtime } = context;
  await runtime.subscribe.textSize();
  return null;
}

// The view call runtime.log.levels.on (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeLogLevelsOn(command, params, context) {
  const { runtime } = context;
  await runtime.subscribe.logLevels();
  return null;
}

// The view call runtime.settings.read (docs/spec/native-surfaces.md#view-call-names).
function answerRuntimeSettingsRead(command, params, context) {
  const { runtime } = context;
  return runtime.settings.read();
}

// The view call runtime.settings.on (docs/spec/native-surfaces.md#view-call-names).
async function answerRuntimeSettingsOn(command, params, context) {
  const { runtime } = context;
  await runtime.subscribe.settings();
  return null;
}

// The view call composition.declaration (docs/spec/native-surfaces.md#view-call-names).
// The composition and the regions of the view run the page operations of its surface with the named fields only, so a field such
// as surface in the params reaches no host call (docs/spec/native-surfaces.md#view-surfaces, regions).
function answerCompositionDeclaration(command, params, context) {
  const { composition } = context;
  return composition.declaration();
}

// The view call composition.place (docs/spec/native-surfaces.md#view-call-names).
function answerCompositionPlace(command, params, context) {
  const { composition } = context;
  const fields = objectOf(command, params);
  if (!Array.isArray(fields.regions) || !Array.isArray(fields.overlays)) {
    throw new TypeError(`view call ${command} requires the arrays regions and overlays`);
  }
  return composition.place(fields.regions, fields.overlays);
}

// The view call composition.report (docs/spec/native-surfaces.md#view-call-names).
function answerCompositionReport(command, params, context) {
  const { composition } = context;
  if (typeof params !== "string" || params === "") throw new TypeError(`view call ${command} requires a non-empty text`);
  return composition.report(params);
}

// The view call document.attach (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentAttach(command, params, context) {
  const { composition } = context;
  return composition.document.attach(regionOf(command, params).name);
}

// The view call document.load (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentLoad(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.load(fields.name, fields.url);
}

// The view call document.zoom (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentZoom(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.zoom(fields.name, fields.zoom);
}

// The view call document.go (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentGo(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.go(fields.name, fields.action, fields.offset);
}

// The view call document.capture (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentCapture(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.capture(fields.name, fields.options);
}

// The view call document.boxes (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentBoxes(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.boxes(fields.name, fields.selector, fields.properties);
}

// The view call document.post (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentPost(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.post(fields.name, fields.message);
}

// The view call document.subscribe (docs/spec/native-surfaces.md#view-call-names).
async function answerDocumentSubscribe(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  // The hosts reply {handle}; the view call replies the handle number, by which the region record of the view keys the
  // messages and the close of the subscription.
  const reply = await composition.document.subscribe(fields.name, fields.stream);
  if (!Number.isSafeInteger(reply?.handle) || reply.handle < 0) {
    throw new Error(`document.subscribe ${fields.name} ${fields.stream}: the host reply has no handle: ${JSON.stringify(reply)}`);
  }
  return reply.handle;
}

// The view call document.unsubscribe (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentUnsubscribe(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.document.unsubscribe(fields.name, fields.handle);
}

// The view call document.detach (docs/spec/native-surfaces.md#view-call-names).
function answerDocumentDetach(command, params, context) {
  const { composition } = context;
  return composition.document.detach(regionOf(command, params).name);
}

// The view call image.attach (docs/spec/native-surfaces.md#view-call-names).
function answerImageAttach(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.image.attach(fields.name, fields.sidecar);
}

// The view call image.focus (docs/spec/native-surfaces.md#view-call-names).
function answerImageFocus(command, params, context) {
  const { composition } = context;
  return composition.image.focus(regionOf(command, params).name);
}

// The view call image.caret (docs/spec/native-surfaces.md#view-call-names).
function answerImageCaret(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.image.caret(fields.name, fields.x, fields.y, fields.width, fields.height);
}

// The view call image.text (docs/spec/native-surfaces.md#view-call-names).
function answerImageText(command, params, context) {
  const { composition } = context;
  const fields = regionOf(command, params);
  return composition.image.text(fields.name, fields.text);
}

// The view call image.detach (docs/spec/native-surfaces.md#view-call-names).
function answerImageDetach(command, params, context) {
  const { composition } = context;
  return composition.image.detach(regionOf(command, params).name);
}

/**
 * The name and the surface of a status watch (docs/spec/native-surfaces.md#view-surfaces, view calls). surface is undefined when the
 * call names none. The surface of a watch must be a surface that the window holds of the owner of the status when the owner is a
 * dependency or the plugin that a category setting names, and of the plugin of the view otherwise; any other surface is refused and runs
 * nothing. An unwatch ends only a watch of this view, whose surface was checked when it started, so its surface is not checked:
 * the surface can close before the view unwatches it.
 */
function statusWatchOf(command, params, plugin, holdsSurface, reaches) {
  const fields = objectOf(command, params);
  const name = statusNameOf(command, fields.name, plugin, reaches);
  if (fields.surface === undefined) return { name, surface: undefined };
  if (typeof fields.surface !== "string" || fields.surface === "") throw new TypeError(`view call ${command} requires a non-empty surface`);
  // A status of a dependency or of the plugin that a category setting names is followed on a surface of that plugin; every other status
  // on a surface of the plugin of the view.
  const owner = name.slice(0, name.indexOf("."));
  const holder = owner !== "core" && owner !== plugin ? owner : plugin;
  if (command === "runtime.status.watch" && !holdsSurface(holder, fields.surface)) {
    throw new Error(`view call ${command} surface ${fields.surface} is not a surface of ${holder}`);
  }
  return { name, surface: fields.surface };
}

/**
 * The status name of a status watch (docs/spec/native-surfaces.md#view-surfaces, view calls): a core status, whose owner is core, a
 * status of the plugin of the view, or a status of a plugin that the plugin of the view lists in its dependencies or that a category
 * setting of the plugin of the view names (reaches(plugin, owner)). A name without an owner or with any other owner is refused, and runs
 * nothing.
 */
function statusNameOf(command, name, plugin, reaches) {
  if (typeof name !== "string" || name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
  const dot = name.indexOf(".");
  const owner = dot < 0 ? null : name.slice(0, dot);
  if (owner !== "core" && owner !== plugin && !reaches(plugin, owner)) {
    throw new Error(`view call ${command} ${name} is neither a core status nor a status of ${plugin} or of its dependencies`);
  }
  return name;
}

/**
 * The plugin whose project data a data call reads or follows (docs/spec/plugins.md#project-data): the plugin of the view when the call
 * names none (named is undefined), and otherwise the dependency that it names, which the plugin of the view lists in its dependencies
 * (dependsOn(plugin, owner)). The plugin of the view itself is refused as no dependency, and so is an empty or non-text name.
 */
function dataOwnerOf(command, named, plugin, dependsOn) {
  if (named === undefined) return plugin;
  if (typeof named !== "string" || named === "") throw new TypeError(`view call ${command} requires a non-empty plugin`);
  if (named === plugin || !dependsOn(plugin, named)) throw new Error(`view call ${command} ${named} is not a dependency of ${plugin}`);
  return named;
}

/** The params of a call that takes named fields. Any other value is refused. */
function objectOf(command, params) {
  if (params === null || typeof params !== "object" || Array.isArray(params)) {
    throw new TypeError(`view call ${command} requires an object`);
  }
  return params;
}

/**
 * The value of the view call tab.focus (docs/spec/native-surfaces.md#view-surfaces, view calls): {name, index} of the focused exposed
 * element of the view, or null when it has none. Any other value is refused, and the refusal names the value.
 */
export function checkViewFocus(value) {
  if (value !== null && (typeof value !== "object" || typeof value.name !== "string" || value.name === ""
      || !Number.isSafeInteger(value.index) || value.index < 0 || Object.keys(value).length !== 2)) {
    throw new TypeError(`view call tab.focus requires {name, index} or null, not ${JSON.stringify(value)}`);
  }
  return value;
}

/**
 * The state of a surface whose view stopped its restarts (docs/spec/native-surfaces.md#view-surfaces): the card shows the reason of
 * the view-stopped event as the error of the surface. An event without a reason is refused.
 */
export function viewStopState(event) {
  if (event === null || typeof event !== "object") throw new TypeError("view stop event is not an object");
  if (typeof event.reason !== "string" || event.reason === "") throw new TypeError("view stop event has no reason");
  return { phase: "error", error: new Error(event.reason) };
}
