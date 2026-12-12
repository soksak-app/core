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
 *                 dataFile.append(name, text, tab), dataFile.read(name, from, to, tab) and dataFile.remove(name, tab): the data files
 *                   of the plugin of the view, or with tab true the tab files of the surface of the view, answered with the host replies
 *                   {offset, size}, {text, size} and null, and dataFile.tabFiles, true when the plugin of the view declares surface.unload;
 *                   dataFile.of(surface) gives the data files of a spec surface of the plugin with the same members, which its service names
 *                   (docs/spec/native-surfaces.md#data-files)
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
  "compositionDeclare", "compositionPlace",
  "documentAttach", "documentLoad", "documentZoom", "documentGo", "documentDetach", "documentSubscribe", "documentUnsubscribe",
  "documentPost", "documentQuery", "documentBoxes", "documentInteractionState", "documentCapture",
  "imageAttach", "imageFocus", "imageCaret", "imageText", "imageDetach",
]);

// The host calls of the view bridge (docs/spec/native-surfaces.md#view-surfaces, view channel). The page sends them itself, so a
// plugin never reaches them.
export const VIEW_BRIDGE_CALLS = new Set(["viewRequest", "viewEvent", "viewReply", "viewSidecarRoute", "viewSidecarSend"]);

// The host commands that plugin code may send through its native handle (docs/spec/native-surfaces.md#view-surfaces). A plugin
// reaches a host command only through this allowlist: a command that is not listed is refused, so a command added to the host
// stays closed to plugins until it is listed here.
export const PLUGIN_HOST_CALLS = new Set(["exposureReply"]);

// The native events of the region record that a view subscribes to (docs/spec/native-surfaces.md#view-surfaces, regions). The other
// events are internal to the view bridge.
export const REGION_EVENTS = new Set(["document-stream", "document-state", "document-message", "image-event"]);

// The native events that plugin code may subscribe to through its native handle (docs/spec/native-surfaces.md#view-surfaces, docs/spec/exposure.md#relay).
// The four region events, document-capture, the event that settles a region capture of the calling surface, exposure-request, the
// declared route of view exposure: the forwarded exposure request reaches the view through this subscription, and group-choice, the
// choice that the person pressed in the header of a group that the tab of the view owns (docs/spec/groups.md#owned-groups). Every other
// event name is refused.
export const PLUGIN_NATIVE_EVENTS = new Set([...REGION_EVENTS, "document-capture", "exposure-request", "group-choice"]);

// The view events of the plugin UI protocol that core sends to a service that subscribed with ui.on (docs/spec/plugin-ui.md#messages).
// The SDK of a service hands each to the listeners of runtime.native.on of its name, so the call runtime.native.on of one of them is
// answered null for a service and registers no subscription, because ui.on is the subscription; another view is refused them.
export const SPEC_EVENTS = new Set(["ui.mounted", "ui.unmounted", "ui.rows", "ui.scrolled"]);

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

// The members of the tab calls that a service makes for a spec surface of its plugin, beside surface (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
const SPEC_TAB_CALLS = new Map([["tab.state.read", []], ["tab.state.write", ["state"]], ["tab.params", ["params"]], ["tab.title", ["title"]],
  ["tab.keep", ["reason", "on"]], ["tab.error", ["text"]]]);
// The project data calls, which a service sends for the project of a spec surface of its plugin when they name it (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
const SPEC_DATA_CALLS = new Set(["runtime.data.get", "runtime.data.set", "runtime.data.replace", "runtime.data.on"]);
// The data file calls, which a service sends with tab true for a tab file of a spec surface of its plugin when they name it
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
const SPEC_FILE_CALLS = new Set(["runtime.dataFile.append", "runtime.dataFile.read", "runtime.dataFile.remove"]);

/**
 * The call of a service that names a spec surface of its plugin, `tab.state.read {surface}`, `tab.state.write {surface, state}`,
 * `tab.params {surface, params}`, `tab.title {surface, title}`, `tab.keep {surface, reason, on}`, `tab.error {surface, text}`,
 * `tab.notify {surface, kind, title, text, action, system}`, a project data call with `surface` or a
 * data file call with `tab: true` and `surface`, as the call of that surface: its surface, its tab and its params, for a data call the start
 * project of the surface, and for a data file call files true, so the call names the tab files of that surface; null for any
 * other call. specTab(surface) returns the tab of a spec surface of the plugin that the window holds, and null for any other surface.
 */
function specTabCall(command, params, plugin, specTab) {
  const named = params !== null && typeof params === "object" && !Array.isArray(params) && Object.hasOwn(params, "surface");
  // A data file call that names a spec surface names a tab file of that surface; the files of the plugin belong to no surface.
  if (SPEC_FILE_CALLS.has(command) && named) {
    if (params.tab !== true) throw new TypeError(`view call ${command} takes surface only with tab true`);
    const { surface: id, ...rest } = params;
    const tab = typeof id === "string" && id !== "" && typeof specTab === "function" ? specTab(id) : null;
    if (!tab) throw new Error(`ui ${id}: not a mounted spec surface of ${plugin}`);
    return { surface: id, tab, params: rest, project: null, files: true };
  }
  if (SPEC_DATA_CALLS.has(command) && named) {
    const { surface: named, ...rest } = params;
    const tab = typeof named === "string" && named !== "" && typeof specTab === "function" ? specTab(named) : null;
    if (!tab) throw new Error(`ui ${named}: not a mounted spec surface of ${plugin}`);
    // default: a spec surface without a recorded start project started with no project.
    return { surface: named, tab, params: rest, project: () => (typeof tab.project === "function" ? tab.project() : null) ?? null };
  }
  // A notice of a spec tab takes the notice fields beside surface, which the check of tab.notify checks as it checks those of a view.
  if (command === "tab.notify" && named) {
    const { surface: id, ...fields } = params;
    const tab = typeof id === "string" && id !== "" && typeof specTab === "function" ? specTab(id) : null;
    if (!tab) throw new Error(`ui ${id}: not a mounted spec surface of ${plugin}`);
    return { surface: id, tab, params: fields, project: null };
  }
  const members = SPEC_TAB_CALLS.get(command);
  if (!members || params === null || typeof params !== "object" || Array.isArray(params) || !Object.hasOwn(params, "surface")) return null;
  const keys = Object.keys(params);
  if (typeof params.surface !== "string" || params.surface === "" || keys.length !== members.length + 1
    || !members.every((member) => Object.hasOwn(params, member))) {
    throw new TypeError(`view call ${command} takes only ${["surface", ...members].join(" and ")}`);
  }
  const tab = typeof specTab === "function" ? specTab(params.surface) : null;
  if (!tab) throw new Error(`ui ${params.surface}: not a mounted spec surface of ${plugin}`);
  const own = { "tab.state.write": params.state, "tab.params": { params: params.params }, "tab.title": params.title, "tab.error": params.text,
    // default: a command outside the table has no answer params, which the caller reads as null.
    "tab.keep": { reason: params.reason, on: params.on } }[command] ?? null;
  return { surface: params.surface, tab, params: own, project: null };
}

/**
 * Whether the data file call names a tab file of the surface of the view, by its member tab: absent or false names a file of the plugin. A
 * tab that is not a boolean is refused, and tab true from a view whose plugin declares no surface.unload, whose surface keeps no tab state
 * (docs/spec/native-surfaces.md#data-files). runtime.dataFile.tabFiles tells whether the plugin of the view declares surface.unload.
 */
function tabFileOf(command, fields, plugin, runtime) {
  if (!Object.hasOwn(fields, "tab")) return false;
  if (typeof fields.tab !== "boolean") throw new TypeError(`view call ${command} requires tab as a boolean`);
  if (fields.tab && runtime.dataFile.tabFiles !== true) {
    throw new Error(`view call ${command}: plugin ${plugin} declares no surface.unload, so its view keeps no tab files`);
  }
  return fields.tab;
}

async function run(command, params, { plugin, surface, tab, overlay, page, shortcuts, emitEvent, contributions, runCore, runOwned, startProject, runtime, composition, signal, specTab, specCall }) {
  // A service reads and writes the tab state and the params of a spec surface of its plugin, which has no view of its own to call them
  // (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
  const spec = isServiceSurface(surface) ? specTabCall(command, params, plugin, specTab) : null;
  if (spec) ({ surface, tab, params } = spec);
  if (spec?.project) startProject = spec.project;
  // default: a runtime without dataFile.of has no tab files of another surface, which the call then refuses.
  if (spec?.files) runtime = { ...runtime, dataFile: runtime.dataFile?.of?.(surface) ?? { tabFiles: false } };
  if (isServiceSurface(surface) && presents(command)) throw new Error(`view call ${command} is not served to a service`);
  if (isOverlaySurface(surface) && presents(command)) throw new Error(`view call ${command} is not served to a tab overlay`);

  switch (command) {
    // The messages of the plugin UI protocol go to the host of the spec surfaces of the window (docs/spec/plugin-ui.md#messages).
    case "ui.on":
    case "ui.state":
    case "ui.patch":
    case "ui.rows.reply":
    case "ui.scroll":
      if (typeof specCall !== "function") throw new Error(`view call ${command} is not served without a spec host`);
      return specCall(command, params);
    case "tab.state.read":
      if (!tab?.state) throw new Error(`view call ${command}: the tab state is not declared`);
      return tab.state.read();
    case "tab.state.write":
      if (!tab?.state) throw new Error(`view call ${command}: the tab state is not declared`);
      tab.state.write(params);
      return null;
    // The overlay state of a tab overlay, which keeps its own entry beside the tab state of its tab (docs/spec/plugins.md#overlay-state).
    case "overlay.state.read":
    case "overlay.state.write":
      if (!isOverlaySurface(surface)) throw new Error(`view call ${command} is served to a tab overlay only`);
      if (!overlay?.state) throw new Error(`view call ${command}: the overlay state is not declared`);
      if (command === "overlay.state.read") return overlay.state.read();
      overlay.state.write(params);
      return null;
    case "runtime.native.call": {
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
        // A service registers a status that its plugin keeps per spec surface on that surface
        // (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
        if (payload.kind === "status" && isServiceSurface(surface) && Object.hasOwn(payload, "surface")
          && !(typeof payload.surface === "string" && payload.surface !== "" && typeof specTab === "function" && specTab(payload.surface))) {
          throw new Error(`view call ${fields.name} status ${payload.name} surface ${payload.surface} is not a spec surface of ${plugin}`);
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
        // A service sends the value of a status of a spec surface of its plugin with that surface
        // (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
        if (Object.hasOwn(payload, "surface") && !(isServiceSurface(surface) && typeof payload.surface === "string" && payload.surface !== ""
          && typeof specTab === "function" && specTab(payload.surface))) {
          throw new Error(`view call ${fields.name} status ${payload.name} surface ${payload.surface} is not a spec surface of ${plugin}`);
        }
        return runtime.exposure.changed(payload);
      }
      if (REGION_HOST_CALLS.has(fields.name)) {
        throw new Error(`view call ${command} ${fields.name} is not served: a view operates its regions through its composition`);
      }
      return runtime.native.call(fields.name, fields.payload);
    }
    case "runtime.sidecar.send": {
      const fields = objectOf(command, params);
      if (typeof fields.sidecar !== "string" || fields.sidecar === "") throw new TypeError(`view call ${command} requires a non-empty sidecar`);
      // The grant of a call is the non-empty setting key of the folder grant: an absent grant is no grant, and any other value is refused
      // before the send (docs/spec/native-surfaces.md#view-surfaces).
      if (fields.grant !== undefined && (typeof fields.grant !== "string" || fields.grant === "")) {
        throw new TypeError(`view call ${command} grant must be a non-empty setting key`);
      }
      return runtime.sidecar.send(fields.id, fields.body, fields.cids, fields.sidecar, fields.grant);
    }
    case "runtime.clipboard.read":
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
    case "runtime.clipboard.persistPNG": {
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
    case "runtime.clipboard.writeText":
      if (typeof params !== "string") throw new TypeError(`view call ${command} requires a string`);
      await runtime.clipboard.writeText(params);
      return null;
    case "runtime.native.on": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
      if (SPEC_EVENTS.has(fields.name)) {
        if (!isServiceSurface(surface)) throw new Error(`native event ${fields.name} is served only to a service`);
        return null;
      }
      await runtime.subscribe.native(fields.name);
      return null;
    }
    case "runtime.sidecar.on":
    case "runtime.sidecar.onFailure": {
      const fields = objectOf(command, params);
      if (typeof fields.id !== "string" || fields.id === "") throw new TypeError(`view call ${command} requires a non-empty id`);
      if (command === "runtime.sidecar.on") await runtime.subscribe.sidecarMessage(fields.id, fields.sidecar);
      else await runtime.subscribe.sidecarFailure(fields.id);
      return null;
    }
    case "runtime.command.register": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
      await runtime.command.register(fields.name);
      return null;
    }
    case "runtime.status.watch":
    case "runtime.status.unwatch": {
      const reaches = (viewPlugin, owner) => [runtime.dependsOn, runtime.chosen].some((reach) => reach(viewPlugin, owner));
      const watch = statusWatchOf(command, params, plugin, runtime.holdsSurface, reaches);
      if (command === "runtime.status.watch") await runtime.subscribe.statusWatch(watch.name, watch.surface);
      else await runtime.subscribe.statusUnwatch(watch.name, watch.surface);
      return null;
    }
    // The screen of an owned session of the surface (docs/spec/plugins.md#owned-sessions): the page refuses a session that the window
    // does not hold and a session of another owner before any sidecar request.
    case "runtime.session.watch":
    case "runtime.session.unwatch": {
      const fields = objectOf(command, params);
      if (typeof fields.session !== "string" || fields.session === "") throw new TypeError(`view call ${command} requires a non-empty session`);
      if (command === "runtime.session.watch") await runtime.subscribe.sessionWatch(fields.session);
      else await runtime.subscribe.sessionUnwatch(fields.session);
      return null;
    }
    // The file watches of the view (docs/spec/native-surfaces.md#file-watches): the page checks the form of the call, and the host checks
    // the paths and watches them for the view document of the call.
    case "runtime.files.watch": {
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
    case "runtime.files.unwatch": {
      const fields = objectOf(command, params);
      if (!isWatch(fields.watch)) throw new TypeError(`view call ${command} requires watch as a positive integer`);
      await runtime.files.unwatch(fields.watch);
      return null;
    }
    // A command on a named surface of its owner (docs/spec/native-surfaces.md#view-surfaces, view calls): a command of the plugin, which a
    // section view runs on the surface that it follows, or a declared command of a dependency or of the plugin that a category setting
    // names, on a surface of that plugin. The surface is checked as a status watch checks it.
    case "runtime.command.run": {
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
    // The project data of the plugin for the project of the start values of the view (docs/spec/plugins.md#project-data). A view of a
    // project that the window does not show reads and writes that project, so the project is not the shown one.
    case "runtime.data.get":
    case "runtime.data.set":
    case "runtime.data.replace": {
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
    // A subscription to the project data of the plugin, or of a dependency that the call names (docs/spec/plugins.md#project-data).
    case "runtime.data.on": {
      // A view without a project follows the plugin keys only, since no project key of it changes (docs/spec/plugins.md#plugin-data).
      // default: a subscription without params, or with null as runtime.data.on sends it, names no plugin.
      const named = params === null || params === undefined ? undefined : objectOf(command, params).plugin;
      const owner = dataOwnerOf(command, named, plugin, runtime.dependsOn);
      // A service that names a spec surface follows the project data of that surface (event data {key, surface}).
      if (spec) await runtime.subscribe.data(owner === plugin ? undefined : owner, spec.surface);
      else await runtime.subscribe.data(owner === plugin ? undefined : owner);
      return null;
    }
    // The data files of the plugin of the view: an append-only file of a name, a byte range of it, and its remove; with tab true a tab
    // file of the surface of the view, which only a view whose plugin declares surface.unload keeps (docs/spec/native-surfaces.md#data-files).
    case "runtime.dataFile.append": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string") throw new TypeError(`view call ${command} requires a name`);
      if (typeof fields.text !== "string") throw new TypeError(`view call ${command} requires a text`);
      return runtime.dataFile.append(fields.name, fields.text, tabFileOf(command, fields, plugin, runtime));
    }
    case "runtime.dataFile.read": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string") throw new TypeError(`view call ${command} requires a name`);
      if (![fields.from, fields.to].every((value) => Number.isSafeInteger(value) && value >= 0)) {
        throw new TypeError(`view call ${command} requires from and to as non-negative integers`);
      }
      return runtime.dataFile.read(fields.name, fields.from, fields.to, tabFileOf(command, fields, plugin, runtime));
    }
    case "runtime.dataFile.remove": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string") throw new TypeError(`view call ${command} requires a name`);
      await runtime.dataFile.remove(fields.name, tabFileOf(command, fields, plugin, runtime));
      return null;
    }
    case "runtime.links.open":
      if (typeof params !== "string" || params === "") throw new TypeError(`view call ${command} requires a non-empty URL`);
      await runtime.links.open(params);
      return null;
    // A program that the plugin declares runs with the argument texts; an absent args is an empty list (docs/spec/native-surfaces.md#program-runs).
    case "runtime.program.run": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
      const args = Object.hasOwn(fields, "args") ? fields.args : [];
      if (!Array.isArray(args) || !args.every((arg) => typeof arg === "string")) {
        throw new TypeError(`view call ${command} args must be an array of texts`);
      }
      return runtime.program.run(fields.name, args);
    }
    // The open call of a dialog lasts until the dialog closes; the runtime receives the signal of the call, which aborts at every
    // end of the call other than its reply, and removes the dialog then (docs/spec/plugins.md#dialogs).
    case "runtime.dialog.open": {
      const fields = objectOf(command, params);
      if (typeof fields.name !== "string" || fields.name === "") throw new TypeError(`view call ${command} requires a non-empty name`);
      if (Object.keys(fields).some((key) => key !== "name" && key !== "params")) throw new TypeError(`view call ${command} takes only name and params`);
      return runtime.dialog.open(fields.name, Object.hasOwn(fields, "params") ? fields.params : null, signal);
    }
    case "runtime.dialog.close": {
      const fields = objectOf(command, params);
      if (Object.keys(fields).some((key) => key !== "result")) throw new TypeError(`view call ${command} takes only result`);
      await runtime.dialog.close(Object.hasOwn(fields, "result") ? fields.result : null);
      return null;
    }
    case "tab.title":
      tab.title(params);
      return null;
    case "tab.focus":
      tab.focus(params);
      return null;
    // A view of a tab replaces the parameters of its own tab; the workbench checks them against surface.params and stores them with the
    // tab, and a section or a dialog has no tab whose parameters it could replace (docs/spec/plugins.md#pluginjson).
    case "tab.params": {
      const fields = params !== null && typeof params === "object" && !Array.isArray(params) ? params : null;
      if (fields === null || !Object.hasOwn(fields, "params") || Object.keys(fields).length !== 1) {
        throw new TypeError(`view call ${command} takes only params`);
      }
      if (surface.includes("/") || typeof tab?.replaceParams !== "function") throw new Error(`view call ${command} is served to a tab only`);
      await tab.replaceParams(fields.params);
      return null;
    }
    case "tab.footer":
      tab.footer(params);
      return null;
    // A right click in the view opens the surface menu at its point in the window (docs/spec/native-surfaces.md#view-surfaces).
    case "surface.menu": {
      const fields = objectOf(command, params);
      if (!Number.isFinite(fields.x) || !Number.isFinite(fields.y)) throw new TypeError(`view call ${command} requires x and y as finite numbers`);
      if (!runtime.menu.declared()) return false;
      const frame = runtime.menu.frame();
      if (frame === null) throw new Error(`view call ${command} surface ${surface} has no applied frame`);
      await runCore("core.surface.menu", { surface, x: frame.x + fields.x, y: frame.y + fields.y });
      return true;
    }
    case "tab.directory":
      tab.directory(params);
      return null;
    case "tab.modified":
      tab.modified(params);
      return null;
    case "tab.error":
      tab.error(params);
      return null;
    // A notice is checked before the tab receives it; the reply is the id that the workbench assigned to the notice.
    case "tab.notify":
      return tab.notify(checkNotice(objectOf(command, params)));
    case "tab.progress": {
      const fields = checkNoticeProgress(objectOf(command, params));
      tab.progress(fields.id, fields.progress);
      return null;
    }
    case "tab.done": {
      const fields = checkNoticeDone(objectOf(command, params));
      tab.done(fields.id, fields.kind, fields.title);
      return null;
    }
    // The page notices of a view belong to no card (docs/spec/notifications.md#plugin-notices); they take the checks of the tab notices.
    case "page.notify":
      return page.notify(checkNotice(objectOf(command, params)));
    case "page.progress": {
      const fields = checkNoticeProgress(objectOf(command, params));
      page.progress(fields.id, fields.progress);
      return null;
    }
    case "page.done": {
      const fields = checkNoticeDone(objectOf(command, params));
      page.done(fields.id, fields.kind, fields.title);
      return null;
    }
    case "tab.keep": {
      const fields = objectOf(command, params);
      tab.keep(fields.reason, fields.on);
      return null;
    }
    case "runtime.error": {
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
    case "runtime.shortcuts.read":
      return viewShortcuts(shortcuts);
    case "runtime.contributions": {
      // The module of an item is a path of the main page; a view imports it from the core root. folder is the installed folder of the
      // contributor, which a provider names to a program that it runs (docs/spec/plugins.md, provider interface).
      const fields = objectOf(command, params);
      return contributions(fields.point).map(({ plugin: owner, index, item, module, folder }) => ({ plugin: owner, index, item, module: `${CORE_ROOT}${module}`, folder }));
    }
    case "runtime.contributions.fail": {
      const fields = objectOf(command, params);
      if (typeof fields.reason !== "string" || fields.reason === "") throw new TypeError(`view call ${command} requires a non-empty reason`);
      const entry = contributions(fields.point).find((item) => item.plugin === fields.plugin && item.index === fields.index);
      if (!entry) throw new Error(`view call ${command}: ${fields.point} has no connected item ${fields.index} of ${fields.plugin}`);
      entry.fail(fields.reason);
      return null;
    }
    case "runtime.textSize.read":
      return runtime.textSize.read();
    case "runtime.textSize.on":
      await runtime.subscribe.textSize();
      return null;
    case "runtime.log.levels.on":
      await runtime.subscribe.logLevels();
      return null;
    case "runtime.settings.read":
      return runtime.settings.read();
    case "runtime.settings.on":
      await runtime.subscribe.settings();
      return null;
    // The composition and the regions of the view run the page operations of its surface with the named fields only, so a field such
    // as surface in the params reaches no host call (docs/spec/native-surfaces.md#view-surfaces, regions).
    case "composition.declaration":
      return composition.declaration();
    case "composition.place": {
      const fields = objectOf(command, params);
      if (!Array.isArray(fields.regions) || !Array.isArray(fields.overlays)) {
        throw new TypeError(`view call ${command} requires the arrays regions and overlays`);
      }
      return composition.place(fields.regions, fields.overlays);
    }
    case "composition.report":
      if (typeof params !== "string" || params === "") throw new TypeError(`view call ${command} requires a non-empty text`);
      return composition.report(params);
    case "document.attach":
      return composition.document.attach(regionOf(command, params).name);
    case "document.load": {
      const fields = regionOf(command, params);
      return composition.document.load(fields.name, fields.url);
    }
    case "document.zoom": {
      const fields = regionOf(command, params);
      return composition.document.zoom(fields.name, fields.zoom);
    }
    case "document.go": {
      const fields = regionOf(command, params);
      return composition.document.go(fields.name, fields.action, fields.offset);
    }
    case "document.capture": {
      const fields = regionOf(command, params);
      return composition.document.capture(fields.name, fields.options);
    }
    case "document.boxes": {
      const fields = regionOf(command, params);
      return composition.document.boxes(fields.name, fields.selector, fields.properties);
    }
    case "document.post": {
      const fields = regionOf(command, params);
      return composition.document.post(fields.name, fields.message);
    }
    case "document.subscribe": {
      const fields = regionOf(command, params);
      // The hosts reply {handle}; the view call replies the handle number, by which the region record of the view keys the
      // messages and the close of the subscription.
      const reply = await composition.document.subscribe(fields.name, fields.stream);
      if (!Number.isSafeInteger(reply?.handle) || reply.handle < 0) {
        throw new Error(`document.subscribe ${fields.name} ${fields.stream}: the host reply has no handle: ${JSON.stringify(reply)}`);
      }
      return reply.handle;
    }
    case "document.unsubscribe": {
      const fields = regionOf(command, params);
      return composition.document.unsubscribe(fields.name, fields.handle);
    }
    case "document.detach":
      return composition.document.detach(regionOf(command, params).name);
    case "image.attach": {
      const fields = regionOf(command, params);
      return composition.image.attach(fields.name, fields.sidecar);
    }
    case "image.focus":
      return composition.image.focus(regionOf(command, params).name);
    case "image.caret": {
      const fields = regionOf(command, params);
      return composition.image.caret(fields.name, fields.x, fields.y, fields.width, fields.height);
    }
    case "image.text": {
      const fields = regionOf(command, params);
      return composition.image.text(fields.name, fields.text);
    }
    case "image.detach":
      return composition.image.detach(regionOf(command, params).name);
    default:
      break;
  }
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
